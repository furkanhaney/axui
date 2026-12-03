//! Ordered planar partitions — an anytime image code for thumbnails (EXPERIMENTAL).
//!
//! An image is described by an ordered list of *sites*. The first `k` sites, for any `k`, give
//! a complete partition of the image (the Voronoi cells of those sites), and every cell is one
//! flat colour. Sites are ordered by value: site 1 alone is the best one-cell picture, sites
//! 1..2 the best two-cell picture, and so on — so a prefix of the *bytes* is a valid, smaller
//! picture, and streaming more bytes only refines it. Nothing is ever rewritten.
//!
//! Why this exists (measured on 1,024 COCO crops, 2026-09-02, `research/image-encode`): at
//! 8 to 64 cells a thumbnail is 62 to 454 bytes, a regime no JPEG can reach at all (its floor
//! is ~300 B), and it decodes with arithmetic — no codec, no model, any tier from a fridge to a
//! data center. Above ~64 cells JPEG wins on PSNR; this is not a codec, it is a thumbnail and a
//! placeholder that happens to be a partition. Consumers gate it behind a preference.
//!
//! # Wire format
//!
//! Little-endian. A 6-byte header — `width: u16`, `height: u16`, `k: u16` — then `k` sites of
//! 7 bytes each: `x: u16`, `y: u16` (position over the image, `0..=65535` ↦ `[0, 1)`), and
//! `r g b: u8`. `k` in the header is the number of sites the *writer* had; a reader accepts
//! fewer trailing sites than that (a truncated stream is a valid prefix) and ignores bytes
//! past the last whole site.
//!
//! # Baking
//!
//! [`Partition::bake`] is the greedy split tree: start with one cell, repeatedly add a site at
//! the worst cell's maximum-error pixel, reassign pixels incrementally, and relax the two
//! affected sites onto the colour-aware centroids of their union (three steps). `O(pixels × k)`,
//! no allocation per step beyond the site list, no floating-point drama: a 128 px image at
//! 64 sites bakes in single-digit milliseconds. Its ordering is the insertion order, which is
//! exactly the prefix property. A learned ordering (nested dropout over sites) scores 0.3–1.4 dB
//! better at low `k` in the research runs; the greedy tree is what fits in a kit with one
//! dependency, and its output is byte-compatible with anything better that bakes later.
//!
//! Colour per site: a single stored colour has to serve the cell at every prefix it appears in
//! (the stream is append-only, so a later site may not rewrite an earlier colour). The stored
//! value is the pixel-weighted mean of the site's cell across the power-of-two prefixes and the
//! full chain — the closed form of the learned colour in the research runs, which measured
//! 0.3–0.5 dB under exact per-prefix means. That is the price of never rewriting a byte.

use egui::ColorImage;

/// Bytes in the header: `width: u16`, `height: u16`, `k: u16`.
pub const HEADER_BYTES: usize = 6;
/// Bytes per site: `x: u16`, `y: u16`, `r g b: u8`.
pub const SITE_BYTES: usize = 7;

/// One site: a position over the image (`0..=65535` ↦ `[0, 1)` on each axis) and its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Site {
    pub x: u16,
    pub y: u16,
    pub rgb: [u8; 3],
}

impl Site {
    #[inline]
    fn fx(self) -> f32 {
        (f32::from(self.x) + 0.5) / 65536.0
    }
    #[inline]
    fn fy(self) -> f32 {
        (f32::from(self.y) + 0.5) / 65536.0
    }
}

/// An ordered partition of an image: the source dimensions it was baked from, and its sites
/// in value order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Partition {
    pub width: u16,
    pub height: u16,
    pub sites: Vec<Site>,
}

