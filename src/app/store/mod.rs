//! What an app keeps between runs, without a word about where.
//!
//! The host hands an app its [`Store`]. A [`Document`] in it is work held in
//! memory and saved whole: the app changes it with [`Document::edit`], and it
//! is written shortly after, away from the page's thread. [`Document::state`]
//! says how that went, and says [`Kept::Saved`] only when the bytes are safe.
//!
//! In a folder:
//! - a save leaves the old bytes or the new ones, never half of either;
//! - the bytes before it stay as a backup, one generation;
//! - a document that is damaged comes from its backup, and
//!   [`Document::origin`] says so;
//! - one that no part of can be read, or that a newer app wrote, is never
//!   written over;
//! - of two pages or programs with the same store, the first writes and the
//!   other only reads.
//!
//! In a browser's page the same holds, in the site's own storage.
//!
//! What grows by small entries, such as a history of answers, is kept as
//! [`Records`]: each is added to the end, and the others are not written again.
//!
//! What is large, such as a recording, goes on a shelf of [`Media`], which a person
//! may put on another disk. What can be made again goes in a [`Cache`].
//!
//! What a person opens and saves by name, such as a text or a picture, does not
//! belong here.
use crate::text::strings::{word, Word};
use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use web_time::Instant;

pub use super::cache::Cache;
pub use holdings::{back_up, Holdings};
pub use media::{Media, MediaShelf, Reading, Writing};
#[cfg(target_arch = "wasm32")]
pub(crate) use page::Keys;
pub use records::{Line, Records};

mod files;
mod holdings;
pub mod json;
mod media;
mod memory;
#[cfg(any(target_arch = "wasm32", test))]
mod page;
mod records;
mod sealed;
#[cfg(test)]
mod tests;

/// A pause in the changes this long starts a save.
const PAUSE: Duration = Duration::from_millis(900);
/// Changes that never pause are saved this often.
const LONGEST: Duration = Duration::from_secs(5);
/// How long after a save that failed the next is tried.
const AGAIN: Duration = Duration::from_secs(5);

type Readable = fn(&[u8]) -> bool;

/// How a document becomes bytes and comes back. The bytes are the app's own
/// format; its files stay as they were.
pub trait Written: Sized {
    fn written(&self) -> Vec<u8>;
    fn read(bytes: &[u8]) -> Result<Self, Unread>;
}

/// Why bytes are no document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unread {
    /// Its backup may still be good.
    Damaged(String),
    /// A newer version of the app wrote it. This one leaves it alone.
    Newer,
}

/// How far a document, or all of a store, is kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kept {
    Saved,
    Saving,
    /// The last save failed, and this is why. It is tried again by itself.
    Failed(String),
    /// Changes are not saved.
    ReadOnly(Barred),
}

impl Kept {
    /// What to tell the person, in their language, if anything is wrong.
    pub fn trouble(&self) -> Option<String> {
        let because = |what, why: &str| format!("{} {why}", word(what));
        match self {
            Self::Saved | Self::Saving => None,
            Self::Failed(why) => Some(because(Word::NotSaved, why)),
            Self::ReadOnly(Barred::InUse) => Some(word(Word::OnlyReadInUse).to_owned()),
            Self::ReadOnly(Barred::Newer) => Some(word(Word::OnlyReadNewer).to_owned()),
            Self::ReadOnly(Barred::Damaged(why) | Barred::Trouble(why)) => {
                Some(because(Word::OnlyReadDamaged, why))
            }
        }
    }
}

/// Why nothing is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Barred {
    /// Another page or program has the store.
    InUse,
    /// A newer version of the app wrote the document.
    Newer,
    /// Neither the document nor its backup can be read. It was left as it is.
    Damaged(String),
    /// The place itself cannot be used.
    Trouble(String),
}

/// Where a document came from when it was opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// There was none, so it is new.
    Fresh,
    Kept,
    /// It was damaged, and this is how. What is shown is the backup.
    Backup(String),
    /// It could not be read, so what is shown is not what is kept.
    Unread,
}

/// Where the bytes go. Only one call to `write` is made at a time.
trait Backing: Send + Sync {
    /// `readable` tells a document from any other bytes. Bytes that are none
    /// are still given.
    fn read(&self, name: &str, readable: Readable) -> io::Result<Option<Vec<u8>>>;
    fn backup(&self, name: &str) -> io::Result<Option<Vec<u8>>>;
    /// `readable` says whether what is there now is good enough for a backup.
    fn write(&self, name: &str, bytes: &[u8], readable: Readable) -> io::Result<()>;
    /// Adds `bytes` to the end of what is under `name`: all of them, or none
    /// if it fails.
    fn append(&self, name: &str, bytes: &[u8]) -> io::Result<()>;
    /// Leaves no backup of `name`.
    fn forget_backup(&self, _name: &str) -> io::Result<()> {
        Ok(())
    }
    /// What became of files that lay open, since it was last asked.
    fn plain(&self) -> Vec<Plain> {
        Vec::new()
    }
}

