//! Shared UI components. One implementation per visual pattern;
//! tabs and dialogs draw these instead of hand-rolling cards, headers, pills, and
//! hover behaviors. Everything is palette-driven (theme-correct in dark and light)
//! and free-standing (the palette is a global; no `&self` needed).
//!
//! The vocabulary:
//! - [`control_row`] — the one chrome control row: fixed height, centered, first-frame
//!   asserted. Every toolbar/search-band lane is built from this, never a bare
//!   `ui.horizontal`.
//! - [`label_value_row`] — the one two-column fact row: both columns bounded, the value
//!   wrapping or cut per [`Overflow`]. Seven sites in three repos hand-rolled a bare
//!   `ui.horizontal` and every one of them ran off its panel.
//! - [`card`] — the interactive glass card: animated hover lift, soft shadow,
//!   accent ring, pointer cursor. THE container for clickable things.
//! - [`one_level_panel`] — the non-interactive content panel. Its [`PanelBudget`]
//!   makes a second panel inside the first a compile error.
//! - [`card_bg`]     — just the glass fill+border (static wells, non-interactive).
//! - [`section_header`] — accent tick + spaced small-caps label (page titles).
//! - [`fold_header`]  — the foldable panel section header: triangle, title, status.
//! - [`thumb_tile`]  — rounded image tile with a monogram fallback.
//! - [`count_pill`]  — a small stat pill with an optional pictograph.
//! - [`stat_value`]  — a large number + short overline label for summary rows.
//! - [`hover_t`]     — the shared 0..1 hover ease, if a custom widget needs it.
use crate::design::palette::Color32;
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

#[cfg(feature = "egui")]
pub use crate::components::panel::{overstage, overstage_scope};
pub use crate::design::palette::{glass_btn, glass_btn_hover, glass_ring, lerp_color};

/// The share of a two-column row the LABEL column takes.
///
/// A third. The two apps that hand-rolled this row typed 140 pt into a desk-width Settings
/// panel and 64 pt into World's 248 pt inspector — 29% and 26% of their rows — so a third is
/// the decision both authors were reaching for, and unlike a number it survives a panel that
/// narrows. The gap between the columns is the theme's own `item_spacing.x`, not a literal.
pub const LABEL_SHARE: f32 = 1.0 / 3.0;

/// How a column too narrow for its text gives way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overflow {
    /// Wrap onto as many lines as it takes: the whole value stays on the surface and the row
    /// grows taller. Right when the value IS the information and the surface may have no
    /// pointer — a phone has no hover, so a tail hidden behind one is a tail nobody reads.
    Wrap,
    /// One line, cut with an ellipsis, the whole value on hover. Right in a LIST, where an
    /// equal row height is itself information — a column of file paths a person scans stops
    /// being scannable the moment one row is four lines tall.
    Cut,
}

/// The page-local capability required to paint a content panel.
///
/// Keep one value for one page composition and pass it to every panel/card on that page.
/// [`one_level_panel`] mutably borrows the capability for its entire body closure, so the
/// same capability cannot be used to create a panel inside that panel. This turns the visual
/// depth budget into a Rust borrowing rule instead of a comment.
#[derive(Default)]
pub struct PanelBudget {
    _private: (),
}

impl PanelBudget {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Shared dashboard-card geometry. Projects, Tasks, and Entities deliberately use one
/// responsive system so switching tabs does not change thumbnail scale, density, or hover targets.
pub const DASH_CARD_GAP: f32 = 12.0;
/// The narrowest a dashboard card may be laid out. 272 pt is set by the 175%-scale dashboard:
/// its ~843 pt logical body must fit three cards (`3*MIN + 2*GAP <= 843`), while a larger
/// ordinary viewport still gets four. Thumbnail, name, metadata, and both destinations fit at
/// this width; below it the name starts losing its identifying words, which is the one thing
/// the card exists to show.
pub const DASH_CARD_MIN_W: f32 = 272.0;
pub const DASH_CARD_HEIGHT: f32 = 96.0;
pub const DASH_THUMB_SIDE: f32 = 64.0;

/// Summary facts are number-and-label tiles, not object cards. They can use a denser minimum
/// without squeezing thumbnails, names, or action affordances; 200 pt keeps the fixed four
/// project facts on one row in the 175%-scale dashboard viewport.
pub const DASH_STAT_MIN_W: f32 = 200.0;

/// The narrowest a PLUGIN card may be laid out. Narrower than [`DASH_CARD_MIN_W`] on
/// purpose: a dashboard card carries a 64 pt thumbnail, a metadata row and two destinations,
/// and a plugin card carries an icon, a name, a switch and one sentence. Holding it to the
/// dataset-card minimum bought nothing but empty card — two columns of 390 pt cells each
/// containing a 40-character sentence. 240 is where the longest description
/// (Compute's, at 72 characters) still lays out in two rows without ellipsizing.
pub const PLUGIN_CARD_MIN_W: f32 = 240.0;

/// Return `(columns, card_width)` for the shared 1–4 column dashboard grid.
pub fn dashboard_card_grid(available: f32) -> (usize, f32) {
    card_grid(available, DASH_CARD_MIN_W)
}

/// Return `(columns, tile_width)` for the compact four-fact project summary strip.
pub fn dashboard_stat_grid(available: f32) -> (usize, f32) {
    card_grid(available, DASH_STAT_MIN_W)
}

/// The grid itself, for a given minimum cell width. ONE implementation — same gap, same
/// 1..=4 clamp, same arithmetic — so a card type that wants denser cells changes a number
/// rather than growing a second responsive system that drifts out of step with this one.
pub fn card_grid(available: f32, min_w: f32) -> (usize, f32) {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a floor()ed count of card columns across one window: the clamp to 1..=4 that follows makes any truncation or sign the cast could produce unobservable"
    )]
    let columns =
        (((available + DASH_CARD_GAP) / (min_w + DASH_CARD_GAP)).floor() as usize).clamp(1, 4);
    #[allow(
        clippy::cast_precision_loss,
        reason = "columns is clamped to 1..=4 one line above, and f32 is exact over that range"
    )]
    let width = (available - DASH_CARD_GAP * (columns as f32 - 1.0)) / columns as f32;
    (columns, width)
}

