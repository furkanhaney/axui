use egui::Ui;

use crate::components as kit;
use crate::components::dial::Dial;
use crate::design::geometry::Scale;
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "dials",
    title: "Dials",
    group: Group::Data,
    icon: Icon::Cpu,
    summary: "A ring gauge cell: label, arc, reading and bound laid out as one unit. \
              Use it for a measurement against a ceiling, such as CPU or memory.",
    api: &[
        "components::dial::dial",
        "components::dial::Dial",
        "components::dial::DIAMETER",
        "components::dial::STROKE",
    ],
    accessibility: &[
        "The accessible name starts from `label`, or `accessible_label` when the visible text is not the whole name.",
        "A missing reading paints an em dash, never a zero.",
        "The arc turns to danger ink above 90%, so colour is not the only signal: the number is always painted.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "basic",
            title: "A reading",
            about: "Label, live value and its bound.",
            run: basic,
        },
        Example {
            id: "row",
            title: "A row of dials",
            about: "Each dial takes an equal share of the width; `reserve_capacity_band` keeps rings aligned.",
            run: row,
        },
        Example {
            id: "empty",
            title: "No reading",
            about: "`fraction: None` paints the bare track and a dash.",
            run: empty,
        },
        Example {
            id: "sizes",
            title: "Sizes",
            about: "`Scale` grows the ring and its stroke together.",
            run: sizes,
        },
    ],
    source: include_str!("dials.rs"),
};

// example: basic
fn basic(ui: &mut Ui, _state: &mut State) {
    kit::dial::dial(
        ui,
        140.0,
        &Dial {
            label: Some("CPU"),
            accessible_label: None,
            primary: "42%",
            capacity: Some("of 8 cores"),
            fraction: Some(0.42),
            reserve_capacity_band: false,
            size: Scale::M,
        },
    );
}
// end

// example: row
fn row(ui: &mut Ui, _state: &mut State) {
    let readings = [
        ("CPU", "42%", Some("of 8 cores"), 0.42),
        ("Memory", "95%", Some("of 16 GB"), 0.95),
        ("Swap", "3%", None, 0.03),
    ];
    ui.columns(readings.len(), |columns| {
        for (ui, (label, primary, capacity, fraction)) in columns.iter_mut().zip(readings) {
            kit::dial::dial(
                ui,
                140.0,
                &Dial {
                    label: Some(label),
                    accessible_label: None,
                    primary,
                    capacity,
                    fraction: Some(fraction),
                    reserve_capacity_band: true,
                    size: Scale::M,
                },
            );
        }
    });
}
// end

// example: empty
fn empty(ui: &mut Ui, _state: &mut State) {
    kit::dial::dial(
        ui,
        140.0,
        &Dial {
            label: Some("GPU"),
            accessible_label: Some("GPU load, unavailable"),
            primary: "0%",
            capacity: None,
            fraction: None,
            reserve_capacity_band: false,
            size: Scale::M,
        },
    );
}
// end

// example: sizes
fn sizes(ui: &mut Ui, _state: &mut State) {
    ui.columns(3, |columns| {
        for (ui, (size, height)) in
            columns
                .iter_mut()
                .zip([(Scale::M, 140.0), (Scale::L, 170.0), (Scale::Xl, 210.0)])
        {
            kit::dial::dial(
                ui,
                height,
                &Dial {
                    label: Some("Disk"),
                    accessible_label: None,
                    primary: "60%",
                    capacity: Some("of 1 TB"),
                    fraction: Some(0.6),
                    reserve_capacity_band: false,
                    size,
                },
            );
        }
    });
}
// end
