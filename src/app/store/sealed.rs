//! A store whose bytes a [`Safe`] seals. The safe has its own backups.
//!
//! An app may have kept the same documents as plain files, before it was
//! private. Each is taken over as it is first opened: sealed, read back, and
//! only then moved to the Trash with its backup.
use super::files::Folder;
use super::{Backing, Barred, Plain, Readable};
use crate::app::private::Safe;
use crate::components::explorer::Ops;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

pub struct Sealed {
    safe: Arc<dyn Safe>,
    /// Holds the lock that makes this the only writer, and the plain files of
    /// before. Nothing is kept in it.
    place: Option<Folder>,
    barred: bool,
    plain: Mutex<Vec<Plain>>,
}

impl Sealed {
    /// `place` is the folder the documents would be in if they were not
    /// sealed; without one there is no other writer.
    pub fn open(safe: Arc<dyn Safe>, place: Option<PathBuf>) -> (Self, Option<Barred>) {
        let (place, barred) = place.map(Folder::open).unzip();
        let barred = barred.flatten();
        let sealed = Self {
            safe,
            place,
            barred: barred.is_some(),
            plain: Mutex::default(),
        };
        (sealed, barred)
    }

    fn note(&self, plain: Plain) {
        let mut all = self.plain.lock().unwrap_or_else(PoisonError::into_inner);
        all.push(plain);
    }

    /// Puts the plain file of `name` and its backup in the Trash.
    fn discard(&self, place: &Folder, name: &str) {
        let trash = Ops::default();
        for path in place.files(name) {
            if path.symlink_metadata().is_err() {
                continue;
            }
            // Of a link, the Trash would get only the link.
            let gone = !path.is_symlink() && trash.trash(&path).is_ok();
            self.note(if gone {
                Plain::InTrash(path)
            } else {
                Plain::Left(path)
            });
        }
    }
}

impl Backing for Sealed {
    fn read(&self, name: &str, readable: Readable) -> io::Result<Option<Vec<u8>>> {
        let sealed = self.safe.read(name)?;
        let Some(place) = &self.place else {
            return Ok(sealed);
        };
        let plain = match place.read(name, readable) {
            Ok(Some(plain)) => plain,
            Ok(None) => return Ok(sealed),
            // It matters only if there is nothing better.
            Err(why) if sealed.is_none() => return Err(why),
            Err(_) => return Ok(sealed),
        };
        match &sealed {
            // An earlier start came no further than this.
            Some(sealed) if *sealed == plain && !self.barred => self.discard(place, name),
            Some(_) => self.note(Plain::Left(place.path(name))),
            // Bytes that are no document are not written over, here or there.
            None if self.barred || !readable(&plain) => return Ok(Some(plain)),
            None => {
                self.safe.write(name, &plain)?;
                if self.safe.read(name)?.as_ref() != Some(&plain) {
                    return Err(io::Error::other("the vault did not give back what it got"));
                }
                self.discard(place, name);
                return Ok(Some(plain));
            }
        }
        Ok(sealed)
    }
    fn backup(&self, _name: &str) -> io::Result<Option<Vec<u8>>> {
        Ok(None)
    }
    fn write(&self, name: &str, bytes: &[u8], _: Readable) -> io::Result<()> {
        self.safe.write(name, bytes)
    }
    /// A safe has no end to add to, so all of it is sealed again.
    fn append(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let mut all = self.safe.read(name)?.unwrap_or_default();
        all.extend_from_slice(bytes);
        self.safe.write(name, &all)
    }
    fn plain(&self) -> Vec<Plain> {
        let mut all = self.plain.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *all)
    }
}
