//! Opens an app in a window of its own, on whichever backend there is.
use super::{App, Host};
use crate::app::runtime::{AppSpec, Harness};
use std::ffi::OsString;

/// Opens the app in a window of its own.
pub fn run<A: App + 'static>(
    spec: AppSpec,
    build: impl FnOnce(Harness) -> A + 'static,
) -> Result<(), String> {
    run_with_host(spec, move |_, harness| build(harness))
}
/// [`run`] for an app that reads what it saved or sets its theme on start.
pub fn run_with_host<A: App + 'static>(
    spec: AppSpec,
    build: impl FnOnce(&Host<'_>, Harness) -> A + 'static,
) -> Result<(), String> {
    run_with_args(spec, move |host, harness, _| build(host, harness))
}
/// [`run_with_host`] for an app that opens what the command line names.
pub fn run_with_args<A: App + 'static>(
    spec: AppSpec,
    build: impl FnOnce(&Host<'_>, Harness, Vec<OsString>) -> A + 'static,
) -> Result<(), String> {
    if spec.private.is_some() {
        return Err(format!(
            "{} is private: start it with run_private",
            spec.name
        ));
    }
    run_any(spec, build)
}
pub(super) fn run_any<A: App + 'static>(
    spec: AppSpec,
    build: impl FnOnce(&Host<'_>, Harness, Vec<OsString>) -> A + 'static,
) -> Result<(), String> {
    #[cfg(all(
        feature = "own-backend",
        not(any(target_os = "android", target_arch = "wasm32"))
    ))]
    if super::own::wanted() {
        return super::own::run(spec, build);
    }
    #[cfg(feature = "egui")]
    return super::desktop::open(spec, build);
    #[cfg(not(feature = "egui"))]
    {
        drop(build);
        Err(format!(
            "{}: Axui was built without anything to draw a window here",
            spec.name
        ))
    }
}
