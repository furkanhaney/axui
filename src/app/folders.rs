//! Where settings, data and caches live, and the scratch folder a test puts in
//! their place.
//!
//! The person's folders come from the environment. A test cannot safely change
//! that once threads run, so [`Folders`] answers before it does.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{PoisonError, RwLock};

/// The scratch folders in use, the latest last.
static SCRATCH: RwLock<Vec<(u64, PathBuf)>> = RwLock::new(Vec::new());

/// What `key` is set to: a folder of the scratch in use, or the environment's.
pub(crate) fn var(key: &str) -> Option<OsString> {
    let scratch = SCRATCH.read().unwrap_or_else(PoisonError::into_inner);
    match scratch.last() {
        Some((_, root)) => within(root, key).map(PathBuf::into_os_string),
        None => std::env::var_os(key),
    }
}

/// Every variable that names one of the person's folders, inside `root`.
fn within(root: &Path, key: &str) -> Option<PathBuf> {
    match key {
        "RASAT_CONFIG_DIR" => Some(root.join("config")),
        "RASAT_DATA_DIR" => Some(root.join("data")),
        "RASAT_CACHE_DIR" => Some(root.join("cache")),
        "XDG_CONFIG_HOME" | "XDG_DATA_HOME" | "XDG_STATE_HOME" | "XDG_CACHE_HOME" | "HOME" => {
            Some(root.join("home").join(key))
        }
        _ => None,
    }
}

/// An empty scratch folder that holds every app's settings, data and caches
/// until this is dropped, for the whole process. The folder is then deleted.
///
/// ```
/// let folders = axui::testing::Folders::new();
/// assert!(axui::app::prefs::config_dir("demo").starts_with(folders.config()));
/// ```
///
/// Tests that run side by side share the latest one, so a test that looks at
/// what was written should hold a lock of its own. To keep a whole test
/// process away from the person's files, put one in a `static` `OnceLock`.
#[derive(Debug)]
#[must_use = "the person's own folders are back once this is dropped"]
pub struct Folders {
    id: u64,
    root: PathBuf,
}

impl Folders {
    /// # Panics
    ///
    /// When the system's temporary folder cannot be written.
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("axui-folders-{}-{id}", std::process::id()));
        // A process with the same number may have left one behind.
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("a scratch folder");
        let mut scratch = SCRATCH.write().unwrap_or_else(PoisonError::into_inner);
        scratch.push((id, root.clone()));
        Self { id, root }
    }

    /// The folder that has one folder of settings for each app.
    #[must_use]
    pub fn config(&self) -> PathBuf {
        self.root.join("config")
    }

    /// The folder that has one folder of data for each app.
    #[must_use]
    pub fn data(&self) -> PathBuf {
        self.root.join("data")
    }

    /// The folder that has one cache for each app.
    #[must_use]
    pub fn cache(&self) -> PathBuf {
        self.root.join("cache")
    }
}

impl Drop for Folders {
    fn drop(&mut self) {
        let mut scratch = SCRATCH.write().unwrap_or_else(PoisonError::into_inner);
        scratch.retain(|(id, _)| *id != self.id);
        drop(scratch);
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// Scratch folders for one test at a time, for one that looks at what is in them.
#[cfg(test)]
pub(crate) struct Alone(
    Folders,
    #[allow(dead_code)] std::sync::MutexGuard<'static, ()>,
);
#[cfg(test)]
impl std::ops::Deref for Alone {
    type Target = Folders;
    fn deref(&self) -> &Folders {
        &self.0
    }
}
#[cfg(test)]
pub(crate) fn alone() -> Alone {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let turn = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    Alone(Folders::new(), turn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scratch_folder_holds_everything_named_and_nothing_else() {
        let root = Path::new("/scratch");
        for key in [
            "RASAT_CONFIG_DIR",
            "RASAT_DATA_DIR",
            "RASAT_CACHE_DIR",
            "XDG_CONFIG_HOME",
            "XDG_DATA_HOME",
            "XDG_CACHE_HOME",
            "HOME",
        ] {
            assert!(within(root, key).unwrap().starts_with(root), "{key}");
        }
        assert_eq!(within(root, "PATH"), None);
    }
}
