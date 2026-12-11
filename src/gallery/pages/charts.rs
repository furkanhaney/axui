use egui::Ui;

use crate::components as kit;
use crate::components::chart::{ChartSpec, Series};
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "charts",
    title: "Charts",
    group: Group::Data,
    icon: Icon::Pulse,
    summary: "Time-series charts on one shared grid: opaque stacked bands or plain \
              overlaid lines, with nice axes. Use them for usage over time; the caller \
              supplies the samples, the x-axis wording and any hover readout.",
    api: &[
        "components::chart::lines",
        "components::chart::stacked_area",
        "components::chart::series_color",
        "components::chart::Series",
        "components::chart::ChartSpec",
        "components::chart::ChartResponse",
        "components::chart::Mode",
        "components::chart::SAMPLES",
    ],
    accessibility: &[
        "The whole chart has one accessible name, taken from `accessible_name`; series are not announced individually.",
        "The chart draws no hover cursor; `hovered_sample`, `hovered_series` and `hovered_value` let the caller write a readout.",
        "`series_color` is stable per id, so a series keeps its colour across charts and frames.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "lines",
            title: "Lines",
            about: "One polyline per series, sharing one y scale.",
            run: lines,
        },
        Example {
            id: "stacked",
            title: "Stacked area",
            about: "Opaque bands stacked in series order, with a caption.",
            run: stacked,
        },
        Example {
            id: "hover",
            title: "Hover readout",
            about: "The response names the band under the pointer; the words are the caller's.",
            run: hover,
        },
        Example {
            id: "colors",
            title: "Series colors",
            about: "`series_color` gives the same hue to the same id, for legends.",
            run: colors,
        },
    ],
    source: include_str!("charts.rs"),
};

fn wave(phase: f64, scale: f64) -> Vec<(f64, f64)> {
    (0..=24)
        .map(|i| {
            let x = f64::from(i);
            (x, scale * (1.5 + (x / 3.0 + phase).sin()))
        })
        .collect()
}

// example: lines
fn lines(ui: &mut Ui, _state: &mut State) {
    let cpu = wave(0.0, 20.0);
    let disk = wave(2.0, 12.0);
    let spec = ChartSpec {
        series: &[
            Series {
                id: "cpu",
                samples: &cpu,
            },
            Series {
                id: "disk",
                samples: &disk,
            },
        ],
        x_label: &|x| format!("{x:.0}h"),
        caption: None,
        accessible_name: "CPU and disk load over a day",
        compact: false,
    };
    kit::chart::lines(ui, 180.0, &spec);
}
// end

// example: stacked
fn stacked(ui: &mut Ui, _state: &mut State) {
    let user = wave(0.0, 10.0);
    let system = wave(1.0, 6.0);
    let io = wave(3.0, 4.0);
    let spec = ChartSpec {
        series: &[
            Series {
                id: "user",
                samples: &user,
            },
            Series {
                id: "system",
                samples: &system,
            },
            Series {
                id: "io",
                samples: &io,
            },
        ],
        x_label: &|x| format!("{x:.0}h"),
        caption: Some("3 series"),
        accessible_name: "CPU time by kind over a day",
        compact: false,
    };
    kit::chart::stacked_area(ui, 180.0, &spec);
}
// end

// example: hover
fn hover(ui: &mut Ui, _state: &mut State) {
    let user = wave(0.0, 10.0);
    let system = wave(1.0, 6.0);
    let spec = ChartSpec {
        series: &[
            Series {
                id: "user",
                samples: &user,
            },
            Series {
                id: "system",
                samples: &system,
            },
        ],
        x_label: &|x| format!("{x:.0}h"),
        caption: None,
        accessible_name: "CPU time by kind",
        compact: true,
    };
    let out = kit::chart::stacked_area(ui, 140.0, &spec);
    let readout = match (out.hovered_series, out.hovered_value) {
        (Some(i), Some(v)) => format!("{}: {v:.1}", spec.series[i].id),
        _ => "Point at a band".to_owned(),
    };
    ui.label(readout);
}
// end

// example: colors
fn colors(ui: &mut Ui, _state: &mut State) {
    ui.horizontal(|ui| {
        for id in ["cpu", "disk", "network", "memory"] {
            ui.label(egui::RichText::new("\u{25A0}").color(kit::chart::series_color(id)));
            ui.label(id);
        }
    });
}
// end
