//! The Studio theme palette — every custom-painted chrome color, resolved from
//! `studio.theme` (see `theme::Theme::id` for which id is which).
//!
//! Rule: UI **chrome** (panels, edges, text tiers, buttons) draws through this
//! palette; **semantic** colors (mask tints, class colors, canvas overlays,
//! danger red) keep their own values in both themes. The DARK palette values are
//! the exact literals the chrome used before theming — dark must stay
//! pixel-identical (docs/todo/light-theme-custom-chrome.md).

use egui::Color32;
use std::sync::OnceLock;

#[path = "scene.rs"]
mod scene_palette;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// window / canvas backdrop
    pub bg: Color32,
    /// raised surface (cards, sidebars, modals)
    pub panel: Color32,
    /// slightly deeper inset surface (input wells, list rows)
    pub well: Color32,
    /// hairline borders between surfaces
    pub edge: Color32,
    /// primary text
    pub fg: Color32,
    /// secondary text (labels, values)
    pub fg_dim: Color32,
    /// tertiary text (hints, section headers, disabled)
    pub fg_faint: Color32,
    /// interactive accent (selection, focused edges, links)
    pub accent: Color32,
    /// accent at low emphasis (hover fills, focus rings)
    pub accent_soft: Color32,
    /// success / signed-in / green states
    pub ok: Color32,
    /// destructive labels (Delete…) — same in both themes on purpose
    pub danger: Color32,
    /// Ground for a FILLED destructive control (the confirm side of a delete, the
    /// read-only banner). `danger` is an ink; this is what you put white ink on.
    pub danger_fill: Color32,
    /// Tinted ground for a destructive/error PANEL (the error toast): loud enough that
    /// the panel is not mistaken for an ordinary one, quiet enough to carry `fg` text.
    pub danger_wash: Color32,
    /// Rim of a filled or washed destructive surface — brighter than either, so the
    /// shape reads at a glance without a second border token.
    pub danger_edge: Color32,
    /// Amber caution tone (non-destructive warnings). Same in both themes.
    pub warn: Color32,
    /// Ink for text/glyphs on accent-filled surfaces. Same in both themes.
    pub on_accent: Color32,
    /// Starred/pinned gold — same in both themes on purpose (a pin marker reads the
    /// same regardless of chrome, like `danger`/`warn`).
    pub star: Color32,
    /// Whether this palette is a LIGHT chrome. egui's stock widgets and the over-stage
    /// backdrop need to know which base to start from, and they used to infer it by
    /// comparing the theme id against the built-in Light id (`1`). That inference is wrong
    /// for any host palette: a host's light theme registered under id 5 got dark stock
    /// visuals behind kit surfaces. The palette is the thing that knows, so it says so.
    pub is_light: bool,
}

/// The pre-theming dark chrome, verbatim: 0xed text (`FG`), 0xb0 labels,
/// 0x88/0x80/0x77 hint tiers, near-black surfaces.
pub const DARK: Palette = Palette {
    bg: Color32::from_gray(0x14),
    panel: Color32::from_gray(0x1c),
    well: Color32::from_gray(0x10),
    edge: Color32::from_gray(0x2c),
    fg: Color32::from_rgb(0xed, 0xed, 0xed),
    fg_dim: Color32::from_gray(0xb0),
    // The tertiary token tier still has to be readable: 0x86 renders at
    // least 4.62:1 against the dark panel in the typography matrix.
    fg_faint: Color32::from_gray(0x86),
    // matches the pre-theming `ACCENT`/`ACCENT_GLASS` consts in app_ui.rs verbatim.
    accent: Color32::from_rgb(0x5a, 0xc8, 0xfa),
    accent_soft: Color32::from_rgb(0x16, 0x3b, 0x4c),
    ok: Color32::from_rgb(0x7f, 0xb8, 0x8a),
    // matches the pre-theming "Delete…" button literal verbatim (0xe0, 0x62, 0x5a).
    danger: Color32::from_rgb(0xe0, 0x62, 0x5a),
    // White ink reads 8.06:1 at rest and 5.21:1 on the brightened hover.
    danger_fill: Color32::from_rgb(0x8f, 0x2f, 0x28),
    // the pre-theming error-toast fill, verbatim; `fg` on it is 13.2:1.
    danger_wash: Color32::from_rgb(0x3a, 0x1c, 0x1a),
    // the pre-theming "Delete…" confirm ring, verbatim.
    danger_edge: Color32::from_rgb(0xd0, 0x55, 0x4c),
    warn: Color32::from_rgb(0xe0, 0xa0, 0x50),
    on_accent: Color32::from_rgb(0x0b, 0x1e, 0x28),
    star: Color32::from_rgb(0xff, 0xd6, 0x0a),
    is_light: false,
};

/// Deep — the third theme, ported from the web mock's `:root[data-theme="deep"]`
/// (`web/styles/theme.css`), where it is the site default: the same neutral structure as
/// Dark but the surfaces carry a blue-green cast and the accent is the site's cyan, so the
/// app and the website read as one design. Values are the web literals except `fg_faint`,
/// lifted from `#657074` to clear the typography matrix's 4.5:1 floor against `panel`
/// (the web tier sat at 3.4:1), and the danger fill/edge pair, which the web block does
/// not define and Dark already tuned for white ink under hover.
pub const DEEP: Palette = Palette {
    bg: Color32::from_rgb(0x0d, 0x10, 0x11),
    panel: Color32::from_rgb(0x17, 0x1b, 0x1d),
    well: Color32::from_rgb(0x0a, 0x0d, 0x0e),
    edge: Color32::from_rgb(0x29, 0x36, 0x3b),
    fg: Color32::from_rgb(0xdf, 0xe4, 0xe5),
    fg_dim: Color32::from_rgb(0x89, 0x93, 0x96),
    fg_faint: Color32::from_rgb(0x7f, 0x8b, 0x8f),
    accent: Color32::from_rgb(0x42, 0xc7, 0xe8),
    accent_soft: Color32::from_rgb(0x19, 0x30, 0x3a),
    ok: Color32::from_rgb(0x6f, 0xbf, 0x9a),
    danger: Color32::from_rgb(0xe0, 0x62, 0x5a),
    danger_fill: Color32::from_rgb(0x8f, 0x2f, 0x28),
    danger_wash: Color32::from_rgb(0x3a, 0x1c, 0x1a),
    danger_edge: Color32::from_rgb(0xd0, 0x55, 0x4c),
    warn: Color32::from_rgb(0xe0, 0xa0, 0x50),
    on_accent: Color32::from_rgb(0x08, 0x17, 0x1d),
    star: Color32::from_rgb(0xff, 0xd6, 0x0a),
    is_light: false,
};

/// Forest — a dark theme with the calm of a pine wood at dusk: near-black surfaces
/// tinted moss green, soft off-white ink, and a muted sage accent. The green
/// stays desaturated on purpose: a bright green chrome is loud, not peaceful.
/// Danger, warn and star keep Dark's values, as every theme does.
pub const FOREST: Palette = Palette {
    bg: Color32::from_rgb(0x10, 0x1b, 0x15),
    panel: Color32::from_rgb(0x18, 0x26, 0x1d),
    well: Color32::from_rgb(0x0c, 0x15, 0x10),
    edge: Color32::from_rgb(0x2c, 0x3f, 0x32),
    fg: Color32::from_rgb(0xe2, 0xea, 0xe3),
    fg_dim: Color32::from_rgb(0xa9, 0xb8, 0xac),
    fg_faint: Color32::from_rgb(0x85, 0x96, 0x8a),
    accent: Color32::from_rgb(0x8c, 0xc0, 0x98),
    accent_soft: Color32::from_rgb(0x21, 0x3a, 0x2b),
    ok: Color32::from_rgb(0xa8, 0xc9, 0x86),
    danger: Color32::from_rgb(0xe0, 0x62, 0x5a),
    danger_fill: Color32::from_rgb(0x8f, 0x2f, 0x28),
    danger_wash: Color32::from_rgb(0x3a, 0x1c, 0x1a),
    danger_edge: Color32::from_rgb(0xd0, 0x55, 0x4c),
    warn: Color32::from_rgb(0xe0, 0xa0, 0x50),
    on_accent: Color32::from_rgb(0x0b, 0x1a, 0x10),
    star: Color32::from_rgb(0xff, 0xd6, 0x0a),
    is_light: false,
};

