//! What of `partition` is drawn with egui, for apps written to egui itself.
use super::*;
use egui::ColorImage;

impl Partition {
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
