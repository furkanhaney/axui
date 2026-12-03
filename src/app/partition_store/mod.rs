//! The fleet's one partition store: bake once, read everywhere.
//!
//! Every Rasat app that shows a picture (a Files tile, a Studio task thumb, a Viewer strip, a
//! Launcher card) wants the same thing — an ordered planar partition of that picture — and the
//! wire format is append-only, so ONE bake at the standard budget serves every size by prefix.
//! Baking it once per app was three bakes of the same bytes; this module puts the bake at the
//! LCA of its consumers:
//!
//! - **One standard.** [`STANDARD`] fixes the bake ladder, denoise and soft-decode width, and
//!   [`sites_for_edge`] says how much of a chain a given pixel budget deserves. An app never picks
//!   numbers.
//! - **One key.** [`content_key`] hashes the SOURCE bytes (128-bit FNV-1a), so the same photo in
//!   two folders (or two apps) is one entry, and a rewritten file is a new one. Paths and mtimes
//!   are not keys. Accidental collision at 128 bits is not a failure mode worth designing for;
//!   adversarial collision is not what a cache defends against.
//! - **One place.** [`PartitionStore::open`] resolves `$RASAT_CACHE_DIR`, else `$XDG_CACHE_HOME/rasat`,
//!   else `$HOME/.cache/rasat`, then `partitions/<key>.part`. Writes are atomic (temp + rename)
//!   so a crashed bake never leaves a half file — and a half file would still decode, because
//!   the format tolerates truncation.
//!
//! Decoding the source (JPEG, PNG, PDF page…) stays with the app: the kit has no image codec
//! and wants none. The app decodes to RGB, the kit prepares, bakes, stores and renders.
//!
//! - **Progressive.** The chain is append-only, so the store bakes in RUNGS (256 sites at 128 px,
//!   2,048 at 256 px, 8,192 at 512 px) and EXTENDS the stored chain in place when a larger
//!   consumer asks: a folder of 2,000 unseen photos costs 2,000 tile-sized bakes, not 2,000 full
//!   ones, and a tile never changes its look when the preview later grows the same entry.
//!
//! ```text
//! bytes ──content_key──▶ key ──PartitionStore::get_or_bake(key, edge, decode)──▶ Partition
//!    hit with enough sites: read      short: decode → prepare at the rung → extend → put
//! ```

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::components::partition::Partition;

/// The one bake budget every Rasat surface shares. A picture baked at this standard serves a
/// 104 px card and a 1536 px preview alike, by prefix — and it is baked in rungs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standard {
    /// Bake rungs `(edge, sites)`, ascending: the source is reduced to `edge` on its long side
    /// and the chain is extended to `sites`. The last rung is the full standard.
    pub rungs: [(usize, usize); 3],
    /// Pixels per site at the full rung; with [`sites_for_edge`] it decides how much of the
    /// chain a render of a given size reads.
    pub pixels_per_site: usize,
    /// Gaussian sigma (px at the FULL bake edge) applied before baking, so cells follow
    /// structure rather than sensor noise; scaled down with the rung edge.
    pub denoise_sigma: f32,
    /// [`Partition::render_soft`] width for the standard decode.
    pub softness: f32,
}

impl Standard {
    /// The full rung: `(edge, sites)`.
    #[must_use]
    pub const fn top(&self) -> (usize, usize) {
        self.rungs[self.rungs.len() - 1]
    }

    /// The smallest rung whose chain has at least `sites` sites (the top rung if none does).
    #[must_use]
    pub fn rung_for(&self, sites: usize) -> (usize, usize) {
        self.rungs
            .iter()
            .copied()
            .find(|&(_, s)| s >= sites)
            .unwrap_or(self.top())
    }
}

/// The current standard. Changing it is a fleet decision: bump [`STORE_VERSION`] with it so old
/// entries are not served as new ones.
pub const STANDARD: Standard = Standard {
    rungs: [(128, 256), (256, 2048), (512, 8192)],
    pixels_per_site: 32,
    denoise_sigma: 1.5,
    softness: 0.6,
};

