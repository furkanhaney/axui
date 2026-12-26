//! How an app is entered in a host's list, without a word about the toolkit.
//!
//! [`AppRegistration`] is the older way, whose apps are made for the desktop's
//! toolkit. It turns into a [`Registration`], so a host takes both.
use super::{App, Host};
#[cfg(feature = "egui")]
use crate::app::runtime::hosting::{AppFactory, AppRegistration};
use crate::app::runtime::{AppSpec, Harness};
use std::ffi::OsString;

/// Makes the app: what it may ask while it starts, its harness, and what it is
/// to open. An error is shown instead of a page.
pub type Create = fn(&Host<'_>, Harness, Vec<OsString>) -> Result<Box<dyn App>, String>;

/// An app a host can show. [`Host::admit`] starts it.
#[derive(Clone, Copy)]
pub struct Registration {
    pub(in crate::app) spec: AppSpec,
    pub(in crate::app) legacy_keys: &'static [&'static str],
    pub(in crate::app) create: Maker,
}

/// Who makes the app.
#[derive(Clone, Copy)]
pub(in crate::app) enum Maker {
    Neutral(Create),
    /// Needs a window of the toolkit's to start in.
    #[cfg(feature = "egui")]
    Toolkit(AppFactory),
}

impl Registration {
    pub const fn new(spec: AppSpec, create: Create) -> Self {
        Self {
            spec,
            legacy_keys: &[],
            create: Maker::Neutral(create),
        }
    }
    /// The unscoped keys this app owned in a host before this one. They are
    /// read until the app is first saved.
    pub const fn legacy_keys(self, keys: &'static [&'static str]) -> Self {
        Self {
            legacy_keys: keys,
            ..self
        }
    }
    pub const fn spec(&self) -> &AppSpec {
        &self.spec
    }
}

#[cfg(feature = "egui")]
impl From<AppRegistration> for Registration {
    fn from(old: AppRegistration) -> Self {
        Self {
            spec: old.spec,
            legacy_keys: old.legacy_keys,
            create: Maker::Toolkit(old.create),
        }
    }
}
