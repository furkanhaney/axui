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

// Straight from `egui`, not through `eframe`'s re-export. Same types — `eframe::egui` IS
// this crate — but depending on eframe dragged in winit, and winit refuses to compile
// without a platform backend it only gets from the root's feature list. That made this
// crate (and everything downstream of it, incl. atlas-annotate) impossible to build or test
// on its own: `cargo check -p axui` died on "platform not supported by winit".
// A design-system layer never owns a window; it has no business depending on the one crate
// that does.
use egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, TextureId, Vec2};

use crate::design::typography::Token;

pub use crate::components::panel::{overstage, overstage_scope};
pub use crate::design::palette::{glass_btn, glass_btn_hover, glass_ring, lerp_color};

/// The shared hover ease: 0..1 over 140 ms, plus the pointer cursor. Every
/// interactive kit component runs on this so the whole app breathes in one rhythm.
pub fn hover_t(ui: &egui::Ui, resp: &egui::Response) -> f32 {
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    ui.ctx()
        .animate_bool_with_time(resp.id.with("kit-hover"), resp.hovered(), 0.14)
}

/// Paint the one keyboard-focus indicator for Kit-owned click targets.
///
/// Selection, hover, and a control's ordinary border all describe different state.  In
/// particular, a selected toolbar toggle can be blue before a keyboard user reaches it, so
/// none of those is allowed to stand in for focus.  This deliberately sits beside
/// [`hover_t`]: custom controls already own their geometry, while the focus indicator's
/// thickness, ink, and inset are one shared accessibility decision.
pub fn focus_ring(
    painter: &egui::Painter,
    response: &egui::Response,
    rounding: impl Into<egui::CornerRadius>,
) {
    // WCAG 2.2 SC 2.4.11: the ring above is worthless if the row it is drawn on sits below a
    // `ScrollArea`'s fold — Settings' Accessibility page Tab-focuses rows egui never scrolls
    // into view on its own (`response.scroll_to_me` is opt-in, not automatic). Every caller
    // that reaches focus through this shared helper gets it scrolled into view once, on the
    // frame it actually gains focus, rather than fighting a person who scrolls away while
    // still tabbed onto it.
    if response.gained_focus() {
        response.scroll_to_me(Some(egui::Align::Center));
    }
    focus_ring_at(painter, response.rect, response.has_focus(), rounding);
}

/// [`focus_ring`] for a composite widget whose focusable inner response and painted shell
/// intentionally have different rectangles.
pub fn focus_ring_at(
    painter: &egui::Painter,
    rect: Rect,
    focused: bool,
    rounding: impl Into<egui::CornerRadius>,
) {
    if focused {
        painter.rect_stroke(
            rect.shrink(1.0),
            rounding,
            Stroke::new(2.0, crate::design::palette::current().accent),
            egui::StrokeKind::Inside,
        );
    }
}

/// The one way to build a chrome control row: search bands, toolbars, filter lanes —
/// anywhere a row of controls sits above content rather than being the content. Reserves
/// the full available width at EXACTLY `height` in the parent, then lays the row out
/// left-to-right, CENTERED, inside that fixed lane.
///
/// egui rows grow DOWNWARD from the row top the instant one child is taller than the
/// rest — a hand-rolled `ui.horizontal(...)` never centers, it just starts every child at
/// the same y and lets the tall one win, so the short ones sit high or low depending on
/// draw order and eventually clip against the row below. `band_lane_holds` in
/// `dashboard_search_ui.rs` is the pattern this generalizes (two owner crops in one day,
/// 2026-08-18) — a mis-centered row is a first-frame dev crash here, not a review comment,
/// because the child is built and measured through this function instead of being handed a
/// bare `ui.horizontal` to grow inside of.
///
/// Use [`control_row_w`] for a caller painting into a reserved lane narrower than the
/// parent's remaining width instead of the full row.
pub fn control_row<R>(ui: &mut egui::Ui, height: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    control_row_w(ui, ui.available_width(), height, add)
}

/// [`control_row`] with an explicit width. Same lane, same centering, same first-frame
/// assert — only the reservation differs.
pub fn control_row_w<R>(
    ui: &mut egui::Ui,
    width: f32,
    height: f32,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width.max(0.0), height), Sense::hover());
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let result = add(&mut row);
    debug_assert!(
        row.min_rect().height() <= height + 0.5,
        "row tenant left the control line — painted {:.1} pt in a {:.1} pt lane — paint \
         directly, never through a nested row context",
        row.min_rect().height(),
        height,
    );
    result
}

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

