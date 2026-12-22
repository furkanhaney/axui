//! A second desktop backend for hosted apps: Axui's own drawing, with no egui
//! context. Unfinished, behind the `own-backend` feature, and chosen at run
//! time by `AXUI_BACKEND=own`. It runs Snake; a part it does not have shows
//! as a box saying so (`unbuilt`).
//!
//! From the ground up:
//!
//! - `raster`, `list` and `text` turn shapes and words into pixels;
//! - `input` and `core` hold what a window hears and remembers;
//! - `brush`, `flow`, `pane`, `surface`, `controls`, `icons`, `sheet` and
//!   `page` are the page;
//! - `shell` is the title bar and what else surrounds every page;
//! - `window`, `view`, `keys` and `saved` are the desktop. Only these name a
//!   windowing library, so the rest can move to a host without one.
use super::{App, Host};
use crate::app::runtime::{seam, AppSpec, Harness, Seam};

mod brush;
mod colors;
mod controls;
mod core;
mod flow;
mod icons;
mod input;
mod keys;
mod list;
mod page;
mod pane;
mod raster;
mod saved;
mod sheet;
mod shell;
mod surface;
#[cfg(test)]
mod tests;
mod text;
mod unbuilt;
mod view;
mod window;

/// Whether to open the window here. `--help` and the like open none, so they
/// are left to the usual runner.
pub fn chosen(spec: &AppSpec) -> bool {
    let own = std::env::var_os("AXUI_BACKEND").is_some_and(|name| name == "own");
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    own && matches!(seam(spec, &args), Seam::Launch(_))
}

pub fn run<A: App + 'static>(
    spec: AppSpec,
    build: impl FnOnce(&Host<'_>, Harness) -> A + 'static,
) -> Result<(), String> {
    window::run(spec, build)
}
