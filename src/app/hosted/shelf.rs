//! Where a host puts an app's store. The store is opened when the app first
//! asks for it, so an app that keeps nothing leaves nothing.
use super::Waker;
use crate::app::cache;
use crate::app::prefs;
use crate::app::private::Safe;
use crate::app::runtime::{AppSpec, Harness};
use crate::app::store::{Cache, Kept, Store};
use std::cell::{Cell, OnceCell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

/// The folder an app's store is in, on a system that has folders. Changing it
/// later loses sight of what people have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Folder {
    /// One of its own, by the app's id.
    #[default]
    Own,
    /// This one among the apps' data, for an app that had it before.
    Data(&'static str),
    /// The one its settings are in, by their name, for an app that keeps both
    /// together.
    Settings(&'static str),
}
impl Folder {
    fn path(self, app_id: &str) -> PathBuf {
        match self {
            Self::Own => data_dir(app_id),
            Self::Data(name) => data_dir(name),
            Self::Settings(name) => prefs::config_dir(name),
        }
    }
    fn cache(self, app_id: &str) -> PathBuf {
        match self {
            Self::Own => cache::root().join(app_id),
            Self::Data(name) | Self::Settings(name) => cache::root().join(name),
        }
    }
}

impl Cache {
    /// The cache [`Host::cache`] gives the app, for a command of its that opens
    /// no window.
    ///
    /// [`Host::cache`]: super::Host::cache
    pub fn of(spec: &AppSpec) -> Self {
        Self::in_folder(spec.keeps.cache(spec.app_id))
    }
}

/// `$RASAT_DATA_DIR/<name>`, or `rasat/<name>` in the system's place for data.
fn data_dir(name: &str) -> PathBuf {
    let set = |key| crate::app::folders::var(key).filter(|dir| !dir.is_empty());
    if let Some(dir) = set("RASAT_DATA_DIR") {
        return PathBuf::from(dir).join(name);
    }
    if let Some(dir) = set("XDG_DATA_HOME") {
        return PathBuf::from(dir).join("rasat").join(name);
    }
    let home = set("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from);
    home.join(".local/share/rasat").join(name)
}

thread_local! {
    /// Set on a test's thread: nothing there may reach what the person keeps.
    /// It has the store for the next app that starts, if the test has one.
    static BENCH: RefCell<Option<Option<Store>>> = const { RefCell::new(None) };
}

/// From now on, stores on this thread are in memory, and the next is `store`.
#[cfg(feature = "accesskit")]
pub(crate) fn on_a_bench(store: Option<Store>) {
    BENCH.with(|bench| *bench.borrow_mut() = Some(store));
}

/// Locks the person's safe: see [`Host::locker`](super::Host::locker).
#[derive(Clone)]
pub struct Locker(Rc<Cell<bool>>, Waker);
impl Locker {
    pub(super) fn new(waker: Waker) -> Self {
        Self(Rc::default(), waker)
    }
    /// Locks it for every app, once this one's work is saved. The app ends.
    pub fn lock(&self) {
        self.0.set(true);
        self.1.wake();
    }
    pub(super) fn asked(&self) -> bool {
        self.0.take()
    }
}

#[derive(Clone)]
pub(in crate::app) struct Shelf(Rc<Inside>, Option<Locker>);
struct Inside {
    place: Place,
    store: OnceCell<Store>,
    cache: Cache,
    waker: Option<Waker>,
}
enum Place {
    Folder(PathBuf),
    Memory,
    Given(Store),
    Safe(Arc<dyn Safe>, PathBuf),
}

impl Shelf {
    pub fn of(spec: &AppSpec, harness: &Harness, waker: Waker) -> Self {
        // A page of made-up things must not become the person's.
        let made_up = harness.fixture.is_some() || cfg!(target_arch = "wasm32");
        let place = match BENCH.with(|bench| bench.borrow_mut().as_mut().map(Option::take)) {
            Some(Some(store)) => Place::Given(store),
            Some(None) => Place::Memory,
            None if made_up => Place::Memory,
            None => Place::Folder(spec.keeps.path(spec.app_id)),
        };
        let cache = match place {
            Place::Folder(_) => Cache::of(spec),
            _ => Cache::in_memory(),
        };
        Self::with(place, cache, Some(waker))
    }
    /// For a private app whose safe is open. What it can make again would tell
    /// as much, so that stays in memory.
    pub fn sealed(spec: &AppSpec, safe: Arc<dyn Safe>, waker: Waker) -> Self {
        let place = Place::Safe(safe, spec.keeps.path(spec.app_id));
        Self::with(place, Cache::in_memory(), Some(waker))
    }
    pub fn with_locker(self, locker: Locker) -> Self {
        Self(self.0, Some(locker))
    }
    pub fn locker(&self) -> Option<Locker> {
        self.1.clone()
    }
    /// Whether what is on it is not the person's.
    pub fn made_up(&self) -> bool {
        matches!(self.0.place, Place::Memory | Place::Given(_))
    }
    /// Wakes the page it was made for.
    pub fn waker(&self) -> Waker {
        let asleep = || Waker(Arc::new(|| {}));
        self.0.waker.clone().unwrap_or_else(asleep)
    }
    /// For a page that no host of ours starts.
    pub fn in_memory() -> Self {
        Self::with(Place::Memory, Cache::in_memory(), None)
    }
    fn with(place: Place, cache: Cache, waker: Option<Waker>) -> Self {
        let store = OnceCell::new();
        let inside = Inside {
            place,
            store,
            cache,
            waker,
        };
        Self(Rc::new(inside), None)
    }
    pub fn store(&self) -> Store {
        let open = || {
            let store = match &self.0.place {
                Place::Folder(path) => Store::in_folder(path),
                Place::Memory => Store::in_memory(),
                Place::Given(store) => store.clone(),
                Place::Safe(safe, place) => Store::in_safe(safe.clone(), Some(place.clone())),
            };
            if let Some(waker) = &self.0.waker {
                store.wakes(waker.0.clone());
            }
            store
        };
        self.0.store.get_or_init(open).clone()
    }
    pub fn cache(&self) -> Cache {
        self.0.cache.clone()
    }
    /// Whether closing now would lose something.
    pub fn unsaved(&self) -> bool {
        let store = self.0.store.get();
        store.is_some_and(|store| store.state() != Kept::Saved)
    }
    /// Saves what still waits.
    pub fn finish(&self) {
        if let Some(store) = self.0.store.get() {
            store.finish();
        }
    }
}