/// A label + value row with BOTH columns bounded: the family's two-column fact row, once.
///
/// `ui.horizontal` hands every item after the first an effectively unbounded width — egui's
/// own rule for a left-to-right layout, `Layout::initial_cursor` sets `cursor.max.x =
/// INFINITY` — so a bare `ui.horizontal(|ui| { ui.label(name); ui.label(value); })` never
/// wraps and never clips a long value. It RUNS, past the panel, past the window. That is not
/// a subtle failure and it shipped seven times in one campaign across three apps, every one
/// of them with arbitrary data in the second column: a mount path, a Wi-Fi profile named
/// after its SSID, an import's provenance string, a camera's reference filename (230 pt past
/// World's panel edge), a file path, a commit subject, a branch name, a stash message. Two
/// apps ended up with a local helper and the third copied a sibling's, which is the copy
/// between siblings this tree's doctrine forbids — and it happened because the kit had
/// nothing to offer. [`control_row`]'s rule, for the other axis: never a bare
/// `ui.horizontal`.
///
/// Both columns are BUILT widgets, not painted text, so both reach the accessibility tree as
/// `Role::Label` in reading order and
/// [`a11y::assert_text_fits_screen`](crate::testing::accessibility::assert_text_fits_screen) walks them. A row
/// that paints its own columns is invisible to that sweep — see
/// [`typography::declare_painted_text`](crate::design::typography::declare_painted_text) for the rule
/// if you must paint one.
///
/// The fix is not `set_max_width` on the row. Both widths are computed BEFORE entering it,
/// from the outer `Ui`'s real available width, and each is reasserted on its own FRESH
/// `ui.scope`: a `set_max_width` on the horizontal row's already-unbounded cursor will not
/// shrink it back down, while a brand new child `Ui` starts with no `min_rect` of its own to
/// widen `max_rect` back out past what is asked for.
///
/// Returns the whole row's response, so a caller can select or interact with the row as a
/// unit ([`Overflow::Cut`] already owes the hover itself).
///
/// The default wraps. [`label_value_row_at`] is the hatch for the other case and for a
/// denser token — a list of rows wants [`Overflow::Cut`], and a tight inspector prints at
/// [`Token::Metadata`].
pub fn label_value_row(ui: &mut egui::Ui, label: &str, value: &str) -> egui::Response {
    label_value_row_at(ui, Token::Body, label, value, Overflow::Wrap)
}

/// [`label_value_row`] at an explicit token and overflow behaviour — the 4% hatch, and the
/// whole of it.
///
/// One token for both columns on purpose: the two apps that converged on this row already
/// distinguish label from value by COLOUR (faint against full), which is the family's idiom
/// and survives a reader who cannot tell 13 pt from 11. A row that genuinely needs two
/// different tokens — git-workbench's branch row prints a `Token::Body` name beside a
/// `Token::Metadata` summary — keeps its hand-rolled shape until a second one asks, which is
/// the same counting rule that earned this function.
pub fn label_value_row_at(
    ui: &mut egui::Ui,
    token: Token,
    label: &str,
    value: &str,
    overflow: Overflow,
) -> egui::Response {
    let pal = crate::design::palette::current();
    let gap = ui.spacing().item_spacing.x;
    let usable = (ui.available_width() - gap).max(0.0);
    let label_w = usable * LABEL_SHARE;
    let value_w = usable - label_w;
    ui.horizontal(|ui| {
        ui.scope(|ui| {
            ui.set_max_width(label_w);
            ui.add(egui::Label::new(token.rich(label, pal).color(pal.fg_faint)).wrap());
        });
        ui.scope(|ui| {
            ui.set_max_width(value_w);
            match overflow {
                Overflow::Wrap => {
                    ui.add(egui::Label::new(token.rich(value, pal).color(pal.fg)).wrap());
                }
                Overflow::Cut => {
                    let (shown, cut) =
                        crate::components::ellipsize(ui.painter(), token, value, value_w);
                    let shown =
                        ui.add(egui::Label::new(token.rich(shown, pal).color(pal.fg)).extend());
                    if cut {
                        // The tail is one layer down rather than gone: a cut this row chose
                        // owes the reader the whole string somewhere.
                        tooltip(shown, value);
                    }
                }
            }
        });
    })
    .response
}

/// The glass card fill + border, palette-driven. `hover` brightens both a step.
pub fn card_bg(painter: &egui::Painter, rect: Rect, hover: bool) {
    let pal = crate::design::palette::current();
    let fill = if hover { pal.hover_ground() } else { pal.panel };
    let radius = crate::design::geometry::Radius::Surface.pt();
    painter.rect_filled(rect, radius, fill);
    let border = if hover { pal.hover_edge() } else { pal.edge };
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, border),
        egui::StrokeKind::Middle,
    );
}