impl Partition {
    /// Serialize: header + every site, in order. `k` in the header is `sites.len()` (saturated
    /// to `u16::MAX`).
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let k = u16::try_from(self.sites.len()).unwrap_or(u16::MAX);
        let mut out = Vec::with_capacity(HEADER_BYTES + SITE_BYTES * usize::from(k));
        out.extend_from_slice(&self.width.to_le_bytes());
        out.extend_from_slice(&self.height.to_le_bytes());
        out.extend_from_slice(&k.to_le_bytes());
        for s in self.sites.iter().take(usize::from(k)) {
            out.extend_from_slice(&s.x.to_le_bytes());
            out.extend_from_slice(&s.y.to_le_bytes());
            out.extend_from_slice(&s.rgb);
        }
        out
    }

    /// Parse. Accepts a *truncated* stream: whatever whole sites are present are the prefix;
    /// the header's `k` is an upper bound, not a requirement. `None` only when there is not
    /// even a header, or the dimensions are zero.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < HEADER_BYTES {
            return None;
        }
        let width = u16::from_le_bytes([bytes[0], bytes[1]]);
        let height = u16::from_le_bytes([bytes[2], bytes[3]]);
        let k = usize::from(u16::from_le_bytes([bytes[4], bytes[5]]));
        if width == 0 || height == 0 {
            return None;
        }
        let avail = (bytes.len() - HEADER_BYTES) / SITE_BYTES;
        let n = k.min(avail);
        let mut sites = Vec::with_capacity(n);
        for i in 0..n {
            let b = &bytes[HEADER_BYTES + i * SITE_BYTES..HEADER_BYTES + (i + 1) * SITE_BYTES];
            sites.push(Site {
                x: u16::from_le_bytes([b[0], b[1]]),
                y: u16::from_le_bytes([b[2], b[3]]),
                rgb: [b[4], b[5], b[6]],
            });
        }
        Some(Self {
            width,
            height,
            sites,
        })
    }

    /// The first `k` sites (all of them if `k` exceeds the count) — itself a valid partition.
    #[must_use]
    pub fn prefix(&self, k: usize) -> Self {
        Self {
            width: self.width,
            height: self.height,
            sites: self.sites[..k.min(self.sites.len())].to_vec(),
        }
    }

    /// Render the first `k` sites (all if `k` exceeds the count) as an `out_w × out_h` image:
    /// every output pixel takes the colour of its nearest site, positions scaled to the output.
    /// The output is the whole source extent; a consumer wanting a square tile crops or letterboxes.
    /// Zero sites renders opaque black.
    #[must_use]
    pub fn render(&self, k: usize, out_w: usize, out_h: usize) -> ColorImage {
        let k = k.min(self.sites.len());
        let mut buf = vec![0u8; 3 * out_w * out_h];
        if k == 0 || out_w == 0 || out_h == 0 {
            return ColorImage::from_rgb([out_w, out_h], &buf);
        }
        // Scale sites to output pixel units once; aspect is the source's, mapped onto the output.
        let sx: Vec<(f32, f32, [u8; 3])> = self.sites[..k]
            .iter()
            .map(|s| (s.fx() * out_w as f32, s.fy() * out_h as f32, s.rgb))
            .collect();
        let pts: Vec<(f32, f32)> = sx.iter().map(|s| (s.0, s.1)).collect();
        let grid = SiteGrid::build(&pts, out_w, out_h);
        for y in 0..out_h {
            let py = y as f32 + 0.5;
            for x in 0..out_w {
                let pxx = x as f32 + 0.5;
                let mut best = f32::INFINITY;
                let mut col = [0u8; 3];
                grid.visit(pxx, py, |j| {
                    let (cx, cy, c) = sx[j];
                    let d = (cx - pxx) * (cx - pxx) + (cy - py) * (cy - py);
                    if d < best {
                        best = d;
                        col = c;
                    }
                    best
                });
                let o = 3 * (y * out_w + x);
                buf[o..o + 3].copy_from_slice(&col);
            }
        }
        ColorImage::from_rgb([out_w, out_h], &buf)
    }

    /// Render like [`Self::render`], but blend colours across nearby sites: each output pixel
    /// takes a distance-weighted mix of its nearest `NEIGHBOURS` sites, weights
    /// `exp(-d² / τ)` with `τ = softness × mean cell area` (in output pixels). `softness` near
    /// 0 is the flat partition; 0.5 to 1.0 smooths the facet texture at high site counts while
    /// leaving boundaries where sites are dense: the blend width follows the local site spacing,
    /// so a dense edge stays crisp beside a sparse flat region.
    /// Same bytes, a different decode — nothing is stored for it.
    #[must_use]
    pub fn render_soft(&self, k: usize, out_w: usize, out_h: usize, softness: f32) -> ColorImage {
        const NEIGHBOURS: usize = 4;
        /// Colour distance² (8-bit units) at which a neighbour's blend weight falls by e.
        const COLOUR_SIGMA2: f32 = 40.0 * 40.0;
        let k = k.min(self.sites.len());
        if k <= 1 || softness <= 0.0 {
            return self.render(k, out_w, out_h);
        }
        let mut buf = vec![0u8; 3 * out_w * out_h];
        if out_w == 0 || out_h == 0 {
            return ColorImage::from_rgb([out_w, out_h], &buf);
        }
        let sx: Vec<(f32, f32, [f32; 3])> = self.sites[..k]
            .iter()
            .map(|s| {
                (
                    s.fx() * out_w as f32,
                    s.fy() * out_h as f32,
                    [
                        f32::from(s.rgb[0]),
                        f32::from(s.rgb[1]),
                        f32::from(s.rgb[2]),
                    ],
                )
            })
            .collect();
        let n = NEIGHBOURS.min(k);
        let pts: Vec<(f32, f32)> = sx.iter().map(|s| (s.0, s.1)).collect();
        let grid = SiteGrid::build(&pts, out_w, out_h);
        // Blend width is LOCAL: each site's scale is the squared distance to its nearest other
        // site (its spacing²), and a pixel blends at `softness` × the smaller scale of its two
        // nearest sites — at softness 1 the ramp spans about half a cell. A global width tied to the mean cell area
        // smeared dense edge cells into their flat neighbours once the baker started
        // allocating sites where the error is (cells differ in size by orders of magnitude).
        let scale: Vec<f32> = pts
            .iter()
            .enumerate()
            .map(|(j, &(x, y))| {
                let mut best = f32::INFINITY;
                grid.visit(x, y, |i| {
                    if i != j {
                        let (ox, oy) = pts[i];
                        let d = (ox - x) * (ox - x) + (oy - y) * (oy - y);
                        if d < best {
                            best = d;
                        }
                    }
                    best
                });
                if best.is_finite() {
                    best
                } else {
                    (out_w * out_h) as f32
                }
            })
            .collect();
        let mut best: [(f32, usize); NEIGHBOURS] = [(f32::INFINITY, 0); NEIGHBOURS];
        for y in 0..out_h {
            let py = y as f32 + 0.5;
            for x in 0..out_w {
                let pxx = x as f32 + 0.5;
                best.fill((f32::INFINITY, 0));
                grid.visit(pxx, py, |j| {
                    let (cx, cy, _) = sx[j];
                    let d = (cx - pxx) * (cx - pxx) + (cy - py) * (cy - py);
                    if d < best[n - 1].0 {
                        // insertion into the small sorted list
                        let mut i = n - 1;
                        while i > 0 && best[i - 1].0 > d {
                            best[i] = best[i - 1];
                            i -= 1;
                        }
                        best[i] = (d, j);
                    }
                    best[n - 1].0 // the walk may stop once the ring cannot beat the n-th best
                });
                let d0 = best[0].0;
                let tau = (softness * scale[best[0].1].min(scale[best[1.min(n - 1)].1])).max(1e-3);
                let (mut acc, mut wsum) = ([0.0f32; 3], 0.0f32);
                let c0 = sx[best[0].1].2;
                for &(d, j) in &best[..n] {
                    let c = sx[j].2;
                    // Bilateral: a site only blends into its neighbour when their colours are
                    // close, so facet seams between like cells soften while true edges stay.
                    let dc = (c[0] - c0[0]) * (c[0] - c0[0])
                        + (c[1] - c0[1]) * (c[1] - c0[1])
                        + (c[2] - c0[2]) * (c[2] - c0[2]);
                    let w = (-(d - d0) / tau - dc / COLOUR_SIGMA2).exp();
                    acc[0] += w * c[0];
                    acc[1] += w * c[1];
                    acc[2] += w * c[2];
                    wsum += w;
                }
                let ch = |v: f32| (v / wsum).round().clamp(0.0, 255.0) as u8;
                let o = 3 * (y * out_w + x);
                buf[o] = ch(acc[0]);
                buf[o + 1] = ch(acc[1]);
                buf[o + 2] = ch(acc[2]);
            }
        }
        ColorImage::from_rgb([out_w, out_h], &buf)
    }

    /// Bake an ordered partition of an RGB image (`rgb.len() == 3 * width * height`) with up
    /// to `k` sites. The algorithm is the split tree from the image-encode study: every round,
    /// every cell that still has error is split once, the new site placed at the best of an
    /// 8×8 candidate lattice over the cell's bounding box by exact two-region SSE reduction; the
    /// tree is grown to 4× the requested budget and the first `k` sites are read off
    /// a heap over the tree keyed by gain plus 0.5× the best gain the split unlocks, so
    /// flat regions never spend sites that edges could use and every prefix is a valid cut of the
    /// tree. Cost is `O(pixels × 64 × rounds)`; a 512 px image with 8,192 sites takes well under
    /// a second. An empty image yields an empty partition; `k == 0` yields no sites.
    #[must_use]
    pub fn bake(rgb: &[u8], width: usize, height: usize, k: usize) -> Self {
        Self::bake_from(&[], rgb, width, height, k)
    }

    /// Extend this partition to `k` sites against a (possibly larger) rendition of the same
    /// image: the existing sites — positions AND stored colours — are kept byte-for-byte as the
    /// prefix, and the split tree continues from their cells. This is how the fleet store grows
    /// one chain rung by rung (256 → 2048 → 8192) as larger consumers ask, without a small tile
    /// ever changing its look. Returns `self` unchanged (re-dimensioned) if `k` is not larger.
    #[must_use]
    pub fn extend(&self, rgb: &[u8], width: usize, height: usize, k: usize) -> Self {
        if k <= self.sites.len() {
            let mut p = self.clone();
            p.width = u16::try_from(width).unwrap_or(u16::MAX);
            p.height = u16::try_from(height).unwrap_or(u16::MAX);
            return p;
        }
        Self::bake_from(&self.sites, rgb, width, height, k)
    }

    fn bake_from(seed: &[Site], rgb: &[u8], width: usize, height: usize, k: usize) -> Self {
        let n = width * height;
        let w16 = u16::try_from(width).unwrap_or(u16::MAX);
        let h16 = u16::try_from(height).unwrap_or(u16::MAX);
        let mut part = Self {
            width: w16,
            height: h16,
            sites: Vec::new(),
        };
        if n == 0 || k == 0 || rgb.len() < 3 * n {
            return part;
        }
        let cols: Vec<[f32; 3]> = (0..n)
            .map(|i| {
                [
                    f32::from(rgb[3 * i]),
                    f32::from(rgb[3 * i + 1]),
                    f32::from(rgb[3 * i + 2]),
                ]
            })
            .collect();
        // Pixel centres in pixel units; sites live in the same frame until the very end.
        let px = |i: usize| -> (f32, f32) { ((i % width) as f32 + 0.5, (i / width) as f32 + 0.5) };
        let target = (k * OVERSPLIT).min(n).max(seed.len());
        let seeds = seed.len().max(1);
        let mut sites: Vec<(f32, f32)> = if seed.is_empty() {
            vec![(width as f32 / 2.0, height as f32 / 2.0)]
        } else {
            seed.iter()
                .map(|s| (s.fx() * width as f32, s.fy() * height as f32))
                .collect()
        };
        let mut parent: Vec<usize> = vec![usize::MAX; seeds];
        let mut gain: Vec<f32> = vec![0.0; seeds];
        let mut label = vec![0u32; n];
        let mut order_buf = vec![0u32; n];
        if seeds > 1 {
            relabel(&sites, &mut label, width, height, &px);
        }
        while sites.len() < target {
            // Group pixels by cell (counting sort).
            let m = sites.len();
            let mut starts = vec![0usize; m + 1];
            for &l in &label {
                starts[l as usize + 1] += 1;
            }
            for j in 0..m {
                starts[j + 1] += starts[j];
            }
            let mut fill = starts.clone();
            for (i, &l) in label.iter().enumerate() {
                order_buf[fill[l as usize]] = i as u32;
                fill[l as usize] += 1;
            }
            let mut born: Vec<(usize, (f32, f32), f32)> = Vec::new();
            for j in 0..m {
                let cell = &order_buf[starts[j]..starts[j + 1]];
                if let Some((pos, g)) = best_split(cell, &cols, &px, sites[j]) {
                    born.push((j, pos, g));
                }
            }
            if born.is_empty() {
                break; // every cell is flat or single-pixel: more sites cannot help
            }
            for (j, pos, g) in born {
                sites.push(pos);
                parent.push(j);
                gain.push(g);
            }
            // Global nearest-site labels: the state stays a true Voronoi partition.
            relabel(&sites, &mut label, width, height, &px);
        }
        let order = tree_order(&parent, &gain, seeds, k);
        let site_pos: Vec<(f32, f32)> = order.iter().map(|&s| sites[s]).collect();
        // Stored colour: one colour per site must serve its cell at EVERY prefix it appears in.
        // Under a log-uniform prefix distribution the best single colour is the pixel-weighted
        // mean of the site's cell across the power-of-two prefixes (plus the full chain) — the
        // closed form of the learned colour in the research runs. Each prefix is one exact
        // nearest-site pass over the pixels through the bucket grid.
        let kk = site_pos.len();
        let mut lad_sum = vec![[0.0f32; 3]; kk];
        let mut lad_cnt = vec![0.0f32; kk];
        // Seeds keep their bytes: only prefixes that contain new sites are visited.
        let mut prefixes: Vec<usize> = (0..)
            .map(|e| 1usize << e)
            .take_while(|&p| p < kk)
            .filter(|&p| p > seed.len())
            .collect();
        prefixes.push(kk);
        for &p in &prefixes {
            let grid = SiteGrid::build(&site_pos[..p], width, height);
            for (i, c) in cols.iter().enumerate() {
                let (x, y) = px(i);
                let (mut best, mut bj) = (f32::INFINITY, 0usize);
                grid.visit(x, y, |s| {
                    let (sx, sy) = site_pos[s];
                    let d = (x - sx) * (x - sx) + (y - sy) * (y - sy);
                    if d < best {
                        best = d;
                        bj = s;
                    }
                    best
                });
                lad_sum[bj][0] += c[0];
                lad_sum[bj][1] += c[1];
                lad_sum[bj][2] += c[2];
                lad_cnt[bj] += 1.0;
            }
        }
        part.sites = site_pos
            .iter()
            .enumerate()
            .map(|(j, &(x, y))| {
                if j < seed.len() {
                    return seed[j];
                }
                let c = lad_cnt[j].max(1.0);
                let ch = |v: f32| (v / c).round().clamp(0.0, 255.0) as u8;
                Site {
                    x: (x / width as f32 * 65536.0).clamp(0.0, 65535.0) as u16,
                    y: (y / height as f32 * 65536.0).clamp(0.0, 65535.0) as u16,
                    rgb: [ch(lad_sum[j][0]), ch(lad_sum[j][1]), ch(lad_sum[j][2])],
                }
            })
            .collect();
        part
    }

    /// Mean squared error (per channel, 0..=255 units) of `render(k)` against an RGB image of
    /// the partition's own dimensions. A diagnostic for tests and tuning; `None` if the
    /// buffer does not match.
    #[must_use]
    pub fn mse(&self, k: usize, rgb: &[u8]) -> Option<f32> {
        let (w, h) = (usize::from(self.width), usize::from(self.height));
        if rgb.len() != 3 * w * h || w == 0 || h == 0 {
            return None;
        }
        let img = self.render(k, w, h);
        let mut acc = 0.0f64;
        for (i, c) in img.pixels.iter().enumerate() {
            for ch in 0..3 {
                let d = f64::from(c[ch]) - f64::from(rgb[3 * i + ch]);
                acc += d * d;
            }
        }
        Some((acc / (3 * w * h) as f64) as f32)
    }
}

