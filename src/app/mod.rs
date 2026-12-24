//! Application lifecycle, hosting, preferences, and platform services.

pub mod catalogue;
pub mod close_guard;
#[cfg(feature = "app")]
pub mod dome;
#[cfg(not(target_arch = "wasm32"))]
pub mod enabled;
pub mod host;
pub mod identity;
pub mod oracle;
pub mod partition_store;
pub mod preferences;
pub mod prefs;
#[cfg(feature = "app")]
pub mod runtime;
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
