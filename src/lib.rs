//! Axui: reusable UI components, design tokens, Unicode text, and application hosting.
//!
//! Modules follow their responsibilities. Use [`prelude`] for the common component vocabulary.

// With no backend there is only what both of them are built on, much of it for
// them alone.
#![cfg_attr(
    not(any(feature = "egui", feature = "own-backend")),
    allow(dead_code, unused_imports)
)]

extern crate alloc;

pub mod app;
pub mod components;
pub mod design;
#[cfg(feature = "gallery")]
pub mod gallery;
pub mod prelude;
pub mod surface;
pub mod testing;
pub mod text;
