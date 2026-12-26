use crate::app::hosted::Ui;
use crate::components::chart::{ChartSpec, Series};
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};
use crate::surface::{Ink, Role};

pub(super) const PAGE: Page = Page {
    id: "charts",
    title: "Charts",
    group: Group::Data,
    icon: Icon::Pulse,
    summary: "Time-series charts on one shared grid: opaque stacked bands or plain \
              overlaid lines, with nice axes, a legend from two series up, and a \
              crosshair and tooltip on hover. Colors come from a fixed, colorblind-checked \
              palette of eight; the caller supplies the samples and the x-axis wording.",
    api: &[
        "Ui::chart",
        "app::hosted::Charted",
        "components::chart::ChartSpec",
        "components::chart::Series",
        "surface::Role::Series",
        "components::chart::CATEGORICAL_SLOTS",
    ],
    egui: &["components::chart::lines","components::chart::stacked_area","components::chart::categorical","components::chart::CATEGORICAL_DARK","components::chart::CATEGORICAL_LIGHT","components::chart::ChartResponse","components::chart::Mode","components::chart::SAMPLES"],
    accessibility: &[
        "The whole chart has one accessible name, taken from `accessible_name`; series are not announced individually.",
        "From two series up a legend names every series, so identity never rests on color alone; the tooltip names them again with their values.",
        "The palette is validated for color-vision deficiency: neighbouring slots stay apart under protan, deutan and tritan simulation.",
        "Series past the eighth are grey, never a generated hue: fold a long tail into one \"Other\" series.",
        "The answer names the sample, the band and its value under the pointer, so the caller can write a readout of its own as well.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "lines",
            title: "Lines",
            about: "One line per series, sharing one scale. Hover for the crosshair and tooltip.",
            run: Part(lines),
        },
        Example {
            id: "stacked",
            title: "Stacked area",
            about: "Opaque bands stacked in series order, with a caption; the legend lists the top band first.",
            run: Part(stacked),
        },
        Example {
            id: "hover",
            title: "Hover readout",
            about: "The answer names the band under the pointer; the words are the caller's.",
            run: Part(hover),
        },
        Example {
            id: "colors",
            title: "Chosen colors",
            about: "Give a series its own ink, or a fixed palette slot so it keeps its color when a filter removes its neighbours.",
            run: Part(colors),
        },
        Example {
            id: "ticks",
            title: "Chosen ticks",
            about: "Place the x labels yourself: here one per day, centred under the day's band, rather than evenly spaced ones that can name a day twice.",
            run: Part(ticks),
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
fn lines(ui: &mut Ui<'_>, _state: &mut State) {
    let cpu = wave(0.0, 20.0);
    let disk = wave(2.0, 12.0);
    let spec = ChartSpec {
        series: &[
            Series {
                id: "cpu",
                samples: &cpu,
                color: None,
            },
            Series {
                id: "disk",
                samples: &disk,
                color: None,
            },
        ],
        x_label: &|x| format!("{x:.0}h"),
        caption: None,
        accessible_name: "CPU and disk load over a day",
        compact: false,
        x_ticks: None,
    };
    ui.chart(180.0, false, &spec);
}
// end

// example: stacked
fn stacked(ui: &mut Ui<'_>, _state: &mut State) {
    let user = wave(0.0, 10.0);
    let system = wave(1.0, 6.0);
    let io = wave(3.0, 4.0);
    let spec = ChartSpec {
        series: &[
            Series {
                id: "user",
                samples: &user,
                color: None,
            },
            Series {
                id: "system",
                samples: &system,
                color: None,
            },
            Series {
                id: "io",
                samples: &io,
                color: None,
            },
        ],
        x_label: &|x| format!("{x:.0}h"),
        caption: Some("3 series"),
        accessible_name: "CPU time by kind over a day",
        compact: false,
        x_ticks: None,
    };
    ui.chart(180.0, true, &spec);
}
// end

// example: hover
fn hover(ui: &mut Ui<'_>, _state: &mut State) {
    let user = wave(0.0, 10.0);
    let system = wave(1.0, 6.0);
    let spec = ChartSpec {
        series: &[
            Series {
                id: "user",
                samples: &user,
                color: None,
            },
            Series {
                id: "system",
                samples: &system,
                color: None,
            },
        ],
        x_label: &|x| format!("{x:.0}h"),
        caption: None,
        accessible_name: "CPU time by kind",
        compact: true,
        x_ticks: None,
    };
    let out = ui.chart(140.0, true, &spec);
    let readout = match (out.series, out.value) {
        (Some(i), Some(v)) => format!("{}: {v:.1}", spec.series[i].id),
        _ => "Point at a band".to_owned(),
    };
    ui.text(Token::Metadata, readout);
}
// end

// example: colors
fn colors(ui: &mut Ui<'_>, _state: &mut State) {
    let gold = wave(0.0, 8.0);
    let silver = wave(1.5, 12.0);
    let spec = ChartSpec {
        series: &[
            Series {
                id: "silver",
                samples: &silver,
                color: Some(Ink::of(Role::Own(0x9a, 0xa4, 0xb0))),
            },
            Series {
                id: "gold",
                samples: &gold,
                // A palette slot of its own: slot 3 whatever else is shown.
                color: Some(Ink::of(Role::Series(3))),
            },
        ],
        x_label: &|x| format!("day {x:.0}"),
        caption: None,
        accessible_name: "Words learned by day",
        compact: false,
        x_ticks: None,
    };
    ui.chart(160.0, true, &spec);
}
// end

// example: ticks
fn ticks(ui: &mut Ui<'_>, _state: &mut State) {
    // A value per day, held over the day: day `d` spans `[d, d + 1)`, and a closing
    // sample at the end of the last day gives that day its full width.
    let words = [12.0, 30.0, 34.0, 41.0, 52.0];
    let samples: Vec<(f64, f64)> = (0..=words.len())
        .map(|d| (d as f64, words[d.min(words.len() - 1)]))
        .collect();
    let middles: Vec<f64> = (0..words.len()).map(|d| d as f64 + 0.5).collect();
    let spec = ChartSpec {
        series: &[Series {
            id: "words",
            samples: &samples,
            color: None,
        }],
        x_label: &|x| format!("day {}", x.floor() as i64 + 1),
        caption: None,
        accessible_name: "Words learned on each of five days",
        compact: false,
        x_ticks: Some(&middles),
    };
    ui.chart(160.0, true, &spec);
}
// end
