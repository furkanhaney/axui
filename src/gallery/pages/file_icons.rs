use egui::{Sense, Ui, Vec2};

use crate::components as kit;
use crate::components::labels::{A11y, ClearLabel, Placeholder};
use crate::design::file_icons::{FileIcon, FileTone};
use crate::design::icons::Icon;
use crate::design::palette;
use crate::design::typography::Token;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "file_icons",
    title: "File icons",
    group: Group::Foundations,
    icon: Icon::File,
    summary: "The standard picture for a file or folder, chosen from its name: a line \
              icon, or a short badge for languages, tinted from the palette. Every app \
              that lists files uses this one table, so a file looks the same \
              everywhere. An app may answer some names itself and ask the table for \
              the rest.",
    api: &[
        "design::file_icons::FileIcon",
        "design::file_icons::FileMark",
        "design::file_icons::FileTone",
    ],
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
            run: names,
        },
        Example {
            id: "own_picture",
            title: "An app's own picture",
            about: "Answer the names your app cares about; leave the rest to the table.",
            run: own_picture,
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

fn tile(ui: &mut Ui, icon: FileIcon, name: &str) {
    let pal = palette::current();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(112.0, 64.0), Sense::hover());
    let glyph = egui::Rect::from_center_size(
        egui::pos2(rect.center().x, rect.top() + 22.0),
        Vec2::splat(22.0),
    );
    icon.paint(ui.painter(), glyph, pal);
    Token::Caption.paint(
        ui.painter(),
        egui::pos2(rect.center().x, rect.bottom() - 12.0),
        egui::Align2::CENTER_CENTER,
        name,
        pal.fg_dim,
    );
}

// example: names
fn names(ui: &mut Ui, state: &mut State) {
    let name = state.text("file icon name");
    kit::search_field(
        ui,
        name,
        260.0,
        A11y("File name"),
        ClearLabel("Clear name"),
        Placeholder("Try a file name"),
    );
    if !name.is_empty() {
        ui.add_space(8.0);
        let typed = name.clone();
        tile(ui, FileIcon::for_file(&typed), &typed);
    }
    ui.add_space(12.0);
    ui.horizontal_wrapped(|ui| {
        for folder in FOLDERS {
            tile(ui, FileIcon::for_folder(folder), folder);
        }
    });
    ui.horizontal_wrapped(|ui| {
        for file in FILES {
            tile(ui, FileIcon::for_file(file), file);
        }
    });
}
// end

// example: own_picture
fn own_picture(ui: &mut Ui, _state: &mut State) {
    // A drawing app marks its own documents; everything else is standard.
    let icon_for = |name: &str| {
        if name.ends_with(".sketch") {
            FileIcon::icon(Icon::Paint, FileTone::Accent)
        } else {
            FileIcon::for_file(name)
        }
    };
    ui.horizontal_wrapped(|ui| {
        for name in ["cover.sketch", "cover.png", "notes.md"] {
            tile(ui, icon_for(name), name);
        }
    });
}
// end