/// Graphite light: a balanced light gray, not paper white. The window is a soft gray,
/// cards sit one step lighter and still clearly off-white, so a full screen does not
/// glare. Text tiers keep at least 4.5:1 against the card surface.
pub const LIGHT: Palette = Palette {
    bg: Color32::from_gray(0xe6),
    panel: Color32::from_gray(0xf0),
    well: Color32::from_gray(0xdc),
    edge: Color32::from_gray(0xc8),
    fg: Color32::from_gray(0x1a),
    fg_dim: Color32::from_gray(0x42),
    fg_faint: Color32::from_gray(0x60),
    accent: Color32::from_rgb(0x1f, 0x6f, 0xa8),
    accent_soft: Color32::from_rgb(0xcc, 0xde, 0xec),
    ok: Color32::from_rgb(0x26, 0x6c, 0x43),
    danger: Color32::from_rgb(0xb5, 0x3a, 0x2a),
    // Deeper than `danger`, because the hover state BRIGHTENS it (see `dialog_danger`) and
    // white ink has to survive that: 7.45:1 at rest, 4.69:1 hot.
    danger_fill: Color32::from_rgb(0x9a, 0x30, 0x22),
    // A pale wash, not a slab — light theme carries ordinary `fg` ink on it (13.8:1).
    danger_wash: Color32::from_rgb(0xfa, 0xdf, 0xda),
    danger_edge: Color32::from_rgb(0x8f, 0x2a, 0x1d),
    warn: Color32::from_rgb(0xe0, 0xa0, 0x50),
    on_accent: Color32::from_rgb(0xfa, 0xfa, 0xfa),
    star: Color32::from_rgb(0xff, 0xd6, 0x0a),
    is_light: true,
};

/// Deep light: the same blue-green character on a pale blue-gray ground, with a
/// deep teal accent.
pub const DEEP_LIGHT: Palette = Palette {
    bg: Color32::from_rgb(0xe3, 0xea, 0xec),
    panel: Color32::from_rgb(0xee, 0xf3, 0xf4),
    well: Color32::from_rgb(0xd8, 0xe1, 0xe4),
    edge: Color32::from_rgb(0xc0, 0xcd, 0xd1),
    fg: Color32::from_rgb(0x12, 0x1c, 0x1f),
    fg_dim: Color32::from_rgb(0x3a, 0x48, 0x4d),
    fg_faint: Color32::from_rgb(0x58, 0x66, 0x6b),
    accent: Color32::from_rgb(0x0f, 0x6e, 0x88),
    accent_soft: Color32::from_rgb(0xc8, 0xe0, 0xe7),
    ok: Color32::from_rgb(0x24, 0x77, 0x58),
    danger: Color32::from_rgb(0xb5, 0x3a, 0x2a),
    danger_fill: Color32::from_rgb(0x9a, 0x30, 0x22),
    danger_wash: Color32::from_rgb(0xfa, 0xdf, 0xda),
    danger_edge: Color32::from_rgb(0x8f, 0x2a, 0x1d),
    warn: Color32::from_rgb(0xe0, 0xa0, 0x50),
    on_accent: Color32::from_rgb(0xfa, 0xfa, 0xfa),
    star: Color32::from_rgb(0xff, 0xd6, 0x0a),
    is_light: true,
};

/// Forest light: pale sage, like light through leaves, with a deep pine accent.
pub const FOREST_LIGHT: Palette = Palette {
    bg: Color32::from_rgb(0xe4, 0xea, 0xe2),
    panel: Color32::from_rgb(0xef, 0xf3, 0xed),
    well: Color32::from_rgb(0xd9, 0xe1, 0xd6),
    edge: Color32::from_rgb(0xc2, 0xce, 0xbf),
    fg: Color32::from_rgb(0x15, 0x20, 0x18),
    fg_dim: Color32::from_rgb(0x3c, 0x4b, 0x40),
    fg_faint: Color32::from_rgb(0x59, 0x68, 0x5c),
    accent: Color32::from_rgb(0x2d, 0x6b, 0x43),
    accent_soft: Color32::from_rgb(0xcd, 0xe2, 0xd1),
    ok: Color32::from_rgb(0x3a, 0x76, 0x2c),
    danger: Color32::from_rgb(0xb5, 0x3a, 0x2a),
    danger_fill: Color32::from_rgb(0x9a, 0x30, 0x22),
    danger_wash: Color32::from_rgb(0xfa, 0xdf, 0xda),
    danger_edge: Color32::from_rgb(0x8f, 0x2a, 0x1d),
    warn: Color32::from_rgb(0xe0, 0xa0, 0x50),
    on_accent: Color32::from_rgb(0xfa, 0xfa, 0xfa),
    star: Color32::from_rgb(0xff, 0xd6, 0x0a),
    is_light: true,
};

/// Rose: deep wine-plum surfaces, blush-white ink and a raspberry-pink accent.
/// The accent leans pink, away from the orange-red of `danger`, so a selection
/// never reads as an error.
pub const ROSE: Palette = Palette {
    bg: Color32::from_rgb(0x1a, 0x11, 0x16),
    panel: Color32::from_rgb(0x24, 0x18, 0x1f),
    well: Color32::from_rgb(0x14, 0x0c, 0x10),
    edge: Color32::from_rgb(0x3e, 0x2b, 0x36),
    fg: Color32::from_rgb(0xf2, 0xe6, 0xea),
    fg_dim: Color32::from_rgb(0xc6, 0xb1, 0xba),
    fg_faint: Color32::from_rgb(0xa0, 0x8a, 0x94),
    accent: Color32::from_rgb(0xec, 0x76, 0xa0),
    accent_soft: Color32::from_rgb(0x4a, 0x22, 0x34),
    ok: Color32::from_rgb(0x8f, 0xc4, 0x9a),
    danger: Color32::from_rgb(0xe0, 0x62, 0x5a),
    danger_fill: Color32::from_rgb(0x8f, 0x2f, 0x28),
    danger_wash: Color32::from_rgb(0x3a, 0x1c, 0x1a),
    danger_edge: Color32::from_rgb(0xd0, 0x55, 0x4c),
    warn: Color32::from_rgb(0xe0, 0xa0, 0x50),
    on_accent: Color32::from_rgb(0x2a, 0x0b, 0x18),
    star: Color32::from_rgb(0xff, 0xd6, 0x0a),
    is_light: false,
};

/// Rose light: a faint blush ground, not a pink one, with a deep raspberry accent.
pub const ROSE_LIGHT: Palette = Palette {
    bg: Color32::from_rgb(0xf0, 0xe6, 0xe9),
    panel: Color32::from_rgb(0xf8, 0xf1, 0xf3),
    well: Color32::from_rgb(0xe7, 0xdb, 0xdf),
    edge: Color32::from_rgb(0xd6, 0xc3, 0xca),
    fg: Color32::from_rgb(0x24, 0x14, 0x1b),
    fg_dim: Color32::from_rgb(0x4e, 0x37, 0x42),
    fg_faint: Color32::from_rgb(0x6c, 0x55, 0x5f),
    accent: Color32::from_rgb(0xa8, 0x2c, 0x62),
    accent_soft: Color32::from_rgb(0xf0, 0xd2, 0xdf),
    ok: Color32::from_rgb(0x26, 0x6c, 0x43),
    danger: Color32::from_rgb(0xb5, 0x3a, 0x2a),
    danger_fill: Color32::from_rgb(0x9a, 0x30, 0x22),
    danger_wash: Color32::from_rgb(0xfa, 0xdf, 0xda),
    danger_edge: Color32::from_rgb(0x8f, 0x2a, 0x1d),
    warn: Color32::from_rgb(0xe0, 0xa0, 0x50),
    on_accent: Color32::from_rgb(0xfa, 0xfa, 0xfa),
    star: Color32::from_rgb(0xff, 0xd6, 0x0a),
    is_light: true,
};

