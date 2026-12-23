//! Scroll areas with explicit, persistent controls.
//!
//! A scrollbar is absent when the content fits. When it does not, it is a 20 pt
//! rail with four 20 pt end controls: jump to the beginning, step backward,
//! step forward, and jump to the end. The thumb remains draggable and the
//! content keeps egui's wheel, keyboard, and touch-drag behaviour.

use egui::{pos2, vec2, CursorIcon, Id, Rect, Response, Sense, Ui, Vec2, Vec2b};

pub use egui::scroll_area::{ScrollAreaOutput, ScrollBarVisibility, ScrollSource};

/// Width of every visible Rasat scrollbar and size of each end control.
pub const BAR_WIDTH: f32 = 20.0;

/// One press of the inner arrow moves by a useful text/list stride.
const STEP: f32 = 48.0;
const END_CONTROLS: f32 = BAR_WIDTH * 2.0;

/// Rasat's drop-in scroll area.
///
/// The builder mirrors egui's `ScrollArea`; the difference is the shared rail
/// and its four end controls. Use this instead of `egui::ScrollArea` so a
/// scrollable region cannot silently fall back to hover-only chrome.
pub struct ScrollArea {
    inner: egui::ScrollArea,
    directions: Vec2b,
    visibility: ScrollBarVisibility,
    max_size: Vec2,
    auto_shrink: Vec2b,
}

impl ScrollArea {
    #[must_use]
    pub fn vertical() -> Self {
        Self::new([false, true])
    }

    #[must_use]
    pub fn horizontal() -> Self {
        Self::new([true, false])
    }

    #[must_use]
    pub fn both() -> Self {
        Self::new([true, true])
    }

    #[must_use]
    pub fn neither() -> Self {
        Self::new([false, false])
    }

    #[must_use]
    pub fn new(directions: impl Into<Vec2b>) -> Self {
        let directions = directions.into();
        Self {
            inner: egui::ScrollArea::new(directions),
            directions,
            visibility: ScrollBarVisibility::VisibleWhenNeeded,
            max_size: Vec2::INFINITY,
            auto_shrink: Vec2b::TRUE,
        }
    }

    #[must_use]
    pub fn max_width(mut self, value: f32) -> Self {
        self.max_size.x = value;
        self.inner = self.inner.max_width(value);
        self
    }

    #[must_use]
    pub fn max_height(mut self, value: f32) -> Self {
        self.max_size.y = value;
        self.inner = self.inner.max_height(value);
        self
    }

    #[must_use]
    pub fn min_scrolled_width(mut self, value: f32) -> Self {
        self.inner = self.inner.min_scrolled_width(value);
        self
    }

    #[must_use]
    pub fn min_scrolled_height(mut self, value: f32) -> Self {
        self.inner = self.inner.min_scrolled_height(value);
        self
    }

    #[must_use]
    pub fn scroll_bar_visibility(mut self, value: ScrollBarVisibility) -> Self {
        self.visibility = value;
        self.inner = self.inner.scroll_bar_visibility(value);
        self
    }

    #[must_use]
    pub fn id_salt(mut self, value: impl std::hash::Hash) -> Self {
        self.inner = self.inner.id_salt(value);
        self
    }

    #[deprecated = "Renamed id_salt"]
    #[must_use]
    pub fn id_source(self, value: impl std::hash::Hash) -> Self {
        self.id_salt(value)
    }

    #[must_use]
    pub fn scroll_offset(mut self, value: Vec2) -> Self {
        self.inner = self.inner.scroll_offset(value);
        self
    }

    #[must_use]
    pub fn vertical_scroll_offset(mut self, value: f32) -> Self {
        self.inner = self.inner.vertical_scroll_offset(value);
        self
    }

    #[must_use]
    pub fn horizontal_scroll_offset(mut self, value: f32) -> Self {
        self.inner = self.inner.horizontal_scroll_offset(value);
        self
    }

    #[must_use]
    pub fn on_hover_cursor(mut self, value: CursorIcon) -> Self {
        self.inner = self.inner.on_hover_cursor(value);
        self
    }