/// An interactive card's response: geometry, input, and how far the hover
/// animation has run (drive reveals and glides off `t`).
pub struct Card {
    pub rect: Rect,
    pub resp: egui::Response,
    /// 0..1 hover ease (see [`hover_t`]).
    pub t: f32,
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

/// One quiet content panel, matching dashboard cards without adding hover behavior.
///
/// The exclusive budget borrow is intentional. This does not compile:
///
/// ```compile_fail
/// # use axui::components::{one_level_panel, PanelBudget};
/// # fn nested(ui: &mut egui::Ui) {
/// let mut panels = PanelBudget::new();
/// one_level_panel(ui, &mut panels, |ui| {
///     one_level_panel(ui, &mut panels, |_ui| {});
/// });
/// # }
/// ```
pub fn one_level_panel<R>(
    ui: &mut egui::Ui,
    _budget: &mut PanelBudget,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let pal = crate::design::palette::current();
    egui::Frame::NONE
        .fill(pal.panel)
        .stroke(Stroke::new(1.0, pal.edge))
        .corner_radius(crate::design::geometry::Radius::Surface.pt())
        .inner_margin(crate::design::geometry::Pad::Card.all())
        .show(ui, add_contents)
}

/// [`card`] registered against the page's [`PanelBudget`]. The budget is not used for
/// painting: asking for it is the rule. A panel's body already holds the budget
/// mutably, so a card inside a panel does not compile:
///
/// ```compile_fail
/// # use axui::components::{one_level_card, one_level_panel, PanelBudget};
/// # fn nested(ui: &mut egui::Ui) {
/// let mut panels = PanelBudget::new();
/// one_level_panel(ui, &mut panels, |ui| {
///     one_level_card(ui, &mut panels, egui::vec2(200.0, 120.0));
/// });
/// # }
/// ```
pub fn one_level_card(ui: &mut egui::Ui, _budget: &mut PanelBudget, size: Vec2) -> Card {
    card(ui, size)
}

/// THE clickable glass card: allocates `size`, animates a 2 px lift with a soft
/// shadow and an accent ring on hover, and hands back `t` for content reveals.
pub fn card(ui: &mut egui::Ui, size: Vec2) -> Card {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let t = hover_t(ui, &resp);
    let lift = rect.expand(2.0 * t);
    let p = ui.painter();
    if t > 0.0 {
        // soft shadow: two nested translucent halos under the lifted card
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "t is the 0..=1 hover ease, so 26.0*t and 36.0*t are 0..=36 — an alpha byte by construction, never negative and never past 255"
        )]
        {
            p.rect_filled(
                lift.expand(5.0),
                crate::design::geometry::Radius::Surface.pt() + 5.0,
                Color32::from_black_alpha((26.0 * t) as u8),
            );
            p.rect_filled(
                lift.expand(2.0),
                crate::design::geometry::Radius::Surface.pt() + 2.0,
                Color32::from_black_alpha((36.0 * t) as u8),
            );
        }
    }
    card_bg(p, lift, resp.hovered());
    focus_ring(p, &resp, crate::design::geometry::Radius::Surface);
    if t > 0.0 {
        p.rect_stroke(
            lift,
            crate::design::geometry::Radius::Surface.pt(),
            Stroke::new(
                1.0,
                crate::design::palette::accent().gamma_multiply(0.55 * t),
            ),
            egui::StrokeKind::Middle,
        );
    }
    Card { rect, resp, t }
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

/// The shared final-cell creation card used by dashboard libraries such as Tasks and Projects.
pub fn dashboard_create_card(ui: &mut egui::Ui, width: f32, label: &str) -> bool {
    dashboard_create_card_with_height(ui, Vec2::new(width, DASH_CARD_HEIGHT), label)
}

/// The same creation card at a surface-specific object-card height. Project cards, for example,
/// need a second full-width metric lane while task cards stay compact; their final creation cell
/// must still share the row height rather than looking like a collapsed or unavailable card.
pub fn dashboard_create_card_with_height(ui: &mut egui::Ui, size: Vec2, label: &str) -> bool {
    let card = card(ui, size);
    let ink = if card.resp.hovered() {
        crate::design::palette::fg()
    } else {
        crate::design::palette::current().fg_dim
    };
    // An accent ring and an accent "+": in plain glass this tile read as an EMPTY SLOT
    // among real cards — the one thing on the page that offers to create something looked
    // like the one thing that was unavailable.
    let ring = crate::design::palette::accent().gamma_multiply(if card.resp.hovered() {
        0.9
    } else {
        0.5
    });
    ui.painter().rect_stroke(
        card.rect,
        crate::design::geometry::Radius::Surface.pt(),
        Stroke::new(1.0, ring),
        egui::StrokeKind::Middle,
    );
    let plus = Token::CardTitle
        .layout_no_wrap(ui.painter(), "+   ", ink)
        .size()
        .x;
    let text_w = Token::CardTitle
        .layout_no_wrap(ui.painter(), format!("+   {label}"), ink)
        .size()
        .x;
    let left = card.rect.center().x - text_w * 0.5;
    Token::CardTitle.paint(
        ui.painter(),
        Pos2::new(left, card.rect.center().y),
        Align2::LEFT_CENTER,
        "+",
        crate::design::palette::accent(),
    );
    Token::CardTitle.paint(
        ui.painter(),
        Pos2::new(left + plus, card.rect.center().y),
        Align2::LEFT_CENTER,
        label,
        ink,
    );
    a11y_label(&card.resp, label);
    card.resp.clicked()
}

/// A square, selectable card for choosing one workflow before entering it. The icon, title,
/// short explanation, selected ring, hover motion, and accessibility state stay identical
/// wherever a setup screen offers a small family of mutually-exclusive paths.
pub fn choice_card(
    ui: &mut egui::Ui,
    side: f32,
    icon: crate::design::icons::Icon,
    title: &str,
    explanation: [&str; 2],
    selected: bool,
) -> bool {
    let card = card(ui, Vec2::splat(side));
    let pal = crate::design::palette::current();
    let painter = ui.painter();
    if selected {
        painter.rect_filled(
            card.rect,
            crate::design::geometry::Radius::Surface.pt(),
            pal.accent_soft,
        );
        painter.rect_stroke(
            card.rect,
            crate::design::geometry::Radius::Surface.pt(),
            Stroke::new(1.8, crate::design::palette::accent()),
            egui::StrokeKind::Middle,
        );
    }

    let icon_side = 30.0_f32.min(side * 0.2);
    let icon_rect = Rect::from_center_size(
        Pos2::new(card.rect.center().x, card.rect.top() + side * 0.25),
        Vec2::splat(icon_side),
    );
    crate::design::icons::draw_icon(
        painter,
        icon_rect,
        icon,
        if selected {
            crate::design::palette::accent()
        } else {
            pal.fg
        },
    );
    Token::CardTitle.paint(
        painter,
        Pos2::new(card.rect.center().x, card.rect.top() + side * 0.48),
        Align2::CENTER_CENTER,
        title,
        pal.fg,
    );
    for (line, y) in explanation
        .into_iter()
        .zip([card.rect.top() + side * 0.67, card.rect.top() + side * 0.78])
    {
        Token::Metadata.paint(
            painter,
            Pos2::new(card.rect.center().x, y),
            Align2::CENTER_CENTER,
            line,
            pal.fg_dim,
        );
    }
    a11y_toggle(&card.resp, title, selected);
    card.resp.clicked()
}