/// Uniform bucket grid over sites in output-pixel space: nearest-site queries visit the 3×3
/// buckets around a pixel (expanding rings until a candidate is found), so rendering is
/// O(pixels × sites per bucket) instead of O(pixels × sites). Buckets are sized so a bucket
/// holds ~2 sites on average.
struct SiteGrid {
    cols: usize,
    rows: usize,
    cell_w: f32,
    cell_h: f32,
    starts: Vec<usize>, // bucket -> first index into `order` (len = cols*rows + 1)
    order: Vec<usize>,  // site indices grouped by bucket
}

impl SiteGrid {
    fn build(pts: &[(f32, f32)], out_w: usize, out_h: usize) -> Self {
        let n = pts.len().max(1);
        let target_buckets = (n as f32 / 2.0).max(1.0);
        let aspect = out_w as f32 / out_h.max(1) as f32;
        let rows = ((target_buckets / aspect).sqrt().ceil() as usize).clamp(1, 512);
        let cols = ((target_buckets / rows as f32).ceil() as usize).clamp(1, 512);
        let cell_w = out_w as f32 / cols as f32;
        let cell_h = out_h as f32 / rows as f32;
        let mut counts = vec![0usize; cols * rows + 1];
        let bucket = |x: f32, y: f32| -> usize {
            let cx = ((x / cell_w) as usize).min(cols - 1);
            let cy = ((y / cell_h) as usize).min(rows - 1);
            cy * cols + cx
        };
        for &(x, y) in pts {
            counts[bucket(x, y) + 1] += 1;
        }
        for i in 1..counts.len() {
            counts[i] += counts[i - 1];
        }
        let starts = counts.clone();
        let mut fill = counts;
        let mut order = vec![0usize; pts.len()];
        for (i, &(x, y)) in pts.iter().enumerate() {
            let b = bucket(x, y);
            order[fill[b]] = i;
            fill[b] += 1;
        }
        Self {
            cols,
            rows,
            cell_w,
            cell_h,
            starts,
            order,
        }
    }