/// How many sites a render with its long side at `edge` deserves: one site per
/// [`Standard::pixels_per_site`] output pixels, clamped to `[64, full]`. Every consumer reads
/// this instead of deciding for itself.
#[must_use]
pub fn sites_for_edge(edge: usize) -> usize {
    let (top_edge, top_sites) = STANDARD.top();
    let e = edge.max(1).min(top_edge);
    (e * e / STANDARD.pixels_per_site).clamp(64, top_sites)
}

/// Bumped whenever [`STANDARD`] or the baker changes in a way that makes stored entries
/// stale. It is part of the on-disk directory name, so a new version starts empty.
pub const STORE_VERSION: u32 = 2;

/// Environment variable that overrides the cache root (tests, sandboxes, portable installs).
pub const CACHE_DIR_ENV: &str = "RASAT_CACHE_DIR";

/// 128-bit FNV-1a over the source bytes: the store key. Not cryptographic — it names a cache
/// entry, it does not authenticate one — but wide enough that an accidental collision (which
/// would serve the wrong picture) is not a failure mode to plan around.
#[must_use]
pub fn content_key(bytes: &[u8]) -> u128 {
    const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;
    let mut h: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    for &b in bytes {
        h ^= u128::from(b);
        h = h.wrapping_mul(PRIME);
    }
    h ^= bytes.len() as u128;
    h.wrapping_mul(PRIME)
}

/// Reduce an RGB image to `edge` on its long side (area average) and denoise it (separable
/// Gaussian, sigma scaled to the edge). Returns `(rgb, width, height)`. Small images are only
/// denoised.
#[must_use]
pub fn prepare(
    rgb: &[u8],
    width: usize,
    height: usize,
    edge: usize,
    standard: &Standard,
) -> (Vec<u8>, usize, usize) {
    if width == 0 || height == 0 || rgb.len() < 3 * width * height {
        return (Vec::new(), 0, 0);
    }
    let long = width.max(height);
    let (small, sw, sh) = if long > edge {
        let scale = edge as f32 / long as f32;
        let sw = ((width as f32 * scale).round() as usize).max(1);
        let sh = ((height as f32 * scale).round() as usize).max(1);
        (downscale_area(rgb, width, height, sw, sh), sw, sh)
    } else {
        (rgb[..3 * width * height].to_vec(), width, height)
    };
    let sigma = standard.denoise_sigma * sw.max(sh) as f32 / standard.top().0 as f32;
    let out = if sigma >= 0.3 {
        gaussian_blur(&small, sw, sh, sigma)
    } else {
        small
    };
    (out, sw, sh)
}

/// Area-average downscale of an RGB buffer. Every source pixel contributes to exactly one
/// destination pixel (box filter on the integer grid), which is what a thumbnail wants.
fn downscale_area(rgb: &[u8], w: usize, h: usize, dw: usize, dh: usize) -> Vec<u8> {
    let mut sum = vec![[0u32; 3]; dw * dh];
    let mut cnt = vec![0u32; dw * dh];
    for y in 0..h {
        let dy = (y * dh / h).min(dh - 1);
        for x in 0..w {
            let dx = (x * dw / w).min(dw - 1);
            let s = &mut sum[dy * dw + dx];
            let i = 3 * (y * w + x);
            s[0] += u32::from(rgb[i]);
            s[1] += u32::from(rgb[i + 1]);
            s[2] += u32::from(rgb[i + 2]);
            cnt[dy * dw + dx] += 1;
        }
    }
    let mut out = Vec::with_capacity(3 * dw * dh);
    for (s, &c) in sum.iter().zip(&cnt) {
        let c = c.max(1);
        out.push(((s[0] + c / 2) / c) as u8);
        out.push(((s[1] + c / 2) / c) as u8);
        out.push(((s[2] + c / 2) / c) as u8);
    }
    out
}

