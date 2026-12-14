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
    println!("cargo:rerun-if-env-changed=AXUI_FONT_DIR");
    println!("cargo:rerun-if-env-changed=CARGO_FEATURE_SHAPED_TEXT");

    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets this"));
    let root = std::env::var_os("AXUI_FONT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest.join("assets/fonts"));
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets this"));

    for (source, name) in FACES.into_iter().chain(INDIC_FACES).chain([
        ("noto-unicode/NotoSansArabic-Regular.ttf", "noto-arabic"),
        ("noto-unicode/NotoSansHebrew-Regular.ttf", "noto-hebrew"),
        ("music-symbols/MusicSymbols-DejaVu.ttf", "music-symbols"),
    ]) {
        let from = root.join(source);
        println!("cargo:rerun-if-changed={}", from.display());
        copy(&from, &out.join(name), &root);
    }
}

fn copy(from: &Path, to: &Path, root: &Path) {
    let bytes = std::fs::read(from).unwrap_or_else(|error| {
        panic!(
            "axui: cannot read {}: {error}; font root is {} (set AXUI_FONT_DIR to override)",
            from.display(),
            root.display()
        )
    });
    #[allow(
        clippy::disallowed_methods,
        reason = "font bytes staged in Cargo OUT_DIR are derived and rebuilt from bundled assets"
    )]
    std::fs::write(to, bytes)
        .unwrap_or_else(|error| panic!("axui: cannot stage {}: {error}", to.display()));
}
