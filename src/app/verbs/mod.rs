//! The verb seam: how a voice daemon, an agent, or a script tells a running
//! kit app to do one named thing — `next-tab`, `previous-tab` — and learns
//! whether it did. The launcher's summon socket was the first of these (one
//! bar, `tab`/`summon` over a unix socket); this is that idea made shared, so
//! every app on the kit answers the same vocabulary through the same door,
//! and "next tab" spoken at Files, Reader, or Console means one thing.
//!
//! # The contract
//!
//! - Each running instance binds `<dir>/<app_id>.<pid>.sock`, where `<dir>` is
//!   `$RASAT_VERBS_DIR`, else `$XDG_RUNTIME_DIR/rasat-verbs`. The file goes
//!   with the [`Verbs`] value (drop removes it); a stale file from a crash is
//!   harmless — connects fail, and the sender skips it.
//! - A caller connects, writes one line — the verb name — and reads one line
//!   back: `ok` (done) or `no` (not this instance: unfocused, or a verb it does
//!   not speak). It is one round trip per verb; there is no session.
//! - The app answers from its frame: [`Verbs::listen`] wakes egui on arrival,
//!   [`handle`] gates on window focus and hands the rest to the app's own
//!   match. **Only the focused instance acts**: a sender broadcasts to every
//!   instance of an app and the focus gate makes exactly one say `ok`.
//! - A [`Verb`] never goes unanswered: an unreplied one says `no` on drop, so
//!   a forgotten arm or an early return cannot hang the caller.
//!
//! # The vocabulary
//!
//! Verbs are kebab-case, two words, and chosen to be things people do not say
//! in conversation — the voice grammar's whole trick is a closed set. The
//! constants below are the shared ones; an app may speak more, but a verb two
//! apps both mean should be named here, once.
//!
//! No `unsafe`, no dependency: `std::os::unix` sockets, one thread per listener.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

/// Select the tab after the active one (wrapping).
pub const NEXT_TAB: &str = "next-tab";
/// Select the tab before the active one (wrapping).
pub const PREVIOUS_TAB: &str = "previous-tab";
/// Close the active tab.
pub const CLOSE_TAB: &str = "close-tab";
/// Open a fresh tab beside the active one.
pub const NEW_TAB: &str = "new-tab";

/// How long a sender waits for the app's frame to answer. An app that is
/// alive but idle repaints on arrival, so a real answer comes in milliseconds;
/// this bounds a hung one.
const REPLY_TIMEOUT: Duration = Duration::from_secs(2);

/// Where the sockets live: `$RASAT_VERBS_DIR`, else `$XDG_RUNTIME_DIR/rasat-verbs`.
pub fn socket_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("RASAT_VERBS_DIR") {
        return Some(PathBuf::from(dir));
    }
    std::env::var_os("XDG_RUNTIME_DIR").map(|dir| PathBuf::from(dir).join("rasat-verbs"))
}

/// One verb delivered to the app, still holding the caller's line open for
/// the answer. Reply with [`Verb::reply`]; dropping it unreplied answers `no`.
#[derive(Debug)]
pub struct Verb {
    /// The verb name, trimmed — compare against the constants above.
    pub name: String,
    stream: Option<UnixStream>,
}

impl Verb {
    /// Answer the caller: `true` means the app did it.
    pub fn reply(mut self, handled: bool) {
        self.send(handled);
    }

    fn send(&mut self, handled: bool) {
        if let Some(mut stream) = self.stream.take() {
            let _ = stream.write_all(if handled { b"ok\n" } else { b"no\n" });
        }
    }
}

impl Drop for Verb {
    fn drop(&mut self) {
        self.send(false);
    }
}

/// A listening instance: the socket file and the queue of arrived verbs.
pub struct Verbs {
    path: PathBuf,
    rx: Receiver<Verb>,
}

