//! One app reading what another lets others read, such as Mail the names and
//! addresses in Contacts.
//!
//! The owner offers a set by name, with [`Store::offer`](super::store::Store::offer).
//! It is in the owner's own store: that of a private app is sealed, and can only be
//! read while the person's safe is open. A reader asks for the set with
//! [`Host::wants`](super::hosted::Host::wants). The person is asked once, may say no,
//! and may change their mind in Settings; until they say yes the app learns only that
//! there is something to ask for. Only the owner writes.
//!
//! What a reader was given it has in memory until it looks again, which it should
//! whenever it is about to use it.
//!
//! Apps in one window share a process, so this guards against mistakes and
//! surprises, and not against an app that means harm.
//!
//! The answers are one shared file beside the fleet settings,
//! `config_dir("_fleet")/shares.txt`, which a person can read and edit too.
use super::hosted::{Folder, Waker};
use super::private::{OpenSafe, Seal};
use super::store::{json, Document, Store, Unread, Written};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Whose set, and who asks for it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Share {
    /// The apps' ids.
    pub reader: String,
    pub owner: String,
    pub set: String,
}

/// The file with what the person answered.
#[must_use]
pub fn path() -> PathBuf {
    super::prefs::config_dir(crate::design::theme::FLEET_APP).join("shares.txt")
}

/// What the person answered so far: whether each may be read.
///
/// # Errors
/// When there is a file and it cannot be read.
pub fn answers() -> io::Result<BTreeMap<Share, bool>> {
    answers_in(&path())
}

fn answers_in(file: &Path) -> io::Result<BTreeMap<Share, bool>> {
    match std::fs::read_to_string(file) {
        Ok(text) => Ok(parse(&text)),
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(why) => Err(why),
    }
}

/// Notes the person's answer, for every program. With `None` they are asked again.
///
/// # Errors
/// When the file can't be read or written. Then the answer from before stands.
pub fn answer(share: &Share, may: Option<bool>) -> io::Result<()> {
    answer_in(&path(), share, may)
}

fn answer_in(file: &Path, share: &Share, may: Option<bool>) -> io::Result<()> {
    let mut all = answers_in(file)?;
    let before = match may {
        Some(may) => all.insert(share.clone(), may),
        None => all.remove(share),
    };
    match before == may {
        true => Ok(()),
        false => super::atomic::replace(file, render(&all).as_bytes()),
    }
}

/// Lines that are no answer are skipped, so a slip of the hand allows nothing.
fn parse(text: &str) -> BTreeMap<Share, bool> {
    let line = |line: &str| {
        let words: Vec<&str> = line.split_whitespace().collect();
        let [may, reader, owner, set] = words[..] else {
            return None;
        };
        let may = match may {
            "yes" => true,
            "no" => false,
            _ => return None,
        };
        let [reader, owner, set] = [reader, owner, set].map(str::to_owned);
        Some((Share { reader, owner, set }, may))
    };
    text.lines().filter_map(line).collect()
}

fn render(all: &BTreeMap<Share, bool>) -> String {
    let mut text =
        String::from("# What an app may read of another's: yes or no, reader, owner, set.\n");
    for (share, may) in all {
        let Share { reader, owner, set } = share;
        let may = if *may { "yes" } else { "no" };
        text.push_str(&format!("{may} {reader} {owner} {set}\n"));
    }
    text
}

fn document(set: &str) -> String {
    format!("offered/{set}.json")
}

/// The bytes of a set, as they are kept.
#[derive(Default)]
struct Bytes(Vec<u8>);
impl Written for Bytes {
    fn written(&self) -> Vec<u8> {
        self.0.clone()
    }
    fn read(bytes: &[u8]) -> Result<Self, Unread> {
        Ok(Self(bytes.to_vec()))
    }
}

/// A set this app lets others read.
pub struct Offer {
    kept: Document<Bytes>,
    version: u32,
}

