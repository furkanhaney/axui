//! Large files an app keeps: recordings, pictures, models. They are read and
//! written in pieces, and a person may put them on another disk.
use crate::app::atomic::{numbered, sync_dir, trash_slot};
use crate::app::prefs;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Cursor, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// One shelf of large files, by name. A copy is the same shelf, for any thread.
///
/// A name is the app's own, such as `rivers/blue.wav`. A new file appears under
/// its name once all of it is safe, and never in part.
///
/// The person may have put the shelf on a disk that is not there now. Then
/// [`Media::missing`] says which, nothing is found, and nothing is written: the
/// files are not made again somewhere else.
#[derive(Clone)]
pub struct Media(Arc<Place>);

enum Place {
    /// A folder the person's choice does not change: for a test.
    Folder(PathBuf),
    /// `home`, unless the person chose a disk for `key`.
    Kept {
        home: PathBuf,
        key: String,
    },
    Memory(Mutex<BTreeMap<String, Vec<u8>>>),
    /// Large files are not sealed yet, so a private app has none.
    Nowhere,
}

/// Where a shelf is at this moment.
struct Spot {
    dir: PathBuf,
    /// The folder the person chose, which must be there already.
    chosen: Option<PathBuf>,
}
impl Spot {
    fn missing(&self) -> Option<PathBuf> {
        self.chosen.clone().filter(|chosen| !chosen.is_dir())
    }
}

impl Media {
    /// A shelf in a folder, which is made when something is put there.
    pub fn in_folder(dir: impl Into<PathBuf>) -> Self {
        Self(Arc::new(Place::Folder(dir.into())))
    }
    /// A shelf that lasts as long as the app: for tests.
    pub fn in_memory() -> Self {
        Self(Arc::new(Place::Memory(Mutex::default())))
    }
    pub(crate) fn nowhere() -> Self {
        Self(Arc::new(Place::Nowhere))
    }
    /// The shelf `name` of the app whose folder is `app`, at `home` unless the
    /// person moved it.
    pub(crate) fn kept(home: PathBuf, app: &str, name: &str) -> Self {
        let key = key(app, name);
        Self(Arc::new(Place::Kept { home, key }))
    }

