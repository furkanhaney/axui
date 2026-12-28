//! How a command changes what an app keeps.
//!
//! One process at a time writes a store. So a change goes to the app if it is
//! open, and it makes the change among its own; or else into the store, which is
//! open for that moment only. A command does its long work first, and then
//! [`deliver`]s what came of it. The app takes changes from
//! [`Host::changes`](crate::app::hosted::Host::changes).
//!
//! The app that has a store listens on a socket named after the store's folder,
//! in `$XDG_RUNTIME_DIR/rasat-commands`: one line of JSON in, one line back.
use super::{consent, Reason, Refusal};
use crate::app::runtime::AppSpec;
use crate::app::store::{Barred, Document, Kept, Store, Written};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::marker::PhantomData;
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

/// How long an open app has to answer. It is asked again by nobody.
const PATIENCE: Duration = Duration::from_secs(15);
/// An app that is just opening or closing has the store but does not listen.
const TRIES: u32 = 10;
const PAUSE: Duration = Duration::from_millis(200);

/// Has `change` made: by the app of this spec if it is open, or else by `apply`
/// in its store. It is done, and saved, when this answers `Ok`, with what the app
/// says of it: the id of the row, for an [`Edit`](super::Edit).
///
/// # Errors
///
/// What refused it: the app, or the disk.
pub fn deliver<T: Serialize>(
    spec: &AppSpec,
    change: &T,
    apply: impl FnOnce(&Store, &T) -> Result<String, Refusal>,
) -> Result<String, Refusal> {
    consent::check(spec)?;
    let folder = spec.keeps.path(spec.app_id);
    let open = || Store::of(spec);
    deliver_to(spec.name, &folder, open, change, apply)
}

#[cfg(test)]
pub(super) fn deliver_in<T: Serialize>(
    name: &str,
    folder: &Path,
    change: &T,
    apply: impl FnOnce(&Store, &T) -> Result<String, Refusal>,
) -> Result<String, Refusal> {
    deliver_to(name, folder, || Store::in_folder(folder), change, apply)
}

fn deliver_to<T: Serialize>(
    name: &str,
    folder: &Path,
    open: impl Fn() -> Store,
    change: &T,
    apply: impl FnOnce(&Store, &T) -> Result<String, Refusal>,
) -> Result<String, Refusal> {
    let line = serde_json::to_string(change).map_err(|why| Refusal::new(why.to_string()))?;
    for _ in 0..TRIES {
        if let Some(answer) = ask(name, folder, &line, PATIENCE, "") {
            return answer;
        }
        let store = open();
        match store.barred() {
            Some(Barred::InUse) => std::thread::sleep(PAUSE),
            Some(barred) => return saved(&Kept::ReadOnly(barred), String::new()),
            None => {
                let answer = apply(&store, change)?;
                return saved(&store.finish(), answer);
            }
        }
    }
    let why = format!("{name} is open, and takes no changes from a command");
    Err(Refusal::because(Reason::Unreachable, why))
}

pub(super) use line::ask;

fn saved(kept: &Kept, answer: String) -> Result<String, Refusal> {
    match kept {
        Kept::Saved => Ok(answer),
        Kept::Saving => Err(Refusal::new("it is not saved yet")),
        kept => Err(Refusal::new(kept.trouble().unwrap_or_default())),
    }
}

/// Opens a document of the app's store for a command, which must not take one it
/// cannot read for an empty one, nor a change to it for done.
///
/// # Errors
///
/// When it is damaged, or a newer version of the app wrote it.
pub fn document<T: Written + Default>(store: &Store, name: &str) -> Result<Document<T>, Refusal> {
    let document = store.document(name);
    match document.state() {
        // The app is open: its document can be read, and a change goes to the app.
        Kept::ReadOnly(Barred::InUse) => Ok(document),
        state @ Kept::ReadOnly(_) => Err(Refusal::new(state.trouble().unwrap_or_default())),
        _ => Ok(document),
    }
}

/// The changes that commands ask an open app for, from
/// [`Host::changes`](crate::app::hosted::Host::changes). The page is woken when
/// one comes, also while it is hidden: take them in its frame and in
/// [`App::background`](crate::app::hosted::App::background).
pub struct Changes<T> {
    asked: Option<(Receiver<Asked>, line::Listening)>,
    of: PhantomData<fn() -> T>,
}

impl<T: DeserializeOwned> Changes<T> {
    /// None ever come: for a test, and a page of made-up things.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            asked: None,
            of: PhantomData,
        }
    }
    /// Listens for the store in `folder`, which the caller has for itself. An app
    /// has [`Host::changes`](crate::app::hosted::Host::changes) for this.
    pub fn listen(folder: &Path, wake: impl Fn() + Send + 'static) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        Self {
            asked: line::listen(folder, tx, wake).map(|listening| (rx, listening)),
            of: PhantomData,
        }
    }
    /// The next change, and who waits for it.
    pub fn take(&self) -> Option<(T, Asked)> {
        let (asked, _) = self.asked.as_ref()?;
        loop {
            let asked = asked.try_recv().ok()?;
            match serde_json::from_str(&asked.line) {
                Ok(change) => return Some((change, asked)),
                Err(why) => {
                    let why = format!("the open app is another version: {why}");
                    asked.refuse(&Refusal::new(why));
                }
            }
        }
    }
}

