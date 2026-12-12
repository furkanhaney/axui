use egui::{Pos2, Sense, Ui, Vec2};

use crate::components as kit;
use crate::components::labels::{A11y, ClearLabel, Placeholder};
use crate::components::search::{fold, fold_char, score_match};
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "helpers",
    title: "Input and accessibility helpers",
    group: Group::Foundations,
    icon: Icon::Keyboard,
    summary: "Small functions that sit under the components: names and roles for \
              hand-painted controls, frame-accurate key checks, accent-blind fuzzy \
              matching and marquee autoscroll. Reach for them when you paint a control \
              yourself.",
    api: &[
        "components::a11y_label",
        "components::a11y_toggle",
        "components::a11y_switch",
        "components::a11y_combo",
        "components::a11y_text_field",
        "components::a11y_slider",
        "components::a11y_disclosure",
        "components::focus_ring",
        "components::focus_ring_at",
        "components::inputs::key_pressed",
        "components::inputs::escape_pressed",
        "components::inputs::enter_pressed",
        "components::search::fold",
        "components::search::fold_char",
        "components::search::score_match",
        "components::selection::autoscroll_velocity",
        "components::selection::Selection",
        "components::selection::Marquee",
        "components::sheet::shown_this_frame",
        "components::no_thumbnails",
        "components::set_no_thumbnails",
    ],
    accessibility: &[
        "`a11y_label` names a painted click target as a button; `a11y_toggle` adds selected state.",
        "`a11y_switch` uses checkbox semantics, `a11y_combo` combo box, `a11y_slider` carries the value.",
        "`a11y_text_field` names a `TextEdit` and accepts a screen reader's `SetValue` request.",
        "`focus_ring` draws the one shared keyboard-focus ring on a painted control and \
         scrolls it into view when it gains focus; `focus_ring_at` rings a different rect.",
        "`escape_pressed` and `enter_pressed` answer for the current frame only.",
        "`shown_this_frame` lets key handlers avoid acting behind a sheet.",
        "`set_no_thumbnails` is a process-wide switch owned by the app shell; this page only reads it.",
        "`Selection` and `Marquee` are pure state types: tests drive them without a window.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "named",
            title: "Naming painted controls",
            about: "Each hand-painted control gets a role and a name with the matching helper.",
            run: named,
        },
        Example {
            id: "focus",
            title: "Focus rings",
            about: "Press Tab to reach these painted controls; the ring shows only for keyboard focus.",
            run: focus,
        },
        Example {
            id: "keys",
            title: "Key checks",
            about: "Press Enter or Escape while this window has focus; the answers are per frame.",
            run: keys,
        },
        Example {
            id: "fuzzy",
            title: "Fuzzy matching",
            about: "Type a query; `score_match` ranks the list ignoring accents and case.",
            run: fuzzy,
        },
        Example {
            id: "autoscroll",
            title: "Marquee autoscroll",
            about: "Move the pointer around the box: outside it, the velocity ramps with distance.",
            run: autoscroll,
        },
        Example {
            id: "switches",
            title: "Frame and shell switches",
            about: "Read-only views of `shown_this_frame` and the `no_thumbnails` switch.",
            run: switches,
        },
    ],
    source: include_str!("helpers.rs"),
};

// example: named
fn named(ui: &mut Ui, state: &mut State) {
    let on = *state.flag("helpers-on");
    let level = *state.number("helpers-level", 0.4);
    ui.horizontal(|ui| {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
        ui.painter()
            .circle_filled(rect.center(), 10.0, ui.visuals().text_color());
        kit::a11y_label(&resp, "Pulse");
        resp.on_hover_text("Pulse: a plain button");

        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
        let fill = if on {
            ui.visuals().selection.bg_fill
        } else {
            ui.visuals().faint_bg_color
        };
        ui.painter().rect_filled(rect, 6.0, fill);
        kit::a11y_toggle(&resp, "Pin", on);
        kit::a11y_switch(&resp, "Pin", on);
        if resp.on_hover_text("Pin: toggle").clicked() {
            *state.flag("helpers-on") = !on;
        }

        let (rect, resp) = ui.allocate_exact_size(Vec2::new(120.0, 16.0), Sense::hover());
        let x = rect.left() + rect.width() * level as f32;
        ui.painter().line_segment(
            [rect.left_center(), rect.right_center()],
            (2.0, ui.visuals().weak_text_color()),
        );
        ui.painter().circle_filled(
            Pos2::new(x, rect.center().y),
            6.0,
            ui.visuals().text_color(),
        );
        kit::a11y_slider(&resp, "Level", level);
    });
    let mut text = state.text("helpers-field").clone();
    let mut resp = kit::text_field(
        ui,
        &mut text,
        240.0,
        A11y("Project name"),
        Placeholder("Project name"),
    );
    kit::a11y_text_field(ui, &mut resp, "Project name", &mut text);
    *state.text("helpers-field") = text;
    let combo = egui::ComboBox::from_id_salt("helpers-combo").selected_text("Medium");
    let shown = combo.show_ui(ui, |ui| {
        ui.label("Small");
    });
    kit::a11y_combo(&shown.response, "Size");
}
// end

