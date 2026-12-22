//! The skeleton of a screen: the body, the bands above and below it, the rails beside it,
//! and the one row shape every band uses.
//!
//! Every app on the kit rebuilds this skeleton by hand in raw egui: `CentralPanel::default`
//! (26 repos), `Frame::NONE` (24), `TopBottomPanel::top` (17), `Layout::right_to_left` +
//! `Align::Center` (17), `SidePanel::left` (13), `TopBottomPanel::bottom` (10) — the second
//! door named in `docs/egui.md`'s "three doors": page scaffolding the kit never provided,
//! rebuilt fresh in every app rather than shared here. This module closes it: one call per
//! band or rail, framed or bare, so a page reaches for `page::top`/`page::left`/`page::body`
//! instead of naming `egui::TopBottomPanel`/`egui::SidePanel`/`egui::CentralPanel` itself.
//!
//! The `_framed` twin of each function exists because most bands paint no chrome of their
//! own (`Frame::NONE`, the plain form) while some need a semantic frame from [`crate::components::panel`]
//! or a caller-built one — never a bare `egui::Frame::new()` typed out again at the call
//! site.

use egui::{Align, Context, Frame, Id, InnerResponse, Layout, Ui};

/// The page's main content, unframed. The common case: a screen with no chrome of its own,
/// filled edge to edge by whatever the caller draws.
pub fn body<R>(ctx: &Context, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    body_framed(ctx, Frame::NONE, add)
}

/// [`body`] with an explicit frame — a semantic recipe from [`crate::components::panel`], or the
/// application's own background fill.
pub fn body_framed<R>(
    ctx: &Context,
    frame: Frame,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    egui::CentralPanel::default().frame(frame).show(ctx, add)
}

/// The room between a scrolling page's content and the window, on every side.
pub const MARGIN: f32 = 16.0;

/// The page's main content when it is taller than the window: ONE scroll area, as wide and
/// as tall as the body itself, so its bar runs down the window's right edge from the band
/// above (an action bar, the tab strip) to the window's bottom (or a status band), wherever
/// the content sits. The margin and the content's width limit live INSIDE the scroll area:
/// a page that wraps its own scroll area in a padded panel, or narrows it to the content's
/// width, puts the bar in the middle of the window, an inset away from every edge.
///
/// `max_width` caps the content's width (a settings column reads best at about 760 pt); the
/// content stays at the left margin, the bar at the right edge. Nothing inside should scroll
/// vertically again: one page, one scrollbar.
pub fn scroll_body<R>(
    ctx: &Context,
    id: &str,
    max_width: Option<f32>,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let pal = crate::design::palette::current();
    egui::CentralPanel::default()
        .frame(Frame::NONE.fill(pal.bg))
        .show(ctx, |ui| scroll_column(ui, id, max_width, add).inner)
}

/// [`scroll_body`]'s scroll area and column, for a body some other code already opened: the
/// bar at the right of `ui`'s whole rect, the content inset by [`MARGIN`] and capped at
/// `max_width`. `ui` should be the body's full rect, with no margin of its own.
pub fn scroll_column<R>(
    ui: &mut Ui,
    id: &str,
    max_width: Option<f32>,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let rect = ui.max_rect();
    let out = crate::components::scroll::ScrollArea::vertical()
        .id_salt(("axui-page-scroll", id))
        .auto_shrink(false)
        .show(ui, |ui| {
            let full = ui.available_width();
            let width = (full - 2.0 * MARGIN).max(0.0);
            let width = max_width.map_or(width, |m| width.min(m));
            Frame::NONE
                .inner_margin(egui::Margin {
                    left: MARGIN as i8,
                    right: MARGIN as i8,
                    top: MARGIN as i8,
                    bottom: MARGIN as i8,
                })
                .show(ui, |ui| {
                    ui.set_width(width);
                    add(ui)
                })
                .inner
        });
    let response = ui.interact(
        rect,
        ui.id().with(("axui-page-scroll", id)),
        egui::Sense::hover(),
    );
    InnerResponse::new(out.inner, response)
}

