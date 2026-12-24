//! What an app can make again: a thumbnail, a count, a page it fetched.
use super::atomic::numbered;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

/// What an app's cache may take.
const LIMIT: u64 = 256 << 20;
/// A use is noted at most this often, so reading does not mean writing.
const NOTED: Duration = Duration::from_secs(60 * 60);

/// Bytes an app can make again, by name, up to a limit: past it, what was not
/// used for longest goes. Any of it may be gone at any time, and it is not
/// saved work, so an app may ignore a failure. A copy is the same cache, for any thread;
/// two programs may share one.
#[derive(Clone)]
pub struct Cache(Arc<Shared>);

struct Shared {
    place: Place,
    limit: u64,
}
enum Place {
    Folder {
        dir: PathBuf,
        /// What is there, once it was counted. Other programs may add to it.
        size: Mutex<Option<u64>>,
    },
    Memory(Mutex<Held>),
}
#[derive(Default)]
struct Held {
    entries: BTreeMap<String, (u64, Vec<u8>)>,
    clock: u64,
}

fn lock<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Cache {
    /// A cache in a folder, which is made when something is put there.
    pub fn in_folder(dir: impl Into<PathBuf>) -> Self {
        Self::with(Place::Folder {
            dir: dir.into(),
            size: Mutex::new(None),
        })
    }
    /// A cache that lasts as long as the app.
    pub fn in_memory() -> Self {
        Self::with(Place::Memory(Mutex::default()))
    }
    fn with(place: Place) -> Self {
        Self(Arc::new(Shared {
            place,
            limit: LIMIT,
        }))
    }
    /// The same, holding at most `bytes`. Only for a cache just opened.
    pub fn limit(self, bytes: u64) -> Self {
        let mut shared = self.0;
        if let Some(shared) = Arc::get_mut(&mut shared) {
            shared.limit = bytes;
        }
        Self(shared)
    }

    pub fn get(&self, name: &str) -> Option<Vec<u8>> {
        match &self.0.place {
            Place::Folder { dir, .. } => {
                let path = dir.join(file_name(name));
                let bytes = fs::read(&path).ok()?;
                note_use(&path);
                Some(bytes)
            }
            Place::Memory(held) => {
                let mut held = lock(held);
                held.clock += 1;
                let now = held.clock;
                let (used, bytes) = held.entries.get_mut(name)?;
                *used = now;
                Some(bytes.clone())
            }
        }
    }

    /// Keeps `bytes` under `name`, and answers whether it could, for whom that
    /// matters. It waits for the disk.
    pub fn put(&self, name: &str, bytes: &[u8]) -> bool {
        self.try_put(name, bytes).is_ok()
    }
    pub(crate) fn try_put(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let new = bytes.len() as u64;
        if new > self.0.limit {
            self.remove(name);
            return Err(io::Error::other("larger than the cache"));
        }
        match &self.0.place {
            Place::Folder { dir, size } => {
                let path = dir.join(file_name(name));
                let old = fs::metadata(&path).map_or(0, |m| m.len());
                write(dir, &path, bytes)?;
                let mut size = lock(size);
                let now = match *size {
                    Some(size) => (size + new).saturating_sub(old),
                    None => entries(dir).iter().map(|e| e.size).sum(),
                };
                *size = Some(if now > self.0.limit {
                    trim(dir, self.0.limit)
                } else {
                    now
                });
            }
            Place::Memory(held) => {
                let mut held = lock(held);
                held.clock += 1;
                let now = held.clock;
                held.entries.insert(name.to_owned(), (now, bytes.to_vec()));
                while held.size() > self.0.limit {
                    let oldest = held.entries.iter().min_by_key(|(_, (used, _))| *used);
                    let Some(name) = oldest.map(|(name, _)| name.clone()) else {
                        break;
                    };
                    held.entries.remove(&name);
                }
            }
        }
        Ok(())
    }

    pub fn remove(&self, name: &str) {
        match &self.0.place {
            Place::Folder { dir, size } => {
                let _ = fs::remove_file(dir.join(file_name(name)));
                *lock(size) = None;
            }
            Place::Memory(held) => {
                lock(held).entries.remove(name);
            }
        }
    }
    pub fn clear(&self) {
        match &self.0.place {
            Place::Folder { dir, size } => *lock(size) = Some(trim(dir, 0)),
            Place::Memory(held) => lock(held).entries.clear(),
        }
    }
    /// How many bytes it holds now.
    pub fn size(&self) -> u64 {
        match &self.0.place {
            Place::Folder { dir, .. } => entries(dir).iter().map(|e| e.size).sum(),
            Place::Memory(held) => lock(held).size(),
        }
    }
}

impl Held {
    fn size(&self) -> u64 {
        self.entries.values().map(|(_, b)| b.len() as u64).sum()
    }
}

/// The file for a name: the name itself where every system takes it, and `%`
/// with a number for any other byte.
pub(crate) fn file_name(name: &str) -> String {
    let plain = |i: usize, b: u8| match b {
        b'.' => i > 0,
        b'-' | b'_' => true,
        _ => b.is_ascii_alphanumeric(),
    };
    let mut file = String::with_capacity(name.len());
    for (i, b) in name.bytes().enumerate() {
        if plain(i, b) {
            file.push(char::from(b));
        } else {
            file.push_str(&format!("%{b:02x}"));
        }
    }
    file
}

/// Whole or not at all. After a power cut an entry is there whole or missing.
fn write(dir: &Path, path: &Path, bytes: &[u8]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let temp = numbered(path);
    let written = File::create_new(&temp).and_then(|mut file| {
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temp, path)
    });
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written
}

