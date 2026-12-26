//! The skeleton of a screen: the body, the bands above and below it, the rails beside it,
//! and the one row shape every band uses.
//!
//! Every app on the kit rebuilds this skeleton by hand in raw egui: `CentralPanel::default`
//! (26 repos), `Frame::NONE` (24), `TopBottomPanel::top` (17), `Layout::right_to_left` +
//! `Align::Center` (17), `SidePanel::left` (13), `TopBottomPanel::bottom` (10) — the second
//! door named in `docs/egui.md`'s "three doors": page scaffolding the kit never provided,
//! rebuilt fresh in every app rather than shared here. This module closes it: one call per
//! band or rail, framed or bare, so a page reaches for `page::top`/`page::left`/`page::body`
//! instead of naming `egui::TopBottomPanel`/`egui::SidePanel`/`egui::CentralPanel` itself.
//!
//! The `_framed` twin of each function exists because most bands paint no chrome of their
//! own (`Frame::NONE`, the plain form) while some need a semantic frame from [`crate::components::panel`]
//! or a caller-built one — never a bare `egui::Frame::new()` typed out again at the call
//! site.
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

/// The room between a scrolling page's content and the window, on every side.
pub const MARGIN: f32 = 16.0;

#[cfg(all(test, feature = "egui"))]
#[path = "tests.rs"]
mod page_tests;