    #[must_use]
    pub fn on_drag_cursor(mut self, value: CursorIcon) -> Self {
        self.inner = self.inner.on_drag_cursor(value);
        self
    }

    #[must_use]
    pub fn hscroll(mut self, value: bool) -> Self {
        self.directions[0] = value;
        self.inner = self.inner.hscroll(value);
        self
    }

    #[must_use]
    pub fn vscroll(mut self, value: bool) -> Self {
        self.directions[1] = value;
        self.inner = self.inner.vscroll(value);
        self
    }

    #[must_use]
    pub fn scroll(mut self, value: impl Into<Vec2b>) -> Self {
        self.directions = value.into();
        self.inner = self.inner.scroll(self.directions);
        self
    }

    #[must_use]
    #[allow(deprecated, reason = "drop-in compatibility with egui's builder API")]
    pub fn enable_scrolling(mut self, value: bool) -> Self {
        self.inner = self.inner.enable_scrolling(value);
        self
    }

    #[must_use]
    #[allow(deprecated, reason = "drop-in compatibility with egui's builder API")]
    pub fn drag_to_scroll(mut self, value: bool) -> Self {
        self.inner = self.inner.drag_to_scroll(value);
        self
    }

    #[must_use]
    pub fn scroll_source(mut self, value: ScrollSource) -> Self {
        self.inner = self.inner.scroll_source(value);
        self
    }

    #[must_use]
    pub fn wheel_scroll_multiplier(mut self, value: Vec2) -> Self {
        self.inner = self.inner.wheel_scroll_multiplier(value);
        self
    }

    #[must_use]
    pub fn auto_shrink(mut self, value: impl Into<Vec2b>) -> Self {
        self.auto_shrink = value.into();
        self.inner = self.inner.auto_shrink(self.auto_shrink);
        self
    }

    #[must_use]
    pub fn animated(mut self, value: bool) -> Self {
        self.inner = self.inner.animated(value);
        self
    }

    #[must_use]
    pub fn stick_to_right(mut self, value: bool) -> Self {
        self.inner = self.inner.stick_to_right(value);
        self
    }

    #[must_use]
    pub fn stick_to_bottom(mut self, value: bool) -> Self {
        self.inner = self.inner.stick_to_bottom(value);
        self
    }

