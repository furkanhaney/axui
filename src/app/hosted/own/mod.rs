//! A second desktop backend for hosted apps: Axui's own drawing, with no egui
//! context. Behind the `own-backend` feature, and the one that is used where
//! that is on; `AXUI_BACKEND=egui` goes back to egui where that is built in too.
//!
//! From the ground up:
//!
//! - `raster`, `facets`, `list` and `text` turn shapes and words into pixels;
//! - `input` and `core` hold what a window hears and remembers;
//! - `brush`, `icons` and `flow` draw and lay out, and `scroll` shows what is
//!   larger than its room;
//! - `editor` is what typing does, over `text::unicode`, and `clipboard` what
//!   was copied;
//! - `pane` is a part of the page, `nests` and `grid` put parts inside each
//!   other, and `controls`, `fields`, `choices`, `settings`, `cards`,
//!   `figures`, `lists`, `table`, `sliders`, `numbers`, `swatch`, `level`,
//!   `chart`, `marks` and `pictures` are what is in them;
//! - `prose` is text to read, of any length, `passages` in any script,
//!   `document` one to write, and `capture` a part that everything typed and
//!   pressed goes to;
//! - `listing` is many things in one place, to choose and carry, `explorer` the
//!   files of a folder and `tabs` the documents that are open;
//! - `page`, `panels`, `side`, `sidebar`, `filters`, `sheet`, `menu` and `notices` are
//!   what a window is divided into and what comes over it;
//! - `scenes` fetches what an app drew itself on the graphics device;
//! - `parts`, `surface` and `page` are the interface apps are written to;
//! - `shell` is the title bar and what else surrounds every page, with `mark`
//!   and `switcher` for what its mark opens, and `guests` puts other apps in it;
//! - `said` is what a part says of itself to who does not see it, `tree` the
//!   page made of that, and `asks` what is asked back;
//! - `window`, `view`, `keys`, `wayland`, `saved` and `older` are the desktop. Only these name a
//!   windowing library, so the rest can move to a host without one. `still` runs a page
//!   on that rest alone, for a test, `unseen` for a stopwatch, and `bare` on a machine without windows.
use super::{App, Host};
use crate::app::runtime::{answered, AppSpec, Harness};
use std::ffi::OsString;

#[cfg(test)]
mod ask_tests;
mod asks;
pub mod bare;
mod brush;
mod capture;
mod cards;
mod chart;
mod choices;
pub(crate) mod clipboard;
mod colors;
mod controls;
pub(crate) mod core;
mod document;
#[cfg(test)]
mod document_tests;
mod editor;
mod explorer;
pub(crate) mod facets;
mod fields;
mod figures;
mod filters;
mod flow;
#[cfg(test)]
mod form_tests;
mod grid;
mod guests;
#[cfg(test)]
mod host_tests;
mod icons;
pub(crate) mod input;
#[cfg(not(target_os = "mosaicos"))]
mod keys;
mod level;
pub(crate) mod list;
mod listing;
#[cfg(test)]
mod listing_tests;
mod lists;
mod mark;
mod marks;
mod menu;
mod menu_rows;
#[cfg(test)]
mod menu_tests;
mod nests;
mod notices;
mod numbers;
mod older;
mod page;
#[cfg(test)]
mod page_tests;
mod pane;
mod panels;
#[cfg(test)]
mod part_tests;
mod parts;
mod passages;
mod picture;
mod pictures;
mod prose;
pub(crate) mod raster;
mod said;
mod saved;
#[cfg(feature = "wgpu")]
mod scenes;
#[cfg(test)]
mod script_tests;
mod scroll;
mod settings;
mod sheet;
mod shell;
mod side;
mod sidebar;
mod sliders;
mod spans;
#[cfg(feature = "accesskit")]
pub(crate) mod still;
mod surface;
mod swatch;
#[cfg(test)]
mod sweep_tests;
mod switcher;
mod table;
mod tabs;
#[cfg(test)]
mod tests;
mod text;
pub(crate) mod tree;
#[cfg(test)]
mod tree_pages;
#[cfg(all(test, feature = "egui"))]
mod tree_tests;
pub(super) mod unseen;
#[cfg(not(target_os = "mosaicos"))]
mod view;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(not(target_os = "mosaicos"))]
mod window;
mod work;

/// Whether this backend is the one to use: it is, unless there is egui to go
/// back to and the person asks for that.
pub fn wanted() -> bool {
    cfg!(not(feature = "egui"))
        || std::env::var_os("AXUI_BACKEND").is_none_or(|name| name != "egui")
}

pub fn run<A: App + 'static>(
    spec: AppSpec,
    build: impl FnOnce(&Host<'_>, Harness, Vec<OsString>) -> A + 'static,
) -> Result<(), String> {
    let Some(args) = answered(&spec)? else {
        return Ok(());
    };
    #[cfg(not(target_os = "mosaicos"))]
    return window::run(spec, args, build);
    #[cfg(target_os = "mosaicos")]
    {
        drop((args, build));
        Err("MosaicOS has no windows: see `hosted::bare`".to_owned())
    }
}