/// A command that waits. Left without an answer, it hears that nothing was done.
pub struct Asked {
    line: String,
    answer: Option<Sender<Result<String, Refusal>>>,
}
impl Asked {
    /// The change is made, and this is how it was kept: what
    /// [`Document::save_now`](crate::app::store::Document::save_now) says.
    /// `answer` is what [`deliver`] gives the command.
    pub fn made(self, kept: &Kept, answer: impl Into<String>) {
        self.reply(saved(kept, answer.into()));
    }
    /// The app does not make it.
    pub fn refuse(self, why: &Refusal) {
        self.reply(Err(why.clone()));
    }
    fn reply(mut self, answer: Result<String, Refusal>) {
        if let Some(waits) = self.answer.take() {
            let _ = waits.send(answer);
        }
    }
}

#[cfg(unix)]
mod line {
    use super::{Asked, Reason, Refusal, PATIENCE};
    use std::fs;
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::Sender;
    use std::time::Duration;

    /// The socket's file goes with it.
    pub struct Listening(PathBuf);
    impl Drop for Listening {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    /// The person's own place for sockets, which nobody else may enter.
    fn socket(folder: &Path) -> Option<PathBuf> {
        let place = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("rasat-commands");
        let folder = folder.canonicalize().unwrap_or_else(|_| folder.to_owned());
        // FNV-1a, which is the same in every build.
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for byte in folder.as_os_str().as_encoded_bytes() {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
        Some(place.join(format!("{hash:016x}.sock")))
    }

    pub fn listen(
        folder: &Path,
        to: Sender<Asked>,
        wake: impl Fn() + Send + 'static,
    ) -> Option<Listening> {
        let path = socket(folder)?;
        fs::create_dir_all(path.parent()?).ok()?;
        // One that is there was left by a crash: only one has the store.
        let _ = fs::remove_file(&path);
        let listener = UnixListener::bind(&path).ok()?;
        let work = move || {
            for stream in listener.incoming().flatten() {
                if !hear(stream, &to, &wake) {
                    return;
                }
            }
        };
        let started = std::thread::Builder::new().name("commands".to_owned());
        started.spawn(work).ok()?;
        Some(Listening(path))
    }

    /// Passes one change on and answers it. False once the app is gone.
    fn hear(stream: UnixStream, to: &Sender<Asked>, wake: &impl Fn()) -> bool {
        let _ = stream.set_read_timeout(Some(PATIENCE));
        let mut line = String::new();
        if BufReader::new(&stream).read_line(&mut line).is_err() || line.is_empty() {
            return true;
        }
        let (tx, answer) = std::sync::mpsc::channel();
        let asked = Asked {
            line,
            answer: Some(tx),
        };
        if to.send(asked).is_err() {
            return false;
        }
        wake();
        let ignored = || Err(Refusal::new("the app let it go"));
        let answer = answer.recv().unwrap_or_else(|_| ignored());
        let said = serde_json::to_string(&answer).unwrap_or_default() + "\n";
        let _ = (&stream).write_all(said.as_bytes());
        true
    }

    /// None if nobody listens. If somebody does, `meanwhile` is told to who waits.
    pub fn ask(
        name: &str,
        folder: &Path,
        line: &str,
        patience: Duration,
        meanwhile: &str,
    ) -> Option<Result<String, Refusal>> {
        let mut stream = UnixStream::connect(socket(folder)?).ok()?;
        if !meanwhile.is_empty() {
            eprintln!("{meanwhile}");
        }
        let _ = stream.set_read_timeout(Some(patience));
        stream.write_all(format!("{line}\n").as_bytes()).ok()?;
        let mut said = String::new();
        let read = BufReader::new(&stream).read_line(&mut said);
        Some(
            match serde_json::from_str::<Result<String, Refusal>>(&said) {
                Ok(answer) => answer,
                Err(_) => {
                    let why = match read {
                        Ok(_) => format!("{name} closed before it answered"),
                        Err(_) => {
                            format!("{name} is open but does not answer; it may still do this")
                        }
                    };
                    Err(Refusal::because(Reason::Unreachable, why))
                }
            },
        )
    }
}

/// A system without such sockets: an open app cannot be reached.
#[cfg(not(unix))]
mod line {
    use super::{Asked, Refusal};
    use std::path::Path;
    use std::sync::mpsc::Sender;
    use std::time::Duration;

    pub struct Listening;
    pub fn listen(_: &Path, _: Sender<Asked>, _: impl Fn() + Send + 'static) -> Option<Listening> {
        None
    }
    pub fn ask(
        _: &str,
        _: &Path,
        _: &str,
        _: Duration,
        _: &str,
    ) -> Option<Result<String, Refusal>> {
        None
    }
}