/// Separable Gaussian blur of an RGB buffer, clamped at the borders.
fn gaussian_blur(rgb: &[u8], w: usize, h: usize, sigma: f32) -> Vec<u8> {
    let radius = (sigma * 3.0).ceil() as isize;
    let kernel: Vec<f32> = (-radius..=radius)
        .map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp())
        .collect();
    let norm: f32 = kernel.iter().sum();
    let mut tmp = vec![0f32; 3 * w * h];
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0f32; 3];
            for (k, &kv) in kernel.iter().enumerate() {
                let sx = (x as isize + k as isize - radius).clamp(0, w as isize - 1) as usize;
                let i = 3 * (y * w + sx);
                acc[0] += kv * f32::from(rgb[i]);
                acc[1] += kv * f32::from(rgb[i + 1]);
                acc[2] += kv * f32::from(rgb[i + 2]);
            }
            let o = 3 * (y * w + x);
            tmp[o] = acc[0] / norm;
            tmp[o + 1] = acc[1] / norm;
            tmp[o + 2] = acc[2] / norm;
        }
    }
    let mut out = vec![0u8; 3 * w * h];
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0f32; 3];
            for (k, &kv) in kernel.iter().enumerate() {
                let sy = (y as isize + k as isize - radius).clamp(0, h as isize - 1) as usize;
                let i = 3 * (sy * w + x);
                acc[0] += kv * tmp[i];
                acc[1] += kv * tmp[i + 1];
                acc[2] += kv * tmp[i + 2];
            }
            let o = 3 * (y * w + x);
            out[o] = (acc[0] / norm).round().clamp(0.0, 255.0) as u8;
            out[o + 1] = (acc[1] / norm).round().clamp(0.0, 255.0) as u8;
            out[o + 2] = (acc[2] / norm).round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// Prepare and bake an RGB image at the FULL standard in one go (no rungs). The store uses
/// [`bake_rung`]; this is for a caller that has the picture and wants the whole chain now.
#[must_use]
pub fn standard_bake(rgb: &[u8], width: usize, height: usize) -> Partition {
    let (edge, sites) = STANDARD.top();
    bake_rung(None, rgb, width, height, edge, sites)
}

/// Bake or extend a chain at one rung: prepare the source at `edge`, then extend `existing`
/// (keeping its bytes) or bake fresh, to `sites`.
#[must_use]
pub fn bake_rung(
    existing: Option<&Partition>,
    rgb: &[u8],
    width: usize,
    height: usize,
    edge: usize,
    sites: usize,
) -> Partition {
    let (small, sw, sh) = prepare(rgb, width, height, edge, &STANDARD);
    match existing {
        Some(p) if !p.sites.is_empty() => p.extend(&small, sw, sh, sites),
        _ => Partition::bake(&small, sw, sh, sites),
    }
}

/// Output size for a partition rendered with its long side at `edge`, aspect-true. The
/// partition remembers the bake dimensions, so this needs nothing from the app.
#[must_use]
pub fn fit_edge(part: &Partition, edge: usize) -> (usize, usize) {
    let (bw, bh) = (
        usize::from(part.width).max(1),
        usize::from(part.height).max(1),
    );
    let edge = edge.max(1) as f32;
    if bw >= bh {
        (
            edge as usize,
            ((edge * bh as f32 / bw as f32).round() as usize).max(1),
        )
    } else {
        (
            ((edge * bw as f32 / bh as f32).round() as usize).max(1),
            edge as usize,
        )
    }
}

/// The standard decode: the prefix [`sites_for_edge`] deserves, soft, long side at `edge`.
#[must_use]
pub fn standard_render(part: &Partition, edge: usize) -> egui::ColorImage {
    let (w, h) = fit_edge(part, edge);
    let k = sites_for_edge(edge).min(part.sites.len());
    part.render_soft(k, w, h, STANDARD.softness)
}

/// One on-disk store of baked partitions, shared by every app on the machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartitionStore {
    dir: PathBuf,
}