impl Verbs {
    /// Bind this instance's socket under [`socket_dir`] and start accepting.
    /// `None` when there is nowhere to bind — the app runs on, deaf, which is
    /// the correct degradation for a seam.
    #[cfg(feature = "egui")]
    pub fn listen(app_id: &str, ctx: &egui::Context) -> Option<Self> {
        Self::listen_in(&socket_dir()?, app_id, ctx)
    }

    /// [`Verbs::listen`] with the directory chosen by the caller (tests).
    #[cfg(feature = "egui")]
    pub fn listen_in(dir: &Path, app_id: &str, ctx: &egui::Context) -> Option<Self> {
        let ctx = ctx.clone();
        Self::listen_with(dir, app_id, move || ctx.request_repaint())
    }

    /// The same in any kind of window: `wake` has it draw a frame, in which the
    /// app polls.
    pub fn listen_with(
        dir: &Path,
        app_id: &str,
        wake: impl Fn() + Send + 'static,
    ) -> Option<Self> {
        std::fs::create_dir_all(dir).ok()?;
        let path = dir.join(format!("{app_id}.{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).ok()?;
        let (tx, rx) = channel();
        std::thread::spawn(move || accept_loop(listener, tx, wake));
        Some(Self { path, rx })
    }

    /// Every verb that arrived since the last frame, in order.
    pub fn poll(&self) -> Vec<Verb> {
        self.rx.try_iter().collect()
    }

    /// The socket path this instance answers on.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Verbs {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn accept_loop(listener: UnixListener, tx: Sender<Verb>, wake: impl Fn()) {
    for stream in listener.incoming().flatten() {
        let _ = stream.set_read_timeout(Some(REPLY_TIMEOUT));
        let mut line = String::new();
        let mut reader = BufReader::new(&stream);
        if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
            continue;
        }
        let verb = Verb {
            name: line.trim().to_string(),
            stream: Some(stream),
        };
        if tx.send(verb).is_err() {
            return; // the Verbs value is gone; the socket file goes with it
        }
        wake();
    }
}

/// The per-frame drain, focus-gated: verbs that arrive while this window is
/// not focused answer `no` without reaching `act` (another instance, or
/// another app, is the one meant), the rest answer what `act` returns.
///
/// ```ignore
/// verbs::handle(&self.verbs, ctx, |verb| match verb {
///     verbs::NEXT_TAB => { self.cycle_tab(false); true }
///     verbs::PREVIOUS_TAB => { self.cycle_tab(true); true }
///     _ => false,
/// });
/// ```
#[cfg(feature = "egui")]
pub fn handle(verbs: &Verbs, ctx: &egui::Context, mut act: impl FnMut(&str) -> bool) {
    let focused = ctx.input(|input| input.focused);
    for verb in verbs.poll() {
        let handled = focused && act(&verb.name);
        verb.reply(handled);
    }
}

/// The caller's side: deliver `verb` to every listening instance of `app_id`
/// under [`socket_dir`], and report whether any said `ok`. The voice daemon
/// and agents use this shape (in Python, over the same sockets); Rust callers
/// and tests use this.
pub fn send(app_id: &str, verb: &str) -> bool {
    socket_dir().is_some_and(|dir| send_in(&dir, app_id, verb))
}

/// [`send`] with the directory chosen by the caller (tests).
pub fn send_in(dir: &Path, app_id: &str, verb: &str) -> bool {
    let prefix = format!("{app_id}.");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    let mut any = false;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with(&prefix) || !name.ends_with(".sock") {
            continue;
        }
        if send_to(&entry.path(), verb) {
            any = true;
        }
    }
    any
}

/// One round trip on one socket: `true` iff the instance answered `ok`.
pub fn send_to(path: &Path, verb: &str) -> bool {
    let Ok(mut stream) = UnixStream::connect(path) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(REPLY_TIMEOUT));
    if stream.write_all(format!("{verb}\n").as_bytes()).is_err() {
        return false;
    }
    let mut reply = String::new();
    let _ = (&stream).take(8).read_to_string(&mut reply);
    reply.trim() == "ok"
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
