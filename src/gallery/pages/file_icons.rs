use crate::app::hosted::{Find, Ui};
use crate::design::file_icons::{FileIcon, FileTone};
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "file_icons",
    title: "File icons",
    group: Group::Foundations,
    icon: Icon::File,
    summary: "The standard picture for a file or folder, chosen from its name: a line \
              icon, or a short badge for languages, in an ink of the theme. Every app \
              that lists files uses this one table, so a file looks the same \
              everywhere. An app may answer some names itself and ask the table for \
              the rest.",
    api: &[
        "design::file_icons::FileIcon",
        "design::file_icons::FileMark",
        "design::file_icons::FileTone",
        "Ui::file_icon_at",
        "Ui::file_icon_in",
    ],
    egui: &[],
    accessibility: &[
        "The icon decorates a row that already shows the name; it is never the only \
         label.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "names",
            title: "Names and their pictures",
            about: "Type a file name to see its icon. Folders are on the first row.",
            run: Part(names),
        },
        Example {
            id: "own_picture",
            title: "An app's own picture",
            about: "Answer the names your app cares about; leave the rest to the table.",
            run: Part(own_picture),
        },
    ],
    source: include_str!("file_icons.rs"),
};

const FOLDERS: [&str; 6] = ["src", "docs", "tests", "target", ".git", "notes"];
const FILES: [&str; 14] = [
    "README.md",
    "Cargo.toml",
    "Cargo.lock",
    "main.rs",
    "app.py",
    "index.ts",
    "style.css",
    "settings.json",
    "photo.jpg",
    "song.flac",
    "paper.pdf",
    "build.sh",
    "backup.tar.gz",
    "mystery",
];

fn tile(ui: &mut Ui<'_>, icon: FileIcon, name: &str) {
    ui.region(112.0, 64.0, |ui| {
        ui.stack(|ui| {
            let room = ui.claim(22.0, 22.0);
            ui.file_icon_at(room, icon);
            ui.text(Token::Caption, name);
        });
    });
}

// example: names
fn names(ui: &mut Ui<'_>, state: &mut State) {
    let name = state.text("file icon name");
    let find = Find {
        hint: "Try a file name",
        clear: Some("Clear name"),
        ..Find::new("File name")
    };
    ui.find(260.0, find, name);
    if !name.is_empty() {
        tile(ui, FileIcon::for_file(name), name);
    }
    ui.wrapped(8.0, |ui| {
        for folder in FOLDERS {
            tile(ui, FileIcon::for_folder(folder), folder);
        }
    });
    ui.wrapped(8.0, |ui| {
        for file in FILES {
            tile(ui, FileIcon::for_file(file), file);
        }
    });
}
// end

// example: own_picture
fn own_picture(ui: &mut Ui<'_>, _state: &mut State) {
    // A drawing app marks its own documents; everything else is standard.
    let icon_for = |name: &str| {
        if name.ends_with(".sketch") {
            FileIcon::icon(Icon::Paint, FileTone::Accent)
        } else {
            FileIcon::for_file(name)
        }
    };
    ui.row(|ui| {
        for name in ["cover.sketch", "cover.png", "notes.md"] {
            tile(ui, icon_for(name), name);
        }
    });
}
// end