impl Store {
    /// Offers other apps a set called `name`, one word, with the version of its shape.
    /// Those that know a later one read it too, and those that know only an earlier
    /// one do not. Open each once.
    pub fn offer(&self, name: &str, version: u32) -> Offer {
        Offer {
            kept: self.document(&document(name)),
            version,
        }
    }
}

impl Offer {
    /// Makes this the set, for every reader. Nothing is written if it is that already,
    /// and nothing is left of the one before, not even a backup.
    pub fn set<T: Serialize>(&mut self, value: &T) {
        let bytes = json::wrapped(value, self.version);
        if bytes != self.kept.get().0 {
            self.kept.erase(|kept| kept.0 = bytes);
        }
    }
}

/// A set of another app's, for [`Host::wants`](super::hosted::Host::wants).
#[derive(Clone, Copy)]
pub struct Wanted {
    /// The owner's id, and the name of its set.
    pub owner: &'static str,
    pub set: &'static str,
    /// The newest version of the set that this app can read.
    pub version: u32,
    /// Where the owner keeps its work, as in its
    /// [`AppSpec`](super::runtime::AppSpec).
    pub keeps: Folder,
    /// How to reach the person's safe, if the owner is private.
    pub private: Option<OpenSafe>,
}

/// How far an app may read a set.
#[derive(Debug, PartialEq, Eq)]
pub enum Access<T> {
    /// It is not known yet, or there is nothing to read.
    Nothing,
    /// There is a set, and the person has not said whether this app may read it. Ask
    /// them where it would be of use, and pass on what they say with
    /// [`Shared::allow`].
    Asks,
    Given(Arc<T>),
    /// It may be read, but the person's safe is locked.
    Locked,
    /// The person said no.
    Refused,
    /// It may be read and could not be, and this is why.
    Trouble(String),
}
impl<T> Clone for Access<T> {
    fn clone(&self) -> Self {
        match self {
            Self::Nothing => Self::Nothing,
            Self::Asks => Self::Asks,
            Self::Given(value) => Self::Given(Arc::clone(value)),
            Self::Locked => Self::Locked,
            Self::Refused => Self::Refused,
            Self::Trouble(why) => Self::Trouble(why.clone()),
        }
    }
}

#[derive(Clone)]
struct Places {
    /// The file with the person's answers.
    answers: PathBuf,
    /// Where the owner's store is, if it lies open.
    owner: PathBuf,
}

/// Where the set of another app comes from.
enum Source<T> {
    Kept {
        share: Share,
        wanted: Wanted,
        places: Places,
        waker: Waker,
    },
    /// A made-up one, and what the made-up person said.
    MadeUp(Option<Arc<T>>, Option<bool>),
}

struct Inside<T> {
    source: Source<T>,
    access: Access<T>,
    /// Counts the times it was looked for, so that a slow answer does not take the
    /// place of a later one.
    looked: u64,
}

