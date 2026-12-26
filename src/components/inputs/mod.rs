//! Named editors for numbers and finite sets of choices.
//!
//! The application owns units, valid ranges and choice identities. Kit owns how
//! edits become values: displaying an imported value never repairs it, invalid
//! numeric input never reaches the model, and `changed` means an accepted edit.

#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

#[cfg(all(test, feature = "egui"))]
#[path = "tests.rs"]
mod tests;