// example: focus
fn focus(ui: &mut Ui, _state: &mut State) {
    ui.horizontal(|ui| {
        for name in ["One", "Two", "Three"] {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(72.0, 32.0), Sense::click());
            ui.painter()
                .rect_filled(rect, 8.0, ui.visuals().faint_bg_color);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                name,
                egui::FontId::proportional(13.0),
                ui.visuals().text_color(),
            );
            kit::a11y_label(&resp, name);
            kit::focus_ring(ui.painter(), &resp, 8.0);
        }
    });
}
// end

// example: keys
fn keys(ui: &mut Ui, state: &mut State) {
    let ctx = ui.ctx().clone();
    if kit::inputs::enter_pressed(&ctx) {
        *state.count("helpers-enter", 0) += 1;
    }
    if kit::inputs::escape_pressed(&ctx) {
        *state.count("helpers-escape", 0) += 1;
    }
    if kit::inputs::key_pressed(&ctx, egui::Key::Space) {
        *state.count("helpers-space", 0) += 1;
    }
    let (e, s, sp) = (
        *state.count("helpers-enter", 0),
        *state.count("helpers-escape", 0),
        *state.count("helpers-space", 0),
    );
    ui.label(format!(
        "Enter {e} times, Escape {s} times, Space {sp} times"
    ));
}
// end

// example: fuzzy
fn fuzzy(ui: &mut Ui, state: &mut State) {
    let query = state.text("helpers-query");
    kit::search_field(
        ui,
        query,
        260.0,
        A11y("Search names"),
        ClearLabel("Clear search"),
        Placeholder("Try stg or dogacal"),
    );
    let query = query.clone();
    let names = [
        "Settings",
        "Storage Tag",
        "App Settings",
        "Çalışma",
        "Doğa",
        "Gemdoku",
    ];
    let mut hits: Vec<(f32, &str)> = names
        .into_iter()
        .filter_map(|name| score_match(name, &query).map(|score| (score, name)))
        .collect();
    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (score, name) in hits {
        let row = if query.is_empty() {
            name.to_string()
        } else {
            format!("{name}  ({score:.2})")
        };
        kit::list_item_icon(ui, &row, Some(Icon::Search), false, 0.0);
    }
    ui.weak(format!(
        "fold(\"İstanbul\") = {}, fold_char('ğ') = {}",
        fold("İstanbul"),
        fold_char('ğ')
    ));
}
// end

// example: autoscroll
fn autoscroll(ui: &mut Ui, _state: &mut State) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(240.0, 80.0), Sense::hover());
    ui.painter().rect_stroke(
        rect,
        4.0,
        (1.0, ui.visuals().weak_text_color()),
        egui::StrokeKind::Inside,
    );
    let pointer = ui.input(|i| i.pointer.hover_pos()).unwrap_or(rect.center());
    let v = kit::selection::autoscroll_velocity(pointer, rect);
    ui.label(format!("velocity: ({:.0}, {:.0}) pt/s", v.x, v.y));
}
// end

// example: switches
fn switches(ui: &mut Ui, _state: &mut State) {
    let sheet = kit::sheet::shown_this_frame(ui.ctx());
    ui.label(format!("A sheet is showing this frame: {sheet}"));
    ui.label(format!(
        "No-thumbnails switch armed: {}",
        kit::no_thumbnails()
    ));
    ui.weak("set_no_thumbnails(true) is the shell's call, once per frame.");
}
// end
