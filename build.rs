//! Resolve the bundled font payload so the crate is RELOCATABLE.
//!
//! `typography.rs` used to `include_bytes!("../../../assets/fonts/…")` — three levels out of
//! its own crate, into a directory that only exists inside the Atlas Studio repository. That
//! made the kit unbuildable by anyone who did not reproduce Studio's directory layout around
//! it, which `source/system-monitor` discovered the hard way and recorded as portability
//! finding #4: a departing plugin developer running `cargo add` got six cryptic
//! `include_bytes!` errors rather than a component library.
//!
//! The faces are 18 MB of licensed binary and twelve packaging call sites already copy them
//! from `assets/fonts/`, so moving the directory into the crate would trade one coupling for
//! twelve. Instead the path becomes an INPUT: `ATLAS_FONT_DIR` names the font root, and the
//! in-repo layout is only its default. A consumer vendoring the faces anywhere points the
//! variable at them and the crate builds.
//!
//! A missing payload fails HERE, naming the variable and the file, instead of six include
//! errors that name a path relative to a source file the reader is not looking at.

use std::path::{Path, PathBuf};

/// Every face the kit embeds, as (source path under the font root, name in `OUT_DIR`).
const FACES: [(&str, &str); 5] = [
    ("inter/Inter-Regular.ttf", "inter-regular"),
    ("inter/Inter-Medium.ttf", "inter-medium"),
    ("inter/Inter-SemiBold.ttf", "inter-semibold"),
    ("inter/Inter-Bold.ttf", "inter-bold"),
    (
        "jetbrains-mono/JetBrainsMono-Regular.ttf",
        "jetbrains-mono-regular",
    ),
];

/// The CJK face, staged only when the `cjk` feature is on. It is 16.4 MB — 91% of the
/// bundled payload — and a wasm target that ships it pays for it before the first frame.
const CJK_FACE: (&str, &str) = (
    "noto-sans-sc/NotoSansCJKsc-Regular.otf",
    "noto-sans-cjk-sc-regular",
);

const INDIC_FACES: [(&str, &str); 3] = [
    (
        "noto-indic/NotoSansDevanagari-Regular.ttf",
        "noto-sans-devanagari",
    ),
    ("noto-indic/NotoSansTamil-Regular.ttf", "noto-sans-tamil"),
    (
        "noto-indic/NotoSansGurmukhi-Regular.ttf",
        "noto-sans-gurmukhi",
    ),
];

fn main() {
    println!("cargo:rerun-if-env-changed=ATLAS_FONT_DIR");
    println!("cargo:rerun-if-env-changed=CARGO_FEATURE_CJK");
    println!("cargo:rerun-if-env-changed=CARGO_FEATURE_SHAPED_TEXT");

    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets this"));
    let root = std::env::var_os("ATLAS_FONT_DIR").map_or_else(
        // Crate-local first: the kit's standalone home carries its own faces
        // (assets/fonts beside this Cargo.toml). Embedded in a host repository
        // (Studio's crates/axui), fall back to the host's
        // `assets/fonts` two levels up — the pre-extraction layout.
        || {
            let local = manifest.join("assets").join("fonts");
            if local.is_dir() {
                local
            } else {
                manifest.join("..").join("..").join("assets").join("fonts")
            }
        },
        PathBuf::from,
    );
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets this"));

    let cjk = std::env::var_os("CARGO_FEATURE_CJK").is_some();
    // Shared Unicode controls require Indic faces in every build.
    let indic = true;
    for (source, name) in FACES
        .into_iter()
        .chain(cjk.then_some(CJK_FACE))
        .chain(INDIC_FACES.into_iter().filter(|_| indic))
        .chain([
            ("noto-unicode/NotoSansArabic-Regular.ttf", "noto-arabic"),
            ("noto-unicode/NotoSansHebrew-Regular.ttf", "noto-hebrew"),
            ("noto-unicode/NotoColorEmoji.ttf", "noto-emoji"),
        ])
    {
        let from = root.join(source);
        println!("cargo:rerun-if-changed={}", from.display());
        copy(&from, &out.join(name), &root);
    }
}

fn copy(from: &Path, to: &Path, root: &Path) {
    let bytes = std::fs::read(from).unwrap_or_else(|error| {
        panic!(
            "axui: cannot read the bundled face {}: {error}\n\
             \n\
             The font root is {} (set ATLAS_FONT_DIR to override).\n\
             The kit embeds its faces, so a build without them would produce an application\n\
             whose text silently falls back to whatever the host has installed — which is not\n\
             the same product. Point ATLAS_FONT_DIR at a directory holding inter/,\n\
             jetbrains-mono/ and noto-sans-sc/.",
            from.display(),
            root.display(),
        )
    });
    #[allow(
        clippy::disallowed_methods,
        reason = "font bytes staged in Cargo OUT_DIR are derived and rebuilt from bundled assets"
    )]
    std::fs::write(to, bytes)
        .unwrap_or_else(|error| panic!("axui: cannot stage {}: {error}", to.display()));
}
