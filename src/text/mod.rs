//! Interface strings, numeral conventions, and Unicode text controls.

pub mod controls;
pub mod numerals;
pub mod strings;
pub mod unicode;

#[path = "../../external/cosmic-text/src/lib.rs"]
#[allow(dead_code, unused_imports, mismatched_lifetime_syntaxes)]
pub(crate) mod backend;
