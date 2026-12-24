//! A store in a folder of ordinary files, which a person can find and copy.
use super::atomic::save_bytes_checked;
use super::{Backing, Readable};
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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
    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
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
    fn read(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        read(&self.path(name))
    }
    fn backup(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        read(&backup_path(&self.path(name)))
    }
    fn write(&self, name: &str, bytes: &[u8], readable: Readable) -> io::Result<()> {
        save_bytes_checked(&self.path(name), bytes, readable).into_result()
    }
}

/// The `.bak` beside a document.
pub(super) fn backup_path(path: &Path) -> PathBuf {
    path.with_extension(match path.extension().and_then(|e| e.to_str()) {
        Some(ext) => format!("{ext}.bak"),
        None => "bak".to_owned(),
    })
}

/// A free name for `path` in the `.trash/` beside it: the file name and the
/// moment, numbered if that is taken. Not created here.
pub(super) fn trash_slot(path: &Path) -> PathBuf {
    let bin = path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(".trash");
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let first = bin.join(format!("{name}.{stamp}"));
    let numbered = (1..).map(|n| bin.join(format!("{name}.{stamp}.{n}")));
    std::iter::once(first)
        .chain(numbered)
        .find(|slot| !slot.exists())
        .unwrap_or_else(|| bin.join(name))
}
