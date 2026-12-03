//! The verb seam on a host without Unix sockets (wasm32): the same public
//! surface as `verbs.rs`, and nobody on the other end. `listen` is `None`,
//! `send` is `false` — the degradation the real seam already promises when
//! there is nowhere to bind, so an app compiles unchanged and runs on, deaf.

use std::path::{Path, PathBuf};

/// Select the tab after the active one (wrapping).
pub const NEXT_TAB: &str = "next-tab";
/// Select the tab before the active one (wrapping).
pub const PREVIOUS_TAB: &str = "previous-tab";
/// Close the active tab.
pub const CLOSE_TAB: &str = "close-tab";
/// Open a fresh tab beside the active one.
pub const NEW_TAB: &str = "new-tab";

/// No socket directory on this host.
#[must_use]
pub fn socket_dir() -> Option<PathBuf> {
    None
}

/// A verb that can never arrive here; the type exists so a consumer's match compiles.
#[derive(Debug)]
pub struct Verb {
    /// The verb name, trimmed — compare against the constants above.
    pub name: String,
}

impl Verb {
    /// Answer the caller: nobody is waiting.
    pub fn reply(self, _handled: bool) {}
}

/// A listener that cannot be opened on this host.
pub struct Verbs {
    path: PathBuf,
}

impl Verbs {
    /// Always `None`: there is nowhere to bind.
    #[must_use]
    pub fn listen(_app_id: &str, _ctx: &egui::Context) -> Option<Self> {
        None
    }

    /// Always `None`: there is nowhere to bind.
    #[must_use]
    pub fn listen_in(_dir: &Path, _app_id: &str, _ctx: &egui::Context) -> Option<Self> {
        None
    }

    /// Nothing ever arrives.
    #[must_use]
    pub fn poll(&self) -> Vec<Verb> {
        Vec::new()
    }

    /// The path this instance would answer on.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Same shape as the real one; `act` is never called.
pub fn handle(verbs: &Verbs, _ctx: &egui::Context, _act: impl FnMut(&str) -> bool) {
    let _ = verbs.poll();
}

/// No instance can be listening on this host.
#[must_use]
pub fn send(_app_id: &str, _verb: &str) -> bool {
    false
}

/// No instance can be listening on this host.
#[must_use]
pub fn send_in(_dir: &Path, _app_id: &str, _verb: &str) -> bool {
    false
}

/// No instance can be listening on this host.
#[must_use]
pub fn send_to(_path: &Path, _verb: &str) -> bool {
    false
}
