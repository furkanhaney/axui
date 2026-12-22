//! Axui: reusable UI components, design tokens, Unicode text, and application hosting.
//!
//! Modules follow their responsibilities. Use [`prelude`] for the common component vocabulary.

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