/// What became of a file from before its app was private.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Plain {
    /// It is sealed now, and the file that was here is in the Trash.
    InTrash(PathBuf),
    /// It is still here, for anyone to read.
    Left(PathBuf),
}

/// What one app keeps. A copy is the same store.
#[derive(Clone)]
pub struct Store(Arc<Shared>);

struct Shared {
    backing: Box<dyn Backing>,
    /// Kept apart, for what a test asks of it.
    memory: Option<memory::Memory>,
    barred: Option<Barred>,
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
struct State {
    waiting: BTreeMap<String, Waiting>,
    /// The document being written now, by whichever thread.
    writing: Option<String>,
    failed: BTreeMap<String, String>,
    /// The thread that saves is running.
    running: bool,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
}

struct Waiting {
    bytes: Vec<u8>,
    job: Job,
    /// What was there before is to be gone, also from the backup.
    erases: bool,
    since: Instant,
    due: Instant,
}

#[derive(Clone, Copy)]
enum Job {
    /// The bytes replace what is there, which may be good enough for a backup.
    Whole(Readable),
    /// They go after it.
    Added,
}

impl Store {
    /// A store in a folder, which is made if it is not there.
    pub fn in_folder(dir: impl Into<PathBuf>) -> Self {
        let (folder, barred) = files::Folder::open(dir.into());
        Self::with(Box::new(folder), None, barred)
    }
    /// A store that lasts as long as the app: for tests, and for pages that show
    /// made-up things.
    pub fn in_memory() -> Self {
        let memory = memory::Memory::default();
        Self::with(Box::new(memory.clone()), Some(memory), None)
    }
    /// The store of this name in the browser this page is in.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn in_page(name: &str) -> Self {
        let paged = page::Paged::new(super::browser::Local, name);
        Self::with(Box::new(paged), None, super::browser::barred())
    }
    /// A store that `safe` seals, with a lock against other writers in `place`.
    pub(crate) fn in_safe(safe: Arc<dyn super::private::Safe>, place: Option<PathBuf>) -> Self {
        let (sealed, barred) = sealed::Sealed::open(safe, place);
        Self::with(Box::new(sealed), None, barred)
    }
    fn with(
        backing: Box<dyn Backing>,
        memory: Option<memory::Memory>,
        barred: Option<Barred>,
    ) -> Self {
        Self(Arc::new(Shared {
            backing,
            memory,
            barred,
            state: Mutex::default(),
            changed: Condvar::new(),
        }))
    }

    /// Opens a document, or a new one if there is none. `name` is the app's
    /// own, such as `words.tsv`, or `progress/30.json` where there are many.
    /// Open each document once.
    pub fn document<T: Written + Default>(&self, name: &str) -> Document<T> {
        let (value, origin, own) = self.0.open::<T>(name);
        Document {
            store: self.clone(),
            name: name.to_owned(),
            bytes: value.written(),
            value,
            origin,
            barred: self.0.barred.clone().or(own),
        }
    }

    /// Opens records, with every entry so far, the oldest first. `name` is the
    /// app's own, such as `picks.jsonl`. Open each once.
    pub fn records<T: Line>(&self, name: &str) -> (Records<T>, Vec<T>) {
        Records::open(self, name)
    }

    /// How all of it is kept: the worst that is true of any document. One that
    /// is only read loses nothing and does not count.
    pub fn state(&self) -> Kept {
        let state = self.0.lock();
        match state.failed.values().next() {
            Some(why) => Kept::Failed(why.clone()),
            None if state.idle() => Kept::Saved,
            None => Kept::Saving,
        }
    }

    /// Saves now what still waits, and answers how it went. The host does this
    /// before a page goes away.
    pub fn finish(&self) -> Kept {
        let mut state = self.0.lock();
        while state.writing.is_some() {
            state = self.0.wait(state, None);
        }
        let names: Vec<String> = state.waiting.keys().cloned().collect();
        for name in names {
            // Meanwhile the thread may have begun the next.
            while state.writing.is_some() {
                state = self.0.wait(state, None);
            }
            state = self.0.save(state, &name);
        }
        drop(state);
        self.state()
    }