    pub fn show<R>(
        mut self,
        ui: &mut Ui,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> ScrollAreaOutput<R> {
        let outer_rect = self.outer_rect(ui);
        self.fit_bar_between_controls(ui);
        let output = with_scroll_visuals(ui, |ui, content_style| {
            self.inner.show(ui, |ui| {
                ui.set_style(content_style);
                add_contents(ui)
            })
        });
        decorate(
            ui,
            self.directions,
            self.visibility,
            self.auto_shrink,
            outer_rect,
            output,
        )
    }

    /// Show a large homogeneous list while only laying out its visible rows.
    pub fn show_rows<R>(
        mut self,
        ui: &mut Ui,
        row_height_sans_spacing: f32,
        total_rows: usize,
        mut add_rows: impl FnMut(&mut Ui, std::ops::Range<usize>) -> R,
    ) -> ScrollAreaOutput<R> {
        let outer_rect = self.outer_rect(ui);
        self.fit_bar_between_controls(ui);
        let output = with_scroll_visuals(ui, |ui, content_style| {
            self.inner
                .show_rows(ui, row_height_sans_spacing, total_rows, |ui, rows| {
                    ui.set_style(content_style);
                    add_rows(ui, rows)
                })
        });
        decorate(
            ui,
            self.directions,
            self.visibility,
            self.auto_shrink,
            outer_rect,
            output,
        )
    }

    /// Show contents with the current viewport in content coordinates.
    pub fn show_viewport<R>(
        mut self,
        ui: &mut Ui,
        add_contents: impl FnOnce(&mut Ui, Rect) -> R,
    ) -> ScrollAreaOutput<R> {
        let outer_rect = self.outer_rect(ui);
        self.fit_bar_between_controls(ui);
        let output = with_scroll_visuals(ui, |ui, content_style| {
            self.inner.show_viewport(ui, |ui, viewport| {
                ui.set_style(content_style);
                add_contents(ui, viewport)
            })
        });
        decorate(
            ui,
            self.directions,
            self.visibility,
            self.auto_shrink,
            outer_rect,
            output,
        )
    }

    fn outer_rect(&self, ui: &Ui) -> Rect {
        let mut bar_rect = ui.available_rect_before_wrap();
        bar_rect.max.x = bar_rect.max.x.min(bar_rect.min.x + self.max_size.x);
        bar_rect.max.y = bar_rect.max.y.min(bar_rect.min.y + self.max_size.y);
        bar_rect
    }

    fn fit_bar_between_controls(&mut self, ui: &Ui) {
        let mut bar_rect = self.outer_rect(ui);
        if self.directions[0] {
            bar_rect.min.x += END_CONTROLS;
            bar_rect.max.x -= END_CONTROLS;
        }
        if self.directions[1] {
            bar_rect.min.y += END_CONTROLS;
            bar_rect.max.y -= END_CONTROLS;
        }
        if bar_rect.is_positive() {
            let inner = std::mem::replace(&mut self.inner, egui::ScrollArea::neither());
            self.inner = inner.scroll_bar_rect(bar_rect);
        }
    }
}

// egui paints the thumb from the parent UI's stock widget visuals. Theme
// only that parent for the duration of layout, restoring the original style
// inside the content closure so buttons and editors do not inherit rail colors.
pub(crate) fn with_scroll_visuals<R>(
    ui: &mut Ui,
    show: impl FnOnce(&mut Ui, std::sync::Arc<egui::Style>) -> R,
) -> R {
    let original = ui.style().clone();
    let palette = crate::design::palette::current();
    let style = ui.style_mut();
    style.spacing.scroll.foreground_color = false;
    style.visuals.extreme_bg_color = palette.panel;
    style.visuals.widgets.inactive.bg_fill = palette.fg_faint;
    style.visuals.widgets.hovered.bg_fill = palette.fg_dim;
    style.visuals.widgets.active.bg_fill = palette.accent;
    let output = show(ui, original.clone());
    ui.set_style(original);
    output
}

fn decorate<R>(
    ui: &mut Ui,
    directions: Vec2b,
    visibility: ScrollBarVisibility,
    auto_shrink: Vec2b,
    outer_rect: Rect,
    mut output: ScrollAreaOutput<R>,
) -> ScrollAreaOutput<R> {
    let overflow = output.content_size - output.inner_rect.size();
    let visible = |axis: usize| match visibility {
        ScrollBarVisibility::AlwaysHidden => false,
        ScrollBarVisibility::AlwaysVisible => directions[axis],
        ScrollBarVisibility::VisibleWhenNeeded => directions[axis] && overflow[axis] > 0.5,
    };

    // egui returns the prepared (pre-shrink) inner_rect, but paints its thumb
    // after fitting that rectangle to the measured content. Follow that same
    // fit so narrow settings pages keep the buttons beside their thumb.
    let mut fitted_size = output.inner_rect.size();
    for axis in 0..2 {
        fitted_size[axis] = match (directions[axis], auto_shrink[axis]) {
            (true, true) => fitted_size[axis].min(output.content_size[axis]),
            (true, false) => fitted_size[axis],
            (false, true) => output.content_size[axis],
            (false, false) => fitted_size[axis].max(output.content_size[axis]),
        };
    }
    let fitted = Rect::from_min_size(output.inner_rect.min, fitted_size);
    let mut changed = false;
    if visible(1) && fitted.height() >= 4.0 * BAR_WIDTH {
        let reserved = (outer_rect.width() - output.inner_rect.width()).clamp(0.0, BAR_WIDTH);
        let right = (fitted.right() + reserved).min(ui.clip_rect().right());
        let rail = Rect::from_min_max(
            pos2(right - reserved + 1.0, outer_rect.top()),
            pos2(right, outer_rect.bottom()),
        );
        if rail.is_positive() {
            changed |= vertical_controls(
                ui,
                output.id,
                rail,
                &mut output.state.offset.y,
                overflow.y.max(0.0),
            );
        }
    }
    if visible(0) && fitted.width() >= 4.0 * BAR_WIDTH {
        let reserved = (outer_rect.height() - output.inner_rect.height()).clamp(0.0, BAR_WIDTH);
        let bottom = (fitted.bottom() + reserved).min(ui.clip_rect().bottom());
        let rail = Rect::from_min_max(
            pos2(outer_rect.left(), bottom - reserved + 1.0),
            pos2(outer_rect.right(), bottom),
        );
        if rail.is_positive() {
            changed |= horizontal_controls(
                ui,
                output.id,
                rail,
                &mut output.state.offset.x,
                overflow.x.max(0.0),
            );
        }
    }
    changed |= accessible_scrolling(ui, &mut output, directions, overflow);
    if changed {
        output.state.store(ui.ctx(), output.id);
        ui.ctx().request_repaint();
    }
    output
}

// egui's pointer drag targets are also real keyboard focus stops. Complete their
// semantics and keyboard/AT actions here, beside the shared visible controls.
fn accessible_scrolling<R>(
    ui: &mut Ui,
    output: &mut ScrollAreaOutput<R>,
    directions: Vec2b,
    overflow: Vec2,
) -> bool {
    let before = output.state.offset;
    let content = output.id.with("area");
    if let Some(response) = ui.ctx().read_response(content) {
        if response.enabled() && response.has_focus() {
            for axis in 0..2 {
                if directions[axis] {
                    keyboard_scroll(
                        ui,
                        axis,
                        &mut output.state.offset[axis],
                        overflow[axis].max(0.0),
                        output.inner_rect.size()[axis],
                    );
                }
            }
            crate::components::focus_ring_at(ui.painter(), output.inner_rect, true, 0.0);
        }
        #[cfg(feature = "accesskit")]
        if response.enabled() {
            ui.input(|input| {
                use egui::accesskit::Action;
                for (axis, back, forward) in [
                    (0, Action::ScrollLeft, Action::ScrollRight),
                    (1, Action::ScrollUp, Action::ScrollDown),
                ] {
                    if directions[axis] {
                        output.state.offset[axis] += output.inner_rect.size()[axis]
                            * (input.num_accesskit_action_requests(content, forward) as f32
                                - input.num_accesskit_action_requests(content, back) as f32);
                        output.state.offset[axis] =
                            output.state.offset[axis].clamp(0.0, overflow[axis].max(0.0));
                    }
                }
            });
        }
        #[cfg(feature = "accesskit")]
        ui.ctx().accesskit_node_builder(content, |node| {
            use egui::accesskit::Action;
            for (axis, back, forward) in [
                (0, Action::ScrollLeft, Action::ScrollRight),
                (1, Action::ScrollUp, Action::ScrollDown),
            ] {
                if response.enabled() && directions[axis] && overflow[axis] > 0.0 {
                    node.add_action(back);
                    node.add_action(forward);
                }
            }
            node.set_role(egui::accesskit::Role::ScrollView);
            node.set_label("Scrollable content");
        });
    }
    for axis in 0..2 {
        if !directions[axis] || overflow[axis] <= 0.0 {
            continue;
        }
        let id = output.id.with(axis);
        let Some(response) = ui.ctx().read_response(id) else {
            continue;
        };
        let maximum = overflow[axis].max(0.0);
        let offset = &mut output.state.offset[axis];
        if response.enabled() {
            if response.has_focus() {
                keyboard_scroll(ui, axis, offset, maximum, output.inner_rect.size()[axis]);
                crate::components::focus_ring(ui.painter(), &response, 0.0);
            }
            #[cfg(feature = "accesskit")]
            ui.input(|input| {
                use egui::accesskit::{Action, ActionData};
                *offset -= STEP * input.num_accesskit_action_requests(id, Action::Decrement) as f32;
                *offset += STEP * input.num_accesskit_action_requests(id, Action::Increment) as f32;
                for request in input.accesskit_action_requests(id, Action::SetValue) {
                    if let Some(ActionData::NumericValue(value)) = request.data {
                        if value.is_finite() {
                            *offset = value as f32;
                        }
                    }
                }
            });
        }
        *offset = offset.clamp(0.0, maximum);
        #[cfg(feature = "accesskit")]
        ui.ctx().accesskit_node_builder(id, |node| {
            use egui::accesskit::{Action, Orientation, Role};
            node.set_role(Role::ScrollBar);
            node.set_label(if axis == 0 {
                "Horizontal scrollbar"
            } else {
                "Vertical scrollbar"
            });
            node.set_orientation(if axis == 0 {
                Orientation::Horizontal
            } else {
                Orientation::Vertical
            });
            node.set_numeric_value(f64::from(*offset));
            node.set_min_numeric_value(0.0);
            node.set_max_numeric_value(f64::from(maximum));
            node.set_numeric_value_step(f64::from(STEP));
            if response.enabled() {
                node.add_action(Action::SetValue);
                if *offset > 0.0 {
                    node.add_action(Action::Decrement);
                }
                if *offset < maximum {
                    node.add_action(Action::Increment);
                }
            }
        });
    }
    output.state.offset != before
}

fn keyboard_scroll(ui: &mut Ui, axis: usize, offset: &mut f32, maximum: f32, page: f32) {
    ui.input_mut(|input| {
        let (back, forward) = if axis == 0 {
            (egui::Key::ArrowLeft, egui::Key::ArrowRight)
        } else {
            (egui::Key::ArrowUp, egui::Key::ArrowDown)
        };
        if input.consume_key(egui::Modifiers::NONE, back) {
            *offset -= STEP;
        }
        if input.consume_key(egui::Modifiers::NONE, forward) {
            *offset += STEP;
        }
        if axis == 1 {
            if input.consume_key(egui::Modifiers::NONE, egui::Key::PageUp) {
                *offset -= page;
            }
            if input.consume_key(egui::Modifiers::NONE, egui::Key::PageDown) {
                *offset += page;
            }
            if input.consume_key(egui::Modifiers::NONE, egui::Key::Home) {
                *offset = 0.0;
            }
            if input.consume_key(egui::Modifiers::NONE, egui::Key::End) {
                *offset = maximum;
            }
        }
        *offset = offset.clamp(0.0, maximum);
    });
}

fn control(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    label: &'static str,
    glyph: Glyph,
    horizontal: bool,
) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    crate::components::a11y_label(&response, label);
    let palette = crate::design::palette::current();
    let t = if response.has_focus() {
        1.0
    } else {
        crate::components::hover_t(ui, &response)
    };
    ui.painter().rect_filled(
        rect,
        0.0,
        crate::components::lerp_color(palette.panel, palette.accent_soft, t),
    );
    ui.painter().rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(1.0, palette.edge),
        egui::StrokeKind::Inside,
    );
    crate::components::focus_ring(ui.painter(), &response, 0.0);
    paint_glyph(ui, rect.shrink(5.0), glyph, palette.fg, horizontal);
    response
}