/// The no-thumbnails switch (Developer plugin): when armed, [`thumb_tile`] paints the tile
/// and its ring but no picture and no monogram. The mechanical strip switch for imagery —
/// a card whose only distinguishing mark is its thumbnail becomes a row of identical tiles,
/// which is exactly the finding. Mirrored once per frame by the app shell.
static NO_THUMBNAILS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Arm or disarm the no-thumbnails switch. App shell only, once per frame.
pub fn set_no_thumbnails(on: bool) {
    NO_THUMBNAILS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether the no-thumbnails switch is armed.
pub fn no_thumbnails() -> bool {
    NO_THUMBNAILS.load(std::sync::atomic::Ordering::Relaxed)
}

include!("pills.rs");

// ── glass tokens (dashboard/dialog surfaces) ────────────────────────────────────
// Palette-aware equivalents of the old dark-only GLASS_* constants. Over-stage
// chrome (dock, layers, labeling panel) follows the selected theme as well.

/// Backdrop for a 3D/image preview tile (scene-builder preview, GPU-less placeholder).
/// Rendered preview pixels keep a stable dark ground independent of application chrome — this
/// is the one shared literal for the live render and no-GPU placeholder.
pub fn preview_canvas_bg() -> Color32 {
    // RATCHET-OK(hardcoded-color): the ground a rendered image is judged against is fixed in
    // both themes by design (`overstage`), and this is the single definition of it.
    Color32::from_rgb(0x0a, 0x0b, 0x0e)
}

/// The gap between a counted chip's name and its tally, shared by paint and measurement.
pub(crate) const BAND_CHIP_COUNT_GAP: f32 = 7.0;
/// The room at both ends of a band chip, together.
pub(crate) const BAND_CHIP_PAD: f32 = 26.0;

include!("navigation.rs");

#[cfg(all(test, feature = "egui"))]
#[path = "tests/mod.rs"]
mod tests;

#[cfg(feature = "egui")]
pub use crate::components::controls::{
    badge_capsule, badge_w, code_field, monospace_field, password_field, plugin_card, prose_field,
    search_field, slider, stepped_slider, switch_row, switch_row_flat, switch_row_flat_unveiled,
    switch_row_unveiled, text_field, title_field_at, toolbar_split_action,
    toolbar_split_action_width, ToolbarSplitResponse,
};
pub use crate::components::controls::{
    BadgeTier, PluginBadge, PluginCard, ToolbarSplitSegment, BADGE_H, BAND_CONTROL_H,
};

#[cfg(feature = "egui")]
pub use crate::components::action_bar::ActionBar;
pub use crate::components::pane::{Pane, PaneMode};
pub use crate::components::sidebar::{Sidebar, SidebarMode, SidebarResponse};
pub use crate::components::table::{Column, SortValue, Table, TableResponse};

pub mod action_bar;
pub mod chart;
pub mod chrome;
pub mod color;
pub(crate) mod controls;
pub mod dial;
#[cfg(feature = "egui")]
pub mod dnd;
pub mod explorer;
pub mod inputs;
pub mod labels;
pub mod level;
pub mod menu;
pub mod metric;
pub mod notification;
pub mod page;
#[cfg(feature = "egui")]
pub(crate) mod painting;
pub mod pane;
#[cfg(feature = "egui")]
pub mod panel;
pub mod panel_surface;
pub mod partition;
pub mod scroll;
pub mod search;
pub mod selection;
pub mod settings;
pub mod sheet;
pub mod shell;
pub mod sidebar;
pub mod splitter;
pub mod stat;
pub mod table;
pub mod tabs;
pub mod theme_thumbnail;
pub mod titlebar;
#[cfg(feature = "egui")]
pub(crate) mod told;