    /// On a platform without threads, tries again what could not be saved, once
    /// that is due. Answers how long until the next is.
    pub(crate) fn catch_up(&self) -> Option<Duration> {
        let mut state = self.0.lock();
        loop {
            if state.running || state.writing.is_some() {
                return None;
            }
            let next = state.waiting.iter().min_by_key(|(_, job)| job.due);
            let (name, due) = next.map(|(name, job)| (name.clone(), job.due))?;
            let left = due.saturating_duration_since(Instant::now());
            if !left.is_zero() {
                return Some(left);
            }
            state = self.0.save(state, &name);
        }
    }

    /// Why it can only be read, if that is so.
    pub(crate) fn barred(&self) -> Option<Barred> {
        self.0.barred.clone()
    }

    /// Whom to wake when [`Store::state`] has changed.
    pub(crate) fn wakes(&self, wake: Arc<dyn Fn() + Send + Sync>) {
        self.0.lock().wake = Some(wake);
    }

    /// What became of the plain files a private app had, once each.
    pub(crate) fn plain(&self) -> Vec<Plain> {
        self.0.backing.plain()
    }

    /// Lets go of what still waits, unsaved.
    pub(crate) fn abandon(&self) {
        let mut state = self.0.lock();
        state.waiting.clear();
        state.failed.clear();
    }

    /// Puts bytes in a store in memory, as if an earlier run had left them.
    pub fn with_bytes(self, name: &str, bytes: impl Into<Vec<u8>>) -> Self {
        if let Some(memory) = &self.0.memory {
            memory.put(name, bytes.into());
        }
        self
    }
    /// What a store in memory holds under `name`.
    pub fn bytes(&self, name: &str) -> Option<Vec<u8>> {
        self.0.memory.as_ref()?.get(name)
    }
    /// Makes a store in memory fail each save with `why`, as a full disk does,
    /// or work again.
    pub fn refuse(&self, why: Option<&str>) {
        if let Some(memory) = &self.0.memory {
            memory.refuse(why);
        }
    }
}

impl Store {
    fn kept(&self, name: &str, barred: Option<&Barred>) -> Kept {
        if let Some(why) = barred {
            return Kept::ReadOnly(why.clone());
        }
        let state = self.0.lock();
        let waits = state.waiting.contains_key(name);
        match state.failed.get(name) {
            Some(why) => Kept::Failed(why.clone()),
            None if waits || state.writing.as_deref() == Some(name) => Kept::Saving,
            None => Kept::Saved,
        }
    }

    /// Has `bytes` written: a document after a pause, an entry at once.
    fn put(&self, name: &str, mut bytes: Vec<u8>, job: Job, erases: bool) {
        let shared = &self.0;
        let mut state = shared.lock();
        let now = Instant::now();
        let before = state.waiting.remove(name);
        let since = before.as_ref().map_or(now, |job| job.since);
        let erases = erases || before.as_ref().is_some_and(|job| job.erases);
        let due = match (job, before) {
            (Job::Whole(_), _) => (now + PAUSE).min(since + LONGEST).max(now),
            (Job::Added, None) => now,
            // It goes with those that wait, also when they are to try again.
            (Job::Added, Some(before)) => {
                bytes = [before.bytes, bytes].concat();
                before.due
            }
        };
        let job = Waiting {
            bytes,
            job,
            erases,
            since,
            due,
        };
        state.waiting.insert(name.to_owned(), job);
        if state.running {
            shared.changed.notify_all();
            return;
        }
        let worker = self.clone();
        let started = std::thread::Builder::new()
            .name("store".to_owned())
            .spawn(move || worker.0.work());
        state.running = started.is_ok();
        // A platform without threads saves at once.
        if started.is_err() && state.writing.is_none() {
            drop(shared.save(state, name));
        }
    }
}

