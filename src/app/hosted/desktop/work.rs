//! A picture that is worked on.
use super::{target, wheel as turn};
use crate::app::hosted::{Button, Pull, Work};
use crate::surface::{Point, Rect};
use egui::{PointerButton, Pos2, Sense};

const BUTTONS: [(PointerButton, Button); 3] = [
    (PointerButton::Primary, Button::Primary),
    (PointerButton::Middle, Button::Middle),
    (PointerButton::Secondary, Button::Secondary),
];
/// How far a press may go and still be a click. How long it lasts does not
/// matter: the toolkit would make a slow click a drag.
const FAR: f32 = 6.0;

/// The press under way, which the first button to go down keeps.
#[derive(Clone, Copy)]
struct Press {
    button: (PointerButton, Button),
    from: Pos2,
    far: bool,
    /// Since when a finger is on it, if it is one.
    touched: Option<f64>,
}

pub fn target(ui: &mut egui::Ui, rect: Rect, name: &str) -> Work {
    let resp = target::claim(ui, rect, name, Sense::click_and_drag());
    let own = resp.id.with("press");
    if !ui.is_enabled() {
        ui.data_mut(|data| data.remove::<Press>(own));
        return Work::default();
    }
    let point = |p: Pos2| Point::new(p.x, p.y);
    let pointer = ui.input(|i| i.pointer.clone());
    let (wheel, zoom) = ui.input(|i| (i.raw_scroll_delta.y, i.zoom_delta()));
    let (now, touches) = ui.input(|i| (i.time, i.any_touches()));
    let long = ui
        .ctx()
        .options(|options| options.input_options.max_click_duration);
    let at = pointer.interact_pos();
    let on = resp.is_pointer_button_down_on();
    let down = |(raw, _): &&(PointerButton, Button)| {
        pointer.button_pressed(*raw) && (on || resp.clicked_by(*raw))
    };
    let pressed = BUTTONS.iter().find(down).copied();
    let pressed = pressed.zip(pointer.press_origin().or(at));

    let kept = ui.data(|data| data.get_temp::<Press>(own));
    let anew = || {
        pressed.map(|(button, from)| Press {
            button,
            from,
            far: false,
            touched: touches.then_some(now),
        })
    };
    let press = kept.or_else(anew).zip(at).and_then(|(press, at)| {
        let raw = press.button.0;
        let let_go = pointer.button_released(raw);
        // It ends unheard when the window loses the keyboard.
        let held = let_go || pointer.button_down(raw);
        let far = press.far || press.from.distance(at) > FAR;
        held.then_some((Press { far, ..press }, at, far && !press.far, let_go))
    });
    // A finger that stays put is the secondary button, and is then done.
    let stayed = |&(press, ..): &(Press, Pos2, bool, bool)| {
        !press.far && press.touched.is_some_and(|since| now - since > long)
    };
    let (long, press) = (press.filter(stayed), press.filter(|press| !stayed(press)));
    ui.data_mut(|data| match press {
        Some((press, _, _, false)) => data.insert_temp(own, press),
        _ => data.remove::<Press>(own),
    });

    let pull = press.filter(|(press, ..)| press.far);
    let pull = pull.map(|(press, at, began, let_go)| {
        let moved = if began {
            at - press.from
        } else {
            pointer.delta()
        };
        Pull {
            button: press.button.1,
            from: point(press.from),
            at: point(at),
            moved: (moved.x, moved.y),
            began,
            let_go,
        }
    });
    let clicked = press
        .filter(|(press, _, _, let_go)| *let_go && !press.far && resp.contains_pointer())
        .map(|(press, ..)| (press.button.1, point(press.from)));
    let long = long.filter(|_| resp.contains_pointer());
    let clicked = long.map_or(clicked, |(press, ..)| {
        Some((Button::Secondary, point(press.from)))
    });
    let hover = resp.hover_pos().map(point);
    let zoom = hover.map_or(1.0, |_| zoom);
    if hover.is_some() {
        turn::take(ui.ctx());
    }
    Work {
        hover,
        pressed: pressed.map(|((_, button), at)| (button, point(at))),
        held: press
            .filter(|(.., let_go)| !let_go)
            .map(|(press, at, ..)| (press.button.1, point(at))),
        clicked,
        double_clicked: clicked.is_some() && resp.double_clicked(),
        pull,
        wheel: hover.filter(|_| zoom == 1.0).map_or(0.0, |_| wheel),
        zoom,
    }
}
