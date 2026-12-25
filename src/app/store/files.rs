//! A store in a folder of ordinary files, which a person can find and copy.
use super::{Backing, Readable};
use crate::app::atomic::{backup_path, save_bytes_checked, sync_dir};
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const LOCK: &str = "store.lock";

pub struct Folder {
    dir: PathBuf,
    /// Held as long as the store is; the system lets go of it if the process
    /// ends in any way.
    _lock: Option<File>,
}

impl Folder {
    /// The folder, and why it can only be read, if that is so. One that is not
    /// there yet is made.
    pub fn open(dir: PathBuf) -> (Self, Option<super::Barred>) {
        let (lock, barred) = match locked(&dir) {
            Ok(Some(file)) => (Some(file), None),
            Ok(None) => (None, Some(super::Barred::InUse)),
            Err(why) => (None, Some(super::Barred::Trouble(why.to_string()))),
        };
        (Self { dir, _lock: lock }, barred)
    }
    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }
    /// Where the bytes of `name` are, and those before them.
    pub fn files(&self, name: &str) -> [PathBuf; 2] {
        let path = self.path(name);
        let backup = backup_path(&path);
        [path, backup]
    }
}

/// None if somebody else writes there.
fn locked(dir: &Path) -> io::Result<Option<File>> {
    fs::create_dir_all(dir)?;
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join(LOCK))?;
    // A page that was just closed may take a moment to let go.
    for _ in 0..10 {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(20)),
            Err(TryLockError::Error(why)) => return Err(why),
        }
    }
    Ok(None)
}

fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(why) => Err(why),
    }
}

impl Backing for Folder {
    fn read(&self, name: &str, _: Readable) -> io::Result<Option<Vec<u8>>> {
        read(&self.path(name))
    }
    fn backup(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        read(&backup_path(&self.path(name)))
    }
    fn write(&self, name: &str, bytes: &[u8], readable: Readable) -> io::Result<()> {
        save_bytes_checked(&self.path(name), bytes, readable).into_result()
    }
    fn forget_backup(&self, name: &str) -> io::Result<()> {
        match fs::remove_file(backup_path(&self.path(name))) {
            Ok(()) => sync_dir(backup_path(&self.path(name)).parent().unwrap_or(&self.dir)),
            Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(why) => Err(why),
        }
    }
    fn append(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let path = self.path(name);
        let new = !path.exists();
        let place = path.parent().unwrap_or(&self.dir);
        fs::create_dir_all(place)?;
        let mut file = OpenOptions::new().append(true).create(true).open(&path)?;
        let before = file.metadata()?.len();
        let done = file.write_all(bytes).and_then(|()| file.sync_data());
        if done.is_err() {
            // The whole of it is tried again, so no part may stay.
            file.set_len(before)?;
        } else if new {
            sync_dir(place)?;
        }
        done
    }
}