/// The time on the file is when it was last used.
fn note_use(path: &Path) {
    let used = fs::metadata(path).and_then(|m| m.modified());
    let old = used.is_ok_and(|used| used.elapsed().is_ok_and(|since| since > NOTED));
    if old {
        let file = File::options().write(true).open(path);
        let _ = file.and_then(|file| file.set_modified(SystemTime::now()));
    }
}

struct Entry {
    path: PathBuf,
    size: u64,
    used: SystemTime,
}

fn entries(dir: &Path) -> Vec<Entry> {
    let Ok(files) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let entry = |file: fs::DirEntry| {
        let about = file.metadata().ok().filter(fs::Metadata::is_file)?;
        Some(Entry {
            path: file.path(),
            size: about.len(),
            used: about.modified().ok()?,
        })
    };
    files.flatten().filter_map(entry).collect()
}

/// Removes what was not used for longest until a tenth of the limit is free, so
/// the next few do not each look through the folder. What is left.
fn trim(dir: &Path, limit: u64) -> u64 {
    let mut entries = entries(dir);
    let mut size = entries.iter().map(|e| e.size).sum();
    if size <= limit && limit > 0 {
        return size;
    }
    entries.sort_by_key(|entry| entry.used);
    for entry in entries {
        if limit > 0 && size <= limit - limit / 10 {
            break;
        }
        if fs::remove_file(entry.path).is_ok() {
            size -= entry.size;
        }
    }
    size
}

/// `<cache>/rasat`, the root of every app's cache: `$RASAT_CACHE_DIR` itself if
/// it is set, or in the system's place for caches.
pub(crate) fn root() -> PathBuf {
    root_from(|key| std::env::var_os(key))
}
fn root_from(set: impl Fn(&str) -> Option<std::ffi::OsString>) -> PathBuf {
    let set = |key| set(key).filter(|dir| !dir.is_empty()).map(PathBuf::from);
    set("RASAT_CACHE_DIR")
        .or_else(|| set("XDG_CACHE_HOME").map(|dir| dir.join("rasat")))
        .or_else(|| set("HOME").map(|home| home.join(".cache/rasat")))
        .unwrap_or_else(|| std::env::temp_dir().join("rasat"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn both(check: impl Fn(Cache)) {
        let dir = tempfile::tempdir().unwrap();
        check(Cache::in_folder(dir.path().join("made/later")));
        check(Cache::in_memory());
    }

    #[test]
    fn it_gives_back_what_was_put_and_can_be_cleared() {
        both(|cache| {
            assert_eq!(cache.get("a"), None);
            cache.put("a", b"one");
            cache.put("a", b"three");
            cache.put("../b c", b"two");
            cache.put("nothing", b"");
            assert_eq!(cache.get("a").as_deref(), Some(&b"three"[..]));
            assert_eq!(cache.get("../b c").as_deref(), Some(&b"two"[..]));
            assert_eq!(cache.size(), 8);
            cache.remove("a");
            assert_eq!((cache.get("a"), cache.size()), (None, 3));
            cache.clear();
            assert_eq!(cache.get("nothing"), None);
            assert_eq!((cache.get("../b c"), cache.size()), (None, 0));
        });
    }

    #[test]
    fn past_the_limit_what_was_not_used_for_longest_goes() {
        let dir = tempfile::tempdir().unwrap();
        let day = Duration::from_secs(24 * 60 * 60);
        let memory = Cache::in_memory().limit(40);
        let folder = Cache::in_folder(dir.path()).limit(40);
        for cache in [&memory, &folder] {
            for name in ["a", "b", "c", "d"] {
                cache.put(name, &[0; 10]);
            }
        }
        for (name, days) in [("a", 4), ("b", 3), ("c", 2), ("d", 1)] {
            let file = File::options().write(true).open(dir.path().join(name));
            let then = SystemTime::now() - day * days;
            file.unwrap().set_modified(then).unwrap();
        }
        for cache in [&memory, &folder] {
            assert!(cache.get("a").is_some());
            cache.put("e", &[0; 10]);
            assert!(cache.size() <= 40);
            assert!(cache.get("b").is_none());
            assert!(cache.get("a").is_some() && cache.get("e").is_some());
            cache.put("a", &[0; 41]);
            assert!(cache.get("a").is_none(), "too large, and the old is stale");
        }
    }

    #[test]
    fn the_root_is_where_the_system_says() {
        let root = |set: &[(&str, &str)]| {
            let find = |key: &str| set.iter().find(|(name, _)| *name == key);
            root_from(|key| find(key).map(|(_, dir)| dir.into()))
        };
        let (home, xdg) = (("HOME", "/h"), ("XDG_CACHE_HOME", "/x"));
        let own = ("RASAT_CACHE_DIR", "/o");
        assert_eq!(root(&[own, xdg, home]), PathBuf::from("/o"));
        assert_eq!(root(&[xdg, home]), PathBuf::from("/x/rasat"));
        let empty = ("RASAT_CACHE_DIR", "");
        assert_eq!(root(&[empty, home]), PathBuf::from("/h/.cache/rasat"));
    }

    #[test]
    fn a_name_stays_in_the_folder() {
        assert_eq!(file_name("rasat.tsv"), "rasat.tsv");
        assert_eq!(file_name(".."), "%2e.");
        assert_eq!(file_name("a/b%é"), "a%2fb%25%c3%a9");
    }

    #[test]
    fn a_folder_that_cannot_be_made_is_an_empty_cache() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("file"), b"").unwrap();
        let cache = Cache::in_folder(dir.path().join("file/below"));
        assert!(!cache.put("a", b"one"));
        assert_eq!((cache.get("a"), cache.size()), (None, 0));
    }
}
