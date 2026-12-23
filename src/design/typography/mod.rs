//! Semantic typography tokens for Atlas Studio.
//!
//! This module is the source of truth for role, family, real weight, size,
//! line height, tracking, default color, and the bundled font map. The shared
//! UI entry point installs that map for native, headless, soak, and kittest
//! contexts before layout.

use std::sync::Arc;

use egui::{
    text::LayoutJob, Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect,
    RichText, TextFormat,
};

use crate::design::palette::Palette;

/// Stable egui family identifiers. These are semantic Atlas names rather than
/// upstream typeface names so components do not change when font assets do.
pub const ATLAS_PRIMARY_REGULAR: &str = "atlas-primary-400";
pub const ATLAS_PRIMARY_MEDIUM: &str = "atlas-primary-500";
pub const ATLAS_PRIMARY_SEMIBOLD: &str = "atlas-primary-600";
pub const ATLAS_PRIMARY_BOLD: &str = "atlas-primary-700";
pub const ATLAS_MONO_REGULAR: &str = "atlas-mono-400";

const INTER_REGULAR_DATA: &str = "atlas-inter-400-data";
const INTER_MEDIUM_DATA: &str = "atlas-inter-500-data";
const INTER_SEMIBOLD_DATA: &str = "atlas-inter-600-data";
const INTER_BOLD_DATA: &str = "atlas-inter-700-data";
const JETBRAINS_MONO_REGULAR_DATA: &str = "atlas-jetbrains-mono-400-data";

// Staged into OUT_DIR by `build.rs` from `AXUI_FONT_DIR` (default: the repository's
// `assets/fonts`). The indirection is what makes this crate relocatable — see build.rs.
const INTER_REGULAR_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/inter-regular"));
const INTER_MEDIUM_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/inter-medium"));
const INTER_SEMIBOLD_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/inter-semibold"));
const INTER_BOLD_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/inter-bold"));
const JETBRAINS_MONO_REGULAR_BYTES: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/jetbrains-mono-regular"));
/// Honest state of Atlas's bundled font supply.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FontSupplyState {
    NotInstalled,
    Installed,
}

pub const FONT_SUPPLY_STATE: FontSupplyState = FontSupplyState::Installed;

