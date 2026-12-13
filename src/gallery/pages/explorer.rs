use std::path::PathBuf;
use std::sync::Mutex;

use egui::Ui;

use crate::components::explorer::{Explorer, Show};
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "explorer",
    title: "Explorer",
    group: Group::Navigation,
    icon: Icon::Folder,
    summary: "A folder's tree on the left of a document app: Edit's project, Reader's \
              notes. It is a side pane with role \"explorer\", one width across apps. \
              The app keeps an Explorer, says which entries show or are greyed, and \
              decides what opening a file means; the rest is standard: keys, type-ahead, \
              the filter, the right-click menus, rename in place, drag to move (Ctrl to \
              copy), the Trash and Ctrl+Z. Nothing is ever deleted for good. An app \
              whose own side panel holds the tree (Files) draws it with `show_tree`.",
    api: &[
        "components::explorer::Explorer",
        "components::explorer::ExplorerResponse",
        "components::explorer::Entry",
        "components::explorer::Show",
        "components::explorer::OpenOn",
        "components::explorer::Change",
        "components::explorer::Ops",
        "components::explorer::EXPLORER",
        "components::explorer::ROW_HEIGHT",
        "components::explorer::free_name",
        "components::explorer::name_problem",
        "components::explorer::copy_path",
        "components::explorer::move_path",
    ],
    accessibility: &[
        "Click into the tree, then Up/Down/Left/Right, Home/End and Enter work as in \
         any file tree; typing jumps to a name.",
        "Every menu command has a key: F2 renames, Delete moves to the Trash, \
         Ctrl+C/X/V copy, cut and paste, Ctrl+Z undoes. Dragging is never the only way.",
    ],
    playground: None,
    examples: &[Example {
        id: "notes",
        title: "Folders and Markdown",
        about: "Reader's setup: folders and Markdown only, names without extensions, and \
                \"New Document\" making .md files. This is a scratch folder; change what you \
                like.",
        run: notes,
    }],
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

// example: notes
fn notes(ui: &mut Ui, state: &mut State) {
    let mut kept = NOTES.lock().unwrap_or_else(|e| e.into_inner());
    let explorer = kept.get_or_insert_with(|| {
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
    });
    ui.allocate_ui(egui::vec2(ui.available_width(), 300.0), |ui| {
        let response = explorer.show_inside(ui);
        if let Some(path) = response.opened {
            *state.text("explorer opened") = path.display().to_string();
        }
        egui::CentralPanel::default().show_inside(ui, |ui| {
            let opened = state.text("explorer opened");
            ui.label(if opened.is_empty() {
                "Open a note".to_owned()
            } else {
                format!("Opened {opened}")
            });
        });
    });
}
// end
