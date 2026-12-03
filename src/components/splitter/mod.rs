//! Pointer-faithful boundaries for columns and split panes.
//!
//! A splitter is a boundary, not a pair of independently resizing regions. While the primary
//! pointer is held, the boundary's displacement equals the pointer's displacement exactly,
//! subject only to the caller's declared limits. The one-point visible rule has a wider hit
//! corridor, but no animation or hidden detent can alter its geometry.

use std::hash::Hash;

use egui::{CursorIcon, Pos2, Rangef, Rect, Response, Sense, Stroke, Ui, Vec2, WidgetInfo};

/// The direction in which the boundary moves.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SplitterAxis {
    /// Move on x; paint a vertical boundary.
    Horizontal,
    /// Move on y; paint a horizontal boundary.
    Vertical,
}

impl SplitterAxis {
    fn delta(self, delta: Vec2) -> f32 {
        match self {
            Self::Horizontal => delta.x,
            Self::Vertical => delta.y,
        }
    }

    fn line(self, coordinate: f32, span: Rangef) -> [Pos2; 2] {
        match self {
            Self::Horizontal => [
                Pos2::new(coordinate, span.min),
                Pos2::new(coordinate, span.max),
            ],
            Self::Vertical => [
                Pos2::new(span.min, coordinate),
                Pos2::new(span.max, coordinate),
            ],
        }
    }

    fn cursor(self) -> CursorIcon {
        match self {
            Self::Horizontal => CursorIcon::ResizeHorizontal,
            Self::Vertical => CursorIcon::ResizeVertical,
        }
    }

    fn hit_rect(self, coordinate: f32, span: Rangef) -> Rect {
        let [first, last] = self.line(coordinate, span);
        Rect::from_two_pos(first, last).expand2(match self {
            Self::Horizontal => Vec2::new(SPLITTER_HIT_WIDTH / 2.0, 0.0),
            Self::Vertical => Vec2::new(0.0, SPLITTER_HIT_WIDTH / 2.0),
        })
    }
}

/// The full pointer target around a one-point splitter rule.
pub const SPLITTER_HIT_WIDTH: f32 = 12.0;

const RESTING_RULE_WIDTH: f32 = 1.0;
const ACTIVE_RULE_WIDTH: f32 = 2.0;

/// Geometry and constraints for one splitter.
///
/// `position` passed to [`Self::show`] is measured from `origin`, along the chosen
/// [`SplitterAxis`]. This
/// keeps caller state independent of screen position: a column persists its width, while a pane
/// persists its leading extent. `span` is in screen coordinates on the perpendicular axis.
#[derive(Clone, Copy, Debug)]
pub struct Splitter {
    axis: SplitterAxis,
    origin: f32,
    span: Rangef,
    limits: Rangef,
}

impl Splitter {
    /// Define a splitter whose persisted position is relative to `origin`.
    pub fn new(
        axis: SplitterAxis,
        origin: f32,
        span: impl Into<Rangef>,
        limits: impl Into<Rangef>,
    ) -> Self {
        Self {
            axis,
            origin,
            span: span.into().as_positive(),
            limits: limits.into().as_positive(),
        }
    }

    /// Paint and interact with the boundary immediately.
    ///
    /// `id_salt` must remain stable across frames. `accessible_label` names the boundary as a
    /// slider in the accessibility tree. Pointer motion is derived from egui's cumulative drag
    /// displacement, never accumulated frame deltas. At a limit the cumulative drag anchor is
    /// rebased to the constrained boundary; reversing by one point therefore moves the boundary
    /// back by exactly one point, including after an arbitrarily large overshoot.
    ///
    /// This convenience paints on the current layer before returning. If opaque child content is
    /// painted later on that layer, use [`Self::interact`] and
    /// [`DeferredSplitterResponse::paint`] instead so the updated geometry is available
    /// immediately while the rule is appended after the child paint.
    pub fn show(
        self,
        ui: &mut Ui,
        id_salt: impl Hash,
        accessible_label: &str,
        position: &mut f32,
    ) -> SplitterResponse {
        self.interact(ui, id_salt, accessible_label, position)
            .paint(ui)
    }