/// The no-text veil (Developer plugin experiment): when armed, every token-styled string
/// loses its words to same-length whitespace before layout, so the chrome keeps its geometry
/// and loses its language. A pseudolocale for representational honesty — run the app veiled
/// and every place you get lost is a spot where the interface leans on text instead of
/// showing the concept.
///
/// **Digits survive.** Arabic numerals are not this interface's language — a person who
/// cannot read `Frames` still reads `48`, so blanking counts would simulate innumeracy
/// rather than illiteracy and would overstate how lost the drawn human actually is. Numbers
/// have their own switch ([`set_no_numbers`]) for when that is the question being asked.
///
/// String replacement, not a color override, on purpose: callers routinely re-`.color()`
/// the `RichText` this module returns (last call wins in egui), so a transparent default
/// here would be quietly resurrected. Whitespace survives any color. Icons are untouched —
/// they are painter-drawn vectors (`icons::draw_icon`), not glyphs.
///
/// A frame-coherence note, honest but acceptable: the app mirrors its persisted setting in
/// here once per frame, so within one frame all text agrees. `Relaxed` suffices — there is
/// no cross-thread ordering to protect, and the worst staleness is one frame.
static NO_TEXT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Arm or disarm the veil. Called by the app shell once per frame (like the palette's
/// theme mirror), never by components.
pub fn set_no_text(on: bool) {
    NO_TEXT.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether the veil is armed. Components normally never need this — the token paths below
/// already veil — but an escape hatch (the toggle that turns text back on) may consult it.
pub fn no_text() -> bool {
    NO_TEXT.load(std::sync::atomic::Ordering::Relaxed)
}

/// The no-numbers veil: the separate experiment that removes digits (and the separators
/// *inside* a number — `3.5`, `1,024`, `12:30` — which are number, not punctuation) while
/// leaving words alone. Independent of [`set_no_text`] on purpose: illiteracy and innumeracy
/// are different conditions and the interface fails them in different places. Arm both to
/// get the old total silence.
static NO_NUMBERS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Arm or disarm the numbers veil. Mirrored once per frame by the app shell, like the theme.
pub fn set_no_numbers(on: bool) {
    NO_NUMBERS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether the numbers veil is armed.
pub fn no_numbers() -> bool {
    NO_NUMBERS.load(std::sync::atomic::Ordering::Relaxed)
}

/// The scramble Veil installs, if a host installed one.
///
/// Veil used to be a CARGO FEATURE with a path dependency on a sibling crate, and cargo
/// resolves optional path deps whether or not the feature is on — so the kit could not be
/// built by anyone who did not have `../atlas-veil` sitting beside it. That was half of
/// portability finding #4, and the fix removes the kit's last non-egui dependency entirely.
///
/// A function pointer, not a trait object: the transform is one pure `String -> String` and
/// its state lives inside whatever installed it. Install-once, because the FUNCTION never
/// changes even when its roll does — a host re-arming Veil changes what the function reads,
/// not which function it is.
static TEXT_TRANSFORM: std::sync::OnceLock<fn(String) -> String> = std::sync::OnceLock::new();

/// Install a text transform for the whole process. Later calls are ignored, which is what
/// makes reading it lock-free on the layout path.
///
/// Returns whether this call was the one that installed.
pub fn install_text_transform(transform: fn(String) -> String) -> bool {
    TEXT_TRANSFORM.set(transform).is_ok()
}

fn text_transform() -> Option<fn(String) -> String> {
    TEXT_TRANSFORM.get().copied()
}

/// Apply whichever veils are armed, or pass the string through untouched. No Text wins over a
/// partial roll — it is the stricter instrument, and a half-blank half-scrambled UI would be
/// a third experiment nobody asked for. No Numbers is orthogonal and applies last, so it
/// composes with either: words gone, numbers gone, or both.
pub(crate) fn veil(text: String) -> String {
    // `if let`, not `map_or`: the closure form would need `text` in two places and a clone
    // on EVERY text layout, which is the hottest path in the crate.
    let worded = if no_text() {
        blank_words(&text)
    } else if let Some(transform) = text_transform() {
        transform(text)
    } else {
        text
    };
    if no_numbers() {
        blank_numbers(&worded)
    } else {
        worded
    }
}

/// Which chars belong to a number: any digit, plus a separator that has a digit on BOTH
/// sides — the `.` of `3.5`, the `,` of `1,024`, the `:` of `12:30`, the `-` of `2026-08-14`,
/// the `/` of `1/2`. Flanked is the whole test: a bare `.` ends a sentence and is language,
/// the same glyph between two digits is part of the quantity, and blanking one while keeping
/// the other would turn `3.5` into two numbers that were never there.
fn is_number_char(chars: &[char], i: usize) -> bool {
    let c = chars[i];
    if c.is_ascii_digit() {
        return true;
    }
    if !matches!(c, '.' | ',' | ':' | '-' | '/') {
        return false;
    }
    let flanked = |j: Option<usize>| {
        j.and_then(|j| chars.get(j))
            .is_some_and(char::is_ascii_digit)
    };
    flanked(i.checked_sub(1)) && flanked(Some(i + 1))
}

/// The no-text veil's pure transform: every non-whitespace `char` becomes a space, EXCEPT
/// the chars that make up a number (see [`is_number_char`]) — digits are not this
/// interface's language and stay legible. Existing whitespace (including newlines — line
/// counts must hold) passes through. Length is preserved per `char` so buttons and columns
/// keep roughly their width — the experiment is "words gone", not "layout collapsed".
/// Split from [`veil`] so it is testable without arming the process-global flag (tests run
/// in parallel threads; a test that armed the veil would race every concurrently-rendering
/// golden test).
fn blank_words(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    (0..chars.len())
        .map(|i| {
            let c = chars[i];
            if c.is_whitespace() || is_number_char(&chars, i) {
                c
            } else {
                ' '
            }
        })
        .collect()
}

/// The no-numbers veil's pure transform, the exact complement of [`blank_words`]: number
/// chars become spaces and everything else — words, punctuation, whitespace — passes
/// through. Same geometry contract: one space per blanked `char`, so a counter that loses
/// its count keeps its column.
fn blank_numbers(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    (0..chars.len())
        .map(|i| {
            if is_number_char(&chars, i) {
                ' '
            } else {
                chars[i]
            }
        })
        .collect()
}

#[cfg(test)]
mod strip_tests {
    use super::{blank_numbers, blank_words};

    #[test]
    fn blank_preserves_geometry_and_removes_ink() {
        assert_eq!(blank_words("Train"), "     ");
        // Newlines survive — a veiled two-line description still occupies two lines.
        assert_eq!(blank_words("two\nlines"), "   \n     ");
        // Multibyte chars map one-to-one, not byte-per-byte.
        assert_eq!(blank_words("görüntü"), "       ");
        assert_eq!(blank_words(""), "");
    }

    /// Digits are not this interface's language. Someone who cannot read `Frames` still
    /// reads `48`, so No Text keeps the counts — blanking them would simulate innumeracy
    /// and overstate how lost the drawn human is.
    #[test]
    fn no_text_keeps_the_numbers() {
        assert_eq!(blank_words("48 frames"), "48       ");
        // A number's internal separators are number, not punctuation: they stay so the
        // quantity reads as one quantity.
        assert_eq!(blank_words("Scale 1,024 x 3.5"), "      1,024   3.5");
        assert_eq!(blank_words("12:30 remaining"), "12:30          ");
        assert_eq!(blank_words("2026-08-14"), "2026-08-14");
        // A separator NOT between digits is language and goes: sentence dots, list commas,
        // the dash in a word pair, a trailing unit.
        assert_eq!(blank_words("Done. 3 left"), "      3     ");
        assert_eq!(blank_words("re-run"), "      ");
    }

    /// The complementary switch: numbers gone, words kept. Same geometry contract.
    #[test]
    fn no_numbers_removes_only_the_numbers() {
        assert_eq!(blank_numbers("48 frames"), "   frames");
        assert_eq!(blank_numbers("Scale 1,024 x 3.5"), "Scale       x    ");
        assert_eq!(blank_numbers("re-run"), "re-run");
        // Armed together, the two switches reproduce the original total silence.
        let both = blank_numbers(&blank_words("48 frames"));
        assert_eq!(both, "         ");
    }
}

const FONT_INSTALL_MARKER: &str = "atlas-studio-fonts-installed";

/// Build the bundled interface font map, retaining egui's small emoji fallbacks.
/// Hebrew is unshaped by egui but needs no shaping beyond bidi, which callers
/// own; bundling it as a fallback lets every app render Hebrew text.
const NOTO_HEBREW_DATA: &str = "noto-sans-hebrew";
const NOTO_HEBREW_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/noto-hebrew"));
/// The flat, natural and sharp signs (♭ ♮ ♯), which Inter lacks: a 2 KB subset
/// of DejaVu Sans, last in every family. Melody's key names need them.
const MUSIC_SYMBOLS_DATA: &str = "music-symbols";
const MUSIC_SYMBOLS_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/music-symbols"));

pub fn font_definitions() -> FontDefinitions {
    let mut definitions = FontDefinitions::default();
    for (name, bytes) in [
        (INTER_REGULAR_DATA, INTER_REGULAR_BYTES),
        (INTER_MEDIUM_DATA, INTER_MEDIUM_BYTES),
        (INTER_SEMIBOLD_DATA, INTER_SEMIBOLD_BYTES),
        (INTER_BOLD_DATA, INTER_BOLD_BYTES),
        (JETBRAINS_MONO_REGULAR_DATA, JETBRAINS_MONO_REGULAR_BYTES),
        (NOTO_HEBREW_DATA, NOTO_HEBREW_BYTES),
        (MUSIC_SYMBOLS_DATA, MUSIC_SYMBOLS_BYTES),
    ] {
        definitions
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    }

    let emoji_fallbacks: Vec<String> = ["NotoEmoji-Regular", "emoji-icon-font"]
        .into_iter()
        .filter(|name| definitions.font_data.contains_key(*name))
        .map(str::to_owned)
        .collect();
    let family = |atlas_faces: &[&str]| {
        let mut names: Vec<String> = atlas_faces.iter().map(|name| (*name).to_owned()).collect();
        names.push(NOTO_HEBREW_DATA.to_owned());
        names.extend(emoji_fallbacks.iter().cloned());
        names.push(MUSIC_SYMBOLS_DATA.to_owned());
        names
    };

    definitions
        .families
        .insert(FontFamily::Proportional, family(&[INTER_REGULAR_DATA]));
    definitions.families.insert(
        FontFamily::Monospace,
        family(&[JETBRAINS_MONO_REGULAR_DATA, INTER_REGULAR_DATA]),
    );
    for (family_name, font_data) in [
        (ATLAS_PRIMARY_REGULAR, INTER_REGULAR_DATA),
        (ATLAS_PRIMARY_MEDIUM, INTER_MEDIUM_DATA),
        (ATLAS_PRIMARY_SEMIBOLD, INTER_SEMIBOLD_DATA),
        (ATLAS_PRIMARY_BOLD, INTER_BOLD_DATA),
    ] {
        definitions.families.insert(
            FontFamily::Name(Arc::<str>::from(family_name)),
            family(&[font_data]),
        );
    }
    definitions.families.insert(
        FontFamily::Name(Arc::<str>::from(ATLAS_MONO_REGULAR)),
        family(&[JETBRAINS_MONO_REGULAR_DATA, INTER_REGULAR_DATA]),
    );
    definitions
}

/// The fonts of symbols and emoji that every family above falls back to.
#[cfg(feature = "own-backend")]
pub(crate) fn symbol_fonts() -> Vec<Vec<u8>> {
    let mut definitions = font_definitions();
    ["NotoEmoji-Regular", "emoji-icon-font", MUSIC_SYMBOLS_DATA]
        .into_iter()
        .filter_map(|name| definitions.font_data.remove(name))
        .map(|data| data.font.to_vec())
        .collect()
}

/// Install the bundled font map before the first Atlas frame is laid out.
///
/// With the `cjk` feature, a Simplified Chinese face is taken from the system
/// fonts (see [`system_cjk_font`]); none is bundled, which keeps the crate
/// within crates.io's size limit. Without one, Chinese renders as missing glyphs.
pub fn install_fonts(ctx: &egui::Context) {
    #[cfg(feature = "cjk")]
    install_indexed_fallbacks(ctx, system_cjk_font().into_iter().cloned().collect());
    #[cfg(not(feature = "cjk"))]
    install_fonts_with_fallbacks(ctx, std::iter::empty());
}

/// Families tried in order for the `cjk` fallback: Linux (Noto, Source Han,
/// WenQuanYi, Droid), macOS (PingFang) and Windows (Microsoft YaHei).
#[cfg(feature = "cjk")]
const CJK_FAMILIES: &[&str] = &[
    "Noto Sans CJK SC",
    "Source Han Sans SC",
    "Noto Sans SC",
    "PingFang SC",
    "Microsoft YaHei",
    "WenQuanYi Micro Hei",
    "Droid Sans Fallback",
];

/// The first installed Simplified Chinese sans face as `(bytes, face index)`.
/// The system is scanned once per process; collections (`.ttc`) keep their index.
#[cfg(feature = "cjk")]
pub fn system_cjk_font() -> Option<&'static (Vec<u8>, u32)> {
    static FONT: std::sync::OnceLock<Option<(Vec<u8>, u32)>> = std::sync::OnceLock::new();
    FONT.get_or_init(|| {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        CJK_FAMILIES.iter().find_map(|family| {
            let id = db.query(&fontdb::Query {
                families: &[fontdb::Family::Name(family)],
                ..fontdb::Query::default()
            })?;
            let (source, index) = db.face_source(id)?;
            let bytes = match source {
                fontdb::Source::Binary(data) => (*data).as_ref().to_vec(),
                fontdb::Source::File(path) | fontdb::Source::SharedFile(path, _) => {
                    std::fs::read(path).ok()?
                }
            };
            Some((bytes, index))
        })
    })
    .as_ref()
}

/// Install bundled fonts plus application-supplied CJK or emoji font bytes.
/// Call before the first frame. Reinstalling also invalidates Unicode layouts.
pub fn install_fonts_with_fallbacks(ctx: &egui::Context, fonts: impl IntoIterator<Item = Vec<u8>>) {
    install_indexed_fallbacks(ctx, fonts.into_iter().map(|bytes| (bytes, 0)).collect());
}

/// [`install_fonts_with_fallbacks`] with a face index for each font collection.
fn install_indexed_fallbacks(ctx: &egui::Context, fonts: Vec<(Vec<u8>, u32)>) {
    let mut definitions = font_definitions();
    for (index, (bytes, face)) in fonts.iter().enumerate() {
        let name = format!("axui-fallback-{index}");
        let mut data = FontData::from_owned(bytes.clone());
        data.index = *face;
        definitions.font_data.insert(name.clone(), Arc::new(data));
        for family in definitions.families.values_mut() {
            family.insert(1.min(family.len()), name.clone());
        }
    }
    let fonts: Vec<Vec<u8>> = fonts.into_iter().map(|(bytes, _)| bytes).collect();
    ctx.set_fonts(definitions);
    crate::text::controls::set_fallback_fonts(ctx, fonts);
    ctx.data_mut(|data| data.insert_temp(egui::Id::new(FONT_INSTALL_MARKER), ()));
}

/// Ensure every Studio UI entry point has the bundled families before layout.
///
/// Native, headless tests, `--soak`, and kittest all drive the app's shared
/// `StudioApp::ui_update` path (`src/studio/studio_app.rs` in the `atlas` binary
/// crate). Keeping the invariant on that shared path makes every context use
/// exactly the same font map without rebuilding it on every frame.
pub fn ensure_fonts(ctx: &egui::Context) {
    let marker = egui::Id::new(FONT_INSTALL_MARKER);
    if !ctx.data(|data| data.get_temp::<()>(marker).is_some()) {
        install_fonts(ctx);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FamilyRole {
    Primary,
    Monospace,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u16)]
pub enum RealWeight {
    Regular = 400,
    Medium = 500,
    SemiBold = 600,
    Bold = 700,
}

impl RealWeight {
    pub const fn value(self) -> u16 {
        self as u16
    }
}

/// Palette role used when a component does not have a state-specific override.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ColorRole {
    Primary,
    Secondary,
    Tertiary,
}

impl ColorRole {
    pub const fn resolve(self, palette: &Palette) -> Color32 {
        match self {
            Self::Primary => palette.fg,
            Self::Secondary => palette.fg_dim,
            Self::Tertiary => palette.fg_faint,
        }
    }
}

/// CSS-pixel equivalent of WCAG's 18 point large-text threshold.
///
/// WCAG 2.2 SC 1.4.3 allows 3:1 only at 18 point normal text. At CSS's
/// 96 pixels per inch, that is 24 CSS pixels. Kit typography sizes are logical
/// UI pixels, so component tests pass the authored logical size. User zoom and
/// device density do not reclassify ordinary authored text as WCAG large text;
/// they are still exercised separately in the rendered-pixel matrix.
pub const WCAG_LARGE_TEXT_NORMAL_MIN_CSS_PX: f32 = 24.0;

/// CSS-pixel equivalent of WCAG's 14 point bold large-text threshold.
///
/// This is deliberately 18.667, not 18: fourteen points are 18⅔ CSS pixels.
/// `SemiBold` is not WCAG bold; only a real 700-or-heavier face may use this
/// lower large-text cutoff.
pub const WCAG_LARGE_TEXT_BOLD_MIN_CSS_PX: f32 = 56.0 / 3.0;

/// One rendered text foreground/background pair promised by a Kit fixture.
///
/// The component test owns the visible-state half: it supplies the exact
/// foreground and its immediately painted opaque ground from the component it
/// just rendered. The assertion owns WCAG's colour maths and large-text rule.
/// Keeping the pair explicit prevents a palette-only sweep from quietly
/// claiming a control state it never drew.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextContrastExpectation<'a> {
    /// Stable identity for a token or a component state in the rendered roster.
    pub name: &'a str,
    /// Semantic token used to paint the text.
    pub token: Token,
    /// Text colour after the component's state styling has been resolved.
    pub foreground: Color32,
    /// Opaque surface immediately behind the text.
    pub background: Color32,
    /// Authored logical/CSS-pixel font size, before user zoom or device scale.
    pub authored_css_px: f32,
}

impl<'a> TextContrastExpectation<'a> {
    #[must_use]
    pub const fn new(
        name: &'a str,
        token: Token,
        foreground: Color32,
        background: Color32,
        authored_css_px: f32,
    ) -> Self {
        Self {
            name,
            token,
            foreground,
            background,
            authored_css_px,
        }
    }
}

/// Resolve a possibly translucent paint colour over an opaque ground.
///
/// Egui's `Color32` is sRGBA and its ordinary UI paint blends in that same
/// gamma-encoded space. SC 1.4.3 judges the colour a person actually receives,
/// so a component with a translucent fill records this final opaque result in
/// its contrast roster rather than comparing text against an impossible
/// half-transparent swatch.
#[must_use]
pub fn composite_over_opaque(foreground: Color32, background: Color32) -> Color32 {
    assert_eq!(
        background.a(),
        u8::MAX,
        "a contrast ground must already be opaque"
    );
    let foreground = foreground.to_srgba_unmultiplied();
    let background = background.to_srgba_unmultiplied();
    let alpha = u16::from(foreground[3]);
    let inverse = u16::from(u8::MAX) - alpha;
    let blend = |front: u8, back: u8| {
        u8::try_from(
            (u16::from(front) * alpha + u16::from(back) * inverse + 127) / u16::from(u8::MAX),
        )
        .expect("an alpha blend of two colour bytes remains a colour byte")
    };
    Color32::from_rgb(
        blend(foreground[0], background[0]),
        blend(foreground[1], background[1]),
        blend(foreground[2], background[2]),
    )
}

/// Required WCAG 2.2 SC 1.4.3 contrast for one authored text size and weight.
#[must_use]
pub fn wcag_1_4_3_required_ratio(authored_css_px: f32, weight: RealWeight) -> f32 {
    let large_normal = authored_css_px >= WCAG_LARGE_TEXT_NORMAL_MIN_CSS_PX;
    let large_bold = weight.value() >= RealWeight::Bold.value()
        && authored_css_px >= WCAG_LARGE_TEXT_BOLD_MIN_CSS_PX;
    if large_normal || large_bold {
        3.0
    } else {
        4.5
    }
}

/// Return all SC 1.4.3 failures in an exact rendered-pair roster.
///
/// A roster cannot be empty: a universal statement over no text becomes easier
/// to satisfy if a fixture accidentally stops drawing its surface. Alpha is
/// rejected rather than guessed at; callers must supply the final opaque colour
/// after every translucent layer has been composited over its real background.
#[must_use]
pub fn wcag_1_4_3_faults(expected: &[TextContrastExpectation<'_>]) -> Vec<String> {
    if expected.is_empty() {
        return vec!["the rendered text-pair roster is empty".to_owned()];
    }

    let mut faults = Vec::new();
    let mut identities = std::collections::BTreeSet::new();
    for pair in expected {
        if pair.name.trim().is_empty() {
            faults.push("a rendered text pair has no identity".to_owned());
            continue;
        }
        if !identities.insert(pair.name) {
            faults.push(format!(
                "{:?} appears more than once in the rendered text-pair roster",
                pair.name
            ));
            continue;
        }
        if !pair.authored_css_px.is_finite() || pair.authored_css_px <= 0.0 {
            faults.push(format!(
                "{:?} has an invalid authored text size {:?}",
                pair.name, pair.authored_css_px
            ));
        }
        if pair.foreground.a() != u8::MAX || pair.background.a() != u8::MAX {
            faults.push(format!(
                "{:?} supplies translucent text or ground; declare the final opaque composited pair",
                pair.name
            ));
            continue;
        }
        let required = wcag_1_4_3_required_ratio(pair.authored_css_px, pair.token.spec().weight);
        let actual = crate::design::palette::contrast_ratio(pair.foreground, pair.background);
        if actual < required {
            faults.push(format!(
                "{:?} ({}) is {:.2}:1, below its {:.1}:1 requirement at authored {:.2} CSS px / {} weight",
                pair.name,
                pair.token.name(),
                actual,
                required,
                pair.authored_css_px,
                pair.token.spec().weight.value(),
            ));
        }
    }
    faults
}

/// Assert WCAG 2.2 SC 1.4.3 for an exact rendered text-pair roster.
///
/// # Panics
///
/// Panics if the roster is empty, contains a malformed pair, or any pair is
/// below the contrast required for its rendered size and real font weight.
pub fn assert_wcag_1_4_3(expected: &[TextContrastExpectation<'_>], screen: &str) {
    let faults = wcag_1_4_3_faults(expected);
    assert!(
        faults.is_empty(),
        "{screen}: WCAG 2.2 SC 1.4.3 Contrast (Minimum) failed: {faults:#?}"
    );
}

/// The eleven semantic roles required by the typography gate.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Token {
    Display,
    ScreenTitle,
    SectionTitle,
    CardTitle,
    Subtitle,
    Body,
    Control,
    Metadata,
    Overline,
    Caption,
    Mono,
}

/// The whole type scale, ascending. Owner ruling 2026-09-21: exactly four sizes,
/// the same four in every app; roles differ by weight, tracking, case and colour.
pub const SIZES: [f32; 4] = [11.0, 13.0, 17.0, 28.0];

pub const ALL_TOKENS: [Token; 11] = [
    Token::Display,
    Token::ScreenTitle,
    Token::SectionTitle,
    Token::CardTitle,
    Token::Subtitle,
    Token::Body,
    Token::Control,
    Token::Metadata,
    Token::Overline,
    Token::Caption,
    Token::Mono,
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TokenSpec {
    /// Stable snake-case role used by audits and exception ledgers.
    pub name: &'static str,
    pub family_role: FamilyRole,
    /// Stable egui family identifier for the exact real weight.
    pub family_id: &'static str,
    pub weight: RealWeight,
    /// Logical points before Atlas UI zoom or OS scaling.
    pub size: f32,
    /// Logical line-box height in points.
    pub line_height: f32,
    /// Letter spacing in logical points.
    pub tracking: f32,
    pub default_color: ColorRole,
    pub intended_use: &'static str,
    /// Whether losing this text would prevent or materially change an action.
    pub essential: bool,
}

impl Token {
    pub const fn spec(self) -> &'static TokenSpec {
        match self {
            Self::Display => &DISPLAY,
            Self::ScreenTitle => &SCREEN_TITLE,
            Self::SectionTitle => &SECTION_TITLE,
            Self::CardTitle => &CARD_TITLE,
            Self::Subtitle => &SUBTITLE,
            Self::Body => &BODY,
            Self::Control => &CONTROL,
            Self::Metadata => &METADATA,
            Self::Overline => &OVERLINE,
            Self::Caption => &CAPTION,
            Self::Mono => &MONO,
        }
    }

    pub const fn name(self) -> &'static str {
        self.spec().name
    }

    /// Build an egui request for the token's named family and size.
    ///
    /// This preserves weight intent in the family identifier; egui's generic
    /// `proportional`/`monospace` families cannot represent the gate's real
    /// weights. Callers must still apply [`TokenSpec::line_height`] and
    /// [`TokenSpec::tracking`] in their layout path. Until
    /// [`FONT_SUPPLY_STATE`] is `Installed`, rendering may fall back and is not
    /// valid typography-acceptance evidence.
    pub fn font_id(self) -> FontId {
        let spec = self.spec();
        FontId::new(
            spec.size,
            FontFamily::Name(Arc::<str>::from(spec.family_id)),
        )
    }

    pub const fn color(self, palette: &Palette) -> Color32 {
        self.spec().default_color.resolve(palette)
    }

    /// Produce the complete egui format for layout jobs and painter-backed
    /// components. This is the preferred bridge because it carries explicit
    /// line height and tracking as well as the named weighted family.
    pub fn text_format(self, palette: &Palette) -> TextFormat {
        self.text_format_with_color(self.color(palette))
    }

    pub fn text_format_with_color(self, color: Color32) -> TextFormat {
        let spec = self.spec();
        TextFormat {
            font_id: self.font_id(),
            extra_letter_spacing: spec.tracking,
            line_height: Some(spec.line_height),
            color,
            ..Default::default()
        }
    }

    /// Produce widget text with the same complete metrics as painter text.
    pub fn rich(self, text: impl Into<String>, palette: &Palette) -> RichText {
        let spec = self.spec();
        RichText::new(veil(text.into()))
            .font(self.font_id())
            .extra_letter_spacing(spec.tracking)
            .line_height(Some(spec.line_height))
            .color(self.color(palette))
    }

    /// Measure a line with the independent platform engine. Paint this same run
    /// with `TextRun::paint` so allocation and visible glyphs share metrics.
    pub fn text_run(
        self,
        painter: &egui::Painter,
        text: impl Into<String>,
        color: Color32,
    ) -> crate::text::controls::TextRun {
        crate::text::controls::text_run(
            painter,
            veil(text.into()),
            self,
            color,
            1.0,
            None,
            usize::MAX,
            egui::Align::Min,
        )
    }

    /// Wrap and ellipsize on grapheme boundaries using the platform engine.
    pub fn wrapped_text_run(
        self,
        painter: &egui::Painter,
        text: impl Into<String>,
        color: Color32,
        max_width: f32,
        max_rows: usize,
    ) -> crate::text::controls::TextRun {
        crate::text::controls::text_run(
            painter,
            veil(text.into()),
            self,
            color,
            1.0,
            Some(max_width),
            max_rows,
            egui::Align::Min,
        )
    }

    /// [`Self::wrapped_text_run`] at `scale` times the token's size, for text the
    /// reader has asked to be larger (a study card's question). Tracking and line
    /// height scale with it. `side` is where each row stands in `max_width`; a run
    /// with a side other than the start is as wide as that.
    pub fn wrapped_text_run_scaled(
        self,
        painter: &egui::Painter,
        text: impl Into<String>,
        color: Color32,
        max_width: f32,
        max_rows: usize,
        scale: f32,
        side: egui::Align,
    ) -> crate::text::controls::TextRun {
        crate::text::controls::text_run(
            painter,
            veil(text.into()),
            self,
            color,
            scale.max(0.1),
            Some(max_width),
            max_rows,
            side,
        )
    }

    /// Lay out a single painter-backed line with the token's tracking and line
    /// height. `Painter::layout_no_wrap` accepts only a `FontId`, so using it
    /// directly would silently discard two required token properties.
    pub fn layout_no_wrap(
        self,
        painter: &egui::Painter,
        text: impl Into<String>,
        color: Color32,
    ) -> Arc<egui::Galley> {
        painter.layout_job(LayoutJob::single_section(
            veil(text.into()),
            self.text_format_with_color(color),
        ))
    }

    /// Lay a token out WRAPPED to `max_width`, capped at `max_rows` (the last row
    /// ellipsized). The no-wrap sibling above is right for a label that must never break;
    /// this is right for prose in a fixed-width cell — a card's description, where the text
    /// is the point and the column width is what it is.
    pub fn layout_wrapped(
        self,
        painter: &egui::Painter,
        text: impl Into<String>,
        color: Color32,
        max_width: f32,
        max_rows: usize,
    ) -> Arc<egui::Galley> {
        self.layout_wrapped_impl(painter, veil(text.into()), color, max_width, max_rows)
    }

    /// The wrapped layout used by a perturbation control's own escape-hatch copy. It keeps
    /// token metrics and wrapping but deliberately bypasses the text/number veil; otherwise
    /// turning No Text on would erase the control needed to turn it back off.
    pub fn layout_wrapped_unveiled(
        self,
        painter: &egui::Painter,
        text: impl Into<String>,
        color: Color32,
        max_width: f32,
        max_rows: usize,
    ) -> Arc<egui::Galley> {
        self.layout_wrapped_impl(painter, text.into(), color, max_width, max_rows)
    }

    fn layout_wrapped_impl(
        self,
        painter: &egui::Painter,
        text: String,
        color: Color32,
        max_width: f32,
        max_rows: usize,
    ) -> Arc<egui::Galley> {
        let mut job = LayoutJob::single_section(text, self.text_format_with_color(color));
        job.wrap.max_width = max_width;
        job.wrap.max_rows = max_rows;
        // Ellipsize rather than hard-clip the final row: a cut glyph amputates mid-letter and
        // says nothing, "…" says the sentence continues (the `text clipped, not ellipsized`
        // ratchet exists for exactly this).
        // One line has no word to keep whole for the next, so it uses all its room.
        job.wrap.break_anywhere = max_rows == 1;
        painter.layout_job(job)
    }

    /// Paint a tokenized single line at an anchored position.
    ///
    /// Pixels only: this declares NOTHING to the accessibility tree, so the words it draws
    /// are invisible to a screen reader and to every label-driven test. That is correct for
    /// scene text and wrong for chrome — [`paint_declared`](Self::paint_declared) is the
    /// sibling that says which, and [`declare_painted_text`] states the rule.
    pub fn paint(
        self,
        painter: &egui::Painter,
        pos: Pos2,
        anchor: Align2,
        text: impl Into<String>,
        color: Color32,
    ) -> Rect {
        let galley = self.layout_no_wrap(painter, text, color);
        let rect = anchor.anchor_size(pos, galley.size());
        painter.galley(rect.min, galley, color);
        rect
    }

    /// [`paint`](Self::paint), and DECLARE the line to the accessibility tree.
    ///
    /// The independent Unicode core owns shaping, measurement and rasterization.
    /// A `Role::Label` node carries the painted words and their ink/advance bounds.
    /// Ordinary `paint` still uses the legacy galley until its callers migrate
    /// measurement and painting together.
    ///
    /// Use it for CHROME: a tile's name, a clock, a column header, a card title, a HUD
    /// readout a person reads as interface. Do NOT use it for SCENE text — a 3-D viewport's
    /// per-body annotations, a fluid field's thousand cell numbers — and see
    /// [`declare_painted_text`] for why that line is drawn where it is, and for what a
    /// consumer's sweep can promise once chrome goes through here.
    ///
    /// The declared string is the core's input, so the text/number veil and any transform
    /// installed by [`install_text_transform`] reach the tree exactly as they reached the
    /// screen: the tree says what the screen says, or it is a second source of truth.
    pub fn paint_declared(
        self,
        painter: &egui::Painter,
        pos: Pos2,
        anchor: Align2,
        text: impl Into<String>,
        color: Color32,
    ) -> Rect {
        let text = veil(text.into());
        let rect = crate::text::controls::paint_token(
            painter,
            pos,
            anchor,
            text.clone(),
            self,
            color,
            1.0,
        );
        declare_painted_text(painter, rect, &text);
        rect
    }

    /// Paint a component-specific size adjustment while retaining this token's family,
    /// weight, tracking, line-height, color, and text/number perturbation behavior.
    ///
    /// Pixels only, the same as [`paint`](Self::paint) —
    /// [`paint_scaled_declared`](Self::paint_scaled_declared) is the declaring sibling.
    pub fn paint_scaled(
        self,
        painter: &egui::Painter,
        pos: Pos2,
        anchor: Align2,
        text: impl Into<String>,
        color: Color32,
        scale: f32,
    ) -> Rect {
        let galley = self.scaled_galley(painter, text, color, scale);
        let rect = anchor.anchor_size(pos, galley.size());
        painter.galley(rect.min, galley, color);
        rect
    }

    /// [`paint_scaled`](Self::paint_scaled), and DECLARE the line to the accessibility tree.
    ///
    /// The scaled path needs its own declaring sibling rather than borrowing the unscaled
    /// one because the SIZE is what the sweep is judging: a dial's value at scale 2.4 is the
    /// string most likely to leave its container, and declaring the unscaled rect would
    /// report a fit that is not there.
    pub fn paint_scaled_declared(
        self,
        painter: &egui::Painter,
        pos: Pos2,
        anchor: Align2,
        text: impl Into<String>,
        color: Color32,
        scale: f32,
    ) -> Rect {
        let text = veil(text.into());
        let rect = crate::text::controls::paint_token(
            painter,
            pos,
            anchor,
            text.clone(),
            self,
            color,
            scale,
        );
        declare_painted_text(painter, rect, &text);
        rect
    }

    /// Legacy scene painting retains egui metrics until its callers migrate
    /// measurement and painting together. Declared labels already use the core.
    pub(crate) fn scaled_galley(
        self,
        painter: &egui::Painter,
        text: impl Into<String>,
        color: Color32,
        scale: f32,
    ) -> Arc<egui::Galley> {
        let mut format = self.text_format_with_color(color);
        format.font_id.size *= scale;
        format.extra_letter_spacing *= scale;
        format.line_height = format.line_height.map(|height| height * scale);
        painter.layout_job(LayoutJob::single_section(veil(text.into()), format))
    }
}

/// Declare a string this frame PAINTED to the accessibility tree: the words, and the rect
/// they occupy.
///
/// # The hole this closes
///
/// egui's accessibility tree is a record of widgets that REGISTERED themselves. A string
/// that reaches the screen through `Painter::galley` registers nothing, so it is invisible
/// to a screen reader and to every instrument built on the tree — including
/// [`a11y::assert_text_fits_screen`](crate::testing::accessibility::assert_text_fits_screen), the sweep built
/// for exactly the clipped-label defect painted text is most prone to.
///
/// The measured shape of that, September 2026: fifteen apps adopted the text sweep in one
/// round and two of the first five passed it VACUOUSLY. The launcher's whole surface yields
/// nine `Role::Button` nodes — its tile labels, its clock and its search field are painted,
/// and register nothing; the store's card names and blurbs go through `Token::CardTitle` and
/// raw galleys, so only its install-state switches were ever swept. A third app's adversary
/// had already exploited the same hole on purpose, painting a caption into an empty strip no
/// tree relation can see. The instrument was sound; its REACH was a fraction of "every app
/// now checks its text", and the gap was here, in the kit's own text helpers.
///
/// # Which text must be declared, and which may be painted
///
/// **Chrome is declared. Scene is painted.**
///
/// - **Chrome** — anything a person reads as INTERFACE: a tile's name, a clock, a column
///   header, a card title or blurb, a stat's value and its caption, a HUD readout, a menu
///   row, a breadcrumb. It goes through [`Token::paint_declared`],
///   [`Token::paint_scaled_declared`], or this function beside a hand-rolled
///   `painter.galley`. A consumer's `assert_text_fits_screen` then covers it.
/// - **Scene** — anything a person reads as CONTENT INSIDE a viewport: per-body annotations
///   in a 3-D scene, a fluid field's per-cell numbers, a waveform's thousand tick marks, a
///   map's every place name at every zoom. It stays on [`Token::paint`]. Declaring it would
///   put thousands of nodes into a tree egui rebuilds EVERY FRAME, and a screen reader
///   handed ten thousand sibling labels is not more accessible than one handed none — it is
///   a different way of being unusable. Such a surface owes a person a summary it declares
///   (what is selected, what is under the cursor, how many bodies there are), not a node per
///   glyph.
///
/// Why an opt-in sibling rather than teaching [`Token::paint`] itself: the token cannot tell
/// chrome from scene, the cost is not hypothetical (a node per painted string per frame,
/// plus a `Context` lock per call even when accessibility is switched off), and the two
/// alternatives are worse. A `Response`-returning variant needs a `&mut Ui` that most of
/// these call sites do not have — they are inside `&Painter`-only helpers by construction.
/// A debug-only ledger of painted strings would close the TEST half and leave the
/// SCREEN-READER half open, and would be a second instrument with its own blind spots to
/// keep in step with the first. So the rule is written down instead of guessed at, which is
/// the honest answer when the cost is real.
///
/// # What it promises, and what it does not
///
/// The node is exactly what egui builds for a plain `ui.label`: `Role::Label`, the string in
/// `value()`, bounds in screen points. A declared painted label is therefore
/// indistinguishable from a built one to every present and future tree-based instrument,
/// with no predicate anywhere needing to know this function exists.
///
/// Three limits, stated because silence about them would read as health:
///
/// - **The rect is the TEXT's, never the clip's.** A string amputated by a narrow clip rect
///   still declares where it wanted to be — intersecting with the clip would report the
///   amputation as a fit, which is the defect wearing the gate's own clothes.
/// - **The reading order is the window's, not the panel's.** A `Painter` does not know which
///   `Ui` it is inside, so the node parents to the accesskit ROOT. A screen reader announces
///   it at window level rather than in its panel's run. Correct order needs a built widget;
///   this is the honest ceiling of declaring from a painter.
/// - **It needs the kit's `accesskit` feature.** Without it this compiles to nothing, which
///   is what keeps the one-dependency standalone build standing. A consumer's a11y tests
///   have the feature by construction (the sweep is behind the same gate), so the test lane
///   always declares; the shipped binary declares only if the app turns the feature on.
///
/// Whitespace declares nothing. A veiled string ([`set_no_text`]) has no words to read, and a
/// `Role::Label` node with an empty value is noise a sweep would have to filter anyway.
///
/// ```ignore
/// // a hand-rolled galley, declared
/// let galley = Token::CardTitle.layout_wrapped(painter, name, color, 180.0, 2);
/// let rect = egui::Rect::from_min_size(pos, galley.size());
/// typography::declare_painted_text(painter, rect, galley.text());
/// painter.galley(rect.min, galley, color);
/// ```
#[allow(
    unused_variables,
    reason = "every argument is unused without `accesskit`"
)]
pub fn declare_painted_text(painter: &egui::Painter, rect: Rect, text: &str) {
    #[cfg(feature = "accesskit")]
    {
        if text.trim().is_empty() {
            return;
        }
        // Salted with this function's own name so a derived id can never collide with a real
        // widget's and stomp its node. Two identical strings anchored at the same point are
        // one node, which is the same node either would have built.
        let id = egui::Id::new((
            "axui::declare_painted_text",
            text,
            rect.min.x.to_bits(),
            rect.min.y.to_bits(),
        ));
        painter.ctx().accesskit_node_builder(id, |node| {
            node.set_role(egui::accesskit::Role::Label);
            node.set_value(text);
            node.set_bounds(egui::accesskit::Rect {
                x0: f64::from(rect.min.x),
                y0: f64::from(rect.min.y),
                x1: f64::from(rect.max.x),
                y1: f64::from(rect.max.y),
            });
        });
    }
}

