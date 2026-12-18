use egui::Ui;

use crate::components as kit;
use crate::components::labels::{Count, Id};
use crate::components::{BadgeTier, PluginBadge, PluginCard};
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "settings-controls",
    title: "Settings controls",
    group: Group::Inputs,
    icon: Icon::Gear,
    summary: "The small controls a settings page is built from: a segmented picker, \
              toggle chips in a wrapping grid, collapsible rows, counted filter chips and \
              plugin cards. `drag_source` makes any row draggable without losing its clicks.",
    api: &[
        "components::settings::line",
        "components::settings::switch_line",
        "components::settings::choice_line",
        "components::settings::slider_line",
        "components::settings::radio_line",
        "components::settings::LINE_H",
        "components::settings::seg_pick",
        "components::settings::chip_grid",
        "components::settings::toggle_chip",
        "components::settings::fold_row",
        "components::band_chip_counted",
        "components::band_chip_counted_width",
        "components::band_chip_width",
        "components::plugin_card",
        "components::PluginCard",
        "components::dnd::drag_source",
        "components::dnd::drop_zone",
    ],
    accessibility: &[
        "A line's control carries the line's label as its name: a switch line is one switch, a choice line's dropdown is named by the label.",
        "`seg_pick` and `toggle_chip` announce a label and their selected or on state.",
        "`seg_pick` only reports a click on an unselected segment.",
        "A counted band chip speaks its name and count together.",
        "`fold_row` remembers its open state per `Id` and announces it as a toggle.",
        "`drag_source` is a pointer interaction; offer a keyboard route to the same move.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "lines",
            title: "Setting lines",
            about: "Label left, control right, one height: a switch, a few short options as segments, many as a dropdown, ordered stops as a slider.",
            run: lines,
        },
        Example {
            id: "radio",
            title: "One of a list",
            about: "Radio lines: the chosen one is tinted and checked; a hint can say more about each.",
            run: radio,
        },
        Example {
            id: "segments",
            title: "Segmented picker",
            about:
                "One pill-shaped row of options; it returns the index of a newly clicked segment.",
            run: segments,
        },
        Example {
            id: "chips",
            title: "Toggle chips in a grid",
            about: "Independent on/off chips that wrap onto new rows in a `chip_grid`.",
            run: chips,
        },
        Example {
            id: "fold",
            title: "Fold rows",
            about: "A collapsible row whose open state persists under its `Id`.",
            run: fold,
        },
        Example {
            id: "counted",
            title: "Counted band chips",
            about: "Measure with the width helpers first, then paint a chip only if it fits.",
            run: counted,
        },
        Example {
            id: "plugin",
            title: "Plugin card",
            about: "The whole card is the enable toggle; badges state what the plugin may do.",
            run: plugin,
        },
        Example {
            id: "drag",
            title: "Drag between lists",
            about: "Rows are `drag_source`s; each column is a drop zone that takes the payload.",
            run: drag,
        },
    ],
    source: include_str!("settings_controls.rs"),
};

// example: lines
fn lines(ui: &mut Ui, state: &mut State) {
    let on = state.flag("tap");
    if kit::settings::switch_line(ui, "Tap to click", None, *on) {
        *on = !*on;
    }
    let side = state.pick("button");
    let picks = [("Right", *side == 0), ("Left", *side == 1)];
    if let Some(i) = kit::settings::choice_line(ui, "button", "Primary button", None, &picks) {
        *side = i;
    }
    let blank = state.pick("blank");
    let times = ["Never", "1 min", "2 min", "5 min", "10 min", "15 min"];
    let picks: Vec<(&str, bool)> = times
        .iter()
        .enumerate()
        .map(|(i, t)| (*t, i == *blank))
        .collect();
    if let Some(i) = kit::settings::choice_line(
        ui,
        "blank",
        "Blank screen",
        Some("After this long without input"),
        &picks,
    ) {
        *blank = i;
    }
    let speed = state.count("speed", 2);
    let steps = [
        (0.0, "Slowest"),
        (1.0, "Slow"),
        (2.0, "Normal"),
        (3.0, "Fast"),
        (4.0, "Fastest"),
    ];
    if let Some(i) = kit::settings::slider_line(ui, "Pointer speed", &steps, *speed) {
        *speed = i;
    }
}
// end

// example: radio
fn radio(ui: &mut Ui, state: &mut State) {
    let chosen = state.pick("language");
    for (i, (name, hint)) in [
        ("English", "English"),
        ("Türkçe", "Turkish"),
        ("Français", "French"),
    ]
    .into_iter()
    .enumerate()
    {
        if kit::settings::radio_line(ui, name, Some(hint), i == *chosen) {
            *chosen = i;
        }
    }
}
// end

