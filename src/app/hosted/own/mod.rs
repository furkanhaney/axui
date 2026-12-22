//! A second desktop backend for hosted apps: Axui's own drawing, with no egui
//! context. Unfinished, behind the `own-backend` feature, and chosen at run
//! time by `AXUI_BACKEND=own`. It runs Snake, SOS, Contacts and Characters; a part it does not have
//! shows as a box saying so (`unbuilt`).
//!
//! From the ground up:
//!
//! - `raster`, `list` and `text` turn shapes and words into pixels;
//! - `input` and `core` hold what a window hears and remembers;
//! - `brush`, `icons` and `flow` draw and lay out, and `scroll` shows what is
//!   larger than its room;
//! - `editor` is what typing does, over `text::unicode`, and `clipboard` what
//!   was copied;
//! - `pane` is a part of the page, `nests` and `grid` put parts inside each
//!   other, and `controls`, `fields`, `choices`, `settings`, `cards`,
//!   `figures`, `lists` and `table` are what is in them;
//! - `page`, `panels`, `sidebar`, `sheet`, `menu` and `notices` are what a window is
//!   divided into and what comes over it;
//! - `parts`, `surface` and `page` are the interface apps are written to;
//! - `shell` is the title bar and what else surrounds every page;
//! - `window`, `view`, `keys` and `saved` are the desktop. Only these name a
//!   windowing library, so the rest can move to a host without one.
use super::{App, Host};
use crate::app::runtime::{seam, AppSpec, Harness, Seam};
use std::ffi::OsString;

mod brush;
mod cards;
mod choices;
mod clipboard;
mod colors;
mod controls;
mod core;
mod document;
#[cfg(test)]
mod document_tests;
mod editor;
mod fields;
mod figures;
mod flow;
#[cfg(test)]
mod form_tests;
mod grid;
mod icons;
mod input;
mod keys;
mod list;
mod lists;
mod menu;
mod nests;
mod notices;
mod page;
#[cfg(test)]
mod page_tests;
mod pane;
mod panels;
mod parts;
mod raster;
mod saved;
mod scroll;
mod settings;
mod sheet;
mod shell;
mod sidebar;
mod surface;
mod table;
#[cfg(test)]
mod tests;
mod text;
mod unbuilt;
mod view;
mod window;

fn asked(spec: &AppSpec) -> Seam {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    seam(spec, &args)
}

/// Whether to open the window here. `--help` and the like open none, so they
/// are left to the usual runner.
pub fn chosen(spec: &AppSpec) -> bool {
    let own = std::env::var_os("AXUI_BACKEND").is_some_and(|name| name == "own");
    own && matches!(asked(spec), Seam::Launch(_))
}

pub fn run<A: App + 'static>(
    spec: AppSpec,
    build: impl FnOnce(&Host<'_>, Harness, Vec<OsString>) -> A + 'static,
) -> Result<(), String> {
    let args = match asked(&spec) {
        Seam::Launch(args) => args,
        _ => Vec::new(),
    };
    window::run(spec, args, build)
}