    /// Visit candidate sites for the pixel at (x, y), ring by ring outward from its bucket.
    /// `f` is called per candidate and returns the caller's current best squared distance;
    /// the walk stops once the next ring cannot hold anything closer (every site in ring `r`
    /// is at least `(r - 1) × min cell` away), so the true nearest is always visited.
    fn visit(&self, x: f32, y: f32, mut f: impl FnMut(usize) -> f32) {
        let cx = ((x / self.cell_w) as isize).clamp(0, self.cols as isize - 1);
        let cy = ((y / self.cell_h) as isize).clamp(0, self.rows as isize - 1);
        let max_ring = self.cols.max(self.rows) as isize;
        let min_cell = self.cell_w.min(self.cell_h);
        let mut best = f32::INFINITY;
        for r in 0..=max_ring {
            if r >= 1 {
                let reach = (r - 1) as f32 * min_cell;
                if reach * reach > best {
                    break;
                }
            }
            for by in (cy - r)..=(cy + r) {
                if by < 0 || by >= self.rows as isize {
                    continue;
                }
                for bx in (cx - r)..=(cx + r) {
                    if bx < 0 || bx >= self.cols as isize {
                        continue;
                    }
                    if (by - cy).abs() != r && (bx - cx).abs() != r {
                        continue; // interior of the ring: already visited
                    }
                    let b = by as usize * self.cols + bx as usize;
                    for &i in &self.order[self.starts[b]..self.starts[b + 1]] {
                        best = f(i).min(best);
                    }
                }
            }
        }
    }
}