pub const DISPLAY: TokenSpec = TokenSpec {
    name: "display",
    family_role: FamilyRole::Primary,
    family_id: ATLAS_PRIMARY_BOLD,
    weight: RealWeight::Bold,
    size: 28.0,
    line_height: 34.0,
    tracking: -0.3,
    default_color: ColorRole::Primary,
    intended_use: "Welcome or one-off display heading only",
    essential: true,
};

pub const SCREEN_TITLE: TokenSpec = TokenSpec {
    name: "screen_title",
    family_role: FamilyRole::Primary,
    family_id: ATLAS_PRIMARY_SEMIBOLD,
    weight: RealWeight::SemiBold,
    size: 28.0,
    line_height: 34.0,
    tracking: -0.2,
    default_color: ColorRole::Primary,
    intended_use: "One title for a major screen",
    essential: true,
};

pub const SECTION_TITLE: TokenSpec = TokenSpec {
    name: "section_title",
    family_role: FamilyRole::Primary,
    family_id: ATLAS_PRIMARY_SEMIBOLD,
    weight: RealWeight::SemiBold,
    size: 17.0,
    line_height: 23.0,
    tracking: 0.0,
    default_color: ColorRole::Primary,
    intended_use: "Major section or expanded object heading",
    essential: true,
};

