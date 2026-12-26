use super::*;

/// A 64×48 test image: left third red, middle third green, right third blue, with a soft
/// vertical gradient so cells have something to refine.
fn tricolour() -> (Vec<u8>, usize, usize) {
    let (w, h) = (64usize, 48usize);
    let mut rgb = Vec::with_capacity(3 * w * h);
    for y in 0..h {
        for x in 0..w {
            let g = (y * 60 / h) as u8;
            let px = match x * 3 / w {
                0 => [200, g, 20],
                1 => [20, 200, g],
                _ => [g, 20, 200],
            };
            rgb.extend_from_slice(&px);
        }
    }
    (rgb, w, h)
}

#[test]
fn bytes_roundtrip_exactly() {
    let (rgb, w, h) = tricolour();
    let p = Partition::bake(&rgb, w, h, 16);
    assert_eq!(p.sites.len(), 16);
    let bytes = p.to_bytes();
    assert_eq!(bytes.len(), HEADER_BYTES + 16 * SITE_BYTES);
    assert_eq!(Partition::from_bytes(&bytes), Some(p));
}

/// `Partition::bake` is documented as a deterministic greedy split tree: the whole point of a
/// wire format with no rewrites is that baking the same picture twice (on the same machine, or
/// two different ones) must land on the identical byte stream — a consumer diffing entries, or
/// deduplicating by content, depends on it. Nothing in the algorithm draws randomness, but that
/// is an accident of the current code, not a promise anything here checks: a counterfeit that
/// picks its very first seed site from, say, a `HashMap` iteration order, a thread id, or a clock
/// would still bake a perfectly plausible-looking partition and pass every quality assertion in
/// this file, because none of them ever call `bake` twice on the same input and compare.
#[test]
fn bake_is_deterministic_for_identical_input() {
    let (rgb, w, h) = tricolour();
    let a = Partition::bake(&rgb, w, h, 24);
    let b = Partition::bake(&rgb, w, h, 24);
    assert_eq!(a, b, "identical input must bake to byte-identical sites");
    // The property must hold at every k, not just the one both calls happened to agree on.
    let c = Partition::bake(&rgb, w, h, 5);
    let d = Partition::bake(&rgb, w, h, 5);
    assert_eq!(c, d);
}

#[test]
fn truncated_bytes_are_a_valid_prefix() {
    let (rgb, w, h) = tricolour();
    let p = Partition::bake(&rgb, w, h, 16);
    let bytes = p.to_bytes();
    // Cut mid-site after 5 whole sites: the reader keeps 5, ignores the fragment.
    let cut = &bytes[..HEADER_BYTES + 5 * SITE_BYTES + 3];
    let q = Partition::from_bytes(cut).expect("header present");
    assert_eq!(q, p.prefix(5));
    // Header alone is a zero-site partition that still renders (black).
    let z = Partition::from_bytes(&bytes[..HEADER_BYTES]).expect("header");
    assert!(z.sites.is_empty());
    let img = z.render(8, 4, 3);
    assert_eq!(img.size, [4, 3]);
    assert!(Partition::from_bytes(&bytes[..3]).is_none());
}

/// The header's `k` is documented as an upper bound, not merely a floor: "a reader accepts
/// fewer trailing sites than that... and ignores bytes past the last whole site." The existing
/// truncation test only exercises the direction where the buffer has FEWER whole sites than `k`
/// claims; it never exercises a buffer with MORE — extra site-shaped bytes appended after a
/// writer's declared `k` without updating the header (a stale header left behind by, say, a
/// racing extend, or a store entry a future writer half-updated). A reader that used `avail`
/// (whatever fits) instead of `k.min(avail)` would read past the writer's true prefix and
/// silently serve sites the writer never intended to publish at that `k`.
#[test]
fn from_bytes_treats_k_as_an_upper_bound_not_just_a_floor() {
    let (rgb, w, h) = tricolour();
    let p = Partition::bake(&rgb, w, h, 5);
    assert_eq!(p.sites.len(), 5);
    let mut bytes = p.to_bytes();
    // Two more whole sites' worth of bytes tacked on, header k still says 5.
    bytes.extend_from_slice(&[7u8; SITE_BYTES * 2]);
    let q = Partition::from_bytes(&bytes).expect("header present");
    assert_eq!(
        q, p,
        "extra whole sites past the header's k must never be read"
    );
}

/// The doc comment on [`Partition::render`] promises "Zero sites renders opaque black" — every
/// consumer that renders a partition before its first site has baked (or a truncated store
/// entry with a headerless prefix) relies on that being an actual black frame, not merely SOME
/// deterministic filler colour. Nothing before this test pins the colour, only the image size.
#[test]
fn zero_sites_render_is_opaque_black() {
    let (rgb, w, h) = tricolour();
    let p = Partition::bake(&rgb, w, h, 4);
    let img = p.render(0, 6, 5);
    assert_eq!(img.size, [6, 5]);
    assert!(
        img.pixels.iter().all(|c| c.to_array() == [0, 0, 0, 255]),
        "every pixel of a zero-site render must be opaque black"
    );
    // Also true of a genuinely empty partition (no baked sites at all), not just k=0 on a full one.
    let empty = Partition {
        width: p.width,
        height: p.height,
        sites: Vec::new(),
    };
    let img2 = empty.render(8, 3, 3);
    assert!(img2.pixels.iter().all(|c| c.to_array() == [0, 0, 0, 255]));
}

