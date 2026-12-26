use crate::app::hosted::Ui;
use crate::design::icons::Icon;
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "settings-controls",
    title: "Settings lines",
    group: Group::Inputs,
    icon: Icon::Gear,
    summary: "The lines a settings page is built from, all one height: the label on the left \
              and its control on the right. Put them in a `section_card`. Each answers what \
              was chosen, so the page can keep it or refuse.",
    api: &[
        "Ui::switch_line",
        "Ui::choice_line",
        "Ui::slider_line",
        "Ui::radio_line",
        "Ui::setting_line",
        "Ui::section_card",
    ],
    egui: &[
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
        "A line's control carries the line's label as its name: a switch line is one \
         switch, a choice line's menu is named by the label.",
        "Options say whether they are chosen; only a click on another one is answered.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "lines",
            title: "A card of settings",
            about: "A switch, a few short options side by side, many in a menu, and \
                    ordered stops on a slider.",
            run: Part(lines),
        },
        Example {
            id: "radio",
            title: "One of a list",
            about: "The chosen one is tinted and checked; a hint can say more about each.",
            run: Part(radio),
        },
        Example {
            id: "own",
            title: "A control of your own",
            about: "Whatever you draw stands at the line's right.",
            run: Part(own),
        },
    ],
    source: include_str!("settings_controls.rs"),
};

// example: lines
fn lines(ui: &mut Ui<'_>, state: &mut State) {
    ui.section_card(None, "Touchpad and screen", |ui| {
        let on = state.flag("tap");
        if ui.switch_line("Tap to click", None, *on) {
            *on = !*on;
        }
        let side = state.pick("button");
        let sides = [("Right", *side == 0), ("Left", *side == 1)];
        if let Some(i) = ui.choice_line("button", "Primary button", None, &sides) {
            *side = i;
        }
        let blank = state.pick("blank");
        let times = ["Never", "1 min", "2 min", "5 min", "10 min", "15 min"];
        let picks: Vec<(&str, bool)> = (0..6).map(|i| (times[i], i == *blank)).collect();
        let hint = Some("After this long without input");
        if let Some(i) = ui.choice_line("blank", "Blank screen", hint, &picks) {
            *blank = i;
        }
        let speed = state.count("pointer speed", 2);
        let steps = [
            (0.0, "Slowest"),
            (1.0, "Slow"),
            (2.0, "Normal"),
            (3.0, "Fast"),
            (4.0, "Fastest"),
        ];
        if let Some(i) = ui.slider_line("Pointer speed", &steps, *speed) {
            *speed = i;
        }
    });
}
// end

// example: radio
fn radio(ui: &mut Ui<'_>, state: &mut State) {
    let chosen = state.pick("language");
    let languages = [
        ("English", "English"),
        ("Türkçe", "Turkish"),
        ("Français", "French"),
    ];
    for (i, (name, hint)) in languages.into_iter().enumerate() {
        if ui.radio_line(name, Some(hint), i == *chosen) {
            *chosen = i;
        }
    }
}
// end

// example: own
fn own(ui: &mut Ui<'_>, state: &mut State) {
    let hint = Some("Shown to people nearby");
    ui.setting_line("Device name", hint, |ui| {
        ui.entry(180.0, state.text("device"), "Device name", "My computer");
    });
}
// end
