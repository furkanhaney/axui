use crate::app::hosted::Ui;
use crate::design::icons::Icon;
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "sliders",
    title: "Sliders and numbers",
    group: Group::Inputs,
    icon: Icon::Gauge,
    summary: "A slider for a value in a range, stops when only some values \
              exist, and a number field when the exact figure matters more than the feel. \
              Each writes to your value and answers whether it changed.",
    api: &[
        "Ui::amount",
        "Ui::amount_once",
        "Ui::amount_live",
        "app::hosted::Slid",
        "Ui::position",
        "Ui::slider",
        "Ui::stops",
        "Ui::number",
        "Ui::quantity",
        "Ui::quantity_as",
        "Ui::quantity_alone",
        "app::hosted::Wording",
    ],
    egui: &[
        "components::slider",
        "components::stepped_slider",
        "components::inputs::number_field",
        "components::inputs::NumberField",
    ],
    accessibility: &[
        "Arrows step, Home and End take the ends; the value is announced as you word it.",
        "A slider with stops says every one, even where labels thin out to fit.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "amount",
            title: "An amount",
            about: "`amount_once` answers only when it is let go, and `amount_live` says when \
                    that was.",
            run: Part(amount),
        },
        Example {
            id: "stops",
            title: "Stops",
            about: "Only these values exist; the answer is the newly chosen one.",
            run: Part(stops),
        },
        Example {
            id: "position",
            title: "A place in time",
            about: "Continuous, and worded by the page.",
            run: Part(position),
        },
        Example {
            id: "number",
            title: "Numbers",
            about: "Drag or type. The ends hold what is entered, never a value that was \
                    already there.",
            run: Part(number),
        },
    ],
    source: include_str!("sliders.rs"),
};

// example: amount
fn amount(ui: &mut Ui<'_>, state: &mut State) {
    let volume = state.whole("volume", 40);
    ui.amount("Volume", volume, 0..=100, 1, |v| format!("{v}%"));
}
// end

// example: stops
fn stops(ui: &mut Ui<'_>, state: &mut State) {
    let speed = state.count("speed", 1);
    let steps = [(0.5, "½×"), (1.0, "1×"), (1.5, "1½×"), (2.0, "2×")];
    if let Some(chosen) = ui.stops("Playback speed", &steps, *speed) {
        *speed = chosen;
    }
}
// end

// example: position
fn position(ui: &mut Ui<'_>, state: &mut State) {
    let at = state.number("position", 75.0);
    ui.position("Time", at, 240.0, |s| {
        format!("{}:{:02}", s as u32 / 60, s as u32 % 60)
    });
}
// end

// example: number
fn number(ui: &mut Ui<'_>, state: &mut State) {
    ui.number("Copies", state.whole("copies", 1), 1..=99, "");
    ui.quantity("Width", state.number("wide", 1.5), 0.0..=10.0, 0.1, "m");
}
// end
