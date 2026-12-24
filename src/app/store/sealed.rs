//! A store whose bytes a [`Safe`] seals. The safe has its own backups.
use super::files::Folder;
use super::{Backing, Barred, Readable};
use crate::app::private::Safe;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

pub struct Sealed {
    safe: Arc<dyn Safe>,
    /// Holds the lock that makes this the only writer. Nothing is kept in it.
    _place: Option<Folder>,
}

impl Sealed {
    /// `place` is a folder for the lock; without one there is no other writer.
    pub fn open(safe: Arc<dyn Safe>, place: Option<PathBuf>) -> (Self, Option<Barred>) {
        let (place, barred) = place.map(Folder::open).unzip();
        let sealed = Self {
            safe,
            _place: place,
        };
        (sealed, barred.flatten())
    }
}

impl Backing for Sealed {
    fn read(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        self.safe.read(name)
    }
    fn backup(&self, _name: &str) -> io::Result<Option<Vec<u8>>> {
        Ok(None)
    }
    fn write(&self, name: &str, bytes: &[u8], _: Readable) -> io::Result<()> {
        self.safe.write(name, bytes)
    }
}
