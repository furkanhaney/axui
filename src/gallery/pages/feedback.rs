use crate::app::hosted::{Context, Notice, Ui};
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::{Part, Window};
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "feedback",
    title: "Warnings and notices",
    group: Group::Overlays,
    icon: Icon::Flag,
    summary: "Ways to tell the person what happened without a dialog. A warning stands in \
              the page for as long as it is true. A notice comes in a corner and goes, and \
              never takes the keyboard; the app keeps the list and the clock. `kept` says \
              along the top that work could not be saved.",
    api: &[
        "Ui::warning",
        "Ui::spinner",
        "Ui::progress",
        "Context::notice",
        "Context::notices",
        "app::hosted::Notice",
        "Context::kept",
        "app::store::Kept",
    ],
    egui: &[
        "components::panel::danger_banner",
        "components::panel::feedback_strip",
        "components::notification::show",
        "components::notification::Toast",
        "components::notification::Corner",
        "components::notification::Labels",
        "components::notification::Response",
    ],
    accessibility: &[
        "Notices never dim the page, take focus, consume Escape or treat a press elsewhere \
         as an answer; each has its own dismiss button.",
        "Wording is yours: the word for \"Error\" and for sending a notice away come with it.",
        "Messages wrap, and a stack taller than the page scrolls.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "standing",
            title: "In the page",
            about: "A warning, something in progress, and how far it is.",
            run: Part(standing),
        },
        Example {
            id: "corner",
            title: "In the corner",
            about: "The answer is the one that was sent away.",
            run: Window(corner),
        },
    ],
    source: include_str!("feedback.rs"),
};

// example: standing
fn standing(ui: &mut Ui<'_>, _state: &mut State) {
    ui.warning("This folder is read-only. Changes stay on this page.".into());
    ui.row(|ui| {
        ui.spinner("Copying photos");
        ui.text(Token::Body, "Copying photos");
        ui.progress(160.0, 0.4, "40 of 100");
    });
}
// end

// example: corner
fn corner(ctx: &Context<'_>, state: &mut State) {
    let mut shown = Vec::new();
    for (key, message, error) in [
        ("saved", "Project saved.", None),
        ("failed", "Could not reach the server.", Some("Error")),
    ] {
        if !*state.flag(key) {
            shown.push(Notice {
                id: key,
                message,
                error,
                dismiss: "Dismiss",
                remaining: None,
            });
        }
    }
    ctx.scroll_column("page", 640.0, |ui| {
        if ui.button(160.0, "Show them again") {
            *state.flag("saved") = false;
            *state.flag("failed") = false;
        }
    });
    if let Some(i) = ctx.notices(&shown) {
        let key = if shown[i].error.is_some() {
            "failed"
        } else {
            "saved"
        };
        *state.flag(key) = true;
    }
}
// end