/// Cosmic light: the ground is cosmic latte, `#FFF8E7`, the average colour of the
/// universe's starlight (Baldry and Glazebrook, 2002). Every other value follows a rule:
/// cards sit halfway from the latte to white, the well and the edge step down from it by
/// Graphite light's own offsets, and the ink is the latte's negative, `#000718`. The text
/// tiers are that ink mixed 25% and 42% of the way toward the ground. The accent is the
/// latte's complementary hue (42.5° + 180° = 222.5°), deep enough for 7:1 on a card.
pub const COSMIC_LIGHT: Palette = Palette {
    bg: Color32::from_rgb(0xff, 0xf8, 0xe7),
    panel: Color32::from_rgb(0xff, 0xfc, 0xf3),
    well: Color32::from_rgb(0xf5, 0xee, 0xdd),
    edge: Color32::from_rgb(0xe1, 0xda, 0xc9),
    fg: Color32::from_rgb(0x00, 0x07, 0x18),
    fg_dim: Color32::from_rgb(0x40, 0x43, 0x4c),
    fg_faint: Color32::from_rgb(0x6b, 0x6c, 0x6f),
    accent: Color32::from_rgb(0x27, 0x4c, 0xa5),
    accent_soft: Color32::from_rgb(0xcf, 0xd5, 0xe2),
    ok: Color32::from_rgb(0x26, 0x6c, 0x43),
    danger: Color32::from_rgb(0xb5, 0x3a, 0x2a),
    danger_fill: Color32::from_rgb(0x9a, 0x30, 0x22),
    danger_wash: Color32::from_rgb(0xfa, 0xdf, 0xda),
    danger_edge: Color32::from_rgb(0x8f, 0x2a, 0x1d),
    warn: Color32::from_rgb(0xe0, 0xa0, 0x50),
    // The ground itself: the latte reads 7.45:1 on the accent.
    on_accent: Color32::from_rgb(0xff, 0xf8, 0xe7),
    star: Color32::from_rgb(0xff, 0xd6, 0x0a),
    is_light: true,
};

/// Cosmic dark: Cosmic light's photographic negative, value for value, so the ground is
/// `255 − cosmic latte` = `#000718`, the dark between the stars, and the ink is the latte.
/// Negating reverses depth, so the panel is the negative of the light well and the well the
/// negative of the light panel: cards still rise and wells still sink. The accent cannot
/// be negated (that would give orange), so it keeps the complementary hue, 222.5°, lifted
/// to 7:1 on a card. The danger, warn and star tokens are Dark's, as in every dark theme.
pub const COSMIC: Palette = Palette {
    bg: Color32::from_rgb(0x00, 0x07, 0x18),
    panel: Color32::from_rgb(0x0a, 0x11, 0x22),
    well: Color32::from_rgb(0x00, 0x03, 0x0c),
    edge: Color32::from_rgb(0x1e, 0x25, 0x36),
    fg: Color32::from_rgb(0xff, 0xf8, 0xe7),
    fg_dim: Color32::from_rgb(0xbf, 0xbc, 0xb3),
    fg_faint: Color32::from_rgb(0x94, 0x93, 0x90),
    accent: Color32::from_rgb(0x76, 0x9c, 0xf9),
    accent_soft: Color32::from_rgb(0x22, 0x30, 0x51),
    ok: Color32::from_rgb(0x7f, 0xb8, 0x8a),
    danger: Color32::from_rgb(0xe0, 0x62, 0x5a),
    danger_fill: Color32::from_rgb(0x8f, 0x2f, 0x28),
    danger_wash: Color32::from_rgb(0x3a, 0x1c, 0x1a),
    danger_edge: Color32::from_rgb(0xd0, 0x55, 0x4c),
    warn: Color32::from_rgb(0xe0, 0xa0, 0x50),
    // The ground again: navy on the accent, 7.56:1.
    on_accent: Color32::from_rgb(0x00, 0x07, 0x18),
    star: Color32::from_rgb(0xff, 0xd6, 0x0a),
    is_light: false,
};

/// The palettes supplied by an application that embeds the kit.
///
/// The built-in ids are a closed set (`0..=BUILT_IN_LAST`). A host reserves ids above that
/// range and keeps its actual colours, names, default and persistence policy in its own
/// repository. Registration is intentionally once-per-process: changing the meaning of an
/// id after widgets have begun painting would produce a split-colour frame.
///
/// This was a single `(u8, &Palette)` pair, which assumed a host ships exactly one theme.
/// The first host that did not — Lernara Desktop, which carries six user-selectable themes
/// from its web app — could register only one of them and had no way to express the rest.
/// A slice costs the same at the one-palette call site and does not cap the host at one.
/// The highest id reserved for built-in themes. 0..=9 are in use (see
/// `theme::Theme::id`); the rest are room for more. Host palettes take ids above it.
pub const BUILT_IN_LAST: u8 = 15;