/// Says that what `heard` holds, drawn in `rect`, is a dialog the page waits on.
pub(crate) fn dialog_node(ctx: &egui::Context, heard: egui::Id, title: &str, rect: egui::Rect) {
    #[cfg(feature = "accesskit")]
    ctx.accesskit_node_builder(heard, |node| {
        node.set_role(egui::accesskit::Role::Dialog);
        if !title.is_empty() {
            node.set_label(title);
        }
        node.set_modal();
        node.set_bounds(egui::accesskit::Rect {
            x0: rect.min.x.into(),
            y0: rect.min.y.into(),
            x1: rect.max.x.into(),
            y1: rect.max.y.into(),
        });
    });
    #[cfg(not(feature = "accesskit"))]
    let _ = (ctx, heard, title, rect);
}

/// A selectable card with a picture over a title and a short explanation: the setup page's
/// way to choose among a few sizes or kinds when a drawing says it best (a board's grid, a
/// puzzle's outline). The caller paints the picture into the square it is handed, in the ink
/// it is handed (the accent when selected, the faint ink otherwise). It reports itself as a
/// selectable item, so a screen reader hears the title and whether it is chosen. Returns
/// whether it was clicked.
pub fn picture_card(
    ui: &mut egui::Ui,
    size: Vec2,
    title: &str,
    explanation: &str,
    selected: bool,
    picture: impl FnOnce(&egui::Painter, Rect, Color32),
) -> bool {
    let card = card(ui, size);
    let pal = crate::design::palette::current();
    let radius = crate::design::geometry::Radius::Surface.pt();
    let painter = ui.painter();
    if selected {
        painter.rect_filled(card.rect, radius, pal.accent_soft);
        painter.rect_stroke(
            card.rect,
            radius,
            Stroke::new(1.8, crate::design::palette::accent()),
            egui::StrokeKind::Middle,
        );
    }
    let rect = card.rect;
    let side = (rect.width() * 0.5).min(rect.height() - 92.0).max(24.0);
    let art = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + 14.0 + side / 2.0),
        Vec2::splat(side),
    );
    let ink = if selected {
        crate::design::palette::accent()
    } else {
        pal.fg_faint
    };
    picture(painter, art, ink);
    Token::CardTitle.paint(
        painter,
        Pos2::new(rect.center().x, art.bottom() + 22.0),
        Align2::CENTER_CENTER,
        title,
        if selected {
            crate::design::palette::accent()
        } else {
            pal.fg
        },
    );
    let galley = painter.layout(
        explanation.to_owned(),
        Token::Metadata.font_id(),
        pal.fg_dim,
        rect.width() - 24.0,
    );
    let at = Pos2::new(rect.center().x - galley.size().x / 2.0, art.bottom() + 38.0);
    painter.galley(at, galley, pal.fg_dim);
    a11y_toggle(&card.resp, title, selected);
    told::describe_control(&card.resp, explanation);
    card.resp.clicked()
}

/// The dashboard page title. The surface below shows what the page does; headers do not
/// repeat that purpose as explanatory subtitle copy.
pub fn page_header(ui: &mut egui::Ui, title: &str) {
    let pal = crate::design::palette::current();
    ui.label(Token::ScreenTitle.rich(title, pal));
}

/// The foldable section header for FLOATING PANELS: a painted disclosure triangle, a spaced
/// small-caps title, and an optional right-aligned status that stays readable while the
/// section is closed. Returns whether the body should be drawn, so a call site reads
/// `if kit::fold_header(...) { …body… }`.
///
/// One implementation, used by every panel section — the labeling panel and the layers panel
/// each grew their own header, and the visible result was that ENTITIES could not fold while
/// LAYERS could. `section_header` above stays the PAGE-level title (Preferences, dashboards);
/// a page is not a panel and does not fold.
///
/// The triangle is painted rather than typed: the ▸/▾ glyphs are absent from the bundled
/// font and render as tofu. `a11y_disclosure` therefore carries the whole affordance for
/// assistive tech and for kittest — the painted title is decoration, the widget info is the
/// truth, and both say `title`.
pub fn fold_header(
    ui: &mut egui::Ui,
    open: &mut bool,
    title: &str,
    status: Option<String>,
) -> bool {
    fold_header_sized(ui, open, title, status, 18.0)
}

