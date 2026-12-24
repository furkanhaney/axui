//! A place for what only its owner may read: the other side of
//! [`AppSpec::private`](super::runtime::AppSpec::private).
//!
//! A private app is an ordinary one. It keeps its work in the same
//! [`Store`](super::store::Store), and is only started once the person has
//! opened the safe. When the safe locks, the app ends and a locked page is in
//! its place, so an app has no code for it.
//!
//! An app that had its documents in the open, in the folder
//! [`AppSpec::keeps`](super::runtime::AppSpec::keeps) names, is private from
//! then on without code either. Each plain file is sealed as its document is
//! first opened, read back, and only then moved to the Trash with its `.bak`.
//! The page says so once. A file that is no document is left where it is.
//!
//! Axui does not know how anything is sealed. It asks a [`Safe`], which on the
//! desktop is a small crate in front of Keep's `keepd`.
use std::collections::BTreeMap;
use std::io;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Opens the way to the person's safe, for the app with this id. It is called
/// as the page appears, so leave anything slow to the [`Safe`]'s own calls.
pub type OpenSafe = fn(&'static str) -> Arc<dyn Safe>;

/// How a safe stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seal {
    /// The person has not made one yet.
    Missing,
    Locked,
    Open,
    /// It cannot be asked, and this is why.
    Unreachable(String),
}

/// Why a safe stayed locked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    WrongPassphrase,
    Failed(String),
}

/// What seals a private app's work. Every call may take its time, and none is
/// made on the page's thread but [`Safe::read`], once the safe is open.
pub trait Safe: Send + Sync {
    /// How it stands once that is not `known`, or after a while anyway. It
    /// answers at once if nothing is known.
    fn wait(&self, known: Option<&Seal>) -> Seal;
    fn unlock(&self, passphrase: &str) -> Result<(), Refusal>;
    /// Locks it, for every app.
    fn lock(&self);
    /// This app's bytes under `name`; none if there are none. Bytes that
    /// cannot be read are an error, and are left alone.
    fn read(&self, name: &str) -> io::Result<Option<Vec<u8>>>;
    /// Seals `bytes`, whole or not at all.
    fn write(&self, name: &str, bytes: &[u8]) -> io::Result<()>;
}

/// A safe that ends with the program: for tests, and for pages that show
/// made-up things. It seals nothing.
pub struct InMemory {
    held: Mutex<Held>,
    changed: Condvar,
}

struct Held {
    seal: Seal,
    passphrase: String,
    documents: BTreeMap<String, Vec<u8>>,
}

impl InMemory {
    /// One that stands as `seal`, and is opened with `passphrase`.
    pub fn new(seal: Seal, passphrase: &str) -> Self {
        Self {
            held: Mutex::new(Held {
                seal,
                passphrase: passphrase.to_owned(),
                documents: BTreeMap::new(),
            }),
            changed: Condvar::new(),
        }
    }
    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// How it stands now.
    pub fn seal(&self) -> Seal {
        self.held().seal.clone()
    }
    /// Makes it stand as `seal`, as another app or the end of the login would.
    pub fn set(&self, seal: Seal) {
        self.held().seal = seal;
        self.changed.notify_all();
    }
    fn opened(&self) -> io::Result<MutexGuard<'_, Held>> {
        let held = self.held();
        match held.seal {
            Seal::Open => Ok(held),
            _ => Err(io::Error::other("the safe is locked")),
        }
    }
}

impl Safe for InMemory {
    fn wait(&self, known: Option<&Seal>) -> Seal {
        let held = self.held();
        let same = |held: &mut Held| Some(&held.seal) == known;
        let most = Duration::from_millis(500);
        let (held, _) = self
            .changed
            .wait_timeout_while(held, most, same)
            .unwrap_or_else(PoisonError::into_inner);
        held.seal.clone()
    }
    fn unlock(&self, passphrase: &str) -> Result<(), Refusal> {
        if self.held().passphrase != passphrase {
            return Err(Refusal::WrongPassphrase);
        }
        self.set(Seal::Open);
        Ok(())
    }
    fn lock(&self) {
        self.set(Seal::Locked);
    }
    fn read(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        Ok(self.opened()?.documents.get(name).cloned())
    }
    fn write(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let mut held = self.opened()?;
        held.documents.insert(name.to_owned(), bytes.to_vec());
        Ok(())
    }
}