// Every app in the process adds its own: Mosaic hosts Files and Melody side by side.
static HOST_PALETTES: std::sync::RwLock<Vec<(u8, &'static Palette)>> =
    std::sync::RwLock::new(Vec::new());

/// Register one application-owned palette under an id outside Studio's built-in range.
///
/// Repeating the exact same registration is harmless, which keeps startup helpers
/// idempotent. Giving an id a different palette is a programming error: a theme id must
/// have one stable meaning for the whole process.
pub fn install_host_palette(theme: u8, palette: &'static Palette) {
    install_host_palettes(&[(theme, palette)]);
}

/// Register the application-owned palettes, as `(id, palette)` pairs.
/// The registry owns the list; callers only need to keep the palettes themselves static.
///
/// Every id must sit outside the built-in range and appear once. Several apps may
/// register (Mosaic hosts many in one process), each under ids of its own. Repeating
/// the exact same registration is harmless, which keeps startup helpers idempotent;
/// giving an id a different palette is a programming error, because a theme id must
/// have one stable meaning for the whole process.
pub fn install_host_palettes(palettes: &[(u8, &'static Palette)]) {
    for (index, (theme, _)) in palettes.iter().enumerate() {
        assert!(
            *theme > BUILT_IN_LAST,
            "host palette ids must not overlap the built-in ids 0..=15"
        );
        assert!(
            *theme < crate::design::theme::user::USER_FIRST,
            "host palette ids stop below 128, where theme files' ids begin"
        );
        assert!(
            !palettes[..index].iter().any(|(other, _)| other == theme),
            "host palette id {theme} registered twice"
        );
    }
    let mut installed = HOST_PALETTES
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    for &(theme, palette) in palettes {
        match installed.iter().find(|(id, _)| *id == theme) {
            Some((_, existing)) => assert!(
                std::ptr::eq(*existing, palette),
                "host palette id {theme} already means another palette"
            ),
            None => installed.push((theme, palette)),
        }
    }
}

// ---- over-stage --------------------------------------------------------------------
//
// The photograph and semantic annotation colours stay unchanged across themes. The chrome
// around and over them does not: Light must remain Light on the labeling screen too. These
// dark literals preserve the pre-theme pixels; the helpers below select them only in Dark.

const DARK_STAGE_BG: Color32 = Color32::from_rgb(0x0d, 0x0e, 0x10);
const DARK_GLASS_BAR: Color32 = Color32::from_rgba_premultiplied(0x14, 0x16, 0x1b, 0xe6);
const DARK_OVERSTAGE_BUTTON: Color32 = Color32::from_gray(0x20);
const DARK_OVERSTAGE_BUTTON_HOVER: Color32 = Color32::from_gray(0x30);
const DARK_OVERSTAGE_RING: Color32 = Color32::from_gray(0x42);

/// The stage backdrop for an explicit theme id.
pub fn stage_bg_for(theme: u8) -> Color32 {
    if palette(theme).is_light {
        palette(theme).bg
    } else {
        DARK_STAGE_BG
    }
}

/// The stage backdrop for the active theme.
pub fn stage_bg() -> Color32 {
    stage_bg_for(current_theme())
}

/// The frosted floating timeline over the stage.
pub fn glass_bar() -> Color32 {
    if current().is_light {
        Color32::from_rgba_unmultiplied(
            current().panel.r(),
            current().panel.g(),
            current().panel.b(),
            0xe6,
        )
    } else {
        DARK_GLASS_BAR
    }
}

/// Selection amber — the over-stage convention for "this is what you have selected"
/// (vertex marquee, the Select tool's bbox and rotate knob). It is deliberately NOT the
/// accent: over the stage, accent means weld/geometry and amber means selection, and the
/// two overlays are routinely on screen together.
pub const SELECTION: Color32 = Color32::from_rgb(0xff, 0xd6, 0x0a);

/// Fill for an over-stage glass panel or HUD at `alpha` opacity. Docks that must be read
/// as chrome sit at 0xF0 and up; a HUD floating over pixels the user is judging goes
/// lower, so the image still shows through.
pub fn overstage_glass(alpha: u8) -> Color32 {
    if current().is_light {
        Color32::from_rgba_unmultiplied(
            current().panel.r(),
            current().panel.g(),
            current().panel.b(),
            alpha,
        )
    } else {
        Color32::from_rgba_unmultiplied(0x12, 0x14, 0x18, alpha)
    }
}

/// The dim behind a centered modal, derived from the active palette's own ground.
///
/// ONE mechanism, every theme: eight Studio surfaces quoted their own ink (`160` six times,
/// `150` in export, a theme-multiplied `bg` twice) and a ninth painted none at all, so how
/// modal a dialog looked depended on which file opened it. The rule is the palette's `bg`
/// carried most of the way to black at a fixed opacity — near-black in DARK, a real dim
/// rather than a white wash in LIGHT, and a host's own hue in a host palette, which is how
/// a shared mechanism still lets an application look like itself.
pub fn modal_scrim() -> Color32 {
    scrim_of(current())
}

/// The scrim ink for an explicit palette. Split out so the derivation is testable against
/// every theme without moving process-wide theme state.
pub fn scrim_of(palette: &Palette) -> Color32 {
    const TOWARD_BLACK: f32 = 0.28;
    const OPACITY: u8 = 0xa0;
    let ground = palette.bg;
    let shade = |channel: u8| (f32::from(channel) * TOWARD_BLACK).round() as u8;
    Color32::from_rgba_unmultiplied(
        shade(ground.r()),
        shade(ground.g()),
        shade(ground.b()),
        OPACITY,
    )
}

/// Resting, hovered, and rim colours for custom controls floating over the stage.
/// Dark retains the original tuned literals; Light uses the ordinary theme surfaces.
pub fn overstage_button() -> Color32 {
    if current().is_light {
        current().well
    } else {
        DARK_OVERSTAGE_BUTTON
    }
}

/// The hover fill for an over-stage button. See [`overstage_ring`].
pub fn overstage_button_hover() -> Color32 {
    if current().is_light {
        current().edge
    } else {
        DARK_OVERSTAGE_BUTTON_HOVER
    }
}

/// The hairline around an over-stage control. Distinct from `edge` in dark chrome, where
/// the over-stage floats above a dimmed backdrop and needs a brighter rim than an ordinary
/// panel border to read as raised.
pub fn overstage_ring() -> Color32 {
    if current().is_light {
        current().edge
    } else {
        DARK_OVERSTAGE_RING
    }
}

/// Colour-vision-safe display set (the Okabe–Ito qualitative palette), used to re-map an
/// entity's DISPLAY colour by roster index when colorblind mode is on — the stored hue is
/// never touched. Verbatim from the published set: the guarantee is that no two of the
/// eight stay confusable under any colour-vision type, and that is a property of these
/// exact values, not of "eight distinct colours". Fixed in both themes — it paints labels
/// over the image, where the ground is the photograph.
pub const OKABE_ITO: [Color32; 8] = [
    Color32::from_rgb(0xE6, 0x9F, 0x00), // orange
    Color32::from_rgb(0x56, 0xB4, 0xE9), // sky blue
    Color32::from_rgb(0x00, 0x9E, 0x73), // bluish green
    Color32::from_rgb(0xF0, 0xE4, 0x42), // yellow
    Color32::from_rgb(0x00, 0x72, 0xB2), // blue
    Color32::from_rgb(0xD5, 0x5E, 0x00), // vermillion
    Color32::from_rgb(0xCC, 0x79, 0xA7), // reddish purple
    Color32::from_rgb(0x99, 0x99, 0x99), // grey
];

/// Stable application identity colors for vector icons when no native artwork
/// is installed. These are identity ink, not the host window's text/accent.
pub fn application_icon_ink(name: &str) -> Color32 {
    let rgb = match name {
        "Edit" => [0x45, 0xbc, 0xe8],
        "Text" => [0x76, 0xb5, 0xdf],
        "Atlas" => [0x56, 0xbd, 0xa1],
        "Melody" => [0xee, 0xad, 0x45],
        "Settings" => [0xaa, 0x8a, 0xe8],
        "Store" => [0x67, 0x9f, 0xe8],
        "Factors" => [0x65, 0xbd, 0x8d],
        _ => {
            let hash = name.bytes().fold(0usize, |hash, byte| {
                hash.wrapping_mul(31).wrapping_add(usize::from(byte))
            });
            let color = OKABE_ITO[hash % 7];
            [color.r(), color.g(), color.b()]
        }
    };
    entity_ink(rgb)
}

/// Resolve the palette for a theme id (`theme::Theme::id`), or the
/// application-owned id registered through [`install_host_palette`]. Unknown ids stay dark,
/// so a settings file from a future build never paints unthemed.
pub fn palette(theme: u8) -> &'static Palette {
    if let Some(scene) = scene_palette::selected() {
        return scene;
    }
    if theme >= crate::design::theme::user::USER_FIRST {
        return crate::design::theme::user::palette(theme).unwrap_or(&DARK);
    }
    if theme > BUILT_IN_LAST {
        let hosts = HOST_PALETTES
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((_, host_palette)) = hosts.iter().find(|(id, _)| *id == theme) {
            return host_palette;
        }
    }
    match theme {
        1 => &LIGHT,
        2 => &DEEP,
        3 => &FOREST,
        4 => &DEEP_LIGHT,
        5 => &FOREST_LIGHT,
        6 => &ROSE,
        7 => &ROSE_LIGHT,
        8 => &COSMIC,
        9 => &COSMIC_LIGHT,
        _ => &DARK,
    }
}

// ---- following the operating system --------------------------------------------------

/// The two theme ids a host wears when the user's choice is "match the operating system".
///
/// Every host on this substrate selects chrome by a `u8` theme id, and every host so far has
/// started from a hardcoded one — so an application opened light on a dark desktop and stayed
/// that way until the user changed it by hand, every launch. egui already knows the answer
/// (`Context::system_theme`, fed by the windowing layer), but it answers in `egui::Theme`,
/// which has two values, while a palette registry has as many ids as the host registered.
/// This is the missing join: the host states which of ITS ids is the light one and which is
/// the dark one, and the kit does the resolving.
///
/// ```
/// # use axui::design::palette::SystemThemes;
/// // A host with six palettes says which two the desktop preference maps onto.
/// const SYSTEM: SystemThemes = SystemThemes::new(10, 11);
/// assert_eq!(SYSTEM.resolve(egui::Theme::Dark), 11);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemThemes {
    /// The id to wear when the desktop asks for light.
    pub light: u8,
    /// The id to wear when the desktop asks for dark.
    pub dark: u8,
}

/// Studio's own built-ins as a system pair: id 1 on a light desktop, id 0 on a dark one.
/// `DEEP` is deliberately not reachable this way — the operating system expresses two
/// preferences, and a third theme is a choice a person makes, not one the desktop states.
pub const STUDIO_SYSTEM_THEMES: SystemThemes = SystemThemes::new(1, 0);

impl SystemThemes {
    #[must_use]
    pub const fn new(light: u8, dark: u8) -> Self {
        Self { light, dark }
    }

    /// The id for an explicit desktop preference.
    #[must_use]
    pub const fn resolve(self, os: egui::Theme) -> u8 {
        match os {
            egui::Theme::Light => self.light,
            egui::Theme::Dark => self.dark,
        }
    }

    /// The id for the desktop preference this context is seeing right now. Cheap enough to
    /// call every frame, which is how a host picks up a preference changed while it runs.
    #[must_use]
    pub fn for_ctx(self, ctx: &egui::Context) -> u8 {
        self.resolve(os_theme(ctx))
    }
}

/// What the operating system is asking for, as far as this process can tell.
///
/// Three sources, in falling order of authority:
///
/// 1. `Context::system_theme`, the preference the windowing layer reported. Right answer
///    where it exists — and it does not exist on Linux: winit 0.30 implements
///    `system_theme()` for Windows and macOS and returns a hardcoded `None` for the whole
///    Linux backend (`platform_impl/linux/mod.rs`), so egui asks and is told nothing.
/// 2. The XDG desktop portal, which is where a Linux desktop actually keeps the answer, and
///    which reported `prefer-dark` on the very session where step 1 returned `None`. See
///    [`desktop_portal_theme`] for why it is a subprocess and what that costs.
/// 3. `Context::theme`, which always answers — resolving egui's own `ThemePreference` and
///    falling back to Dark. It is last rather than first because a host that has set a
///    `ThemePreference` of its own would otherwise be told its own answer back.
#[must_use]
///
/// The desktop's light/dark preference, by the most reliable route available: egui's own
/// detection, then the XDG desktop portal on Linux, then egui's current theme as a floor.
///
/// The portal fallback exists because `system_theme()` returns `None` on most Linux
/// desktops — the compositor never tells the window. Without it a GNOME user in dark mode
/// got a light application and no setting explaining why.
pub fn os_theme(ctx: &egui::Context) -> egui::Theme {
    ctx.system_theme()
        .or_else(desktop_portal_theme)
        .unwrap_or_else(|| ctx.theme())
}

/// The Linux desktop's colour-scheme preference, read from the XDG desktop portal —
/// `org.freedesktop.appearance`'s `color-scheme`, whose values are 0 no preference, 1 prefer
/// dark, 2 prefer light. `None` on any other platform, and on a Linux session with no portal.
///
/// **Why a subprocess.** Speaking D-Bus in-process means a `zbus` dependency, and this crate
/// has exactly one dependency — egui — on purpose (portability finding #4 exists because of
/// what a second one cost). `gdbus` ships with glib, so it is present anywhere a portal is.
/// The kit is not the place to decide that a design-system crate now links a D-Bus stack.
///
/// **Why it is read once.** A subprocess per frame is not affordable, so the answer is cached
/// for the life of the process. The consequence is stated plainly: a desktop switched from
/// light to dark WHILE an app is running is not followed until that app restarts. Following
/// it live means subscribing to the portal's `SettingChanged` signal, which is the D-Bus
/// dependency this function exists to avoid. Starting in the right theme is the whole of what
/// is offered here, and it is the part that was actually broken.
#[must_use]
/// Linux only: read `org.freedesktop.appearance color-scheme` from the XDG desktop portal.
/// `None` everywhere else, and `None` on Linux when no portal answers.
///
/// Cached for the process. The portal is a D-Bus round trip and the answer does not change
/// often enough to justify paying for it per frame — a user who switches the desktop theme
/// mid-session restarts, which is also true of every other application they own.
pub fn desktop_portal_theme() -> Option<egui::Theme> {
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
    #[cfg(target_os = "linux")]
    {
        static CACHED: OnceLock<Option<egui::Theme>> = OnceLock::new();
        *CACHED.get_or_init(|| parse_portal_color_scheme(&read_portal_color_scheme()?))
    }
}

#[cfg(target_os = "linux")]
fn read_portal_color_scheme() -> Option<String> {
    let output = std::process::Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.freedesktop.portal.Desktop",
            "--object-path",
            "/org/freedesktop/portal/desktop",
            "--method",
            "org.freedesktop.portal.Settings.ReadOne",
            "org.freedesktop.appearance",
            "color-scheme",
        ])
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// `gdbus` prints the variant, not the number: a `prefer-dark` reply arrives as the literal
/// `(<uint32 1>,)`. Split out from the call so the shape can be tested without a session bus.
#[cfg(any(test, target_os = "linux"))]
fn parse_portal_color_scheme(reply: &str) -> Option<egui::Theme> {
    // The LAST digit run, not the first: `uint32` carries digits of its own, and a parser
    // that reached for the first one would read every reply as the type name's `32`.
    let value = reply
        .rsplit(|c: char| !c.is_ascii_digit())
        .find(|run| !run.is_empty())?;
    match value.parse::<u32>().ok()? {
        1 => Some(egui::Theme::Dark),
        2 => Some(egui::Theme::Light),
        // 0 is "no preference", and so is anything a future portal adds. Saying nothing lets
        // the caller fall through to its own default rather than inventing a preference.
        _ => None,
    }
}