/// [`fold_header`] with an explicit row height — the ONE painting implementation behind
/// both fold grammars: floating panels keep the dense 18 pt row, while Settings'
/// `settings_kit::fold_row` asks for a roomier one. Same triangle, same `a11y_disclosure`.
pub fn fold_header_sized(
    ui: &mut egui::Ui,
    open: &mut bool,
    title: &str,
    status: Option<String>,
    height: f32,
) -> bool {
    let full_w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(full_w, height), Sense::click());
    let p = ui.painter();
    let t = hover_t(ui, &resp);
    if t > 0.0 {
        p.rect_filled(
            rect,
            crate::design::geometry::Radius::Inset.pt(),
            crate::design::palette::current()
                .hover_ground()
                .gamma_multiply(t),
        );
    }
    focus_ring(p, &resp, crate::design::geometry::Radius::Inset);
    let col = if resp.hovered() {
        crate::design::palette::current().fg_dim
    } else {
        crate::design::palette::current().fg_faint
    };
    let c = Pos2::new(rect.left() + 6.0, rect.center().y);
    let s = 3.5;
    let pts = if *open {
        vec![
            Pos2::new(c.x - s, c.y - s * 0.6),
            Pos2::new(c.x + s, c.y - s * 0.6),
            Pos2::new(c.x, c.y + s),
        ]
    } else {
        vec![
            Pos2::new(c.x - s * 0.6, c.y - s),
            Pos2::new(c.x + s, c.y),
            Pos2::new(c.x - s * 0.6, c.y + s),
        ]
    };
    p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
    Token::Overline.paint(
        p,
        Pos2::new(rect.left() + 15.0, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        col,
    );
    if let Some(s) = &status {
        Token::Metadata.paint(
            p,
            Pos2::new(rect.right() - 2.0, rect.center().y),
            Align2::RIGHT_CENTER,
            s,
            crate::design::palette::current().fg_faint,
        );
    }
    a11y_disclosure(&resp, title, *open);
    told::describe_control(&resp, status.as_deref().unwrap_or_default());
    if resp.clicked() {
        *open = !*open;
    }
    *open
}

/// A panel section that owns its own fold state, keyed by `id` and persisted by egui across
/// restarts — the same mechanism the developer instruments use. Prefer this: a section whose
/// fold is a field somewhere needs that field declared, defaulted, saved, restored and
/// migrated, and `Settings` is not the right home for "is this header twirled open".
///
/// Sections default to OPEN. A key that has never been written must not collapse a panel the
/// user has never touched — that reads as controls going missing, not as a remembered choice.
pub fn fold_section(
    ui: &mut egui::Ui,
    id: crate::components::labels::Id<'_>,
    title: &str,
    status: Option<String>,
) -> bool {
    let id = id.0;
    let key = ui.make_persistent_id(("fold_section", id));
    let mut open = ui.ctx().data_mut(|d| *d.get_persisted_mut_or(key, true));
    let shown = fold_header(ui, &mut open, title, status);
    ui.ctx().data_mut(|d| d.insert_persisted(key, open));
    shown
}

/// Section header: a 3 px accent tick + a spaced small-caps label. The one way
/// sections are titled everywhere (Preferences pioneered it).
pub fn section_header(ui: &mut egui::Ui, label: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::new(3.0, 13.0), Sense::hover());
        ui.painter()
            .rect_filled(r, 1.0, crate::design::palette::accent());
        ui.label(Token::Overline.rich(label, crate::design::palette::current()));
    });
    ui.add_space(2.0);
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

/// Rounded image tile with a monogram fallback and a ring that warms toward the
/// accent as `ring_t` (usually the card's hover ease) runs.
///
/// Under [`no_thumbnails`] the tile keeps its geometry and its ring and loses its contents —
/// both the image and the monogram, because a letter standing in for a picture is still the
/// identity the switch exists to withhold.
pub fn thumb_tile(
    p: &egui::Painter,
    rect: Rect,
    tex: Option<TextureId>,
    fallback_initial: char,
    ring_t: f32,
) {
    let tex = if no_thumbnails() { None } else { tex };
    match tex {
        Some(id) => {
            paint_rounded_image(p, rect, id, crate::design::geometry::Radius::Surface.pt());
        }
        None => {
            p.rect_filled(
                rect,
                crate::design::geometry::Radius::Surface.pt(),
                crate::design::palette::current().accent_soft,
            );
            if !no_thumbnails() {
                Token::SectionTitle.paint(
                    p,
                    rect.center(),
                    Align2::CENTER_CENTER,
                    fallback_initial.to_uppercase().to_string(),
                    crate::design::palette::accent(),
                );
            }
        }
    }
    let ring = if ring_t > 0.0 {
        crate::design::palette::accent().gamma_multiply(0.35 + 0.65 * ring_t)
    } else {
        crate::design::palette::current().edge
    };
    p.rect_stroke(
        rect,
        crate::design::geometry::Radius::Surface.pt(),
        Stroke::new(1.0, ring),
        egui::StrokeKind::Middle,
    );
}