/// [`scroll_column`] for a long, even list: only the rows in view are laid out, as egui's
/// `show_rows` does, but `header` (a summary line, filter chips, a column head) is drawn
/// first INSIDE the same scroll area and the same margin, so it scrolls away with the list
/// and the bar still runs the body's full height. `row_height` excludes the item spacing,
/// like `show_rows`; `add_rows` gets the visible range and lays the rows out top-down.
///
/// When the header and the rows both need the same `&mut` state, use [`list_column`]: one
/// closure that draws the header and then calls [`List::rows`].
pub fn rows_column<R>(
    ui: &mut Ui,
    id: &str,
    max_width: Option<f32>,
    header: impl FnOnce(&mut Ui),
    row_height: f32,
    total_rows: usize,
    add_rows: impl FnOnce(&mut Ui, std::ops::Range<usize>) -> R,
) -> InnerResponse<R> {
    list_column(ui, id, max_width, |list| {
        header(list);
        list.rows(row_height, total_rows, add_rows)
    })
}

/// A page column being filled by [`list_column`]: a `Ui` (it derefs to one) that also knows
/// what part of the page is in view, so [`List::rows`] can lay out only the visible rows.
pub struct List<'a> {
    ui: &'a mut Ui,
    origin: f32,
    viewport: egui::Rect,
}

impl List<'_> {
    /// The column's `Ui`, for a call that wants `&mut Ui` by name.
    pub fn ui(&mut self) -> &mut Ui {
        self.ui
    }

    /// `total_rows` rows of `row_height` (spacing excluded) from the cursor down, laying out
    /// only the ones in view: `add_rows` gets their range and draws them top-down. The
    /// cursor then moves past the whole list, so more content may follow.
    pub fn rows<R>(
        &mut self,
        row_height: f32,
        total_rows: usize,
        add_rows: impl FnOnce(&mut Ui, std::ops::Range<usize>) -> R,
    ) -> R {
        let view = self.viewport.translate(egui::vec2(0.0, self.origin));
        rows_in_view(self.ui, view, row_height, total_rows, add_rows)
    }
}

/// [`List::rows`] in any `ui` that scrolls, given the part of the screen in `view`.
pub(crate) fn rows_in_view<R>(
    ui: &mut Ui,
    view: egui::Rect,
    row_height: f32,
    total_rows: usize,
    add_rows: impl FnOnce(&mut Ui, std::ops::Range<usize>) -> R,
) -> R {
    let gap = ui.spacing().item_spacing.y;
    let stride = row_height + gap;
    let top = ui.cursor().top();
    let left = ui.cursor().left();
    let width = ui.available_width();
    let list_h = (stride * total_rows as f32 - gap).max(0.0);
    let (first, last) = visible_rows(view, top, stride, total_rows);
    let rows = egui::Rect::from_min_size(
        egui::pos2(left, top + first as f32 * stride),
        egui::vec2(width, (last - first) as f32 * stride),
    );
    let inner = ui
        .scope_builder(egui::UiBuilder::new().max_rect(rows), |ui| {
            ui.skip_ahead_auto_ids(first);
            add_rows(ui, first..last)
        })
        .inner;
    ui.advance_cursor_after_rect(egui::Rect::from_min_size(
        egui::pos2(left, top),
        egui::vec2(width, list_h),
    ));
    inner
}

impl std::ops::Deref for List<'_> {
    type Target = Ui;
    fn deref(&self) -> &Ui {
        self.ui
    }
}

impl std::ops::DerefMut for List<'_> {
    fn deref_mut(&mut self) -> &mut Ui {
        self.ui
    }
}