    fn spot(&self) -> io::Result<Spot> {
        match &*self.0 {
            Place::Folder(dir) => Ok(Spot {
                dir: dir.clone(),
                chosen: None,
            }),
            Place::Kept { home, key } => {
                let chosen = places().remove(key);
                Ok(Spot {
                    dir: match &chosen {
                        Some(chosen) => chosen.join(key),
                        None => home.clone(),
                    },
                    chosen,
                })
            }
            Place::Memory(_) | Place::Nowhere => Err(io::ErrorKind::Unsupported.into()),
        }
    }
    fn path(&self, name: &str) -> io::Result<PathBuf> {
        let spot = self.spot()?;
        match spot.missing() {
            Some(chosen) => Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("{} is not here now", chosen.display()),
            )),
            None => Ok(spot.dir.join(name)),
        }
    }

    /// The disk or folder the person chose for this shelf, if that is not there
    /// now. Say so calmly: the files are safe where they are.
    pub fn missing(&self) -> Option<PathBuf> {
        self.spot().ok()?.missing()
    }

    /// Opens a file to read any part of it.
    ///
    /// # Errors
    /// When there is none of that name, or it cannot be read.
    pub fn open(&self, name: &str) -> io::Result<Reading> {
        plain(name)?;
        if let Place::Memory(held) = &*self.0 {
            let bytes = lock(held).get(name).cloned();
            let bytes = bytes.ok_or(io::ErrorKind::NotFound)?;
            return Ok(Reading(Source::Memory(Cursor::new(bytes))));
        }
        let file = File::open(self.path(name)?)?;
        Ok(Reading(Source::File(BufReader::new(file))))
    }
    /// All of a file, for one that fits in memory well.
    pub fn read(&self, name: &str) -> Option<Vec<u8>> {
        let mut bytes = Vec::new();
        self.open(name).ok()?.read_to_end(&mut bytes).ok()?;
        Some(bytes)
    }
    /// How many bytes the file has, if there is one.
    pub fn size(&self, name: &str) -> Option<u64> {
        plain(name).ok()?;
        if let Place::Memory(held) = &*self.0 {
            return lock(held).get(name).map(|bytes| bytes.len() as u64);
        }
        let about = fs::metadata(self.path(name).ok()?).ok()?;
        about.is_file().then_some(about.len())
    }
    /// Every name on the shelf that starts with `start`, in order.
    pub fn names(&self, start: &str) -> Vec<String> {
        let mut names = match &*self.0 {
            Place::Memory(held) => lock(held).keys().cloned().collect(),
            _ => match self.path("") {
                Ok(dir) => within(&dir),
                Err(_) => Vec::new(),
            },
        };
        names.retain(|name| name.starts_with(start));
        names.sort();
        names
    }

    /// Begins a file, to be written in pieces. It takes its name, and the place
    /// of one that has it already, with [`Writing::finish`].
    ///
    /// # Errors
    /// When the disk is not there or takes nothing.
    pub fn create(&self, name: &str) -> io::Result<Writing> {
        plain(name)?;
        if matches!(&*self.0, Place::Memory(_)) {
            return Ok(Writing(Target::Memory {
                shelf: self.clone(),
                name: name.to_owned(),
                bytes: Vec::new(),
            }));
        }
        let path = self.path(name)?;
        fs::create_dir_all(path.parent().unwrap_or(&path))?;
        let part = numbered(&path);
        let file = File::create_new(&part)?;
        Ok(Writing(Target::File {
            file: BufWriter::new(file),
            part: Part(part),
            path,
        }))
    }
    /// Keeps all of `bytes` under `name`.
    ///
    /// # Errors
    /// As [`Media::create`] and [`Writing::finish`].
    pub fn put(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let mut file = self.create(name)?;
        file.write_all(bytes)?;
        file.finish()
    }
    /// Takes a file off the shelf. It stays in the `.trash` beside it.
    ///
    /// # Errors
    /// When there is none, or it cannot be moved.
    pub fn remove(&self, name: &str) -> io::Result<()> {
        plain(name)?;
        if let Place::Memory(held) = &*self.0 {
            let gone = lock(held).remove(name);
            return gone.map(|_| ()).ok_or(io::ErrorKind::NotFound.into());
        }
        let path = self.path(name)?;
        let slot = trash_slot(&path);
        fs::create_dir_all(slot.parent().unwrap_or(&slot))?;
        fs::rename(path, slot)
    }

    /// The file itself, to hand to another program, such as a player. None if
    /// there is none, and always on a system without files.
    pub fn file(&self, name: &str) -> Option<PathBuf> {
        plain(name).ok()?;
        self.path(name).ok().filter(|path| path.is_file())
    }
}

fn lock<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A name must not lead off the shelf, or to what is hidden on it.
fn plain(name: &str) -> io::Result<()> {
    let bad = |part: &str| part.is_empty() || part.starts_with('.') || part.contains(['\\', ':']);
    match name.split('/').any(bad) {
        true => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{name:?} is no name for a file"),
        )),
        false => Ok(()),
    }
}

/// Every file below `dir`, by name. What is hidden or half written is not one.
pub(super) fn within(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut left = vec![(dir.to_path_buf(), String::new())];
    while let Some((dir, before)) = left.pop() {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if plain(&name).is_err() || name.contains(".tmp.") {
                continue;
            }
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                left.push((path, format!("{before}{name}/")));
            } else if path.is_file() {
                found.push(format!("{before}{name}"));
            }
        }
    }
    found
}