#[derive(Clone, Copy)]
enum Glyph {
    Start,
    Back,
    Forward,
    End,
}

fn paint_glyph(ui: &Ui, rect: Rect, glyph: Glyph, color: egui::Color32, horizontal: bool) {
    let p = ui.painter();
    let c = rect.center();
    let (forward, boundary) = match glyph {
        Glyph::Start => (false, true),
        Glyph::Back => (false, false),
        Glyph::Forward => (true, false),
        Glyph::End => (true, true),
    };
    let points = if horizontal && forward {
        vec![
            pos2(rect.left(), rect.top()),
            pos2(rect.right(), c.y),
            pos2(rect.left(), rect.bottom()),
        ]
    } else if horizontal {
        vec![
            pos2(rect.right(), rect.top()),
            pos2(rect.left(), c.y),
            pos2(rect.right(), rect.bottom()),
        ]
    } else if forward {
        vec![
            pos2(rect.left(), rect.top()),
            pos2(c.x, rect.bottom()),
            pos2(rect.right(), rect.top()),
        ]
    } else {
        vec![
            pos2(rect.left(), rect.bottom()),
            pos2(c.x, rect.top()),
            pos2(rect.right(), rect.bottom()),
        ]
    };
    p.add(egui::Shape::convex_polygon(
        points,
        color,
        egui::Stroke::NONE,
    ));
    if boundary {
        if horizontal {
            let x = if forward { rect.right() } else { rect.left() };
            p.line_segment(
                [pos2(x, rect.top()), pos2(x, rect.bottom())],
                egui::Stroke::new(2.0, color),
            );
        } else {
            let y = if forward { rect.bottom() } else { rect.top() };
            p.line_segment(
                [pos2(rect.left(), y), pos2(rect.right(), y)],
                egui::Stroke::new(2.0, color),
            );
        }
    }
}