thread_local! {
    /// The theme being drawn, per thread. egui draws on one thread, and every
    /// palette read happens there; keeping it per thread means parallel tests
    /// (in Axui and in every app) can each run their own theme without
    /// recoloring each other between setting it and asserting on it.
    static CURRENT_THEME: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

/// Record the active theme (call once per frame, before drawing).
pub fn set_current_theme(theme: u8) {
    CURRENT_THEME.with(|current| current.set(theme));
}

/// egui's stock `Visuals` for a theme id, carrying the kit's own surface roles.
///
/// egui paints things the kit does not: the `CentralPanel` backdrop, stock windows, the
/// `extreme_bg_color` behind text edits and scroll troughs. Left at egui's defaults they are
/// a DIFFERENT grey from `palette.bg`/`panel`/`well`, and the seam shows wherever a stock
/// widget sits beside a kit one.
///
/// This lived as `apply_theme` on `StudioApp` until `source/system-monitor` — a second
/// application on a frozen copy of the kit — needed the same bridge and had nowhere to get
/// it. The values are Studio's, moved rather than redesigned. Shadows are cleared on both
/// themes because the kit's own surfaces carry their elevation in fill and edge, and a stock
/// shadow under one of them reads as a second, contradictory depth system.
///
/// A caller owns WHEN to push this (`ctx.set_visuals`) and any app-specific override on top;
/// the kit owns only what the theme means.
#[must_use]
/// egui's own [`Visuals`](egui::Visuals) reconciled with a kit palette, for the stock
/// widgets the kit does not replace.
///
/// Shadows are removed outright. egui's defaults blur under a surface that already carries
/// a hairline edge, and the two read as a rendering fault rather than as depth — the kit
/// separates surfaces with `edge`, not with shadow.
pub fn visuals(theme: u8) -> egui::Visuals {
    let p = palette(theme);
    let mut visuals = if p.is_light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    visuals.panel_fill = p.bg;
    visuals.window_fill = p.panel;
    visuals.extreme_bg_color = p.well;
    visuals.popup_shadow = egui::epaint::Shadow::NONE;
    visuals.window_shadow = egui::epaint::Shadow::NONE;
    // Selected text, found text and what stays pressed, which egui would show in its own blue.
    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = egui::Stroke::new(1.0, p.accent);
    scene_palette::apply(&mut visuals);
    visuals
}

/// Theme id last recorded by Studio (see `theme::Theme::id`).
pub fn current_theme() -> u8 {
    CURRENT_THEME.with(std::cell::Cell::get)
}

/// The palette for the theme last recorded via `set_current_theme`.
pub fn current() -> &'static Palette {
    palette(current_theme())
}

/// Convenience: `current().accent`, for call sites that only need the one color.
pub fn accent() -> Color32 {
    current().accent
}

/// Convenience: `current().fg`.
pub fn fg() -> Color32 {
    current().fg
}

/// Hugging Face's fixed brand accent. This is identity rather than Atlas chrome, so it
/// remains the same in both themes and is defined once beside the other colour vocabulary.
pub fn hugging_face_accent() -> Color32 {
    Color32::from_rgb(0xff, 0xd2, 0x1e)
}

/// The same colour, less of it — an existing colour at an explicit alpha.
///
/// This introduces no colour: `at_alpha(accent, 90)` is the accent, faded. It lives here
/// because three call sites in the icon set each carried a `RATCHET-OK(hardcoded-color)`
/// waiver saying that in their own words ("`accent` faded by the wake sweep — same colour,
/// less of it", "the heartbeat is `accent` fading out — alpha only", "the flash is `amber`
/// fading out — alpha only"). Three ways of writing one fact is a missing function, and the
/// annotate crate had already learned this lesson once: `on_image_color_at_alpha` collapsed
/// six identical conversions into one audited boundary. This is that boundary for chrome.
///
/// Use it wherever an alpha is applied to a colour that came from somewhere else. Reach for
/// `Color32::gamma_multiply` instead when you want to scale the EXISTING alpha rather than
/// replace it — the two are not the same operation and the difference is visible.
pub fn at_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

/// Fixed identity hues for a dataset's modality — image, text, video, audio, mixed.
///
/// Identity rather than Atlas chrome, exactly like [`hugging_face_accent`]: a dataset of
/// photographs reads blue in both themes because that is what the badge MEANS, not because
/// blue suits the dark palette. They live here for the reason every colour does, and for one
/// more: as five literals at the call site they were five `RATCHET-OK(hardcoded-color)`
/// waivers, each writing the same sentence with a different noun ("stable blue identity for
/// image modality", "stable green identity for text modality", …). Five spellings of one
/// decision is not five exceptions, it is a missing function — and because the reasons were
/// worded differently, `repeated waiver reasons` could not see it while `waived exceptions`
/// quietly carried all five.
///
/// Kept as separate accessors rather than a lookup keyed on an enum because the kit does not
/// know the app's `Modality` type and must not learn it; the caller's `match` stays where
/// the domain type lives.
pub fn modality_image_ink() -> Color32 {
    Color32::from_rgb(0x5a, 0xb8, 0xf2)
}

