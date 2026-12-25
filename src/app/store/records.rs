//! Many small entries that are only added to: picks, answers, sentences.
use super::{Barred, Job, Kept, Store};
use std::marker::PhantomData;

/// How an entry becomes a line and comes back. The line is the app's own
/// format, and has no line break in it.
pub trait Line: Sized {
    fn line(&self) -> String;
    /// None for a line that is no entry, or one of a newer app. It stays where
    /// it is.
    fn read(line: &str) -> Option<Self>;
}
impl Line for String {
    fn line(&self) -> String {
        self.clone()
    }
    fn read(line: &str) -> Option<Self> {
        (!line.is_empty()).then(|| line.to_owned())
    }
}

/// Entries kept one to a line, in the order they were added. A new one is
/// written at once, away from the page's thread, at the end of the others:
/// a crash loses at most what was being written then, and never one before.
pub struct Records<T> {
    store: Store,
    name: String,
    unread: usize,
    /// The last line has no end yet, as after a crash.
    torn: bool,
    barred: Option<Barred>,
    entry: PhantomData<fn(T)>,
}

impl<T: Line> Records<T> {
    /// The records, and every entry they have so far.
    pub(super) fn open(store: &Store, name: &str) -> (Self, Vec<T>) {
        let mut records = Self {
            store: store.clone(),
            name: name.to_owned(),
            unread: 0,
            torn: false,
            barred: store.0.barred.clone(),
            entry: PhantomData,
        };
        let bytes = match store.0.backing.read(name, |_| true) {
            Ok(bytes) => bytes.unwrap_or_default(),
            Err(why) => {
                records.barred = Some(Barred::Damaged(why.to_string()));
                return (records, Vec::new());
            }
        };
        records.torn = bytes.last().is_some_and(|last| *last != b'\n');
        let mut entries = Vec::new();
        for line in bytes.split(|byte| *byte == b'\n') {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            if line.is_empty() {
                continue;
            }
            match std::str::from_utf8(line).ok().and_then(T::read) {
                Some(entry) => entries.push(entry),
                None => records.unread += 1,
            }
        }
        (records, entries)
    }

    /// Adds an entry after the others.
    pub fn add(&mut self, entry: &T) {
        if self.barred.is_some() {
            return;
        }
        let line = entry.line();
        debug_assert!(!line.contains('\n'), "an entry is one line");
        // Half a line stays as it is, but must not swallow this one.
        let mut bytes = match std::mem::take(&mut self.torn) {
            true => vec![b'\n'],
            false => Vec::new(),
        };
        bytes.extend(line.bytes().map(|byte| match byte {
            b'\n' => b' ',
            byte => byte,
        }));
        bytes.push(b'\n');
        self.store.put(&self.name, bytes, Job::Added, false);
    }

    /// How many lines there were that are no entry this app knows. They are
    /// left where they are.
    pub fn unread(&self) -> usize {
        self.unread
    }
    /// Whether what is added is kept. If not, offer nothing that adds.
    pub fn writable(&self) -> bool {
        self.barred.is_none()
    }
    /// Writes now what still waits, and answers how that went.
    pub fn save_now(&self) -> Kept {
        self.store.finish();
        self.state()
    }
    pub fn state(&self) -> Kept {
        self.store.kept(&self.name, self.barred.as_ref())
    }
}

#[cfg(test)]
#[path = "records_tests.rs"]
mod tests;