/// A file being read, from any place in it.
pub struct Reading(Source);
enum Source {
    File(BufReader<File>),
    Memory(Cursor<Vec<u8>>),
}
impl Read for Reading {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        match &mut self.0 {
            Source::File(file) => file.read(into),
            Source::Memory(bytes) => bytes.read(into),
        }
    }
}
impl Seek for Reading {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        match &mut self.0 {
            Source::File(file) => file.seek(to),
            Source::Memory(bytes) => bytes.seek(to),
        }
    }
}

/// A file being written. Without [`Writing::finish`] nothing of it stays.
pub struct Writing(Target);
enum Target {
    File {
        file: BufWriter<File>,
        part: Part,
        path: PathBuf,
    },
    Memory {
        shelf: Media,
        name: String,
        bytes: Vec<u8>,
    },
}
/// What is written so far, gone once it has its name or is given up.
struct Part(PathBuf);
impl Drop for Part {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
impl Write for Writing {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match &mut self.0 {
            Target::File { file, .. } => file.write(bytes),
            Target::Memory { bytes: held, .. } => held.write(bytes),
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        match &mut self.0 {
            Target::File { file, .. } => file.flush(),
            Target::Memory { .. } => Ok(()),
        }
    }
}
impl Writing {
    /// Makes sure all of it is on the disk, and gives it its name.
    ///
    /// # Errors
    /// When the disk could not take it. A file that had the name is still there.
    pub fn finish(self) -> io::Result<()> {
        match self.0 {
            Target::Memory { shelf, name, bytes } => {
                if let Place::Memory(held) = &*shelf.0 {
                    lock(held).insert(name, bytes);
                }
                Ok(())
            }
            Target::File { file, part, path } => {
                file.into_inner()
                    .map_err(io::IntoInnerError::into_error)?
                    .sync_all()?;
                fs::rename(&part.0, &path)?;
                sync_dir(path.parent().unwrap_or(&path))
            }
        }
    }
}

fn key(app: &str, name: &str) -> String {
    format!("{app}/{name}")
}

/// The list of shelves the person moved, one to a line: the shelf, a tab, and
/// the folder.
fn list() -> PathBuf {
    prefs::config_dir(crate::design::theme::FLEET_APP).join("media.tsv")
}
fn places() -> BTreeMap<String, PathBuf> {
    let text = fs::read_to_string(list()).unwrap_or_default();
    let entries = text.lines().filter_map(|line| line.split_once('\t'));
    entries
        .map(|(key, dir)| (key.to_owned(), PathBuf::from(dir)))
        .collect()
}

/// A shelf an app keeps, for a page that shows and moves them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaShelf {
    home: PathBuf,
    key: String,
}

impl MediaShelf {
    pub(crate) fn new(home: PathBuf, app: &str, name: &str) -> Self {
        let key = key(app, name);
        Self { home, key }
    }
    pub(super) fn key(&self) -> &str {
        &self.key
    }
    pub(super) fn home(&self) -> &Path {
        &self.home
    }
    /// What the app calls it.
    pub fn name(&self) -> &str {
        self.key.rsplit('/').next().unwrap_or(&self.key)
    }
    /// The folder its files are in now.
    pub fn dir(&self) -> PathBuf {
        match self.chosen() {
            Some(chosen) => chosen.join(&self.key),
            None => self.home.clone(),
        }
    }
    /// The disk or folder the person chose for it.
    pub fn chosen(&self) -> Option<PathBuf> {
        places().remove(&self.key)
    }
    /// How many files it has, and their bytes.
    pub fn size(&self) -> (usize, u64) {
        let dir = self.dir();
        let names = within(&dir);
        let about = names.iter().map(|name| fs::metadata(dir.join(name)));
        (names.len(), about.flatten().map(|about| about.len()).sum())
    }

