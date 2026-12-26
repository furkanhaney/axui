use crate::app::close_guard::{CloseChoice, ClosePrompt};
use crate::app::hosted::{Context, Ui};
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::{Part, Window};
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "sheet",
    title: "Sheets and dialogs",
    group: Group::Overlays,
    icon: Icon::Grid,
    summary: "A sheet sits over the page for a short side task (details, shortcuts, a \
              small form) and closes with its button, Escape, or a press beside it. A dialog \
              asks one question and dims the page. `close_question` is the one for work that \
              is not saved. Draw them after the body.",
    api: &[
        "Context::sheet",
        "Context::dialog",
        "Context::close_question",
        "app::close_guard::ClosePrompt",
        "app::close_guard::CloseChoice",
        "Ui::shortcuts",
        "Ui::footer",
    ],
    egui: &[
        "components::sheet::show",
        "components::sheet::shortcuts",
        "components::sheet::shortcut_list",
        "components::sheet::SheetResponse",
        "components::tooltip",
    ],
    accessibility: &[
        "Escape closes a sheet and a dialog; the page under a dialog is out of reach until \
         then.",
        "The title is the dialog's name.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "sheet",
            title: "Sheet",
            about: "Keep the open flag in your state; the sheet clears it when closed.",
            run: Window(sheet),
        },
        Example {
            id: "dialog",
            title: "Dialog",
            about: "The answer says that the person left it without choosing.",
            run: Window(dialog),
        },
        Example {
            id: "unsaved",
            title: "Work that is not saved",
            about: "The same three answers in every app.",
            run: Window(unsaved),
        },
        Example {
            id: "keys",
            title: "Shortcut list",
            about: "The body of a keyboard-help sheet: keys in one column, actions wrapping \
                    beside them, stacked when narrow.",
            run: Part(keys),
        },
    ],
    source: include_str!("sheet.rs"),
};

// example: sheet
fn sheet(ctx: &Context<'_>, state: &mut State) {
    let open = state.flag("details open");
    ctx.scroll_column("page", 640.0, |ui| {
        if ui.button(160.0, "Show details") {
            *open = true;
        }
    });
    ctx.sheet("details", "Details", open, |ui| {
        ui.text(Token::Body, "A sheet holds a short side task.");
    });
}
// end

// example: dialog
fn dialog(ctx: &Context<'_>, state: &mut State) {
    let open = state.flag("delete open");
    ctx.scroll_column("page", 640.0, |ui| {
        if ui.button(160.0, "Delete project") {
            *open = true;
        }
    });
    if !*open {
        return;
    }
    let mut done = false;
    let left = ctx.dialog("delete", "Delete project?", 360.0, |ui| {
        ui.text(Token::Body, "This cannot be undone.");
        let footer = ui.footer("Cancel", "Delete");
        done = footer.primary_clicked || footer.secondary_clicked;
    });
    if left || done {
        *open = false;
    }
}
// end

// example: unsaved
fn unsaved(ctx: &Context<'_>, state: &mut State) {
    let open = state.flag("unsaved open");
    ctx.scroll_column("page", 640.0, |ui| {
        if ui.button(160.0, "Close the file") {
            *open = true;
        }
    });
    if *open {
        let question = ClosePrompt::new("Save changes to notes.md?")
            .detail("Your changes will be lost if you don't save them.")
            .choice(CloseChoice::Save, "Save")
            .choice(CloseChoice::Discard, "Don't save")
            .choice(CloseChoice::Cancel, "Cancel")
            .primary(CloseChoice::Save);
        if ctx.close_question(&question).is_some() {
            *open = false;
        }
    }
}
// end

// example: keys
fn keys(ui: &mut Ui<'_>, _state: &mut State) {
    ui.shortcuts(&[
        ("Arrows", "Steer"),
        ("Space", "Pause or resume"),
        ("Ctrl+N", "Start a new game, keeping your best score"),
        ("?", "Show these keys"),
    ]);
}
// end