fn vertical_controls(ui: &mut Ui, area_id: Id, rail: Rect, offset: &mut f32, max: f32) -> bool {
    let rect = |slot: usize| {
        Rect::from_min_size(
            pos2(rail.left(), rail.top() + slot as f32 * BAR_WIDTH),
            vec2(rail.width(), BAR_WIDTH),
        )
    };
    let bottom = |slot: usize| {
        Rect::from_min_size(
            pos2(rail.left(), rail.bottom() - (2 - slot) as f32 * BAR_WIDTH),
            vec2(rail.width(), BAR_WIDTH),
        )
    };
    // Rail geometry animates as egui reserves scrollbar width. Identity must
    // survive that movement between pointer press and release.
    let id = area_id.with("rasat-scroll-v");
    let old = *offset;
    if control(
        ui,
        rect(0),
        id.with("start"),
        "Scroll to top",
        Glyph::Start,
        false,
    )
    .clicked()
    {
        *offset = 0.0;
    }
    if control(
        ui,
        rect(1),
        id.with("back"),
        "Scroll up",
        Glyph::Back,
        false,
    )
    .clicked()
    {
        *offset -= STEP;
    }
    if control(
        ui,
        bottom(0),
        id.with("forward"),
        "Scroll down",
        Glyph::Forward,
        false,
    )
    .clicked()
    {
        *offset += STEP;
    }
    if control(
        ui,
        bottom(1),
        id.with("end"),
        "Scroll to bottom",
        Glyph::End,
        false,
    )
    .clicked()
    {
        *offset = max;
    }
    *offset = offset.clamp(0.0, max);
    *offset != old
}