/// See [`modality_image_ink`] — the text modality's fixed identity hue.
pub fn modality_text_ink() -> Color32 {
    Color32::from_rgb(0x7e, 0xd8, 0x9a)
}

/// See [`modality_image_ink`] — the video modality's fixed identity hue.
pub fn modality_video_ink() -> Color32 {
    Color32::from_rgb(0xf2, 0x6a, 0xa8)
}

/// See [`modality_image_ink`] — the audio modality's fixed identity hue.
pub fn modality_audio_ink() -> Color32 {
    Color32::from_rgb(0xf0, 0xb4, 0x4a)
}

/// See [`modality_image_ink`] — the mixed-modality identity hue.
pub fn modality_mixed_ink() -> Color32 {
    Color32::from_rgb(0xb0, 0x8a, 0xf2)
}

/// Fixed identity hues for the Layers panel legend — one per structural label kind (Point,
/// Box, Polygon, Paint, Partition, Image, Upscale).
///
/// Identity rather than Atlas chrome, exactly like [`modality_image_ink`]: the legend answers
/// "which layer kind is this row" and a hue that slid with the theme would break that
/// association, so all seven stay the same in both themes. They were seven separate
/// `RATCHET-OK(hardcoded-color)` waivers before this, each writing "stable `<kind>` legend
/// `<hue>`" or "legend `<hue>` for `<kind>`" — one decision, seven spellings of it.
///
/// Kept as separate accessors rather than a lookup keyed on an enum for the same reason as
/// `modality_*_ink`: the kit does not know Studio's layer-kind type and must not learn it, so
/// the caller's `if admits(...)` stays where that type lives.
pub fn layer_legend_point_ink() -> Color32 {
    // The sparsest label kind — the calmest hue in the legend.
    Color32::from_rgb(0x7e, 0xe0, 0x8a)
}

/// See [`layer_legend_point_ink`]. `DARK.accent`'s value, but deliberately NOT `accent()`:
/// light theme's accent is 0x1f6fa8, navy on the tile behind it.
pub fn layer_legend_box_ink() -> Color32 {
    Color32::from_rgb(0x5a, 0xc8, 0xfa)
}

/// See [`layer_legend_point_ink`]. Warm, so it parts from the Box cyan beside it.
pub fn layer_legend_polygon_ink() -> Color32 {
    Color32::from_rgb(0xf0, 0xb4, 0x4a)
}

/// See [`layer_legend_point_ink`]. The teal the Paint icon is itself drawn in
/// (`icons::draw_icon`), so glyph and legend cannot drift apart.
pub fn layer_legend_paint_ink() -> Color32 {
    Color32::from_rgb(0x4a, 0xe0, 0xcd)
}

/// See [`layer_legend_point_ink`]. The only DERIVED row among the label kinds, and the only
/// violet in the legend, so "this one is computed" reads before the name does.
pub fn layer_legend_partition_ink() -> Color32 {
    Color32::from_rgb(0xbf, 0x5a, 0xf2)
}

/// See [`layer_legend_point_ink`]. The only row that is not vector, and the only slate in the
/// legend, so it cannot collide with a class hue.
pub fn layer_legend_image_ink() -> Color32 {
    Color32::from_rgb(0x8f, 0x9b, 0xb3)
}

/// See [`layer_legend_point_ink`]. Pale on purpose, quieter than the Box cyan, because
/// Upscale enhances the photo and labels nothing.
pub fn layer_legend_upscale_ink() -> Color32 {
    Color32::from_rgb(0x8a, 0xa8, 0xff)
}

/// Light foreground ink for compact readouts painted over arbitrary image pixels.
///
/// On-image geometry readouts and topology badges each supply their own dark backing, then use
/// this fixed opaque ink for the text or metadata above it. The value is independent of the
/// application theme because the photograph is the surrounding surface. This is presentation
/// ink, not an entity or class colour; callers with stored data colours use [`entity_ink`].
pub fn on_image_light_ink() -> Color32 {
    Color32::from_rgb(0xf0, 0xf0, 0xf0)
}

