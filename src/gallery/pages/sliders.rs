use egui::Ui;

use crate::components as kit;
use crate::components::inputs::number_field;
use crate::components::labels::A11y;
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "sliders",
    title: "Sliders and numbers",
    group: Group::Inputs,
    icon: Icon::Gauge,
    summary: "A slider for a value in a range, a stepped slider when only some values \
              exist, and a number field when the exact figure matters more than the feel.",
    api: &[
        "components::slider",
        "components::stepped_slider",
        "components::inputs::number_field",
        "components::inputs::NumberField",
    ],
    accessibility: &[
        "Arrows step, Home and End take the ends; the value is announced with its unit.",
        "A stepped slider exposes every stop, even when labels thin out to fit.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "continuous",
            title: "Slider",
            about: "Read `changed()` for live feedback, `drag_stopped()` for the commit.",
            run: continuous,
        },
        Example {
            id: "stepped",
            title: "Stepped slider",
            about: "Only these values exist; returns the newly chosen stop.",
            run: stepped,
        },
        Example {
            id: "number",
            title: "Number field",
            about: "Drag or type; bounds apply to edits, never to an imported value.",
            run: number,
        },
    ],
    source: include_str!("sliders.rs"),
};

// example: continuous
fn continuous(ui: &mut Ui, state: &mut State) {
    let volume = state.number("volume", 40.0);
    kit::slider(ui, A11y("Volume"), volume, 0.0..=100.0, "%");
}
// end

// example: stepped
fn stepped(ui: &mut Ui, state: &mut State) {
    let speed = state.pick("speed");
    let steps = [(0.5, "½×"), (1.0, "1×"), (1.5, "1½×"), (2.0, "2×")];
    if let Some(chosen) = kit::stepped_slider(ui, "Playback speed", &steps, *speed) {
        *speed = chosen;
    }
}
// end

// example: number
fn number(ui: &mut Ui, state: &mut State) {
    let width = state.number("width", 1.5);
    number_field(width, A11y("Width"))
        .unit("m")
        .range(0.0..=10.0)
        .show(ui);
}
// end
