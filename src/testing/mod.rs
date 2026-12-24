//! Accessibility inspection, interaction witnesses, and acceptance tools.

#[cfg(feature = "app")]
pub mod acceptance;
#[cfg(feature = "accesskit")]
pub mod accessibility;
#[cfg(all(feature = "app", feature = "accesskit"))]
pub mod bench;
#[cfg(feature = "accesskit")]
pub mod drive;
pub mod pointer_gestures;

pub use crate::app::folders::Folders;

#[cfg(test)]
pub(crate) static SWITCH_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
