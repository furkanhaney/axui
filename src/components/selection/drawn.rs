//! What of `selection` is drawn with egui, for apps written to egui itself.
use super::*;
use egui::{Pos2, Rect, Vec2};

/// A live rectangle select, from press on empty background to release.
///
/// The lifecycle a surface drives, per frame:
/// 1. On a primary `drag_started` over empty background: [`Marquee::begin`]
///    with the press position and the base selection (the standing selection
///    under Ctrl, else empty).
/// 2. At the top of the frame: [`Marquee::begin_frame`].
/// 3. As each row/tile paints: [`Marquee::hit_test`] with its rect and id.
/// 4. After the listing: [`Marquee::paint`], then set the selection to
///    [`Marquee::target`] — via [`SelectionCommand::SetTo`] — whenever it
///    differs from what stands. Drop the marquee on `drag_stopped`, and when
///    no primary button is down (the pointer can evaporate on focus loss).
/// 5. If the listing scrolls (a `ScrollArea`): feed [`autoscroll_velocity`] of
///    the pointer against the viewport into `ui.scroll_with_delta` so dragging
///    past the edge reaches offscreen rows, and report however far the content
///    actually moved — autoscroll or wheel — via [`Marquee::shift_origin`], so
///    the rectangle stays pinned to the rows it was pressed on, not the glass.
///
/// Because the selection is re-set to `base ∪ covered` every frame, shrinking
/// the rectangle releases rows exactly; nothing accumulates.
#[derive(Clone, Debug)]
pub struct Marquee<Id: Copy + Ord> {
    pub(super) origin: Pos2,
    pub(super) base: BTreeSet<Id>,
    pub(super) hits: Vec<Id>,
}

impl<Id: Copy + Ord> Marquee<Id> {
    /// Opens a marquee at the press position. `base` is what a growing
    /// rectangle adds to — pass the standing selection for Ctrl-additive
    /// behavior, or empty to select the rectangle alone.
    #[must_use]
    pub fn begin(origin: Pos2, base: BTreeSet<Id>) -> Self {
        Self {
            origin,
            base,
            hits: Vec::new(),
        }
    }

    /// Clears this frame's covered set; call before the listing paints.
    pub fn begin_frame(&mut self) {
        self.hits.clear();
    }

    /// Content scrolled under the held rectangle: move the press origin with
    /// it. `delta` is how far the content moved on screen (scrolling down
    /// carries content up, so the origin's y falls). Without this the origin
    /// is pinned to the glass and autoscroll silently re-selects whatever
    /// scrolls under the stale corner.
    pub fn shift_origin(&mut self, delta: Vec2) {
        self.origin += delta;
    }

    /// The rectangle in screen space this frame, if the pointer has a position.
    #[must_use]
    pub fn rect(&self, ui: &egui::Ui) -> Option<Rect> {
        let pointer = ui.input(|input| input.pointer.latest_pos())?;
        Some(self.rect_to(pointer))
    }

    /// The rectangle spanned to an explicit pointer position — the pure half of
    /// [`Marquee::rect`].
    #[must_use]
    pub fn rect_to(&self, pointer: Pos2) -> Rect {
        Rect::from_two_pos(self.origin, pointer)
    }

    /// Called by each widget as it paints: records `id` as covered when the
    /// live rectangle intersects `widget`. Hit-testing at paint time is what
    /// makes list and grid one code path and bounds the work to the
    /// virtualized window.
    pub fn hit_test(&mut self, ui: &egui::Ui, widget: Rect, id: Id) {
        if let Some(rect) = self.rect(ui) {
            if rect.intersects(widget) {
                self.hits.push(id);
            }
        }
    }

    /// Paints the rectangle — accent wash and accent edge — clipped to the
    /// surface, over whatever already painted.
    pub fn paint(&self, ui: &egui::Ui, clip: Rect) {
        let Some(rect) = self.rect(ui) else { return };
        let palette = crate::design::palette::current();
        let painter = ui.painter().with_clip_rect(clip);
        painter.rect_filled(rect, 0.0, palette.accent_soft.gamma_multiply(0.5));
        painter.rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(1.0, palette.accent),
            egui::StrokeKind::Inside,
        );
    }

    /// The selection the rectangle asks for: `base ∪ covered`, filtered through
    /// `visible_order` so the result is in presentation order.
    #[must_use]
    pub fn target(&self, visible_order: impl IntoIterator<Item = Id>) -> Vec<Id> {
        let covered: BTreeSet<Id> = self
            .base
            .iter()
            .copied()
            .chain(self.hits.iter().copied())
            .collect();
        visible_order
            .into_iter()
            .filter(|id| covered.contains(id))
            .collect()
    }
}

/// Scroll velocity a surface should apply while a marquee's pointer sits
/// outside its viewport, in points per second — zero inside, ramping with the
/// distance past the edge and capped so a wild fling stays steerable.
///
/// Per frame: `ui.scroll_with_delta(-autoscroll_velocity(pointer, viewport) * dt)`
/// (a pointer below the viewport must carry content up), then hand the
/// offset change to [`Marquee::shift_origin`]. Request a repaint while the
///   velocity is nonzero — the pointer holding still past the edge produces no
///   events, and the scroll must continue anyway.
#[must_use]
pub fn autoscroll_velocity(pointer: Pos2, viewport: Rect) -> Vec2 {
    fn overshoot(position: f32, min: f32, max: f32) -> f32 {
        if position < min {
            position - min
        } else if position > max {
            position - max
        } else {
            0.0
        }
    }
    Vec2::new(
        overshoot(pointer.x, viewport.min.x, viewport.max.x),
        overshoot(pointer.y, viewport.min.y, viewport.max.y),
    )
    .clamp(
        Vec2::splat(-AUTOSCROLL_REACH),
        Vec2::splat(AUTOSCROLL_REACH),
    ) * AUTOSCROLL_RATE
}

/// Overshoot beyond which autoscroll stops getting faster, in points.
pub(super) const AUTOSCROLL_REACH: f32 = 48.0;
/// Scroll speed per point of overshoot, per second.
pub(super) const AUTOSCROLL_RATE: f32 = 12.0;
