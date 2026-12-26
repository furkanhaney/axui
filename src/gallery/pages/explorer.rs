use std::path::PathBuf;
use std::sync::Mutex;

use crate::app::hosted::{Context, Ui};
use crate::components::explorer::{Explorer, Show};
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::{Part, Window};
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "explorer",
    title: "Explorer",
    group: Group::Navigation,
    icon: Icon::Folder,
    summary: "A folder's tree on the left of a document app: Edit's project, Reader's \
              notes. It has one width across apps. \
              The app keeps an Explorer, says which entries show or are greyed, and \
              decides what opening a file means; the rest is standard: keys, type-ahead, \
              the filter, the right-click menus, rename in place, drag to move (Ctrl to \
              copy), the Trash and Ctrl+Z. Nothing is ever deleted for good. An app \
              whose own panel holds the tree (Files) draws it with `explorer_tree`.",
    api: &[
        "Context::explorer",
        "Ui::explorer_tree",
        "Context::in_place_of_explorer",
        "components::explorer::Explorer",
        "components::explorer::ExplorerResponse",
        "components::explorer::Entry",
        "components::explorer::Show",
        "components::explorer::OpenOn",
        "components::explorer::Change",
        "components::explorer::Ops",
        "components::explorer::free_name",
        "components::explorer::name_problem",
        "components::explorer::copy_path",
        "components::explorer::move_path",
    ],
    egui: &[
        "components::explorer::EXPLORER",
        "components::explorer::ROW_HEIGHT",
    ],
    accessibility: &[
        "Click into the tree, then Up/Down/Left/Right, Home/End and Enter work as in \
         any file tree; typing jumps to a name.",
        "Every menu command has a key: F2 renames, Delete moves to the Trash, \
         Ctrl+C/X/V copy, cut and paste, Ctrl+Z undoes. Dragging is never the only way.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "notes",
            title: "Folders and Markdown",
            about: "Reader's setup: folders and Markdown only, names without extensions, and \
                    \"New Document\" making .md files. This is a scratch folder; change what \
                    you like.",
            run: Window(notes),
        },
        Example {
            id: "tree",
            title: "The tree alone",
            about: "The same Explorer in a part of the page.",
            run: Part(tree),
        },
    ],
    source: include_str!("explorer.rs"),
};

fn demo_folder() -> PathBuf {
    let root = std::env::temp_dir().join("axui-gallery-explorer/notes");
    if !root.exists() {
        for (path, text) in [
            ("ideas/garden.md", "# Garden\n"),
            ("ideas/kitchen.md", "# Kitchen\n"),
            ("journal/2026-12-11.md", "# Thursday\n"),
            ("journal/photo.jpg", ""),
            ("todo.md", "- [ ] Water the plants\n"),
            ("README.md", "# Notes\n"),
        ] {
            let path = root.join(path);
            let _ = std::fs::create_dir_all(path.parent().unwrap_or(&root));
            let _ = std::fs::write(path, text);
        }
    }
    root
}

/// An app keeps its Explorer in its own state; the gallery keeps one here.
static NOTES: Mutex<Option<Explorer>> = Mutex::new(None);

fn new_explorer() -> Explorer {
    let scratch = std::env::temp_dir().join("axui-gallery-explorer");
    Explorer::new("gallery", demo_folder())
        .show_when(|entry| {
            if entry.is_dir || entry.name.ends_with(".md") {
                Show::Shown
            } else {
                Show::Hidden
            }
        })
        .hide_extensions()
        .new_file_as("New Document", "md")
        .pane_file(scratch.join("pane.toml"))
        .memory(scratch.join("open.txt"))
        .trash(scratch.join("Trash"))
}

// example: notes
fn notes(ctx: &Context<'_>, state: &mut State) {
    let mut kept = NOTES.lock().unwrap_or_else(|e| e.into_inner());
    let explorer = kept.get_or_insert_with(new_explorer);
    let opened = state.text("explorer opened");
    if let Some(path) = ctx.explorer(explorer).opened {
        *opened = path.display().to_string();
    }
    ctx.scroll_column("page", 640.0, |ui| {
        if opened.is_empty() {
            ui.text(Token::Body, "Open a note");
        } else {
            ui.written(opened);
        }
    });
}
// end

// example: tree
fn tree(ui: &mut Ui<'_>, state: &mut State) {
    let mut kept = NOTES.lock().unwrap_or_else(|e| e.into_inner());
    let explorer = kept.get_or_insert_with(new_explorer);
    let width = ui.width();
    ui.region(width, 240.0, |ui| {
        if let Some(path) = ui.explorer_tree(explorer).opened {
            *state.text("explorer opened") = path.display().to_string();
        }
    });
}
// end