/// An entity's own stored colour, as ink.
///
/// This is **data, not a token**: the hue the user picked for that class, the one its rings
/// wear on the stage. So it is deliberately identical in both themes, and `current()` must
/// never be substituted for it — a menu row that names an entity has to wear its colour, or
/// it is naming a different entity.
///
/// It lives here so the call site says which of the two it means. Eight places spelled it
/// `Color32::from_rgb(c[0], c[1], c[2])`, indistinguishable at a glance from a colour we
/// chose ourselves, and each needed its own waiver to explain that it wasn't one.
pub fn entity_ink(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

/// High-contrast text ink for a surface filled by an entity's stored RGB data.
///
/// This preserves Studio's original byte-space luminance boundary: weighted RGB values
/// greater than 140 use `#141414`; values at or below 140 use white. The stored bytes decide
/// the ink even when presentation effects such as hover temporarily alter the painted fill.
#[must_use]
pub fn data_contrast_ink(rgb: [u8; 3]) -> Color32 {
    let luminance =
        0.299 * f32::from(rgb[0]) + 0.587 * f32::from(rgb[1]) + 0.114 * f32::from(rgb[2]);
    if luminance > 140.0 {
        Color32::from_rgb(0x14, 0x14, 0x14)
    } else {
        Color32::WHITE
    }
}

/// WCAG 2.2 SC 1.4.11's minimum contrast for a graphical object or a user-interface
/// component boundary. This is deliberately separate from the 4.5:1 text floor: a
/// two-point focus ring or a selected control can be discernible without carrying prose.
pub const NON_TEXT_CONTRAST_MINIMUM: f32 = 3.0;

/// A rendered, essential non-text state and the adjacent colour it must be distinguishable
/// from. The caller supplies colours from the actual paint path, rather than a constructor's
/// nominal size or a copied token name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NonTextContrastState {
    /// The rendered state, including the component and the adjacent surface, being measured.
    pub name: &'static str,
    /// The component boundary or graphical object colour.
    pub foreground: Color32,
    /// The immediately adjacent surface colour.
    pub background: Color32,
    exception: Option<NonTextContrastException>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NonTextContrastException {
    /// WCAG's inactive-component exception; no contrast claim is made for this state.
    Inactive,
    /// A control supplied by the platform/user agent is outside Kit's colour contract.
    UserAgent,
    /// An essential/legal presentation exception, retained with a reason for review.
    Essential(&'static str),
}

impl NonTextContrastState {
    /// Require this rendered state to meet the 3:1 non-text contrast floor.
    #[must_use]
    pub const fn required(name: &'static str, foreground: Color32, background: Color32) -> Self {
        Self {
            name,
            foreground,
            background,
            exception: None,
        }
    }

    /// Record a deliberately inactive state without treating it as a passing contrast pair.
    #[must_use]
    pub const fn inactive(name: &'static str, foreground: Color32, background: Color32) -> Self {
        Self {
            name,
            foreground,
            background,
            exception: Some(NonTextContrastException::Inactive),
        }
    }

    /// Record a platform/user-agent-owned state outside Kit's colour contract.
    #[must_use]
    pub const fn user_agent_control(
        name: &'static str,
        foreground: Color32,
        background: Color32,
    ) -> Self {
        Self {
            name,
            foreground,
            background,
            exception: Some(NonTextContrastException::UserAgent),
        }
    }

    /// Record WCAG's essential/legal exception with a nonempty reviewer-facing reason.
    #[must_use]
    pub const fn essential(
        name: &'static str,
        foreground: Color32,
        background: Color32,
        reason: &'static str,
    ) -> Self {
        Self {
            name,
            foreground,
            background,
            exception: Some(NonTextContrastException::Essential(reason)),
        }
    }
}

/// A colour as a palette holds it. An app that keeps or computes colours works in
/// `[u8; 3]` and converts with [`color`] and [`rgb`], so what this stands for can change.
pub type Color = Color32;

/// A palette's colour from red, green and blue.
#[must_use]
pub const fn color([r, g, b]: [u8; 3]) -> Color {
    Color32::from_rgb(r, g, b)
}

/// The red, green and blue of an opaque palette colour.
#[must_use]
pub const fn rgb(color: Color) -> [u8; 3] {
    [color.r(), color.g(), color.b()]
}

/// WCAG relative luminance for an opaque sRGB colour.
#[must_use]
pub fn relative_luminance(color: Color32) -> f32 {
    let linear = |channel: u8| {
        let channel = f32::from(channel) / 255.0;
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
}

/// WCAG contrast ratio between two opaque sRGB colours.
#[must_use]
pub fn contrast_ratio(foreground: Color32, background: Color32) -> f32 {
    let lighter = relative_luminance(foreground).max(relative_luminance(background));
    let darker = relative_luminance(foreground).min(relative_luminance(background));
    (lighter + 0.05) / (darker + 0.05)
}

/// Faults in a nonempty, explicitly enumerated SC 1.4.11 component-state matrix.
#[must_use]
pub fn non_text_contrast_faults(states: &[NonTextContrastState]) -> Vec<String> {
    assert!(
        !states.is_empty(),
        "WCAG 1.4.11: the component-state matrix is empty, so it proves nothing"
    );
    let mut faults = Vec::new();
    for state in states {
        if state.name.trim().is_empty() {
            faults.push("WCAG 1.4.11: a component-state witness has an empty name".to_string());
            continue;
        }
        if state.foreground.a() != 0xff || state.background.a() != 0xff {
            faults.push(format!(
                "{}: contrast requires opaque rendered colours, got alpha {:#04x}/{:#04x}",
                state.name,
                state.foreground.a(),
                state.background.a()
            ));
        }
        match state.exception {
            Some(NonTextContrastException::Inactive | NonTextContrastException::UserAgent) => {}
            Some(NonTextContrastException::Essential(reason)) if !reason.trim().is_empty() => {}
            Some(NonTextContrastException::Essential(_)) => faults.push(format!(
                "{}: the essential exception needs a nonempty reason",
                state.name
            )),
            None => {
                let ratio = contrast_ratio(state.foreground, state.background);
                if ratio < NON_TEXT_CONTRAST_MINIMUM {
                    faults.push(format!(
                        "{}: {ratio:.2}:1 is below the WCAG 1.4.11 minimum of 3:1",
                        state.name
                    ));
                }
            }
        }
    }
    faults
}

/// Assert a rendered component-state matrix against WCAG 2.2 SC 1.4.11.
pub fn assert_wcag_1_4_11(states: &[NonTextContrastState], screen: &str) {
    let faults = non_text_contrast_faults(states);
    assert!(
        faults.is_empty(),
        "{screen}: WCAG 1.4.11 non-text contrast failed: {faults:#?}"
    );
}

/// The first Kit-level SC 1.4.11 matrix. These are the actual shared paint pairings for
/// selected/essential states: primary button ring and fill, selected toggle, slider knob and
/// track, and danger notice edge and wash. Neutral secondary boundaries, focus indicators,
/// navigation rows, and host palettes remain unclaimed until consumers provide their own evidence.
#[must_use]
pub fn non_text_contrast_matrix(palette: &Palette) -> [NonTextContrastState; 5] {
    [
        NonTextContrastState::required(
            "primary button ring against accent wash",
            palette.accent,
            palette.accent_soft,
        ),
        NonTextContrastState::required(
            "primary button ring against panel",
            palette.accent,
            palette.panel,
        ),
        NonTextContrastState::required(
            "selected toggle ring against accent wash",
            palette.accent,
            palette.accent_soft,
        ),
        NonTextContrastState::required(
            "slider knob against slider track",
            palette.accent,
            gray_tier(palette, 0x35),
        ),
        NonTextContrastState::required(
            "danger notice edge against danger wash",
            palette.danger_edge,
            palette.danger_wash,
        ),
    ]
}

/// Quiet dashboard/dialog button fill for the active theme.
pub fn glass_btn() -> Color32 {
    current().panel
}

/// Hovered dashboard/dialog button fill for the active theme.
pub fn glass_btn_hover() -> Color32 {
    current().edge
}

/// Dashboard/dialog control ring for the active theme.
pub fn glass_ring() -> Color32 {
    current().edge
}

/// Map a legacy `from_gray(g)` chrome value onto the text tier it belonged to.
/// Conversion helper for the rollout — see the mapping table in
/// docs/todo/light-theme-custom-chrome.md.
pub fn gray_tier(p: &Palette, g: u8) -> Color32 {
    match g {
        0xd0..=0xff => p.fg,
        0x98..=0xcf => p.fg_dim,
        0x60..=0x97 => p.fg_faint,
        0x24..=0x5f => p.edge,
        0x15..=0x23 => p.panel,
        _ => p.well,
    }
}

impl Palette {
    /// A surface's ground under the pointer: one visible step from `panel` toward `edge`.
    #[must_use]
    pub fn hover_ground(&self) -> Color32 {
        lerp_color(self.panel, self.edge, 0.45)
    }

    /// A surface's ground when it is the current or selected item.
    #[must_use]
    pub fn selected_ground(&self) -> Color32 {
        lerp_color(self.panel, self.accent_soft, 0.45)
    }

    /// A surface's edge under the pointer: brighter than `edge`, quieter than text.
    #[must_use]
    pub fn hover_edge(&self) -> Color32 {
        lerp_color(self.edge, self.fg_faint, 0.5)
    }
}

/// Linear blend between two colors in gamma space (good enough for hover fades).
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| -> u8 {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "t is clamped to 0..=1 just above, so the interpolation stays between the two u8 endpoints — the rounded result is a channel byte, never negative and never past 255"
        )]
        {
            (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8
        }
    };
    let a = a.to_srgba_unmultiplied();
    let b = b.to_srgba_unmultiplied();
    // Not a colour: this reassembles the two the caller passed in, channel by channel, and
    // there is nothing here for a theme to choose. It carried a `hardcoded-color` waiver
    // until someone noticed the measure skips every path containing "palette" — so the
    // waiver granted nothing and cost a point on `waived exceptions`. A waiver in an exempt
    // file is pure overhead; the explanation is what was worth keeping.
    Color32::from_rgba_unmultiplied(l(a[0], b[0]), l(a[1], b[1]), l(a[2], b[2]), l(a[3], b[3]))
}

/// Deterministic per-instance accent off a CLASS color, for telling apart same-class
/// instances that legitimately share one base hue (e.g. two entities both labeled "red
/// blood cell", one occluding the other). `index` 0 always returns `base` unchanged — the
/// first/only instance of a class never shifts, so a lone-instance class is pixel-identical
/// to before this existed. Every other index nudges HSV value (brightness) and saturation
/// within a small **±10% band**, so the class hue stays the dominant, obvious signal and
/// only a subtle lightness/richness difference separates instances. The per-index offset
/// is spread via the golden-ratio conjugate (irrational step) so consecutive indices don't
/// alias onto similar shifts the way `index / N` would for small `N`.
///
/// Deterministic and pure: same `(base, index)` always returns the same color; no randomness,
/// no global state.
pub fn instance_accent(base: Color32, index: usize) -> Color32 {
    if index == 0 {
        return base;
    }
    const BAND: f32 = 0.10; // ±10%
    const GOLDEN_CONJUGATE: f32 = 0.618_034;
    // fract(index * φ⁻¹) is well-spread in [0,1) for consecutive indices (low-discrepancy).
    let t = (index as f32 * GOLDEN_CONJUGATE).fract();
    let delta = (t - 0.5) * 2.0 * BAND; // in [-BAND, +BAND]
    let mut hsva = egui::ecolor::Hsva::from(base);
    hsva.v = (hsva.v + delta).clamp(0.0, 1.0);
    hsva.s = (hsva.s + delta * 0.5).clamp(0.0, 1.0); // half-strength on saturation
    Color32::from(hsva)
}

#[cfg(test)]
mod chrome_token_tests {
    use super::*;

    /// The free helper inks resolve through the active palette (they exist so painter-heavy
    /// helpers with no `&self` stay theme-correct), entity ink is DATA — identical bytes in,
    /// identical color out, in any theme — and the over-stage surfaces follow the theme.
    #[test]
    fn helper_inks_resolve_through_the_active_palette() {
        assert_eq!(fg(), current().fg);
        assert_eq!(accent(), current().accent);
        assert_eq!(
            entity_ink([0x12, 0x34, 0x56]),
            Color32::from_rgb(0x12, 0x34, 0x56)
        );
        set_current_theme(0);
        assert_eq!(stage_bg(), DARK_STAGE_BG);
        assert_eq!(glass_bar(), DARK_GLASS_BAR);
        assert_eq!(overstage_button(), DARK_OVERSTAGE_BUTTON);
        assert_eq!(overstage_button_hover(), DARK_OVERSTAGE_BUTTON_HOVER);
        assert_eq!(overstage_ring(), DARK_OVERSTAGE_RING);
        assert_eq!(
            overstage_glass(0xff),
            Color32::from_rgba_unmultiplied(0x12, 0x14, 0x18, 0xff)
        );

        set_current_theme(1);
        assert_eq!(stage_bg(), LIGHT.bg);
        assert_eq!(overstage_button(), LIGHT.well);
        assert_eq!(overstage_button_hover(), LIGHT.edge);
        assert_eq!(overstage_ring(), LIGHT.edge);
        assert_eq!(overstage_glass(0xff), LIGHT.panel);
        assert_eq!(overstage_glass(0x80).a(), 0x80);
        assert_ne!(overstage_glass(0x40), overstage_glass(0xf0));
        assert_eq!(
            glass_bar(),
            Color32::from_rgba_unmultiplied(
                LIGHT.panel.r(),
                LIGHT.panel.g(),
                LIGHT.panel.b(),
                0xe6
            )
        );
        set_current_theme(0);
        // Fixed brand identity: same bytes regardless of the active theme.
        assert_eq!(hugging_face_accent(), Color32::from_rgb(0xff, 0xd2, 0x1e));
    }

    #[test]
    fn data_contrast_ink_holds_the_stored_rgb_luminance_boundary() {
        assert_eq!(data_contrast_ink([139; 3]), Color32::WHITE);
        assert_eq!(data_contrast_ink([140; 3]), Color32::WHITE);
        assert_eq!(
            data_contrast_ink([141; 3]),
            Color32::from_rgb(0x14, 0x14, 0x14)
        );
    }

    /// `gray_tier` maps every legacy `from_gray(g)` band onto its semantic token in BOTH
    /// palettes — the conversion table the light-theme rollout rides on. A band that slid
    /// into a neighbouring tier would silently recolor whole swaths of chrome.
    #[test]
    fn gray_tier_maps_every_legacy_band_onto_its_token() {
        for p in [&DARK, &LIGHT] {
            assert_eq!(gray_tier(p, 0xed), p.fg);
            assert_eq!(gray_tier(p, 0xb0), p.fg_dim);
            assert_eq!(gray_tier(p, 0x77), p.fg_faint);
            assert_eq!(gray_tier(p, 0x2c), p.edge);
            assert_eq!(gray_tier(p, 0x1c), p.panel);
            assert_eq!(gray_tier(p, 0x10), p.well);
        }
    }
}

#[cfg(test)]
#[path = "accent_tests.rs"]
mod instance_accent_tests;

/// Where INK stops and SURFACE begins on the `gray_tier` ramp.
#[cfg(test)]
#[path = "ink_tests.rs"]
mod ink_tier_tests;

#[cfg(test)]
mod system_theme_tests {
    use super::*;

    /// The join the type exists for: a host's own ids, not egui's two.
    #[test]
    fn a_host_pair_resolves_to_the_hosts_own_ids() {
        let pair = SystemThemes::new(10, 11);
        assert_eq!(pair.resolve(egui::Theme::Light), 10);
        assert_eq!(pair.resolve(egui::Theme::Dark), 11);
    }

    /// Studio's own pair must name Studio's own built-ins, and the palettes it lands on must
    /// actually BE light and dark — the point of following the desktop is lost if the pair
    /// is transposed, and nothing but this test would catch it.
    #[test]
    fn the_studio_pair_lands_on_a_light_and_a_dark_palette() {
        assert_eq!(STUDIO_SYSTEM_THEMES.light, 1);
        assert_eq!(STUDIO_SYSTEM_THEMES.dark, 0);
        assert!(palette(STUDIO_SYSTEM_THEMES.resolve(egui::Theme::Light)).is_light);
        assert!(!palette(STUDIO_SYSTEM_THEMES.resolve(egui::Theme::Dark)).is_light);
    }

    /// The reply is a printed D-Bus variant, and the type name in it has digits.
    #[test]
    fn a_portal_reply_is_read_past_the_type_name() {
        assert_eq!(
            parse_portal_color_scheme("(<uint32 1>,)\n"),
            Some(egui::Theme::Dark)
        );
        assert_eq!(
            parse_portal_color_scheme("(<uint32 2>,)\n"),
            Some(egui::Theme::Light)
        );
        // 0 is "no preference"; so is an unparseable or empty reply. All three say nothing
        // rather than inventing one, so the caller falls through to its own default.
        assert_eq!(parse_portal_color_scheme("(<uint32 0>,)\n"), None);
        assert_eq!(parse_portal_color_scheme(""), None);
        assert_eq!(parse_portal_color_scheme("no such key"), None);
    }

    /// `os_theme` is a three-level precedence and its doc comment says why each level is
    /// there: the compositor first, the XDG portal second "because `system_theme()` returns
    /// `None` on most Linux desktops — the compositor never tells the window", and
    /// `ctx.theme()` last so the caller always gets an answer.
    ///
    /// Only the ENDS of that chain were witnessed. `parse_portal_color_scheme` has its own
    /// test, and `a_silent_context_still_answers` covers the case where the compositor says
    /// nothing. The first level — that a compositor which DOES speak is obeyed, and obeyed
    /// ahead of everything below it — had no test, and `os_theme` itself had never been
    /// executed by anything (measured by `cargo llvm-cov`).
    ///
    /// Replace `ctx.system_theme()` with `None` and the whole suite stays green (measured:
    /// 22 passed, 0 failed) while every user whose compositor reports dark gets whatever the
    /// portal or the default says instead — which is precisely the bug the comment above
    /// describes as the reason the portal fallback was added in the first place, now
    /// reintroduced one level up.
    #[test]
    fn a_compositor_that_speaks_is_obeyed_ahead_of_the_portal_and_the_default() {
        for (said, opposite) in [
            (egui::Theme::Dark, egui::Theme::Light),
            (egui::Theme::Light, egui::Theme::Dark),
        ] {
            let ctx = egui::Context::default();
            // Pin the LAST resort to the opposite of what the compositor says, so a
            // counterfeit that skips straight to `ctx.theme()` cannot accidentally agree.
            ctx.set_theme(opposite);
            let _ = ctx.run(
                egui::RawInput {
                    system_theme: Some(said),
                    ..Default::default()
                },
                |_| {},
            );
            assert_eq!(
                ctx.system_theme(),
                Some(said),
                "the fixture must actually reach egui, or this test proves nothing"
            );
            assert_eq!(
                os_theme(&ctx),
                said,
                "a compositor that reports {said:?} must be obeyed, whatever the default is"
            );
            assert_eq!(
                STUDIO_SYSTEM_THEMES.for_ctx(&ctx),
                STUDIO_SYSTEM_THEMES.resolve(said),
                "and the id the app actually uses must follow it"
            );
        }
    }

    /// A context that reports no desktop preference still has to answer, because the caller
    /// is picking a theme this frame either way.
    #[test]
    fn a_silent_context_still_answers() {
        let ctx = egui::Context::default();
        assert_eq!(ctx.system_theme(), None);
        // With no windowing-layer answer, the portal decides, and `ctx.theme()` catches what
        // is left. Which of the two answered depends on the machine running the test, so the
        // contract asserted is that SOMETHING did and that the pair maps it onto a real id.
        let os = os_theme(&ctx);
        assert!(os == desktop_portal_theme().unwrap_or_else(|| ctx.theme()));
        assert_eq!(
            STUDIO_SYSTEM_THEMES.for_ctx(&ctx),
            STUDIO_SYSTEM_THEMES.resolve(os)
        );
    }
}

// Host-palette registration, `visuals`, and fixed-identity-hue coverage — split into their own
// file to keep this one under the size ceiling, the same way `dial.rs` mounts `dial_tests.rs`.
#[cfg(test)]
#[path = "tests.rs"]
mod palette_tests;
