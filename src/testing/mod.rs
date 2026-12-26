//! Accessibility inspection, interaction witnesses, and acceptance tools.

#[cfg(all(feature = "app", feature = "egui"))]
pub mod acceptance;
#[cfg(feature = "accesskit")]
pub mod accessibility;
#[cfg(all(feature = "app", feature = "accesskit"))]
pub mod bench;
#[cfg(feature = "accesskit")]
pub mod drive;
pub mod pointer_gestures;

pub use crate::app::folders::Folders;

#[cfg(all(test, feature = "egui"))]
pub(crate) static SWITCH_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
