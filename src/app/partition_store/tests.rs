#![allow(
    clippy::disallowed_methods,
    reason = "tests corrupt store files on purpose under a temp dir; nothing here is persisted state"
)]

use super::*;

fn tricolour(w: usize, h: usize) -> Vec<u8> {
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
    rgb
}

/// A picture with edges everywhere, so every rung fills its site budget.
fn textured(w: usize, h: usize) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(3 * w * h);
    for y in 0..h {
        for x in 0..w {
            let check = if (x / 16 + y / 16) % 2 == 0 { 180 } else { 30 };
            rgb.push((x * 255 / w) as u8);
            rgb.push((y * 255 / h) as u8);
            rgb.push(check);
        }
    }
    rgb
}

fn temp_root(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!(
        "kit-partition-store-{tag}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("temp root");
    dir
}

#[test]
fn content_key_depends_on_bytes_and_length_only() {
    assert_eq!(content_key(b"abc"), content_key(b"abc"));
    assert_ne!(content_key(b"abc"), content_key(b"abd"));
    assert_ne!(content_key(b"abc"), content_key(b"ab"));
    assert_ne!(content_key(b""), content_key(b"\0"));
}

#[test]
fn prepare_reduces_to_the_bake_edge_and_keeps_aspect() {
    let (w, h) = (1024usize, 256usize);
    let rgb = tricolour(w, h);
    let (small, sw, sh) = prepare(&rgb, w, h, STANDARD.top().0, &STANDARD);
    assert_eq!((sw, sh), (512, 128));
    assert_eq!(small.len(), 3 * sw * sh);
    // Left third still red, right third still blue after downscale + blur.
    let px = |x: usize, y: usize| &small[3 * (y * sw + x)..3 * (y * sw + x) + 3];
    assert!(px(20, 64)[0] > 150 && px(20, 64)[2] < 80);
    assert!(px(500, 64)[2] > 150 && px(500, 64)[0] < 80);
    // A small image is not enlarged.
    let (s2, w2, h2) = prepare(&tricolour(64, 48), 64, 48, 512, &STANDARD);
    assert_eq!((w2, h2), (64, 48));
    assert_eq!(s2.len(), 3 * 64 * 48);
    assert_eq!(prepare(&[], 0, 0, 512, &STANDARD).1, 0);
}

#[test]
fn blur_is_an_average_that_preserves_flat_regions() {
    let flat = vec![77u8; 3 * 32 * 32];
    assert_eq!(gaussian_blur(&flat, 32, 32, 1.5), flat);
}

#[test]
fn standard_bake_yields_the_standard_chain_and_fits_any_edge() {
    let (w, h) = (640usize, 480usize);
    let part = standard_bake(&tricolour(w, h), w, h);
    assert_eq!((part.width, part.height), (512, 384));
    assert!(part.sites.len() > 3 && part.sites.len() <= STANDARD.top().1);
    assert_eq!(fit_edge(&part, 128), (128, 96));
    assert_eq!(fit_edge(&part, 1536), (1536, 1152));
    let img = standard_render(&part, 64);
    assert_eq!(img.size, [64, 48]);
}

#[test]
fn store_round_trips_and_misses_cleanly() {
    let root = temp_root("roundtrip");
    let store = PartitionStore::at(&root);
    assert_eq!(
        store.dir(),
        root.join(format!("partitions-v{STORE_VERSION}"))
    );
    let key = content_key(b"some source bytes");
    assert!(store.get(key).is_none(), "empty store is a miss");
    let part = Partition::bake(&tricolour(64, 48), 64, 48, 16);
    store.put(key, &part).expect("put");
    assert_eq!(store.get(key), Some(part.clone()));
    // A truncated entry still decodes to a prefix; garbage is a miss.
    let bytes = part.to_bytes();
    std::fs::write(store.path(key), &bytes[..bytes.len() - 5]).unwrap();
    assert_eq!(
        store.get(key).map(|p| p.sites.len()),
        Some(part.sites.len() - 1)
    );
    std::fs::write(store.path(key), b"xx").unwrap();
    assert!(store.get(key).is_none());
    // No temp files left behind.
    let leftovers = std::fs::read_dir(store.dir())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .count();
    assert_eq!(leftovers, 0);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn sites_for_edge_is_monotone_and_bounded() {
    assert_eq!(sites_for_edge(0), 64);
    assert_eq!(sites_for_edge(104), 338);
    assert_eq!(sites_for_edge(256), 2048);
    assert_eq!(sites_for_edge(512), 8192);
    assert_eq!(sites_for_edge(4096), 8192);
    assert_eq!(STANDARD.rung_for(338), (256, 2048));
    assert_eq!(STANDARD.rung_for(64), (128, 256));
    assert_eq!(STANDARD.rung_for(9000), (512, 8192));
}

#[test]
fn get_or_bake_climbs_rungs_and_keeps_the_prefix() {
    let root = temp_root("rungs");
    let store = PartitionStore::at(&root);
    let key = content_key(b"photo");
    let (w, h) = (1024usize, 768usize);
    let src = textured(w, h);
    let mut decodes = 0;
    // A card asks: the smallest rung is baked (128 px, 256 sites).
    let card = store
        .get_or_bake(key, 64, || {
            decodes += 1;
            Some((src.clone(), w, h))
        })
        .expect("baked");
    assert_eq!(decodes, 1);
    assert_eq!(card.sites.len(), 256);
    assert_eq!((card.width, card.height), (128, 96));
    // Another card of the same size: a hit, no decode.
    let again = store.get_or_bake(key, 64, || {
        decodes += 1;
        None
    });
    assert_eq!(decodes, 1);
    assert_eq!(again.as_ref(), Some(&card));
    // A preview asks: the chain is EXTENDED at the top rung; the card's bytes are the prefix.
    let preview = store
        .get_or_bake(key, 1536, || {
            decodes += 1;
            Some((src.clone(), w, h))
        })
        .expect("extended");
    assert_eq!(decodes, 2);
    assert!(preview.sites.len() > card.sites.len());
    assert_eq!(&preview.sites[..card.sites.len()], &card.sites[..]);
    assert_eq!((preview.width, preview.height), (512, 384));
    assert_eq!(store.get(key), Some(preview.clone()));
    // The card renders the same picture from the extended entry (same prefix, same size).
    let before = standard_render(&card, 104);
    let after = standard_render(&preview, 104);
    assert_eq!(before.size, after.size);
    // Undecodable source: no entry, no panic.
    assert!(store
        .get_or_bake(content_key(b"broken"), 64, || None)
        .is_none());
    assert!(!store.path(content_key(b"broken")).exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn cache_root_resolution_order() {
    let os = |s: &str| Some(std::ffi::OsString::from(s));
    assert_eq!(
        resolve_cache_root(os("/o"), os("/x"), os("/h")),
        PathBuf::from("/o")
    );
    assert_eq!(
        resolve_cache_root(None, os("/x"), os("/h")),
        PathBuf::from("/x/rasat")
    );
    assert_eq!(
        resolve_cache_root(os(""), None, os("/h")),
        PathBuf::from("/h/.cache/rasat")
    );
}

/// `put`'s doc promise is atomic: temp file + rename, so "a reader never sees a partial write."
/// A lazy counterfeit that just opens the final path and overwrites its bytes in place would
/// still pass every round-trip test in this file (the happy path reads back fine) and would
/// still leave zero `.tmp` files behind — the one existing check for atomicity is silent on it.
/// The real distinguishing behaviour: creating a NEW directory entry (a temp file, or a rename
/// target) needs write permission on the DIRECTORY; overwriting the CONTENT of an
/// already-existing file at a fixed path does not. So make the entry directory read-only after
/// seeding it with `v1`, then attempt to `put` `v2` over it: a genuinely atomic writer cannot
/// create its temp file and must fail, leaving `v1` on disk untouched; an in-place-overwrite
/// counterfeit can still open and rewrite the existing file's bytes despite the "protected"
/// directory, silently corrupting the entry.
#[test]
fn put_is_atomic_a_failed_write_never_corrupts_the_entry() {
    use std::os::unix::fs::PermissionsExt;
    let root = temp_root("atomic");
    let store = PartitionStore::at(&root);
    let key = content_key(b"atomic probe");
    let v1 = Partition::bake(&tricolour(64, 48), 64, 48, 8);
    store.put(key, &v1).expect("initial put");
    assert_eq!(store.get(key), Some(v1.clone()));

    let dir_perm = std::fs::metadata(store.dir()).unwrap().permissions();
    std::fs::set_permissions(store.dir(), std::fs::Permissions::from_mode(0o555)).unwrap();

    // This test's whole lever is that a read-only DIRECTORY blocks creating a temp file.
    // Root ignores that (CAP_DAC_OVERRIDE), and a CI container commonly runs as root — so
    // check the precondition actually holds instead of asserting into an environment where
    // the specimen and the real code behave identically. A test that cannot distinguish
    // them must say so, not quietly report success; that is the failure this whole campaign
    // is about, and it would have arrived as a RED pipeline the first time CI ran this.
    let probe = store.dir().join(".permission-probe");
    if std::fs::File::create(&probe).is_ok() {
        let _ = std::fs::remove_file(&probe);
        std::fs::set_permissions(store.dir(), dir_perm).unwrap();
        let _ = std::fs::remove_dir_all(&root);
        eprintln!(
            "SKIPPED put_is_atomic...: a read-only directory did not block file creation \
             (running as root?), so this environment cannot tell an atomic writer from an \
             in-place one. The assertion below was NOT made."
        );
        return;
    }

    let v2 = Partition::bake(&tricolour(64, 48), 64, 48, 32);
    let result = store.put(key, &v2);

    // Restore permissions before any assertion can panic and skip cleanup below.
    std::fs::set_permissions(store.dir(), dir_perm).unwrap();

    assert!(
        result.is_err(),
        "a write that cannot create a temp file and rename it must fail, not silently succeed"
    );
    assert_eq!(
        store.get(key),
        Some(v1),
        "a failed write must never corrupt the existing entry"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// [`PartitionStore::path`] names the entry from the FULL 128-bit key, not a truncated view of
/// it: two keys that agree on one 64-bit half but differ on the other must never collide on
/// disk, or one photo's cache entry silently becomes another photo's. Pick two keys that share
/// every bit in the low half and differ only in the high half (and the mirror case) — a
/// counterfeit that formats only `key as u64`, or only the upper 64 bits, collides on one of
/// the two pairs below.
#[test]
fn store_path_uses_the_full_128_bit_key() {
    let root = temp_root("path-width");
    let store = PartitionStore::at(&root);
    let low_shared = 0x0000_0000_0000_0000_dead_beef_cafe_babeu128;
    let a = low_shared | (0x1u128 << 96);
    let b = low_shared | (0x2u128 << 96);
    assert_ne!(
        store.path(a),
        store.path(b),
        "keys differing only in the high 64 bits must not collide"
    );
    let high_shared = 0xdead_beef_cafe_babe_0000_0000_0000_0000u128;
    let c = high_shared | 0x1;
    let d = high_shared | 0x2;
    assert_ne!(
        store.path(c),
        store.path(d),
        "keys differing only in the low 64 bits must not collide"
    );
}