pub const CARD_TITLE: TokenSpec = TokenSpec {
    name: "card_title",
    family_role: FamilyRole::Primary,
    family_id: ATLAS_PRIMARY_MEDIUM,
    weight: RealWeight::Medium,
    size: 17.0,
    line_height: 21.0,
    tracking: 0.0,
    default_color: ColorRole::Primary,
    intended_use: "Project, task, scene, entity, and library-card names",
    essential: true,
};

pub const SUBTITLE: TokenSpec = TokenSpec {
    name: "subtitle",
    family_role: FamilyRole::Primary,
    family_id: ATLAS_PRIMARY_REGULAR,
    weight: RealWeight::Regular,
    size: 13.0,
    line_height: 18.0,
    tracking: 0.0,
    default_color: ColorRole::Secondary,
    intended_use: "Screen subtitle and explanatory lead-in",
    essential: true,
};

pub const BODY: TokenSpec = TokenSpec {
    name: "body",
    family_role: FamilyRole::Primary,
    family_id: ATLAS_PRIMARY_REGULAR,
    weight: RealWeight::Regular,
    size: 13.0,
    line_height: 18.0,
    tracking: 0.0,
    default_color: ColorRole::Primary,
    intended_use: "Prose, descriptions, help, and ordinary values",
    essential: true,
};