#[test]
fn error_falls_as_the_prefix_grows() {
    let (rgb, w, h) = tricolour();
    let p = Partition::bake(&rgb, w, h, 32);
    let m1 = p.mse(1, &rgb).unwrap();
    let m3 = p.mse(3, &rgb).unwrap();
    let m8 = p.mse(8, &rgb).unwrap();
    let m32 = p.mse(32, &rgb).unwrap();
    // Append-only colours: site 1's single colour serves both the 1-cell and the 3-cell
    // picture, so three cells cannot zero the error — but they must clearly beat one.
    assert!(
        m3 < m1 * 0.7,
        "three cells must beat one clearly: {m1} -> {m3}"
    );
    assert!(
        m8 <= m3 && m32 <= m8,
        "prefix quality must be monotone: {m3} {m8} {m32}"
    );
    assert!(
        m32 < m1 * 0.25,
        "32 cells must resolve stripes and gradient: {m1} -> {m32}"
    );
}

#[test]
fn flat_image_stops_early() {
    let (w, h) = (16usize, 16usize);
    let rgb = vec![90u8; 3 * w * h];
    let p = Partition::bake(&rgb, w, h, 8);
    assert_eq!(p.sites.len(), 1, "a flat image has nothing to split");
    assert_eq!(p.sites[0].rgb, [90, 90, 90]);
    assert_eq!(p.mse(1, &rgb), Some(0.0));
}

#[test]
fn render_scales_to_any_output_and_keeps_aspect_mapping() {
    let (rgb, w, h) = tricolour();
    let p = Partition::bake(&rgb, w, h, 3);
    let img = p.render(3, 96, 72);
    assert_eq!(img.size, [96, 72]);
    // The three stripes must appear left/middle/right at output scale.
    let at = |x: usize, y: usize| img.pixels[y * 96 + x];
    let l = at(8, 36);
    let m = at(48, 36);
    let r = at(88, 36);
    assert!(l.r() > l.g() && l.r() > l.b(), "left is red: {l:?}");
    assert!(m.g() > m.r() && m.g() > m.b(), "middle is green: {m:?}");
    assert!(r.b() > r.r() && r.b() > r.g(), "right is blue: {r:?}");
}

#[test]
fn degenerate_inputs_do_not_panic() {
    assert!(Partition::bake(&[], 0, 0, 8).sites.is_empty());
    assert!(
        Partition::bake(&[1, 2], 2, 2, 8).sites.is_empty(),
        "short buffer"
    );
    let (rgb, w, h) = tricolour();
    assert!(Partition::bake(&rgb, w, h, 0).sites.is_empty());
    let p = Partition::bake(&rgb, w, h, 4);
    let _ = p.render(0, 8, 8);
    let _ = p.render(99, 8, 8);
    let _ = p.render(2, 0, 0);
    assert!(p.mse(2, &rgb[..10]).is_none());
}

#[cfg(feature = "egui")]
#[test]
fn soft_render_matches_flat_at_zero_softness_and_smooths_otherwise() {
    // A smooth gradient baked with few sites has facet seams between like-coloured cells:
    // exactly what the soft decode is for.
    let (w, h) = (64usize, 48usize);
    let mut rgb = Vec::with_capacity(3 * w * h);
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 / w as f32;
            let fy = y as f32 / h as f32;
            rgb.push((40.0 + 180.0 * fx) as u8);
            rgb.push((40.0 + 180.0 * fy) as u8);
            rgb.push((120.0 + 100.0 * (fx - fy).abs()) as u8);
        }
    }
    let p = Partition::bake(&rgb, w, h, 64);
    let flat = p.render(64, 64, 48);
    assert_eq!(p.render_soft(64, 64, 48, 0.0).pixels, flat.pixels);
    let soft = p.render_soft(64, 64, 48, 1.0);
    assert_eq!(soft.size, [64, 48]);
    // The soft decode must land closer to the smooth source than the flat one (facet seams
    // become ramps) without adding hard steps, since the bilateral blend keeps true edges.
    let err = |img: &egui::ColorImage| -> f64 {
        img.pixels
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let d = |a: u8, b: u8| (f64::from(a) - f64::from(b)).powi(2);
                d(p.r(), rgb[3 * i]) + d(p.g(), rgb[3 * i + 1]) + d(p.b(), rgb[3 * i + 2])
            })
            .sum::<f64>()
    };
    let jumps = |img: &egui::ColorImage| -> usize {
        let mut n = 0;
        for y in 0..48 {
            for x in 1..64 {
                let a = img.pixels[y * 64 + x - 1];
                let b = img.pixels[y * 64 + x];
                let d = (i32::from(a.r()) - i32::from(b.r())).abs()
                    + (i32::from(a.g()) - i32::from(b.g())).abs()
                    + (i32::from(a.b()) - i32::from(b.b())).abs();
                if d > 60 {
                    n += 1;
                }
            }
        }
        n
    };
    let (ef, es) = (err(&flat), err(&soft));
    assert!(
        es < ef * 0.9,
        "soft must cut the error to the smooth source by >10%: {es:.0} vs {ef:.0}"
    );
    assert!(
        jumps(&soft) <= jumps(&flat),
        "soft must not add hard steps: {} vs {}",
        jumps(&soft),
        jumps(&flat)
    );
}