/// Paint a texture as actual rounded geometry. A rounded stroke over a square image is not
/// clipping: its corner pixels still spill across the ring on hover. This mesh follows the
/// rounded perimeter, so every dashboard thumbnail shares the same real crop.
fn paint_rounded_image(p: &egui::Painter, rect: Rect, texture: TextureId, radius: f32) {
    let perimeter = rounded_rect_perimeter(rect, radius, 5);
    if perimeter.len() < 3 || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let uv_for = |pos: Pos2| {
        Pos2::new(
            (pos.x - rect.left()) / rect.width(),
            (pos.y - rect.top()) / rect.height(),
        )
    };
    let mut mesh = egui::Mesh::with_texture(texture);
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.center(),
        uv: Pos2::new(0.5, 0.5),
        color: Color32::WHITE,
    });
    for pos in perimeter {
        mesh.vertices.push(egui::epaint::Vertex {
            pos,
            uv: uv_for(pos),
            color: Color32::WHITE,
        });
    }
    let edge_count = mesh.vertices.len() - 1;
    for edge in 0..edge_count {
        let current = 1 + edge;
        let next = 1 + (edge + 1) % edge_count;
        #[allow(
            clippy::cast_possible_truncation,
            reason = "these index a fan mesh this function just built from a fixed segment count — tens of vertices, decades away from u32"
        )]
        mesh.indices
            .extend_from_slice(&[0, current as u32, next as u32]);
    }
    p.add(egui::Shape::mesh(mesh));
}

fn rounded_rect_perimeter(rect: Rect, radius: f32, segments_per_corner: usize) -> Vec<Pos2> {
    let radius = radius.clamp(0.0, rect.width().min(rect.height()) * 0.5);
    let segments = segments_per_corner.max(1);
    let corners = [
        (
            Pos2::new(rect.left() + radius, rect.top() + radius),
            std::f32::consts::PI,
        ),
        (
            Pos2::new(rect.right() - radius, rect.top() + radius),
            std::f32::consts::PI * 1.5,
        ),
        (
            Pos2::new(rect.right() - radius, rect.bottom() - radius),
            0.0,
        ),
        (
            Pos2::new(rect.left() + radius, rect.bottom() - radius),
            std::f32::consts::FRAC_PI_2,
        ),
    ];
    let mut points = Vec::with_capacity(corners.len() * (segments + 1));
    for (center, start) in corners {
        for step in 0..=segments {
            #[allow(
                clippy::cast_precision_loss,
                reason = "step and segments are a corner's arc subdivision — a few dozen at most, exact in f32"
            )]
            let angle = start + std::f32::consts::FRAC_PI_2 * step as f32 / segments as f32;
            points.push(Pos2::new(
                (center.x + radius * angle.cos()).clamp(rect.left(), rect.right()),
                (center.y + radius * angle.sin()).clamp(rect.top(), rect.bottom()),
            ));
        }
    }
    points
}

include!("pills.rs");

/// A compact summary metric: one prominent value above a short uppercase label.
///
/// `rect` is also the hard clip boundary, so three neighboring metrics never paint into one
/// another when a count grows. Zero/absent values use `active = false` to stay legible without
/// competing with actual labeled work.
pub fn stat_value(
    p: &egui::Painter,
    rect: Rect,
    value: crate::components::labels::Value<'_>,
    label: &str,
    active: bool,
) {
    let value = value.0;
    let pal = crate::design::palette::current();
    let value_ink = if active { pal.fg } else { pal.fg_faint };
    let label_ink = pal.fg_faint;
    // HORIZONTAL clip only. The cell's job is to stop a figure running into its neighbour,
    // which is a left/right concern — nothing sits above or below it for a vertical cut to
    // protect. The vertical half was cutting 1.5 px off the bottom of EVERY label in the app
    // (`RINGS`, `VERTICES`, `IMAGES`, `SHAPES`, `LABELED`): a stat band is 33 px tall, the
    // label hangs 14 px below centre, and the two do not fit. Reported from a screenshot,
    // then found on 21 strings on the Home screen alone.
    let clipped = p.with_clip_rect(Rect::from_min_max(
        Pos2::new(rect.left(), rect.top() - 24.0),
        Pos2::new(rect.right(), rect.bottom() + 24.0),
    ));
    let gv = Token::SectionTitle.layout_no_wrap(&clipped, value.to_owned(), value_ink);
    // A label that cannot fit its cell is ellipsized rather than amputated: the horizontal
    // clip is the last line of defence, not the design (kit's own rule — a hard cut gives the
    // reader no signal that a word continues).
    let (label, _) = ellipsize(&clipped, Token::Overline, label, rect.width());
    let gl = Token::Overline.layout_no_wrap(&clipped, label, label_ink);
    // The label is centred on the NUMBER, not on the cell — and that distinction is the
    // whole fix. Both were centred on `rect.center().x` independently, which is exact in
    // float maths (measured: zero difference) and still visibly wrong on screen, because
    // epaint snaps every galley origin to the physical pixel grid
    // (`tessellator`: `galley_pos.round_to_pixels`). Two strings of different width therefore
    // round to different fractions of a pixel, and the label drifts off the figure it
    // belongs to by up to a whole physical pixel — a hairline misalignment repeated down a
    // column of cards, which reads as a messy hierarchy rather than as a rounding artefact.
    //
    // So: place the figure, see where it actually landed, and hang the label under that.
    // `Painter::round_to_pixel` is deprecated; `GuiRounding` is the replacement and takes
    // the scale factor explicitly rather than reading it off the painter.
    use egui::emath::GuiRounding as _;
    let ppp = clipped.pixels_per_point();
    let vx = (rect.center().x - gv.size().x * 0.5).round_to_pixels(ppp);
    let value_centre = vx + gv.size().x * 0.5;
    let lx = (value_centre - gl.size().x * 0.5).round_to_pixels(ppp);
    let vy = rect.center().y - crate::components::stat::VALUE_RISE - gv.size().y * 0.5;
    // 12, not 14: with the value's own box above it, +14 hung the label's descender line past
    // a 33 px cell. Two pixels of the gap buys the whole label back and the pairing still
    // reads as one unit.
    let ly = rect.center().y + crate::components::stat::LABEL_DROP - gl.size().y * 0.5;
    clipped.galley(Pos2::new(vx, vy), gv, value_ink);
    clipped.galley(Pos2::new(lx, ly), gl, label_ink);
}