fn horizontal_controls(ui: &mut Ui, area_id: Id, rail: Rect, offset: &mut f32, max: f32) -> bool {
    let rect = |slot: usize| {
        Rect::from_min_size(
            pos2(rail.left() + slot as f32 * BAR_WIDTH, rail.top()),
            vec2(BAR_WIDTH, rail.height()),
        )
    };
    let right = |slot: usize| {
        Rect::from_min_size(
            pos2(rail.right() - (2 - slot) as f32 * BAR_WIDTH, rail.top()),
            vec2(BAR_WIDTH, rail.height()),
        )
    };
    let id = area_id.with("rasat-scroll-h");
    let old = *offset;
    if control(
        ui,
        rect(0),
        id.with("start"),
        "Scroll to left edge",
        Glyph::Start,
        true,
    )
    .clicked()
    {
        *offset = 0.0;
    }
    if control(
        ui,
        rect(1),
        id.with("back"),
        "Scroll left",
        Glyph::Back,
        true,
    )
    .clicked()
    {
        *offset -= STEP;
    }
    if control(
        ui,
        right(0),
        id.with("forward"),
        "Scroll right",
        Glyph::Forward,
        true,
    )
    .clicked()
    {
        *offset += STEP;
    }
    if control(
        ui,
        right(1),
        id.with("end"),
        "Scroll to right edge",
        Glyph::End,
        true,
    )
    .clicked()
    {
        *offset = max;
    }
    *offset = offset.clamp(0.0, max);
    *offset != old
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

/// The family's one scrollbar style: non-floating and full size. It is absent while
/// content fits; when needed it reserves a real 20 pt rail flush with the outer edge,
/// where [`ScrollArea`] adds its four end controls. The app runner installs it, and so
/// does the headless test context, so tests see the scrollbars people do.
pub fn install_style(ctx: &egui::Context) {
    ctx.style_mut(|style| {
        let scroll = &mut style.spacing.scroll;
        scroll.floating = false;
        scroll.bar_width = BAR_WIDTH;
        scroll.bar_inner_margin = 0.0;
        scroll.bar_outer_margin = 0.0;
        scroll.foreground_color = false;
    });
}