    /// Moves every file to a folder of the shelf's own inside `to`, or back home,
    /// and has the app look there from then on. It is slow; `going` hears how many
    /// bytes are done, of how many, and stops it by answering false.
    ///
    /// Each file is copied and read back. The old ones go once every copy is good
    /// and the choice is saved, so a move that fails or is stopped changes nothing.
    ///
    /// # Errors
    /// What the disk said, or [`io::ErrorKind::Interrupted`] if it was stopped.
    pub fn move_to(
        &self,
        to: Option<&Path>,
        mut going: impl FnMut(u64, u64) -> bool,
    ) -> io::Result<()> {
        let old = self.dir();
        let new = match to {
            Some(to) if !to.is_dir() => return Err(io::ErrorKind::NotFound.into()),
            Some(to) => to.join(&self.key),
            None => self.home.clone(),
        };
        if new == old {
            return Ok(());
        }
        if new.starts_with(&old) || old.starts_with(&new) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "one folder is inside the other",
            ));
        }
        let names = within(&old);
        let (_, all) = self.size();
        let (from, into) = (Media::in_folder(&old), Media::in_folder(&new));
        let mut made = Vec::new();
        let mut done = 0;
        let copied = names.iter().try_for_each(|name| {
            // One that is there already is not ours to replace.
            if into.size(name).is_some() {
                return same(&from, &into, name);
            }
            copy(&from, &into, name, |count| {
                done += count;
                going(done, all)
            })?;
            made.push(name);
            same(&from, &into, name)
        });
        if let Err(why) = copied.and_then(|()| self.choose(to)) {
            for name in made {
                let _ = fs::remove_file(new.join(name));
            }
            return Err(why);
        }
        for name in &names {
            let _ = fs::remove_file(old.join(name));
        }
        // What the app added meanwhile goes too, if it can.
        for name in within(&old) {
            let there = into.size(&name).is_some();
            if !there && copy(&from, &into, &name, |_| true).is_ok() {
                let _ = fs::remove_file(old.join(name));
            }
        }
        emptied(&old);
        Ok(())
    }

    fn choose(&self, to: Option<&Path>) -> io::Result<()> {
        let mut places = places();
        match to {
            Some(to) => places.insert(self.key.clone(), to.to_path_buf()),
            None => places.remove(&self.key),
        };
        let mut text = String::new();
        for (key, dir) in places {
            let dir = dir.to_str().filter(|dir| !dir.contains(['\t', '\n']));
            let dir = dir.ok_or(io::ErrorKind::InvalidInput)?;
            text.push_str(&format!("{key}\t{dir}\n"));
        }
        crate::app::atomic::write_bytes_atomic(&list(), text.as_bytes()).into_result()
    }
}

/// Copies one file; `going` hears of each piece, and stops it by answering false.
pub(super) fn copy(
    from: &Media,
    into: &Media,
    name: &str,
    mut going: impl FnMut(u64) -> bool,
) -> io::Result<()> {
    let mut writing = into.create(name)?;
    let mut reading = from.open(name)?;
    let mut piece = vec![0; 1 << 20];
    loop {
        let count = reading.read(&mut piece)?;
        if count == 0 {
            return writing.finish();
        }
        writing.write_all(&piece[..count])?;
        if !going(count as u64) {
            return Err(io::ErrorKind::Interrupted.into());
        }
    }
}

/// Whether both shelves have the same bytes under `name`.
fn same(one: &Media, other: &Media, name: &str) -> io::Result<()> {
    let differ = || io::Error::other(format!("{name} differs from its copy"));
    if one.size(name) != other.size(name) {
        return Err(differ());
    }
    let (mut one, mut other) = (one.open(name)?, other.open(name)?);
    let (mut a, mut b) = (vec![0; 1 << 20], vec![0; 1 << 20]);
    loop {
        let count = one.read(&mut a)?;
        other.read_exact(&mut b[..count])?;
        if a[..count] != b[..count] {
            return Err(differ());
        }
        if count == 0 {
            return Ok(());
        }
    }
}

/// Removes the folders below `dir` that have nothing left in them, and `dir`.
fn emptied(dir: &Path) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            emptied(&entry.path());
        }
    }
    let _ = fs::remove_dir(dir);
}

#[cfg(test)]
#[path = "media_tests.rs"]
mod tests;