    /// Interact with the boundary now and defer only its rule paint.
    ///
    /// Geometry, bounds, drag state, cursor, accessibility, and `position` updates are identical
    /// to [`Self::show`]. The returned response owns the final rule geometry for this frame. Paint
    /// opaque children using the updated `position`, then consume the response with
    /// [`DeferredSplitterResponse::paint`].
    pub fn interact(
        self,
        ui: &mut Ui,
        id_salt: impl Hash,
        accessible_label: &str,
        position: &mut f32,
    ) -> DeferredSplitterResponse {
        let Self {
            axis,
            origin,
            span,
            limits,
        } = self;
        debug_assert!(origin.is_finite(), "splitter origin must be finite");
        debug_assert!(span.min.is_finite() && span.max.is_finite());
        debug_assert!(limits.min.is_finite() && limits.max.is_finite());

        let before = *position;
        *position = bounded_position(*position, limits);

        let id = ui.make_persistent_id(id_salt);
        let coordinate = origin + *position;
        let hit_rect = axis.hit_rect(coordinate, span);
        // Splitters are composed over child panes that commonly register a full-surface
        // click/drag response after this call. On one shared layer egui gives that later,
        // larger response the pointer, making the visible boundary impossible to grab.
        // Keep the narrow corridor in a dedicated layer at the parent's order: it stays
        // below menus/tooltips, but above later sibling content in the same surface.
        let interaction_layer =
            egui::LayerId::new(ui.layer_id().order, id.with("splitter-interaction-layer"));
        ui.ctx().move_to_top(interaction_layer);
        let mut response = ui
            .scope_builder(egui::UiBuilder::new().layer_id(interaction_layer), |ui| {
                ui.interact(hit_rect, id, Sense::drag())
            })
            .inner
            .on_hover_and_drag_cursor(axis.cursor());
        let drag_state_id = id.with("splitter-drag-state");

        if response.drag_started() {
            ui.ctx()
                .data_mut(|data| data.insert_temp(drag_state_id, DragState::new(*position)));
        }
        if let Some(total) = response.total_drag_delta() {
            let mut drag_state = ui
                .ctx()
                .data(|data| data.get_temp::<DragState>(drag_state_id))
                .unwrap_or_else(|| DragState::new(*position));
            let total = axis.delta(total);
            let unconstrained = drag_state.anchor + total;
            *position = bounded_position(unconstrained, limits);

            if *position != unconstrained {
                drag_state.anchor = *position - total;
                ui.ctx()
                    .data_mut(|data| data.insert_temp(drag_state_id, drag_state));
            }
        }
        if response.drag_stopped() {
            ui.ctx()
                .data_mut(|data| data.remove::<DragState>(drag_state_id));
        }

        // WCAG 2.2 SC 4.1.2: a slider-role component must expose a complete numeric range
        // and the AccessKit action that can set it — dragging alone left this splitter a
        // slider with a value and neither, so `wcag_4_1_2_faults` (and every Files, Sudoku,
        // and Calculator surface that carries one) failed on it. `Increment`/`Decrement`
        // move by a point, the same step keyboard drag has no equivalent for; `SetValue`
        // accepts an absolute target exactly like `kit::slider`'s does.
        #[cfg(feature = "accesskit")]
        ui.input(|input| {
            use egui::accesskit::{Action, ActionData};
            for _ in 0..input.num_accesskit_action_requests(id, Action::Decrement) {
                *position = bounded_position(*position - 1.0, limits);
            }
            for _ in 0..input.num_accesskit_action_requests(id, Action::Increment) {
                *position = bounded_position(*position + 1.0, limits);
            }
            for request in input.accesskit_action_requests(id, Action::SetValue) {
                if let Some(ActionData::NumericValue(value)) = request.data {
                    *position = bounded_position(value as f32, limits);
                }
            }
        });

        let changed = before != *position;
        if changed {
            response.mark_changed();
        }
        response.widget_info(|| {
            WidgetInfo::slider(ui.is_enabled(), f64::from(*position), accessible_label)
        });
        #[cfg(feature = "accesskit")]
        ui.ctx().accesskit_node_builder(id, |node| {
            use egui::accesskit::Action;
            node.set_min_numeric_value(f64::from(limits.min));
            node.set_max_numeric_value(f64::from(limits.max));
            node.add_action(Action::SetValue);
            if *position > limits.min {
                node.add_action(Action::Decrement);
            }
            if *position < limits.max {
                node.add_action(Action::Increment);
            }
        });

        let palette = crate::design::palette::current();
        let active = response.is_pointer_button_down_on();
        let (ink, width) = if active {
            (palette.accent, ACTIVE_RULE_WIDTH)
        } else if response.hovered() {
            (palette.fg_faint, RESTING_RULE_WIDTH)
        } else {
            (palette.edge, RESTING_RULE_WIDTH)
        };
        let painted_coordinate = origin + *position;

        DeferredSplitterResponse {
            response,
            position: *position,
            changed,
            paint: SplitterPaint {
                points: axis.line(painted_coordinate, span),
                stroke: Stroke::new(width, ink),
            },
        }
    }
}

/// What one splitter did this frame.
#[derive(Clone, Debug)]
pub struct SplitterResponse {
    /// egui's complete interaction response, including focus and drag lifecycle.
    pub response: Response,
    /// The bounded caller-relative position painted this frame.
    pub position: f32,
    /// Whether clamping or interaction changed `position` this frame.
    pub changed: bool,
}

/// A fully resolved splitter interaction whose rule has not been painted yet.
///
/// Its public interaction fields mirror [`SplitterResponse`]. Calling [`Self::paint`] consumes
/// this deferred value and returns the established immediate response type, so the normal path
/// cannot accidentally paint the same rule twice.
#[derive(Debug)]
pub struct DeferredSplitterResponse {
    /// egui's complete interaction response, including focus and drag lifecycle.
    pub response: Response,
    /// The bounded caller-relative position to paint this frame.
    pub position: f32,
    /// Whether clamping or interaction changed `position` this frame.
    pub changed: bool,
    paint: SplitterPaint,
}

impl DeferredSplitterResponse {
    /// Paint a deferred splitter rule after any opaque child content.
    ///
    /// Interaction and geometry were already resolved by [`Splitter::interact`]. This consumes the
    /// deferred value, appends the final rule to the current painter layer, and returns the
    /// established response type with no second paint operation.
    pub fn paint(self, ui: &Ui) -> SplitterResponse {
        let Self {
            response,
            position,
            changed,
            paint,
        } = self;
        ui.painter().line_segment(paint.points, paint.stroke);
        SplitterResponse {
            response,
            position,
            changed,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct SplitterPaint {
    points: [Pos2; 2],
    stroke: Stroke,
}

#[derive(Clone, Copy)]
struct DragState {
    anchor: f32,
}

impl DragState {
    fn new(position: f32) -> Self {
        Self { anchor: position }
    }
}

fn bounded_position(position: f32, limits: Rangef) -> f32 {
    if position.is_nan() {
        limits.min
    } else {
        limits.clamp(position)
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