// example: segments
fn segments(ui: &mut Ui, state: &mut State) {
    let theme = state.pick("settings-controls-theme");
    let options = ["Dark", "Light", "Fleet"].map(|name| name.to_string());
    let row: Vec<(&str, bool)> = options
        .iter()
        .enumerate()
        .map(|(i, name)| (name.as_str(), *theme == i))
        .collect();
    if let Some(i) = kit::settings::seg_pick(ui, &row) {
        *theme = i;
    }
}
// end

// example: chips
fn chips(ui: &mut Ui, state: &mut State) {
    let on = state.text("settings-controls-on");
    if on.is_empty() {
        *on = "0,2".into();
    }
    let mut next = on.clone();
    kit::settings::chip_grid(ui, |ui| {
        for (i, label) in [
            "Spelling",
            "Autosave",
            "Line numbers",
            "Minimap",
            "Wrap lines",
        ]
        .into_iter()
        .enumerate()
        {
            let tag = i.to_string();
            let is_on = on.split(',').any(|s| s == tag);
            if kit::settings::toggle_chip(ui, label, is_on) {
                let rest = on.split(',').filter(|s| *s != tag && !s.is_empty());
                let mut all: Vec<&str> = rest.collect();
                if !is_on {
                    all.push(&tag);
                }
                next = all.join(",");
            }
        }
    });
    *on = next;
}
// end

// example: fold
fn fold(ui: &mut Ui, _state: &mut State) {
    for (id, title, status) in [
        (
            "settings-controls-editor",
            "Editor",
            Some("3 changed".to_string()),
        ),
        ("settings-controls-files", "Files", None),
    ] {
        if kit::settings::fold_row(ui, Id(id), title, status) {
            ui.label("Rows hide their body until opened.");
            ui.add_space(6.0);
        }
    }
}
// end

// example: counted
fn counted(ui: &mut Ui, state: &mut State) {
    let picked = state.pick("settings-controls-band");
    let lane = ui.available_width();
    let mut used = 0.0;
    ui.horizontal(|ui| {
        for (i, (name, n)) in [
            ("SATA", "12"),
            ("NVMe", "4"),
            ("USB", "9"),
            ("Optical", "1"),
        ]
        .into_iter()
        .enumerate()
        {
            let width = kit::band_chip_counted_width(ui, name, Count(n));
            if used + width > lane {
                break;
            }
            used += width + ui.spacing().item_spacing.x;
            if kit::band_chip_counted(ui, name, Count(n), *picked == i) {
                *picked = i;
            }
        }
    });
    let all = kit::band_chip_width(ui, "All");
    ui.weak(format!("A plain \"All\" chip would claim {all:.0} pt."));
}
// end

// example: plugin
fn plugin(ui: &mut Ui, state: &mut State) {
    let on = state.flag("settings-controls-plugin");
    let mut budget = kit::PanelBudget::new();
    let badges = [
        PluginBadge {
            icon: None,
            label: "Read",
            detail: "Reads files you open",
            tier: BadgeTier::Read,
        },
        PluginBadge {
            icon: None,
            label: "Network",
            detail: "Talks to the internet",
            tier: BadgeTier::Network,
        },
    ];
    let card = PluginCard {
        width: 320.0,
        on: *on,
        icon: Icon::Gear,
        label: "Scenes",
        description: "Save and recall window layouts.",
        note: Some(("Restart to apply", false)),
        badges: &badges,
    };
    if kit::plugin_card(ui, &mut budget, card) {
        *on = !*on;
    }
}
// end

// example: drag
fn drag(ui: &mut Ui, state: &mut State) {
    let names = ["Alpha", "Beta", "Gamma", "Delta"];
    let right = state.text("settings-controls-right").clone();
    let mut moved = None;
    ui.columns(2, |cols| {
        for (side, ui) in cols.iter_mut().enumerate() {
            let (_, dropped) =
                kit::dnd::drop_zone::<usize, ()>(ui, kit::panel::editor_well(), |ui| {
                    ui.set_min_size(egui::vec2(ui.available_width(), 130.0));
                    kit::section_header(ui, if side == 0 { "AVAILABLE" } else { "ENABLED" });
                    let mut any = false;
                    for (i, name) in names.iter().enumerate() {
                        if right.contains(&i.to_string()) != (side == 1) {
                            continue;
                        }
                        any = true;
                        let id = egui::Id::new(("settings-controls-row", i));
                        kit::dnd::drag_source(ui, id, i, |ui| {
                            kit::list_item_icon(ui, name, Some(Icon::Gear), false, 0.0);
                        });
                    }
                    if !any {
                        ui.weak("Drop a row here");
                    }
                });
            if let Some(i) = dropped {
                moved = Some((*i, side));
            }
        }
    });
    if let Some((i, side)) = moved {
        let mut kept: Vec<String> = right.chars().map(String::from).collect();
        kept.retain(|s| *s != i.to_string());
        if side == 1 {
            kept.push(i.to_string());
        }
        *state.text("settings-controls-right") = kept.concat();
    }
}
// end