/// A tiny picture pictograph (frame + sun + mountain) — used where a count needs
/// an icon and the text fonts have no reliable glyph for one.
pub fn image_glyph(p: &egui::Painter, r: Rect, ink: Color32) {
    p.rect_stroke(r, 2.0, Stroke::new(1.2, ink), egui::StrokeKind::Middle);
    let sun = Pos2::new(r.left() + r.width() * 0.30, r.top() + r.height() * 0.32);
    p.circle_filled(sun, 1.3, ink);
    let base = r.bottom() - 1.2;
    let peak = Pos2::new(r.left() + r.width() * 0.45, r.top() + r.height() * 0.45);
    p.line_segment(
        [Pos2::new(r.left() + 1.5, base), peak],
        Stroke::new(1.2, ink),
    );
    p.line_segment(
        [peak, Pos2::new(r.right() - 1.5, base)],
        Stroke::new(1.2, ink),
    );
}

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

/// A selectable pill (filter chips and compact dashboard lenses): accent-soft
/// when selected, quiet glass otherwise, shared hover ease. Tabs use
/// [`segmented_tab`] so their geometry cannot drift between surfaces.
/// The reserved band's chip: a true capsule at [`crate::components::controls::BAND_CONTROL_H`], radius
/// derived as half the height so an asymmetric cap is unrepresentable, one shared hpad.
/// Band code calls THIS, never `choice_pill` with hand-picked geometry — the 2026-08-17
/// audit's lopsided caps and 2-point height drift came from exactly that freedom.
pub fn band_chip(ui: &mut egui::Ui, label: &str, selected: bool) -> bool {
    choice_pill(
        ui,
        label,
        selected,
        crate::design::geometry::PillGeometry::band(),
    )
}

/// [`band_chip`] whose accessible name differs from its painted label: a terse visible
/// word ("Completed") with a descriptive toggle name ("Show completed") — a screen reader
/// hears what the toggle DOES, not just the word on it. The longer name must contain `label`;
/// the constructor enforces WCAG 2.2 SC 2.5.3 before painting.
pub fn band_chip_named(
    ui: &mut egui::Ui,
    label: &str,
    accessible_label: crate::components::labels::A11y<'_>,
    selected: bool,
) -> bool {
    let accessible_label = accessible_label.0;
    crate::components::labels::assert_visible_label_in_name(label, accessible_label);
    const H: f32 = crate::components::controls::BAND_CONTROL_H;
    choice_pill_impl(
        ui,
        label,
        selected,
        crate::design::geometry::pill(H),
        H,
        26.0,
        accessible_label,
    )
}

/// The gap between a counted chip's name and its tally, shared by paint and measurement.
pub(crate) const BAND_CHIP_COUNT_GAP: f32 = 7.0;
/// The room at both ends of a band chip, together.
pub(crate) const BAND_CHIP_PAD: f32 = 26.0;

/// The width [`band_chip`] (and [`band_chip_named`]) will claim for this painted label.
/// Band tenants measure BEFORE painting: the band cannot wrap, so a chip that cannot fit
/// the lane is elided whole — painting it cut is the one thing chrome may never do.
pub fn band_chip_width(ui: &egui::Ui, label: &str) -> f32 {
    Token::Control
        .layout_no_wrap(ui.painter(), label, Color32::WHITE)
        .size()
        .x
        + 26.0
}

/// The width [`band_chip_counted`] will claim for this name/count pair — same contract as
/// [`band_chip_width`]: measure first, elide whole, never paint cut.
pub fn band_chip_counted_width(
    ui: &egui::Ui,
    label: &str,
    count: crate::components::labels::Count<'_>,
) -> f32 {
    let count = count.0;
    let name = Token::Control.layout_no_wrap(ui.painter(), label, Color32::WHITE);
    let tally = Token::Metadata.layout_no_wrap(ui.painter(), count, Color32::WHITE);
    name.size().x + BAND_CHIP_COUNT_GAP + tally.size().x + 26.0
}

/// [`band_chip`] carrying its match count: the fact's name in control ink, the count a
/// step dimmer in metadata type, one capsule. The count is a measurement, not part of the
/// name — painting both in one ink made "SATA 3" read as a model number (owner crop,
/// 2026-08-18). Accessibility speaks name and count together.
pub fn band_chip_counted(
    ui: &mut egui::Ui,
    label: &str,
    count: crate::components::labels::Count<'_>,
    selected: bool,
) -> bool {
    let heard = format!("{label} {}", count.0);
    band_chip_of(ui, label, Some(count), &heard, selected).clicked()
}