pub const CONTROL: TokenSpec = TokenSpec {
    name: "control",
    family_role: FamilyRole::Primary,
    family_id: ATLAS_PRIMARY_MEDIUM,
    weight: RealWeight::Medium,
    size: 13.0,
    line_height: 16.0,
    tracking: 0.0,
    default_color: ColorRole::Primary,
    intended_use: "Buttons, tabs, menu items, chips, and navigation",
    essential: true,
};

pub const METADATA: TokenSpec = TokenSpec {
    name: "metadata",
    family_role: FamilyRole::Primary,
    family_id: ATLAS_PRIMARY_REGULAR,
    weight: RealWeight::Regular,
    size: 11.0,
    line_height: 14.0,
    tracking: 0.0,
    default_color: ColorRole::Secondary,
    intended_use: "Counts, hints, timestamps, and subordinate state",
    essential: true,
};

pub const OVERLINE: TokenSpec = TokenSpec {
    name: "overline",
    family_role: FamilyRole::Primary,
    family_id: ATLAS_PRIMARY_SEMIBOLD,
    weight: RealWeight::SemiBold,
    size: 11.0,
    line_height: 14.0,
    // Positive tracking is part of the corrected gate requirement for short,
    // uppercase structural labels.
    tracking: 0.8,
    default_color: ColorRole::Tertiary,
    intended_use: "Short uppercase structural label only",
    essential: false,
};

pub const CAPTION: TokenSpec = TokenSpec {
    name: "caption",
    family_role: FamilyRole::Primary,
    family_id: ATLAS_PRIMARY_REGULAR,
    weight: RealWeight::Regular,
    size: 11.0,
    line_height: 14.0,
    tracking: 0.0,
    default_color: ColorRole::Tertiary,
    intended_use: "Rare tertiary annotation; never an essential action",
    essential: false,
};

pub const MONO: TokenSpec = TokenSpec {
    name: "mono",
    family_role: FamilyRole::Monospace,
    family_id: ATLAS_MONO_REGULAR,
    weight: RealWeight::Regular,
    size: 11.0,
    line_height: 14.0,
    tracking: 0.0,
    default_color: ColorRole::Secondary,
    intended_use: "Paths, ids, coordinates, measurements, hashes, and shortcuts",
    essential: true,
};

#[cfg(test)]
include!("token_tests.rs");

#[cfg(test)]
#[path = "render_tests.rs"]
mod render_tests;

/// Opt-in complex-script layout and painting with preserved UTF-8 clusters.
#[cfg(feature = "shaped-text")]
pub mod shaped;