/// The tree is grown to this multiple of the requested budget; the prefix cut then allocates
/// sites where the error is, instead of one per cell per round.
const OVERSPLIT: usize = 4;
/// Candidate lattice per cell: `GRID × GRID` positions over the cell's bounding box.
const GRID: usize = 8;
/// Non-myopic heap key: a split's gain plus this fraction of the best gain among the two
/// splits it unlocks (the cell's next split and the new cell's first).
const LOOKAHEAD: f32 = 0.5;

/// Global nearest-site labels for every pixel through the bucket grid.
fn relabel(
    sites: &[(f32, f32)],
    label: &mut [u32],
    width: usize,
    height: usize,
    px: &impl Fn(usize) -> (f32, f32),
) {
    let grid = SiteGrid::build(sites, width, height);
    for (i, l) in label.iter_mut().enumerate() {
        let (x, y) = px(i);
        let (mut best, mut bj) = (f32::INFINITY, 0usize);
        grid.visit(x, y, |s| {
            let (sx, sy) = sites[s];
            let d = (x - sx) * (x - sx) + (y - sy) * (y - sy);
            if d < best {
                best = d;
                bj = s;
            }
            best
        });
        *l = bj as u32;
    }
}

/// Best split of one cell: the candidate on the lattice whose two-region SSE (pixels nearer the
/// candidate vs. pixels staying with the current site) is lowest. `None` when the cell cannot
/// improve (fewer than two pixels, flat, or no candidate takes any pixel).
fn best_split(
    cell: &[u32],
    cols: &[[f32; 3]],
    px: &impl Fn(usize) -> (f32, f32),
    site: (f32, f32),
) -> Option<((f32, f32), f32)> {
    if cell.len() < 2 {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f32::INFINITY, f32::INFINITY, 0.0f32, 0.0f32);
    let (mut s, mut q) = ([0.0f32; 3], 0.0f32);
    for &i in cell {
        let (x, y) = px(i as usize);
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
        let c = cols[i as usize];
        s[0] += c[0];
        s[1] += c[1];
        s[2] += c[2];
        q += c[0] * c[0] + c[1] * c[1] + c[2] * c[2];
    }
    let n = cell.len() as f32;
    let sse = q - (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]) / n;
    if sse <= 1e-3 {
        return None;
    }
    // Lattice over the bounding box, extended by half a pixel so edge pixels sit inside it.
    let (bx, by, bw, bh) = (x0 - 0.5, y0 - 0.5, x1 - x0 + 1.0, y1 - y0 + 1.0);
    let mut cand = [(0.0f32, 0.0f32); GRID * GRID];
    for (c, slot) in cand.iter_mut().enumerate() {
        let (ix, iy) = ((c % GRID) as f32, (c / GRID) as f32);
        *slot = (
            bx + (ix + 0.5) / GRID as f32 * bw,
            by + (iy + 0.5) / GRID as f32 * bh,
        );
    }
    let mut n1 = [0.0f32; GRID * GRID];
    let mut s1 = [[0.0f32; 3]; GRID * GRID];
    let mut q1 = [0.0f32; GRID * GRID];
    for &i in cell {
        let (x, y) = px(i as usize);
        let d_old = (x - site.0) * (x - site.0) + (y - site.1) * (y - site.1);
        let c = cols[i as usize];
        let cq = c[0] * c[0] + c[1] * c[1] + c[2] * c[2];
        for (k, &(cx, cy)) in cand.iter().enumerate() {
            let d = (x - cx) * (x - cx) + (y - cy) * (y - cy);
            if d < d_old {
                n1[k] += 1.0;
                s1[k][0] += c[0];
                s1[k][1] += c[1];
                s1[k][2] += c[2];
                q1[k] += cq;
            }
        }
    }
    let mut best: Option<(usize, f32)> = None;
    for k in 0..GRID * GRID {
        let m1 = n1[k];
        let m0 = n - m1;
        if m1 <= 0.0 || m0 <= 0.0 {
            continue;
        }
        let a = s1[k];
        let b = [s[0] - a[0], s[1] - a[1], s[2] - a[2]];
        let sse1 = q1[k] - (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]) / m1;
        let sse0 = (q - q1[k]) - (b[0] * b[0] + b[1] * b[1] + b[2] * b[2]) / m0;
        let g = sse - sse1 - sse0;
        if g > 0.0 && best.is_none_or(|(_, bg)| g > bg) {
            best = Some((k, g));
        }
    }
    best.map(|(k, g)| (cand[k], g))
}

