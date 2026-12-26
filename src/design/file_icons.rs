//! The standard picture for a file or folder, by its name.
//!
//! One table for every app that lists files (Explorer, Files, tabs of open
//! documents), so a `Cargo.toml` looks the same wherever it appears. Each
//! entry is a mark (a line icon, or a short badge such as `RS` for languages
//! with no natural picture) and a tone taken from the palette, so the icons
//! follow the theme. An app that wants a different picture for some names
//! builds its own [`FileIcon`] for those and asks this table for the rest.

use std::path::Path;
use std::sync::Arc;

use egui::{Align2, Color32, FontFamily, FontId, Painter, Rect, Vec2};

use crate::design::icons::{draw_icon, no_icons, Icon};
use crate::design::palette::Palette;
use crate::design::typography::ATLAS_PRIMARY_SEMIBOLD;
use crate::surface::Ink;

/// What is drawn: a line icon, or a badge of one to three letters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileMark {
    Icon(Icon),
    Badge(&'static str),
}

/// Which palette color a mark takes. Named by hue, not meaning, so a
/// language can borrow whichever color suits it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileTone {
    /// `palette.accent`.
    Accent,
    /// `palette.danger`.
    Red,
    /// `palette.star`.
    Gold,
    /// `palette.ok`.
    Green,
    /// `palette.warn`: ordinary folders.
    Amber,
    /// `palette.fg_dim`: configuration and plain files.
    Dim,
    /// `palette.fg_faint`: generated or disposable things.
    Faint,
}

impl FileTone {
    pub fn color(self, palette: &Palette) -> Color32 {
        match self {
            Self::Accent => palette.accent,
            Self::Red => palette.danger,
            Self::Gold => palette.star,
            Self::Green => palette.ok,
            Self::Amber => palette.warn,
            Self::Dim => palette.fg_dim,
            Self::Faint => palette.fg_faint,
        }
    }

    /// The same, for what is drawn on a [`Canvas`](crate::surface::Canvas).
    pub const fn ink(self) -> Ink {
        match self {
            Self::Accent => Ink::ACCENT,
            Self::Red => Ink::DANGER,
            Self::Gold => Ink::GOLD,
            Self::Green => Ink::GOOD,
            Self::Amber => Ink::WARN,
            Self::Dim => Ink::DIM,
            Self::Faint => Ink::FAINT,
        }
    }
}

/// A file's picture: a mark and its tone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileIcon {
    pub mark: FileMark,
    pub tone: FileTone,
}

impl FileIcon {
    pub const fn icon(icon: Icon, tone: FileTone) -> Self {
        Self {
            mark: FileMark::Icon(icon),
            tone,
        }
    }

    pub const fn badge(text: &'static str, tone: FileTone) -> Self {
        Self {
            mark: FileMark::Badge(text),
            tone,
        }
    }