/// [`scroll_column`] whose content may hold long lists: `add` gets a [`List`], draws what
/// it likes through it, and calls [`List::rows`] for each list, which lays out only the
/// rows in view. One scroll area, one bar at the body's right edge, the margin inside.
pub fn list_column<R>(
    ui: &mut Ui,
    id: &str,
    max_width: Option<f32>,
    add: impl FnOnce(&mut List<'_>) -> R,
) -> InnerResponse<R> {
    let rect = ui.max_rect();
    let out = crate::components::scroll::ScrollArea::vertical()
        .id_salt(("axui-page-scroll", id))
        .auto_shrink(false)
        .show_viewport(ui, |ui, viewport| {
            let origin = ui.max_rect().top();
            let full = ui.available_width();
            let width = (full - 2.0 * MARGIN).max(0.0);
            let width = max_width.map_or(width, |m| width.min(m));
            Frame::NONE
                .inner_margin(egui::Margin::same(MARGIN as i8))
                .show(ui, |ui| {
                    ui.set_width(width);
                    add(&mut List {
                        ui,
                        origin,
                        viewport,
                    })
                })
                .inner
        });
    let response = ui.interact(
        rect,
        ui.id().with(("axui-page-scroll", id)),
        egui::Sense::hover(),
    );
    InnerResponse::new(out.inner, response)
}

/// [`list_column`] as the whole body.
pub fn list_body<R>(
    ctx: &Context,
    id: &str,
    max_width: Option<f32>,
    add: impl FnOnce(&mut List<'_>) -> R,
) -> InnerResponse<R> {
    let pal = crate::design::palette::current();
    egui::CentralPanel::default()
        .frame(Frame::NONE.fill(pal.bg))
        .show(ctx, |ui| list_column(ui, id, max_width, add).inner)
}

/// [`rows_column`] as the whole body: the window form, as [`scroll_body`] is of
/// [`scroll_column`].
pub fn rows_body<R>(
    ctx: &Context,
    id: &str,
    max_width: Option<f32>,
    header: impl FnOnce(&mut Ui),
    row_height: f32,
    total_rows: usize,
    add_rows: impl FnOnce(&mut Ui, std::ops::Range<usize>) -> R,
) -> InnerResponse<R> {
    let pal = crate::design::palette::current();
    egui::CentralPanel::default()
        .frame(Frame::NONE.fill(pal.bg))
        .show(ctx, |ui| {
            rows_column(ui, id, max_width, header, row_height, total_rows, add_rows).inner
        })
}

/// The rows of a list starting `list_top` into the content that a `viewport` (content
/// coordinates) shows, one extra each side so a half row is never missing.
fn visible_rows(viewport: egui::Rect, list_top: f32, stride: f32, total: usize) -> (usize, usize) {
    if total == 0 || stride <= 0.0 {
        return (0, 0);
    }
    let first = ((viewport.min.y - list_top) / stride).floor().max(0.0) as usize;
    let last = ((viewport.max.y - list_top) / stride).ceil().max(0.0) as usize + 1;
    (first.min(total), last.min(total).max(first.min(total)))
}

/// The page's main content, egui's own default themed frame. Measured leftover after the
/// page and [`Band`] ports (2026-09-22): Files has nine call sites and launcher's desk one
/// that write `egui::CentralPanel::default().show(ctx, ..)` with no `.frame()` call at all,
/// which neither [`body`] (hard-codes [`Frame::NONE`]) nor [`body_framed`] (needs a frame
/// argument) can express. The frame this paints is egui's, not the kit's — an app that wants
/// the kit's own themed look passes a semantic frame from [`crate::components::panel`] to [`body_framed`]
/// instead.
pub fn body_themed<R>(ctx: &Context, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    egui::CentralPanel::default().show(ctx, add)
}

/// A band pinned to the top of the screen, unframed and fixed-height by whatever the caller
/// draws inside it. `id` distinguishes it from any other panel in the same frame; it needs
/// no more structure than a short literal such as `"replace-band"`.
///
/// Never resizable: a band's height is a design decision, not something the viewer drags.
pub fn top<R>(ctx: &Context, id: &str, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    top_framed(ctx, id, Frame::NONE, add)
}

/// [`top`] with an explicit frame.
pub fn top_framed<R>(
    ctx: &Context,
    id: &str,
    frame: Frame,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    egui::TopBottomPanel::top(Id::new(id))
        .frame(frame)
        .resizable(false)
        .show(ctx, add)
}

/// A band pinned to the bottom of the screen. See [`top`] for `id` and the resizing rule.
pub fn bottom<R>(ctx: &Context, id: &str, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    bottom_framed(ctx, id, Frame::NONE, add)
}

/// [`bottom`] with an explicit frame.
pub fn bottom_framed<R>(
    ctx: &Context,
    id: &str,
    frame: Frame,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    egui::TopBottomPanel::bottom(Id::new(id))
        .frame(frame)
        .resizable(false)
        .show(ctx, add)
}

/// A rail pinned to the left of the screen, exactly `width` wide and never resizable — same
/// rule as [`top`]: a rail's width is drawn by the app, not dragged by the viewer.
pub fn left<R>(
    ctx: &Context,
    id: &str,
    width: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    left_framed(ctx, id, width, Frame::NONE, add)
}

/// [`left`] with an explicit frame.
pub fn left_framed<R>(
    ctx: &Context,
    id: &str,
    width: f32,
    frame: Frame,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    egui::SidePanel::left(Id::new(id))
        .exact_width(width)
        .resizable(false)
        .frame(frame)
        .show(ctx, add)
}

/// A rail pinned to the right of the screen. See [`left`] for `id`, `width`, and the
/// resizing rule.
pub fn right<R>(
    ctx: &Context,
    id: &str,
    width: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    right_framed(ctx, id, width, Frame::NONE, add)
}

/// [`right`] with an explicit frame.
pub fn right_framed<R>(
    ctx: &Context,
    id: &str,
    width: f32,
    frame: Frame,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    egui::SidePanel::right(Id::new(id))
        .exact_width(width)
        .resizable(false)
        .frame(frame)
        .show(ctx, add)
}

/// Which edge a [`Band`] pins to.
#[derive(Clone, Copy)]
enum BandSide {
    Top,
    Bottom,
    Left,
    Right,
}

/// A band or rail with the options the fleet actually sets, beyond what [`top`], [`bottom`],
/// [`left`], and [`right`] hard-code. Four apps ported onto `page::*` and each kept a
/// hand-rolled `TopBottomPanel`/`SidePanel` chain because the plain helpers could not express
/// an exact height alongside a non-default frame, a rail with no separator, or a resizable
/// rail with a width range (measured 2026-09-22, `docs/page.md`). `Band` covers exactly those
/// leftovers: set only the options a caller needs, and [`show`](Band::show) applies them in
/// the same order egui's own builder would.
pub struct Band {
    side: BandSide,
    id: Id,
    resizable: bool,
    default_width: Option<f32>,
    default_height: Option<f32>,
    width_range: Option<egui::Rangef>,
    exact: Option<f32>,
    separator: Option<bool>,
    frame: Option<Frame>,
}

impl Band {
    fn new(side: BandSide, id: &str) -> Self {
        Self {
            side,
            id: Id::new(id),
            resizable: false,
            default_width: None,
            default_height: None,
            width_range: None,
            exact: None,
            separator: None,
            frame: None,
        }
    }

    /// A band pinned to the top of the screen. See [`top`] for `id`.
    pub fn top(id: &str) -> Self {
        Self::new(BandSide::Top, id)
    }

    /// A band pinned to the bottom of the screen. See [`bottom`] for `id`.
    pub fn bottom(id: &str) -> Self {
        Self::new(BandSide::Bottom, id)
    }

    /// A rail pinned to the left of the screen. See [`left`] for `id`.
    pub fn left(id: &str) -> Self {
        Self::new(BandSide::Left, id)
    }

    /// A rail pinned to the right of the screen. See [`right`] for `id`.
    pub fn right(id: &str) -> Self {
        Self::new(BandSide::Right, id)
    }

    /// Enforce this exact height, including margins. Top and bottom bands only.
    pub fn height(mut self, h: f32) -> Self {
        self.exact = Some(h);
        self
    }

    /// Enforce this exact width, including margins. Left and right rails only.
    pub fn width(mut self, w: f32) -> Self {
        self.exact = Some(w);
        self
    }

    /// The rail's initial width, before the viewer drags it. Left and right rails only, and
    /// only meaningful once [`resizable(true)`](Band::resizable) is set too.
    pub fn default_width(mut self, w: f32) -> Self {
        self.default_width = Some(w);
        self
    }

    /// Initial height before resizing a top or bottom band.
    pub fn default_height(mut self, h: f32) -> Self {
        self.default_height = Some(h);
        self
    }

    /// The rail's allowable width range while the viewer drags it. Left and right rails only.
    pub fn width_range(mut self, r: impl Into<egui::Rangef>) -> Self {
        self.width_range = Some(r.into());
        self
    }

    /// Can the viewer drag this band's edge to resize it? Default `false`, the same rule
    /// [`top`]/[`bottom`]/[`left`]/[`right`] hard-code: a caller opts in explicitly, the way
    /// edit's project tree needs to.
    pub fn resizable(mut self, on: bool) -> Self {
        self.resizable = on;
        self
    }

    /// An explicit frame. Left unset, the band paints egui's own default themed panel frame,
    /// not [`Frame::NONE`] — `Band::top(id).frame(Frame::NONE)` is what [`top`] does
    /// underneath.
    pub fn frame(mut self, f: Frame) -> Self {
        self.frame = Some(f);
        self
    }

    /// Paint the separator line between this band and its neighbor, even when the viewer
    /// isn't interacting with it. Left unset, egui's own default (on) applies.
    pub fn separator(mut self, on: bool) -> Self {
        self.separator = Some(on);
        self
    }

    /// Show the band, applying only the options a caller actually set.
    pub fn show<R>(self, ctx: &Context, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let Self {
            side,
            id,
            resizable,
            default_width,
            default_height,
            width_range,
            exact,
            separator,
            frame,
        } = self;
        match side {
            BandSide::Top | BandSide::Bottom => {
                let mut panel = if matches!(side, BandSide::Top) {
                    egui::TopBottomPanel::top(id)
                } else {
                    egui::TopBottomPanel::bottom(id)
                }
                .resizable(resizable);
                if let Some(h) = default_height {
                    panel = panel.default_height(h);
                }
                if let Some(h) = exact {
                    panel = panel.exact_height(h);
                }
                if let Some(on) = separator {
                    panel = panel.show_separator_line(on);
                }
                if let Some(frame) = frame {
                    panel = panel.frame(frame);
                }
                panel.show(ctx, add)
            }
            BandSide::Left | BandSide::Right => {
                let mut panel = if matches!(side, BandSide::Left) {
                    egui::SidePanel::left(id)
                } else {
                    egui::SidePanel::right(id)
                }
                .resizable(resizable);
                if let Some(w) = default_width {
                    panel = panel.default_width(w);
                }
                if let Some(r) = width_range {
                    panel = panel.width_range(r);
                }
                if let Some(w) = exact {
                    panel = panel.exact_width(w);
                }
                if let Some(on) = separator {
                    panel = panel.show_separator_line(on);
                }
                if let Some(frame) = frame {
                    panel = panel.frame(frame);
                }
                panel.show(ctx, add)
            }
        }
    }
}

/// A band's trailing cluster: right-to-left, vertically centered. The first widget the
/// closure adds sits at the band's trailing edge; each widget added after it lands to that
/// widget's LEFT, same as reading the row's construction backwards.
pub fn row_end<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    ui.with_layout(Layout::right_to_left(Align::Center), add)
}

/// A band's leading cluster: left-to-right, vertically centered — the ordinary reading
/// order, named to sit beside [`row_end`] rather than left as a bare `ui.horizontal`.
pub fn row_start<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    ui.with_layout(Layout::left_to_right(Align::Center), add)
}

#[cfg(test)]
#[path = "tests.rs"]
mod page_tests;
