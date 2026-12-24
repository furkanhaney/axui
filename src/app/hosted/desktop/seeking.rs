//! A slider along cells the page paints.
use super::{logical, Painting};
use crate::app::hosted::backend::Seek;
use crate::components;
use crate::design::geometry::Radius;
use crate::surface::{Canvas, Rect};
use egui::{EventFilter, Key, Modifiers, Sense, Vec2};

/// What the arrows, Home and End make of the cell `at`.
fn typed(input: &mut egui::InputState, at: usize, last: usize) -> usize {
    let mut count = |key| input.count_and_consume_key(Modifiers::NONE, key);
    let back = count(Key::ArrowLeft) + count(Key::ArrowDown);
    let on = count(Key::ArrowRight) + count(Key::ArrowUp);
    let (home, end) = (count(Key::Home) > 0, count(Key::End) > 0);
    match (home, end) {
        (_, true) => last,
        (true, false) => 0,
        (false, false) => (at + on).saturating_sub(back).min(last),
    }
}

/// What a screen reader asked of it, which counts from 1.
#[cfg(feature = "accesskit")]
fn asked(input: &egui::InputState, id: egui::Id, at: usize, last: usize) -> usize {
    use egui::accesskit::{Action, ActionData};
    let on = input.num_accesskit_action_requests(id, Action::Increment);
    let back = input.num_accesskit_action_requests(id, Action::Decrement);
    let mut next = (at + on).saturating_sub(back).min(last);
    for request in input.accesskit_action_requests(id, Action::SetValue) {
        if let Some(ActionData::NumericValue(value)) = request.data {
            next = (value.round() - 1.0).clamp(0.0, last as f64) as usize;
        }
    }
    next
}

pub fn seek_bar(
    ui: &mut egui::Ui,
    seek: &Seek<'_>,
    paint: &mut dyn FnMut(&mut dyn Canvas, Rect, usize),
) -> Option<usize> {
    let size = Vec2::new(ui.available_width(), seek.height);
    let Some(last) = seek.of.checked_sub(1) else {
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        paint(&mut Painting(p), logical(rect), 0);
        return None;
    };
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let room = logical(rect);
    let mut next = seek.at;
    if resp.clicked() || resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            next = seek.under(pos.x, room);
        }
    }
    if resp.has_focus() {
        let filter = EventFilter {
            horizontal_arrows: true,
            vertical_arrows: true,
            ..Default::default()
        };
        ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, filter));
        next = ui.input_mut(|input| typed(input, next, last));
    }
    #[cfg(feature = "accesskit")]
    {
        next = ui.input(|input| asked(input, resp.id, next, last));
    }

    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    paint(&mut Painting(p), room, next);
    components::focus_ring(ui.painter(), &resp, Radius::Inset);
    components::a11y_slider(&resp, seek.name, next as f64 + 1.0);
    components::told::a11y_value(&resp, &(seek.shown)(next));
    #[cfg(feature = "accesskit")]
    ui.ctx().accesskit_node_builder(resp.id, |node| {
        use egui::accesskit::Action;
        node.set_min_numeric_value(1.0);
        node.set_max_numeric_value(seek.of as f64);
        node.set_numeric_value_step(1.0);
        node.add_action(Action::SetValue);
        if next > 0 {
            node.add_action(Action::Decrement);
        }
        if next < last {
            node.add_action(Action::Increment);
        }
    });
    if let Some(at) = resp.hover_pos() {
        let tip = (seek.shown)(seek.under(at.x, room));
        resp.on_hover_text(tip);
    }
    (next != seek.at).then_some(next)
}