impl State {
    fn idle(&self) -> bool {
        self.waiting.is_empty() && self.writing.is_none()
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
    fn wait<'a>(
        &self,
        state: MutexGuard<'a, State>,
        most: Option<Duration>,
    ) -> MutexGuard<'a, State> {
        match most {
            None => self
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner),
            Some(most) => {
                self.changed
                    .wait_timeout(state, most)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0
            }
        }
    }

    fn open<T: Written + Default>(&self, name: &str) -> (T, Origin, Option<Barred>) {
        let damage = match self.backing.read(name, readable::<T>) {
            Ok(None) => return (T::default(), Origin::Fresh, None),
            Ok(Some(bytes)) => match T::read(&bytes) {
                Ok(value) => return (value, Origin::Kept, None),
                Err(Unread::Newer) => {
                    return (T::default(), Origin::Unread, Some(Barred::Newer));
                }
                Err(Unread::Damaged(why)) => why,
            },
            Err(why) => why.to_string(),
        };
        if let Ok(Some(bytes)) = self.backing.backup(name) {
            if let Ok(value) = T::read(&bytes) {
                return (value, Origin::Backup(damage), None);
            }
        }
        (T::default(), Origin::Unread, Some(Barred::Damaged(damage)))
    }

    /// Writes `name` now, if it waits. Nothing else may be writing.
    fn save<'a>(&'a self, mut state: MutexGuard<'a, State>, name: &str) -> MutexGuard<'a, State> {
        let Some(job) = state.waiting.remove(name) else {
            return state;
        };
        state.writing = Some(name.to_owned());
        drop(state);
        let written = match job.job {
            Job::Whole(readable) => self.backing.write(name, &job.bytes, readable),
            Job::Added => self.backing.append(name, &job.bytes),
        };
        let result = match job.erases {
            true => written.and_then(|()| self.backing.forget_backup(name)),
            false => written,
        };
        let mut state = self.lock();
        state.writing = None;
        match result {
            Ok(()) => {
                state.failed.remove(name);
            }
            Err(why) => {
                state.failed.insert(name.to_owned(), why.to_string());
                let due = Instant::now() + AGAIN;
                match (job.job, state.waiting.remove(name)) {
                    // A change that came meanwhile is newer.
                    (Job::Whole(_), Some(mut newer)) => {
                        newer.erases |= job.erases;
                        state.waiting.insert(name.to_owned(), newer)
                    }
                    // An entry that did comes after.
                    (Job::Added, Some(after)) => {
                        let bytes = [job.bytes, after.bytes].concat();
                        let job = Waiting {
                            bytes,
                            due,
                            ..after
                        };
                        state.waiting.insert(name.to_owned(), job)
                    }
                    (_, None) => state
                        .waiting
                        .insert(name.to_owned(), Waiting { due, ..job }),
                };
            }
        }
        self.changed.notify_all();
        if let Some(wake) = state.wake.clone() {
            drop(state);
            wake();
            state = self.lock();
        }
        state
    }

    /// The thread that saves. It ends when nothing waits.
    fn work(&self) {
        let mut state = self.lock();
        loop {
            if state.writing.is_some() {
                state = self.wait(state, None);
                continue;
            }
            let next = state.waiting.iter().min_by_key(|(_, job)| job.due);
            let Some((name, due)) = next.map(|(name, job)| (name.clone(), job.due)) else {
                state.running = false;
                return;
            };
            let left = due.saturating_duration_since(Instant::now());
            state = if left.is_zero() {
                self.save(state, &name)
            } else {
                self.wait(state, Some(left))
            };
        }
    }
}

fn readable<T: Written>(bytes: &[u8]) -> bool {
    T::read(bytes).is_ok()
}

/// Work held in memory and saved whole.
pub struct Document<T> {
    store: Store,
    name: String,
    value: T,
    /// As it was last given to the store, or read.
    bytes: Vec<u8>,
    origin: Origin,
    barred: Option<Barred>,
}

impl<T: Written> Document<T> {
    pub fn get(&self) -> &T {
        &self.value
    }
    /// Changes it. It is saved after a short pause, and not at all if it is
    /// written as it was before.
    pub fn edit<R>(&mut self, change: impl FnOnce(&mut T) -> R) -> R {
        let answer = change(&mut self.value);
        let bytes = self.value.written();
        if bytes != self.bytes {
            self.bytes = bytes;
            if self.barred.is_none() {
                self.put(false);
            }
        }
        answer
    }
    /// Changes it so that nothing is left of what goes, not even in the backup:
    /// for a person who clears their history.
    pub fn erase<R>(&mut self, change: impl FnOnce(&mut T) -> R) -> R {
        let answer = change(&mut self.value);
        self.bytes = self.value.written();
        if self.barred.is_none() {
            self.put(true);
        }
        answer
    }
    pub fn set(&mut self, value: T) {
        self.edit(|now| *now = value);
    }
    pub fn origin(&self) -> &Origin {
        &self.origin
    }
    /// Whether changes are saved. If not, offer none.
    pub fn writable(&self) -> bool {
        self.barred.is_none()
    }
    /// Saves it now and answers how that went, for an app that goes on only once
    /// it is safe. It waits for the disk, so not while the person types.
    pub fn save_now(&self) -> Kept {
        self.store.finish();
        self.state()
    }
    pub fn state(&self) -> Kept {
        self.store.kept(&self.name, self.barred.as_ref())
    }

    fn put(&self, erases: bool) {
        let job = Job::Whole(readable::<T>);
        self.store.put(&self.name, self.bytes.clone(), job, erases);
    }
}