#[test]
fn grid_search_matches_brute_force_nearest() {
    // Random sites; every output pixel's colour must equal the brute-force nearest site's.
    let mut seed = 12345u32;
    let mut rnd = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let sites: Vec<Site> = (0..700)
        .map(|i| Site {
            x: (rnd() % 65536) as u16,
            y: (rnd() % 65536) as u16,
            rgb: [(i % 251) as u8, (i * 7 % 253) as u8, (i * 13 % 254) as u8],
        })
        .collect();
    let p = Partition {
        width: 200,
        height: 120,
        sites,
    };
    let img = p.render(700, 200, 120);
    for y in 0..120usize {
        for x in 0..200usize {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let mut best = (f32::INFINITY, 0usize);
            for (j, s) in p.sites.iter().enumerate() {
                let sx = (f32::from(s.x) + 0.5) / 65536.0 * 200.0;
                let sy = (f32::from(s.y) + 0.5) / 65536.0 * 120.0;
                let d = (sx - px) * (sx - px) + (sy - py) * (sy - py);
                if d < best.0 {
                    best = (d, j);
                }
            }
            let c = p.sites[best.1].rgb;
            let got = img.pixels[y * 200 + x];
            assert_eq!([got.r(), got.g(), got.b()], c, "pixel ({x},{y})");
        }
    }
}

/// Timing probe for the deployed budget (512 px bake, 8,192 sites): run with
/// `cargo test --release --lib partition::tests::bake_timing -- --ignored --nocapture`.
#[test]
#[ignore]
fn bake_timing() {
    let (w, h) = (512usize, 512usize);
    let mut rgb = Vec::with_capacity(3 * w * h);
    let mut seed = 7u32;
    for y in 0..h {
        for x in 0..w {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let noise = (seed % 40) as i32 - 20;
            let base = (
                (x * 255 / w) as i32,
                (y * 255 / h) as i32,
                (((x / 64 + y / 64) % 2) * 200) as i32,
            );
            rgb.push((base.0 + noise).clamp(0, 255) as u8);
            rgb.push((base.1 + noise).clamp(0, 255) as u8);
            rgb.push((base.2 + noise).clamp(0, 255) as u8);
        }
    }
    let t = std::time::Instant::now();
    let p = Partition::bake(&rgb, w, h, 8192);
    let dt = t.elapsed();
    let m = p.mse(p.sites.len(), &rgb).unwrap();
    println!(
        "bake 512x512 -> {} sites in {:.2?}, mse {m:.1}",
        p.sites.len(),
        dt
    );
}

#[test]
fn extend_keeps_the_prefix_bytes_and_lowers_error() {
    let (rgb, w, h) = tricolour();
    let small = Partition::bake(&rgb, w, h, 8);
    let big = small.extend(&rgb, w, h, 48);
    assert_eq!(
        &big.sites[..small.sites.len()],
        &small.sites[..],
        "prefix is byte-identical"
    );
    assert!(big.sites.len() > small.sites.len());
    let m8 = big.mse(small.sites.len(), &rgb).unwrap();
    let m48 = big.mse(big.sites.len(), &rgb).unwrap();
    assert!(
        m48 < m8 * 0.6,
        "extension must keep cutting error: {m8} -> {m48}"
    );
    // Extending against a larger rendition of the same picture works (positions are relative).
    let (w2, h2) = (128usize, 96usize);
    let mut rgb2 = Vec::with_capacity(3 * w2 * h2);
    for y in 0..h2 {
        for x in 0..w2 {
            let i = 3 * ((y / 2) * w + x / 2);
            rgb2.extend_from_slice(&rgb[i..i + 3]);
        }
    }
    let bigger = small.extend(&rgb2, w2, h2, 64);
    assert_eq!(&bigger.sites[..small.sites.len()], &small.sites[..]);
    assert_eq!((bigger.width, bigger.height), (128, 96));
    // No-op extension re-dimensions only.
    let same = big.extend(&rgb2, w2, h2, 10);
    assert_eq!(same.sites, big.sites);
    assert_eq!((same.width, same.height), (128, 96));
}
