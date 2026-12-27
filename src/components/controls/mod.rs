//! Settings switches, discrete sliders, and plugin cards.
//!
//! These are the stateful controls built from the lower-level geometry in `kit`. Keeping
//! them separate holds the shared vocabulary below the file-size ceiling without creating
//! a second implementation of any visual pattern.
use crate::design::palette::Color32;
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

/// One interactive segment of a compound toolbar action.
pub struct ToolbarSplitSegment<'a> {
    pub icon: crate::design::icons::Icon,
    pub accessible_label: &'a str,
    pub tooltip: &'a str,
}
pub(crate) const SPLIT_SUFFIX_W: f32 = 32.0;
pub(crate) const SPLIT_ICON: f32 = 15.0;
pub(crate) const SPLIT_PAD: f32 = 11.0;
pub(crate) const SPLIT_GAP: f32 = 9.0;

/// A compact dashboard search field: one coherent surface with a search glyph, frameless
/// editor, and integrated clear action. It deliberately has no visual hint: the glyph and
/// shared geometry identify search without repeating per-tab "Filter …" copy. `width` is the
/// whole surface width, not merely the editor width, so the clear control can never spill over
/// a neighboring toolbar action.
/// The one height for every control that sits on the reserved band's line — the field,
/// its chips, the sort selector, and the sidebar's scope selector across the seam. A
/// second height in that lane is a defect by definition, so there is no second constant.
pub const BAND_CONTROL_H: f32 = crate::design::geometry::Height::Control.pt();

/// The measures of a search field, the same on both backends.
#[derive(Clone, Copy)]
pub(crate) struct SearchSize {
    pub height: f32,
    pub icon: f32,
    /// Before the magnifier, and between it and the words.
    pub left: f32,
    pub gap: f32,
    pub right: f32,
    /// The room of the button that empties it.
    pub clear: f32,
    pub token: crate::design::typography::Token,
}
impl SearchSize {
    /// In a bar, beside other controls.
    pub const BAND: Self = Self {
        height: BAND_CONTROL_H,
        icon: 15.0,
        left: 9.0,
        gap: 8.0,
        right: 8.0,
        clear: 24.0,
        token: crate::design::typography::Token::Body,
    };
    /// By itself, as the main thing on a page.
    pub const LARGE: Self = Self {
        height: 44.0,
        icon: 20.0,
        left: 15.0,
        gap: 11.0,
        right: 10.0,
        clear: 32.0,
        token: crate::design::typography::Token::CardTitle,
    };
}

/// A plugin as a CARD: icon, name, wrapped description, and the switch — sized to the shared
/// dashboard grid so Plugins reads like Tasks, Entities and Projects rather than a settings
/// list.
///
/// Why a card and not the [`switch_row`] above: a full-width row spends a 1200 pt window on
/// one 340 pt sentence and stacks nine of them into a column you have to scroll. These are
/// capabilities, not preferences — the same "library of things" the dashboard already shows
/// — so they get the same object. `dashboard_card_grid` decides the columns, which means the
/// card count reflows 1–4 across without a second responsive system to keep in step.
///
/// Height is [`DASH_CARD_HEIGHT`] verbatim, not a plugin-specific number: a card is a card
/// (`design_card_height_comes_from_the_kit`).
///
/// Returns true when clicked. The caller flips its own state — the switch is a report, not
/// the owner. Assistive tech sees a Checkbox named `label` carrying `on`, identical to the
/// row it replaces, so the AccessKit contract survives the change of shape.
/// Risk tier of one capability badge. The doctrine (owner, 2026-08-18): state is shown,
/// capability is badged, risk is signaled, explanation is on demand, prose is the fallback.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BadgeTier {
    Read,
    Write,
    Network,
    Warn,
    Unknown,
}

impl BadgeTier {
    /// Ink + ring for one tier — Read gray, Write brighter gray, Network fg+ring,
    /// Warn/Unknown orange-ish ring. The one lookup every capsule badge paints through, so a
    /// plugin capability and a fact stated on any other card read as the same grammar.
    #[must_use]
    pub fn ink_ring(self, pal: &crate::design::palette::Palette) -> (Color32, bool) {
        match self {
            Self::Read => (pal.fg_faint, false),
            Self::Write => (pal.fg_dim, false),
            Self::Network => (pal.fg, true),
            Self::Warn | Self::Unknown => (pal.warn, true),
        }
    }
}

/// One capability badge on a plugin card: scan reads the badge, hover reads the sentence.
/// The same shape carries any small typed fact a card states elsewhere (a dataset's
/// modality, durability, or location) — one capsule grammar, not a re-rolled look per screen.
pub struct PluginBadge<'a> {
    pub icon: Option<crate::design::icons::Icon>,
    pub label: &'a str,
    /// The full sentence — the tooltip and the assistive-tech name.
    pub detail: &'a str,
    pub tier: BadgeTier,
}

/// Height of one badge capsule — 16 pt, the plugin capability badge's own number.
pub const BADGE_H: f32 = 16.0;

pub struct PluginCard<'a> {
    pub width: f32,
    pub on: bool,
    pub icon: crate::design::icons::Icon,
    pub label: &'a str,
    pub description: &'a str,
    pub note: Option<(&'a str, bool)>,
    pub badges: &'a [PluginBadge<'a>],
}

#[cfg(all(test, feature = "egui"))]
#[path = "tests.rs"]
mod tests;

// Included controls return their editor response so shells can attach focused overlays while
// preserving one implementation of the field geometry.
include!("fields.rs");

#[cfg(all(test, feature = "egui"))]
#[path = "editor_tests.rs"]
mod editor_tests;