/// A set of another app's, as far as this one may read it. A copy is the same.
pub struct Shared<T>(Arc<Mutex<Inside<T>>>);
impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T: DeserializeOwned + Send + Sync + 'static> Shared<T> {
    pub(super) fn of(reader: &str, wanted: Wanted, waker: Waker) -> Self {
        let places = Places {
            answers: path(),
            owner: wanted.keeps.path(wanted.owner),
        };
        Self::at(places, reader, wanted, waker)
    }
    fn at(places: Places, reader: &str, wanted: Wanted, waker: Waker) -> Self {
        let share = Share {
            reader: reader.to_owned(),
            owner: wanted.owner.to_owned(),
            set: wanted.set.to_owned(),
        };
        let shared = Self::with(Source::Kept {
            share,
            wanted,
            places,
            waker,
        });
        shared.look();
        shared
    }
    /// One the person has not been asked about yet, for tests and pages of made-up
    /// things. Nothing reaches what a person keeps.
    pub fn asking(value: T) -> Self {
        let shared = Self::with(Source::MadeUp(Some(Arc::new(value)), None));
        shared.look();
        shared
    }
    /// One with nothing to read.
    pub fn none() -> Self {
        Self::with(Source::MadeUp(None, None))
    }
    fn with(source: Source<T>) -> Self {
        Self(Arc::new(Mutex::new(Inside {
            source,
            access: Access::Nothing,
            looked: 0,
        })))
    }
    fn inside(&self) -> MutexGuard<'_, Inside<T>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// How far it may be read, as of the last look.
    pub fn access(&self) -> Access<T> {
        self.inside().access.clone()
    }

    /// Reads it anew, away from the page's thread, and wakes the page after. Do so as
    /// the page comes forward and before the set is used.
    pub fn look(&self) {
        let mut inside = self.inside();
        inside.looked += 1;
        let number = inside.looked;
        let (share, wanted, places, waker) = match &inside.source {
            Source::Kept {
                share,
                wanted,
                places,
                waker,
            } => (share.clone(), *wanted, places.clone(), waker.clone()),
            Source::MadeUp(value, may) => {
                inside.access = match (value, may) {
                    (None, _) => Access::Nothing,
                    (Some(_), None) => Access::Asks,
                    (Some(value), Some(true)) => Access::Given(Arc::clone(value)),
                    (Some(_), Some(false)) => Access::Refused,
                };
                return;
            }
        };
        drop(inside);
        let shared = self.clone();
        let read = move || {
            let access = read(&share, &wanted, &places);
            let mut inside = shared.inside();
            if inside.looked == number {
                inside.access = access;
                drop(inside);
                waker.wake();
            }
        };
        // Without threads there is no other app's store to read either.
        let _ = std::thread::Builder::new()
            .name("shared".to_owned())
            .spawn(read);
    }

    /// Passes on what the person said when they were asked.
    ///
    /// # Errors
    /// When it could not be noted. Then nothing is read.
    pub fn allow(&self, may: bool) -> io::Result<()> {
        let mut inside = self.inside();
        match &mut inside.source {
            Source::Kept { share, places, .. } => answer_in(&places.answers, share, Some(may))?,
            Source::MadeUp(_, said) => *said = Some(may),
        }
        if !may {
            inside.access = Access::Refused;
        }
        drop(inside);
        self.look();
        Ok(())
    }
}

fn read<T: DeserializeOwned>(share: &Share, wanted: &Wanted, places: &Places) -> Access<T> {
    let may = match answers_in(&places.answers) {
        Ok(all) => all.get(share).copied(),
        // Without knowing what they said, nothing is read and nobody is asked.
        Err(_) => return Access::Nothing,
    };
    if may == Some(false) {
        return Access::Refused;
    }
    let allowed = may == Some(true);
    let trouble = |why: String| match allowed {
        true => Access::Trouble(why),
        false => Access::Nothing,
    };
    let name = document(wanted.set);
    let found = match wanted.private {
        Some(open) => {
            let safe = open(wanted.owner);
            match safe.wait(None) {
                Seal::Open => safe.read(&name),
                Seal::Locked if allowed => return Access::Locked,
                Seal::Locked | Seal::Missing => return Access::Nothing,
                Seal::Unreachable(why) => return trouble(why),
            }
        }
        None => match std::fs::read(places.owner.join(name)) {
            Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(None),
            found => found.map(Some),
        },
    };
    let bytes = match found {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return Access::Nothing,
        Err(why) => return trouble(why.to_string()),
    };
    match json::unwrapped(&bytes, wanted.version) {
        Ok(value) if allowed => Access::Given(Arc::new(value)),
        Ok(_) => Access::Asks,
        // A later version of the owner's; nothing here is broken.
        Err(Unread::Newer) => Access::Nothing,
        Err(Unread::Damaged(why)) => trouble(why),
    }
}

#[cfg(test)]
#[path = "sharing_tests.rs"]
mod tests;