/// A band chip with or without a count, which is heard as `heard`.
pub(crate) fn band_chip_of(
    ui: &mut egui::Ui,
    label: &str,
    count: Option<crate::components::labels::Count<'_>>,
    heard: &str,
    selected: bool,
) -> egui::Response {
    const H: f32 = crate::components::controls::BAND_CONTROL_H;
    let name = Token::Control.layout_no_wrap(ui.painter(), label, Color32::WHITE);
    let tally = count.map_or(0.0, |count| {
        let words = Token::Metadata.layout_no_wrap(ui.painter(), count.0, Color32::WHITE);
        BAND_CHIP_COUNT_GAP + words.size().x
    });
    let text_w = name.size().x + tally;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(text_w + BAND_CHIP_PAD, H), Sense::click());
    let t = hover_t(ui, &resp);
    let pal = crate::design::palette::current();
    let p = ui.painter();
    let fill = if selected {
        pal.accent_soft
    } else {
        lerp_color(glass_btn(), glass_btn_hover(), t)
    };
    p.rect_filled(rect, crate::design::geometry::pill(H), fill);
    p.rect_stroke(
        rect,
        H / 2.0,
        Stroke::new(
            if selected { 1.4 } else { 1.0 },
            if selected {
                crate::design::palette::accent()
            } else {
                lerp_color(
                    glass_ring(),
                    crate::design::palette::accent().gamma_multiply(0.5),
                    t,
                )
            },
        ),
        egui::StrokeKind::Middle,
    );
    focus_ring(p, &resp, crate::design::geometry::pill(H));
    let fg = if selected { pal.fg } else { pal.fg_dim };
    let dim = if selected { pal.fg_dim } else { pal.fg_faint };
    let left = rect.center().x - text_w / 2.0;
    Token::Control.paint(
        p,
        Pos2::new(left, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        fg,
    );
    if let Some(count) = count {
        Token::Metadata.paint(
            p,
            Pos2::new(left + name.size().x + BAND_CHIP_COUNT_GAP, rect.center().y),
            Align2::LEFT_CENTER,
            count.0,
            dim,
        );
    }
    a11y_toggle(&resp, heard, selected);
    resp
}

/// A single-select pill: a rounded, outlined chip that reads as pressed when `selected`.
/// Its width is the laid-out label plus `geometry.hpad`, so a row of pills is ragged by
/// design — they size to their words rather than to each other.
///
/// The accessible name is the visible label. Use
/// [`chip_named`] when the two must differ.
pub fn choice_pill(
    ui: &mut egui::Ui,
    label: &str,
    selected: bool,
    geometry: crate::design::geometry::PillGeometry,
) -> bool {
    let crate::design::geometry::PillGeometry {
        rounding,
        height,
        hpad,
    } = geometry;
    choice_pill_impl(ui, label, selected, rounding, height, hpad, label)
}

fn choice_pill_impl(
    ui: &mut egui::Ui,
    label: &str,
    selected: bool,
    rounding: f32,
    height: f32,
    hpad: f32,
    accessible_label: &str,
) -> bool {
    let galley = Token::Control.layout_no_wrap(ui.painter(), label, Color32::WHITE);
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(galley.size().x + hpad, height), Sense::click());
    let t = hover_t(ui, &resp);
    let pal = crate::design::palette::current();
    let p = ui.painter();
    let fill = if selected {
        pal.accent_soft
    } else {
        lerp_color(glass_btn(), glass_btn_hover(), t)
    };
    p.rect_filled(rect, rounding, fill);
    p.rect_stroke(
        rect,
        rounding,
        Stroke::new(
            if selected { 1.4 } else { 1.0 },
            if selected {
                crate::design::palette::accent()
            } else {
                lerp_color(
                    glass_ring(),
                    crate::design::palette::accent().gamma_multiply(0.5),
                    t,
                )
            },
        ),
        egui::StrokeKind::Middle,
    );
    focus_ring(p, &resp, rounding);
    let fg = if selected { pal.fg } else { pal.fg_dim };
    Token::Control.paint(p, rect.center(), Align2::CENTER_CENTER, label, fg);
    a11y_toggle(&resp, accessible_label, selected);
    resp.clicked()
}

/// The one segmented-tab shape used by dashboard pages and dialogs.
pub fn segmented_tab(ui: &mut egui::Ui, label: &str, selected: bool) -> bool {
    choice_pill(
        ui,
        label,
        selected,
        crate::design::geometry::PillGeometry::tab(),
    )
}

include!("navigation.rs");

#[cfg(test)]
#[path = "tests/mod.rs"]
mod tests;

pub use crate::components::controls::{
    badge_capsule, badge_w, code_field, monospace_field, password_field, plugin_card, prose_field,
    search_field, slider, stepped_slider, switch_row, switch_row_flat, switch_row_flat_unveiled,
    switch_row_unveiled, text_field, title_field_at, toolbar_split_action,
    toolbar_split_action_width, BadgeTier, PluginBadge, PluginCard, ToolbarSplitResponse,
    ToolbarSplitSegment, BADGE_H, BAND_CONTROL_H,
};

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
pub mod dnd;
pub mod explorer;
pub mod inputs;
pub mod labels;
pub mod level;
pub mod menu;
pub mod metric;
pub mod notification;
pub mod page;
pub(crate) mod painting;
pub mod pane;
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
pub(crate) mod told;

/// Has the page drawn again at once, for a part that now knows its size. Not on
/// a window's first frame, which nobody sees yet: its scale may just have been
/// chosen, and egui takes that up on the next pass. The next frame does there.
pub(crate) fn draw_again(ctx: &egui::Context, why: &'static str) {
    if ctx.cumulative_frame_nr() == 0 {
        ctx.request_repaint();
    } else {
        ctx.request_discard(why);
    }
}
