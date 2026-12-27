use crate::app::hosted::{Document, Entry, Find, Ui};
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "text-fields",
    title: "Text fields",
    group: Group::Inputs,
    icon: Icon::TextDoc,
    summary: "Fields of one line share one capsule, 30 pt high, so they sit in a \
              row beside chips. `entry` is the plain one; `enter` takes an `Entry` that says \
              more: a password, code, several lines, or that typing replaces what it \
              holds, for a new name. `find` is a search, and `find_large` one that stands by itself, 44 pt high. `document` is \
              a whole text to write in, and `code` one with colors.",
    api: &[
        "Ui::entry",
        "Ui::enter",
        "app::hosted::Entry",
        "app::hosted::FieldResponse",
        "Ui::field",
        "Ui::search",
        "Ui::find",
        "Ui::find_large",
        "app::hosted::Find",
        "Ui::document",
        "Ui::code",
        "app::hosted::Document",
        "app::hosted::Caret",
        "app::hosted::Colours",
        "Ui::wheel_sizes",
    ],
    egui: &[
        "components::text_field",
        "components::password_field",
        "components::search_field",
        "components::monospace_field",
        "components::code_field",
        "components::prose_field",
        "components::title_field_at",
    ],
    accessibility: &[
        "Every field takes a name separate from its hint: the \
         hint disappears once someone types.",
        "Search's clear button has its own name, so a listener knows which control they are on.",
        "Tab types a tab in a document; Ctrl+Tab leaves it.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "plain",
            title: "Text",
            about: "The answer says whether it changed, and when Enter was pressed or the \
                    person left it.",
            run: Part(plain),
        },
        Example {
            id: "secret",
            title: "Password",
            about: "Hidden, and no copy of it is kept to undo with.",
            run: Part(secret),
        },
        Example {
            id: "search",
            title: "Search",
            about: "A magnifier, and a clear button once there is something to clear.",
            run: Part(search),
        },
        Example {
            id: "search_large",
            title: "Large search",
            about: "For a page that is mostly its search, such as a home screen.",
            run: Part(search_large),
        },
        Example {
            id: "code_name",
            title: "Letters of one width",
            about: "For identifiers and short code.",
            run: Part(code_name),
        },
        Example {
            id: "lines",
            title: "Several lines",
            about: "Enter starts a new one.",
            run: Part(lines),
        },
        Example {
            id: "document",
            title: "A whole text",
            about: "Your state keeps the text and the caret.",
            run: Part(document),
        },
    ],
    source: include_str!("text_fields.rs"),
};

// example: plain
fn plain(ui: &mut Ui<'_>, state: &mut State) {
    let field = ui.entry(260.0, state.text("name"), "Project name", "Project name");
    if field.submitted {
        *state.count("named", 0) += 1;
    }
    let named = *state.count("named", 0);
    ui.text(Token::Metadata, format!("Enter was pressed {named} times"));
}
// end

// example: secret
fn secret(ui: &mut Ui<'_>, state: &mut State) {
    let entry = Entry::new("Access token", 260.0).hint("Access token");
    ui.enter(entry.secret(), state.text("token"));
}
// end

// example: search
fn search(ui: &mut Ui<'_>, state: &mut State) {
    let find = Find {
        hint: "Search apps",
        ..Find::new("Search apps")
    };
    ui.find(320.0, find, state.text("query"));
}
// end

// example: search_large
fn search_large(ui: &mut Ui<'_>, state: &mut State) {
    let find = Find::new("Search apps");
    ui.find_large(480.0, find, state.text("large query"));
}
// end

// example: code_name
fn code_name(ui: &mut Ui<'_>, state: &mut State) {
    let entry = Entry::new("App id", 320.0).hint("io.example.App");
    ui.enter(entry.mono(), state.text("app id"));
}
// end

// example: lines
fn lines(ui: &mut Ui<'_>, state: &mut State) {
    let entry = Entry::new("Message", 420.0).hint("What happened?");
    ui.enter(entry.lines(4), state.text("message"));
}
// end

// example: document
fn document(ui: &mut Ui<'_>, state: &mut State) {
    let (text, caret) = state.document("poem", "Roses are red,\nviolets are blue.\n");
    let width = ui.width();
    ui.region(width, 140.0, |ui| {
        ui.document(Document::new("poem", "Poem", 14.0).wrap(true), text, caret);
    });
    ui.text(Token::Metadata, format!("At letter {}", caret.at));
}
// end
