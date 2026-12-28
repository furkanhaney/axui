//! Application lifecycle, hosting, preferences, and platform services.

// Without the `app` feature only settings and thumbnails are written.
#[cfg_attr(not(feature = "app"), allow(dead_code))]
pub(crate) mod atomic;
#[cfg(all(target_arch = "wasm32", feature = "app"))]
mod browser;
#[cfg_attr(not(feature = "app"), allow(dead_code))]
pub(crate) mod cache;
pub mod catalogue;
pub mod close_guard;
#[cfg(feature = "app")]
pub mod commands;
#[cfg(feature = "app")]
pub mod dome;
#[cfg(not(target_arch = "wasm32"))]
pub mod enabled;
#[cfg(feature = "app")]
pub mod file_dialog;
#[cfg(all(test, feature = "accesskit"))]
mod file_dialog_tests;
pub mod files;
pub(crate) mod folders;
pub mod host;
pub mod identity;
pub mod oracle;
pub mod partition_store;
pub mod preferences;
pub mod prefs;
#[cfg(feature = "app")]
pub mod private;
#[cfg(feature = "app")]
pub mod runtime;
#[cfg(feature = "app")]
pub mod sharing;
#[cfg(feature = "app")]
pub mod store;
#[cfg(unix)]
pub mod verbs;
#[cfg(feature = "app")]
pub(crate) mod window_identity;
#[cfg(feature = "app")]
pub mod windows;

#[cfg(not(unix))]
#[path = "verbs/stub.rs"]
pub mod verbs;

#[cfg(feature = "app")]
pub mod hosted;
