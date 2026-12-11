use egui::Ui;

use crate::components as kit;
use crate::components::labels::Secondary;
use crate::components::notification::{self, Corner, Labels, Toast};
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "feedback",
    title: "Banners and toasts",
    group: Group::Overlays,
    icon: Icon::Flag,
    summary: "Ways to tell the reader what happened without a dialog. A banner is a standing \
              condition at the top of the app; a feedback strip answers the action they just \
              took; toasts are transient, dismissible cards that never take focus. The app \
              keeps the queue and the clock.",
    api: &[
        "components::panel::danger_banner",
        "components::panel::feedback_strip",
        "components::panel::notification_toast",
        "components::notification::show",
        "components::notification::Toast",
        "components::notification::Corner",
        "components::notification::Labels",
        "components::notification::Response",
    ],
    accessibility: &[
        "Toasts never dim the page, take focus, consume Escape or treat an outside click \
         as dismissal; each has its own dismiss button.",
        "Wording is yours: Labels carries the dismiss text and the error prefix, so the \
         component has no language policy.",
        "Messages wrap, and a stack taller than its bounds scrolls.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "banner",
            title: "Danger banner",
            about: "A persistent warning the reader cannot act their way out of from here.",
            run: banner,
        },
        Example {
            id: "strip",
            title: "Feedback strip",
            about: "The result of something the reader just did, shown inside the editor.",
            run: strip,
        },
        Example {
            id: "card",
            title: "Toast card frames",
            about: "The frame alone, for a notification you lay out yourself: normal and error.",
            run: card,
        },
        Example {
            id: "toasts",
            title: "Toast stack",
            about: "A stack pinned to a corner of its bounds. The app removes dismissed ones.",
            run: toasts,
        },
    ],
    source: include_str!("feedback.rs"),
};

// example: banner
fn banner(ui: &mut Ui, _state: &mut State) {
    kit::panel::danger_banner().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label("This session is read-only. Sign in again to make changes.");
    });
}
// end

// example: strip
fn strip(ui: &mut Ui, state: &mut State) {
    if kit::chip(ui, "Run", kit::ChipKind::Neutral).clicked() {
        *state.flag("strip ran") = true;
    }
    if *state.flag("strip ran") {
        kit::panel::feedback_strip().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label("Ran 12 checks: 11 passed, 1 skipped.");
        });
    }
}
// end

// example: card
fn card(ui: &mut Ui, _state: &mut State) {
    for (error, text) in [
        (false, "Project saved."),
        (true, "Could not reach the server."),
    ] {
        kit::panel::notification_toast(error).show(ui, |ui| ui.label(text));
        ui.add_space(6.0);
    }
}
// end

// example: toasts
fn toasts(ui: &mut Ui, state: &mut State) {
    let (bounds, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 240.0),
        egui::Sense::hover(),
    );
    ui.painter().rect_stroke(
        bounds,
        4.0,
        egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
        egui::StrokeKind::Inside,
    );
    let hidden_saved = *state.flag("toast saved hidden");
    let hidden_failed = *state.flag("toast failed hidden");
    let saved = Toast {
        id: egui::Id::new("toast saved"),
        message: "Project saved.",
        error: false,
        remaining: None,
    };
    let failed = Toast {
        id: egui::Id::new("toast failed"),
        message: "Could not reach the server.",
        error: true,
        remaining: None,
    };
    let mut queue = Vec::new();
    if !hidden_saved {
        queue.push(saved);
    }
    if !hidden_failed {
        queue.push(failed);
    }
    let labels = Labels {
        dismiss: Secondary("Dismiss"),
        error: "Error",
    };
    let out = notification::show(
        ui.ctx(),
        egui::Id::new("toast stack"),
        bounds,
        Corner::TopRight,
        labels,
        &queue,
    );
    for id in out.dismissed {
        if id == egui::Id::new("toast saved") {
            *state.flag("toast saved hidden") = true;
        } else {
            *state.flag("toast failed hidden") = true;
        }
    }
    if hidden_saved
        && hidden_failed
        && kit::chip(ui, "Show again", kit::ChipKind::Neutral).clicked()
    {
        *state.flag("toast saved hidden") = false;
        *state.flag("toast failed hidden") = false;
    }
}
// end