impl PartitionStore {
    /// The machine's shared store: `$RASAT_CACHE_DIR`, else `$XDG_CACHE_HOME/rasat`, else
    /// `$HOME/.cache/rasat`, then `partitions-v<STORE_VERSION>/`.
    #[must_use]
    pub fn open() -> Self {
        // A browser has no cache directory and `std::env::temp_dir` panics there
        // ("no filesystem on this platform"): the store is rooted at a path that
        // never exists, so every read misses and every write fails quietly — the
        // degradation `docs/app.md` promises for the web.
        if cfg!(target_arch = "wasm32") {
            return Self::at("/rasat-no-store");
        }
        Self::at(resolve_cache_root(
            std::env::var_os(CACHE_DIR_ENV),
            std::env::var_os("XDG_CACHE_HOME"),
            std::env::var_os("HOME"),
        ))
    }

    /// A store rooted at an explicit cache root (tests, or an app that must not share).
    #[must_use]
    pub fn at(cache_root: impl Into<PathBuf>) -> Self {
        Self {
            dir: cache_root
                .into()
                .join(format!("partitions-v{STORE_VERSION}")),
        }
    }

    /// Where the entries live.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Path of the entry for `key` (whether or not it exists).
    #[must_use]
    pub fn path(&self, key: u128) -> PathBuf {
        self.dir.join(format!("{key:032x}.part"))
    }

    /// The stored partition for `key`, if any. A truncated file decodes to its valid prefix;
    /// an unreadable or headerless one is a miss.
    #[must_use]
    pub fn get(&self, key: u128) -> Option<Partition> {
        let bytes = std::fs::read(self.path(key)).ok()?;
        Partition::from_bytes(&bytes)
    }

    /// Store `part` under `key`, atomically: a reader never sees a partial write.
    pub fn put(&self, key: u128, part: &Partition) -> io::Result<()> {
        static NONCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        std::fs::create_dir_all(&self.dir)?;
        let final_path = self.path(key);
        // Process id + a process-wide counter: two threads baking the same key never share a
        // temp file, and the rename still makes the last writer win atomically.
        let tmp = self.dir.join(format!(
            ".{key:032x}.{}.{}.tmp",
            std::process::id(),
            NONCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        {
            #[allow(
                clippy::disallowed_methods,
                reason = "a nonce'd temp file, synced, then renamed over the key: crash-atomic by construction"
            )]
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(&part.to_bytes())?;
            f.sync_all()?;
        }
        std::fs::rename(&tmp, &final_path)
    }

    /// The chain for `key` with at least the sites a render at `edge` deserves (see
    /// [`sites_for_edge`]): a stored chain long enough is returned as is; otherwise `decode`
    /// runs (once) to yield the source as `(rgb, width, height)`, the chain is extended at the
    /// rung that covers `edge` — keeping every stored byte — and stored. `None` from `decode`
    /// (undecodable) yields `None` and stores nothing.
    pub fn get_or_bake(
        &self,
        key: u128,
        edge: usize,
        decode: impl FnOnce() -> Option<(Vec<u8>, usize, usize)>,
    ) -> Option<Partition> {
        let need = sites_for_edge(edge);
        let existing = self.get(key);
        if let Some(p) = &existing {
            if p.sites.len() >= need {
                return existing;
            }
        }
        let (rung_edge, rung_sites) = STANDARD.rung_for(need);
        let (rgb, w, h) = decode()?;
        let part = bake_rung(existing.as_ref(), &rgb, w, h, rung_edge, rung_sites);
        if part.sites.is_empty() {
            return None;
        }
        // A failed write is a cache miss next time, not an error for the caller.
        let _ = self.put(key, &part);
        Some(part)
    }
}

fn resolve_cache_root(
    override_dir: Option<std::ffi::OsString>,
    xdg_cache_home: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
) -> PathBuf {
    if let Some(dir) = override_dir.filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    if let Some(dir) = xdg_cache_home.filter(|d| !d.is_empty()) {
        return PathBuf::from(dir).join("rasat");
    }
    if let Some(home) = home.filter(|d| !d.is_empty()) {
        return PathBuf::from(home).join(".cache").join("rasat");
    }
    std::env::temp_dir().join("rasat")
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