/// Dependency-compatible prefix order over the split tree: a heap keyed by gain (plus the
/// lookahead term) in which a split becomes available once the split that made its cell has
/// been taken. The first `seeds` sites are roots, emitted first in their given order (a seeded
/// bake keeps its prefix). Returns the first `k` site indices.
fn tree_order(parent: &[usize], gain: &[f32], seeds: usize, k: usize) -> Vec<usize> {
    let m = parent.len();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); m];
    for s in seeds..m {
        children[parent[s]].push(s);
    }
    // key = own gain + LOOKAHEAD × best of (next split of the parent cell, first split of this cell)
    let mut key = gain.to_vec();
    for j in 0..m {
        for (i, &s) in children[j].iter().enumerate() {
            let next_sibling = children[j].get(i + 1).map(|&t| gain[t]);
            let first_child = children[s].first().map(|&t| gain[t]);
            let unlocked = next_sibling.unwrap_or(0.0).max(first_child.unwrap_or(0.0));
            key[s] += LOOKAHEAD * unlocked;
        }
    }
    #[derive(PartialEq)]
    struct Item(f32, usize);
    impl Eq for Item {}
    impl PartialOrd for Item {
        fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
            Some(self.cmp(o))
        }
    }
    impl Ord for Item {
        fn cmp(&self, o: &Self) -> std::cmp::Ordering {
            self.0.total_cmp(&o.0).then(o.1.cmp(&self.1))
        }
    }
    let mut next = vec![0usize; m];
    let mut heap = std::collections::BinaryHeap::new();
    let mut push = |j: usize, heap: &mut std::collections::BinaryHeap<Item>| {
        if next[j] < children[j].len() {
            let s = children[j][next[j]];
            next[j] += 1;
            heap.push(Item(key[s], s));
        }
    };
    let mut order: Vec<usize> = (0..seeds).collect();
    for s in 0..seeds {
        push(s, &mut heap);
    }
    while order.len() < k {
        let Some(Item(_, s)) = heap.pop() else { break };
        order.push(s);
        push(parent[s], &mut heap);
        push(s, &mut heap);
    }
    order
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