    /// The picture for a path, folder or file.
    pub fn for_path(path: &Path, is_dir: bool) -> Self {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy())
            .unwrap_or_default();
        if is_dir {
            Self::for_folder(&name)
        } else {
            Self::for_file(&name)
        }
    }

    /// A folder, by its name. Well-known names get their own picture;
    /// everything else is an amber folder.
    pub fn for_folder(name: &str) -> Self {
        use FileTone::*;
        let (icon, tone) = match name.to_ascii_lowercase().as_str() {
            "src" | "source" => (Icon::Modules, Green),
            "test" | "tests" | "spec" | "specs" => (Icon::Checklist, Red),
            "doc" | "docs" | "documentation" | "documents" | "blogs" => (Icon::TextDoc, Accent),
            "data" | "dataset" | "datasets" => (Icon::Layers, Gold),
            "assets" | "images" | "media" | "pictures" | "photos" => (Icon::Image, Accent),
            "music" | "audio" | "sounds" => (Icon::Audio, Accent),
            "videos" | "movies" => (Icon::Video, Accent),
            "downloads" => (Icon::ArrowDown, Accent),
            "fonts" => (Icon::TypeT, Accent),
            "scripts" | "tools" | "bin" => (Icon::Pulse, Accent),
            "build" | "dist" | "out" | "target" | "node_modules" => (Icon::Box, Faint),
            "archive" | "attic" | "vendor" | "external" => (Icon::Queue, Faint),
            "scratch" | "scratchpad" | "temp" | "tmp" | "trash" => (Icon::Erase, Faint),
            "lib" | "library" | "libs" | "crates" | "packages" => (Icon::Layers, Amber),
            ".git" | ".github" | ".gitlab" | ".vscode" | ".idea" | ".cargo" | ".config" => {
                (Icon::Gear, Dim)
            }
            ".claude" | ".agents" => (Icon::Sparkle, Dim),
            "examples" | "samples" | "studies" | "labs" => (Icon::Sparkle, Amber),
            "ax" => (Icon::Folder, Red),
            _ => (Icon::Folder, Amber),
        };
        Self::icon(icon, tone)
    }

    /// A file, by its name: a few whole names first (`Cargo.toml`,
    /// `README.md`), then the extension.
    pub fn for_file(name: &str) -> Self {
        use FileTone::*;
        let lower = name.to_ascii_lowercase();
        let whole = match lower.as_str() {
            "readme" | "readme.md" | "readme.txt" => Some(Self::icon(Icon::TextDoc, Accent)),
            "contributing.md" => Some(Self::icon(Icon::Plus, Green)),
            "trademark.md" => Some(Self::icon(Icon::Tag, Gold)),
            "license" | "license.md" | "license.txt" | "copying" | "copying.md" => {
                Some(Self::icon(Icon::Checklist, Gold))
            }
            "third_party.md" | "third-party.md" | "notice" | "notice.md" => {
                Some(Self::icon(Icon::Layers, Amber))
            }
            "agents.md" | "claude.md" | "gemini.md" => Some(Self::icon(Icon::Chip, Accent)),
            "cargo.toml" => Some(Self::icon(Icon::Cube, Amber)),
            "package.json" | "pyproject.toml" => Some(Self::icon(Icon::Modules, Amber)),
            "cargo.lock" | "package-lock.json" | "pnpm-lock.yaml" | "yarn.lock" | "uv.lock"
            | "poetry.lock" => Some(Self::icon(Icon::Lock, Gold)),
            ".gitignore" | ".ignore" | ".gitattributes" | ".gitmodules" => {
                Some(Self::icon(Icon::Flag, Red))
            }
            "dockerfile" | "containerfile" => Some(Self::icon(Icon::Box, Accent)),
            "makefile" | "justfile" => Some(Self::icon(Icon::Gear, Dim)),
            _ => None,
        };
        if let Some(icon) = whole {
            return icon;
        }
        let extension = match lower.rsplit_once('.') {
            Some((stem, extension)) if !stem.is_empty() => extension,
            _ => "",
        };
        match extension {
            "md" | "markdown" | "txt" | "rst" | "org" => Self::icon(Icon::TextDoc, Accent),
            "pdf" | "epub" | "djvu" => Self::badge("PDF", Red),
            "rs" => Self::badge("RS", Red),
            "py" | "pyi" => Self::badge("PY", Gold),
            "ax" => Self::icon(Icon::Axe, Red),
            "js" | "jsx" | "mjs" | "cjs" => Self::badge("JS", Gold),
            "ts" | "tsx" => Self::badge("TS", Accent),
            "c" | "h" => Self::badge("C", Accent),
            "cc" | "cpp" | "cxx" | "hpp" | "hh" => Self::badge("C++", Accent),
            "go" => Self::badge("GO", Accent),
            "java" | "kt" | "kts" => Self::badge("JV", Red),
            "rb" => Self::badge("RB", Red),
            "swift" => Self::badge("SW", Red),
            "lua" => Self::badge("LUA", Accent),
            "html" | "htm" | "xml" => Self::badge("<>", Red),
            "css" | "scss" => Self::badge("#", Accent),
            "sql" => Self::icon(Icon::Layers, Gold),
            "sh" | "bash" | "zsh" | "fish" => Self::icon(Icon::Keyboard, Green),
            "toml" | "yaml" | "yml" | "json" | "jsonc" | "ini" | "conf" | "cfg" => {
                Self::icon(Icon::Gear, Dim)
            }
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "ico" | "avif" => {
                Self::icon(Icon::Image, Green)
            }
            "wav" | "mp3" | "flac" | "ogg" | "opus" | "m4a" => Self::icon(Icon::Audio, Accent),
            "mp4" | "mov" | "mkv" | "webm" | "avi" => Self::icon(Icon::Video, Accent),
            "csv" | "tsv" | "parquet" | "sqlite" | "db" | "xlsx" | "ods" => {
                Self::icon(Icon::Layers, Gold)
            }
            "ttf" | "otf" | "woff" | "woff2" => Self::icon(Icon::TypeT, Accent),
            "zip" | "gz" | "xz" | "tar" | "zst" | "bz2" | "7z" => Self::icon(Icon::Box, Faint),
            _ => Self::icon(Icon::File, Dim),
        }
    }

    pub fn color(self, palette: &Palette) -> Color32 {
        self.tone.color(palette)
    }

    /// Draw the mark centred in `rect`, sized to its shorter side. Like
    /// every icon it draws nothing in the no-icons harness mode.
    pub fn paint(self, painter: &Painter, rect: Rect, palette: &Palette) {
        self.paint_in(painter, rect, self.color(palette));
    }

    /// How large a badge's letters are in a slot of size 1. Three letters need
    /// a smaller face to stay inside it.
    pub(crate) fn badge_scale(text: &str) -> f32 {
        if text.chars().count() > 2 {
            0.42
        } else {
            0.55
        }
    }

    /// Draw in a given color: greyed for a dimmed row, say.
    pub fn paint_in(self, painter: &Painter, rect: Rect, color: Color32) {
        let side = rect.width().min(rect.height());
        let square = Rect::from_center_size(rect.center(), Vec2::splat(side));
        match self.mark {
            FileMark::Icon(icon) => draw_icon(painter, square, icon, color),
            FileMark::Badge(text) => {
                if no_icons() {
                    return;
                }
                let scale = Self::badge_scale(text);
                painter.text(
                    square.center(),
                    Align2::CENTER_CENTER,
                    text,
                    FontId::new(
                        side * scale,
                        FontFamily::Name(Arc::<str>::from(ATLAS_PRIMARY_SEMIBOLD)),
                    ),
                    color,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests;
