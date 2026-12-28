//! Where a host puts an app's store. The store is opened when the app first
//! asks for it, so an app that keeps nothing leaves nothing.
use super::{Context, Waker};
use crate::app::cache;
use crate::app::close_guard::{CloseChoice, ClosePrompt};
use crate::app::commands::Changes;
use crate::app::prefs::{self, data_dir};
use crate::app::private::Safe;
use crate::app::runtime::{AppSpec, Harness};
use crate::app::sharing::{Shared, Wanted};
use crate::app::store::{Cache, Holdings, Kept, Media, MediaShelf, Store};
use crate::text::strings::{word, Word};
use serde::de::DeserializeOwned;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::BTreeMap;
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
    /// This one in the system's place for state, for an app that had it before.
    State(&'static str),
}
impl Folder {
    pub(in crate::app) fn path(self, app_id: &str) -> PathBuf {
        match self {
            Self::Own => data_dir(app_id),
            Self::Data(name) => data_dir(name),
            Self::Settings(name) => prefs::config_dir(name),
            Self::State(name) => prefs::state_dir(name),
        }
    }
    fn name(self, app_id: &str) -> &str {
        match self {
            Self::Own => app_id,
            Self::Data(name) | Self::Settings(name) | Self::State(name) => name,
        }
    }
}

impl Cache {
    /// The cache [`Host::cache`] gives the app, for a command of its that opens
    /// no window.
    ///
    /// [`Host::cache`]: super::Host::cache
    pub fn of(spec: &AppSpec) -> Self {
        Self::in_folder(cache::root().join(spec.keeps.name(spec.app_id)))
    }
}

impl Store {
    /// The store [`Host::store`] gives the app, for a command of its that opens
    /// no window. While the app is open it can only be read. A private app's is
    /// in the person's safe: in a command it is opened only once they allowed it.
    ///
    /// [`Host::store`]: super::Host::store
    pub fn of(spec: &AppSpec) -> Self {
        let folder = spec.keeps.path(spec.app_id);
        match spec.private {
            Some(open) => Self::in_safe(open(spec.app_id), Some(folder)),
            None => Self::in_folder(folder),
        }
    }
}

impl Media {
    /// The shelf [`Host::media`] gives the app, for a command of its that opens
    /// no window.
    ///
    /// [`Host::media`]: super::Host::media
    pub fn of(spec: &AppSpec, name: &str) -> Self {
        let home = spec.keeps.path(spec.app_id).join(name);
        Self::kept(home, spec.keeps.name(spec.app_id), name)
    }
}

impl Holdings {
    /// What the app with this spec has.
    pub fn of(spec: &AppSpec) -> Self {
        let folder = spec.keeps.path(spec.app_id);
        let name = spec.keeps.name(spec.app_id);
        let shelf = |shelf: &&str| MediaShelf::new(folder.join(shelf), name, shelf);
        Self {
            cache: cache::root().join(name),
            shelves: spec.media.iter().map(shelf).collect(),
            sealed: spec.private.is_some(),
            folder,
        }
    }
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

/// Whether this thread runs an app for a test, where no system dialog may open.
#[cfg(feature = "system-dialogs")]
pub(in crate::app) fn benched() -> bool {
    BENCH.with(|bench| bench.borrow().is_some())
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
    media: RefCell<BTreeMap<String, Media>>,
    /// The name of the app's folder.
    name: String,
    /// The app's id.
    app: &'static str,
    waker: Option<Waker>,
    leaving: Cell<Leaving>,
}
/// How far closing the window is, when the store cannot save.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Leaving {
    #[default]
    Not,
    Asked,
    /// The person gave up what is not saved.
    Agreed,
}
enum Place {
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Folder(PathBuf),
    /// The browser's, by the name of the app's folder.
    #[cfg(target_arch = "wasm32")]
    Page,
    Memory,
    Given(Store),
    Safe(Arc<dyn Safe>, PathBuf),
}

impl Shelf {
    pub fn of(spec: &AppSpec, harness: &Harness, waker: Waker) -> Self {
        // A page of made-up things must not become the person's.
        let made_up = harness.fixture.is_some();
        let place = match BENCH.with(|bench| bench.borrow_mut().as_mut().map(Option::take)) {
            Some(Some(store)) => Place::Given(store),
            Some(None) => Place::Memory,
            None if made_up => Place::Memory,
            #[cfg(target_arch = "wasm32")]
            None => Place::Page,
            #[cfg(not(target_arch = "wasm32"))]
            None => Place::Folder(spec.keeps.path(spec.app_id)),
        };
        let cache = match place {
            Place::Folder(_) => Cache::of(spec),
            _ => Cache::in_memory(),
        };
        let name = spec.keeps.name(spec.app_id);
        Self::with(place, cache, Some(waker), name, spec.app_id)
    }
    /// For a private app whose safe is open. What it can make again would tell
    /// as much, so that stays in memory.
    pub fn sealed(spec: &AppSpec, safe: Arc<dyn Safe>, waker: Waker) -> Self {
        let place = Place::Safe(safe, spec.keeps.path(spec.app_id));
        let name = spec.keeps.name(spec.app_id);
        Self::with(place, Cache::in_memory(), Some(waker), name, spec.app_id)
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
    #[cfg(any(test, feature = "egui"))]
    pub fn in_memory() -> Self {
        Self::with(Place::Memory, Cache::in_memory(), None, "", "")
    }
    fn with(
        place: Place,
        cache: Cache,
        waker: Option<Waker>,
        name: &str,
        app: &'static str,
    ) -> Self {
        let store = OnceCell::new();
        let inside = Inside {
            place,
            store,
            cache,
            media: RefCell::default(),
            name: name.to_owned(),
            app,
            waker,
            leaving: Cell::default(),
        };
        Self(Rc::new(inside), None)
    }
    pub fn store(&self) -> Store {
        let open = || {
            let store = match &self.0.place {
                Place::Folder(path) => Store::in_folder(path),
                #[cfg(target_arch = "wasm32")]
                Place::Page => Store::in_page(&self.0.name),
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
    pub fn media(&self, name: &str) -> Media {
        let open = || match &self.0.place {
            Place::Folder(path) => Media::kept(path.join(name), &self.0.name, name),
            Place::Memory | Place::Given(_) => Media::in_memory(),
            #[cfg(target_arch = "wasm32")]
            Place::Page => Media::nowhere(),
            Place::Safe(..) => Media::nowhere(),
        };
        let mut shelves = self.0.media.borrow_mut();
        let shelf = shelves.entry(name.to_owned()).or_insert_with(open);
        shelf.clone()
    }
    /// The set of another app's that this one asks for.
    pub fn wants<T>(&self, wanted: Wanted) -> Shared<T>
    where
        T: DeserializeOwned + Send + Sync + 'static,
    {
        match self.0.place {
            Place::Folder(_) | Place::Safe(..) => Shared::of(self.0.app, wanted, self.waker()),
            _ => Shared::none(),
        }
    }
    /// The changes that commands ask for. They go to the page that has the store.
    pub fn changes<T: DeserializeOwned>(&self) -> Changes<T> {
        match &self.0.place {
            Place::Folder(path) | Place::Safe(_, path) if self.store().barred().is_none() => {
                let waker = self.waker();
                Changes::listen(path, move || waker.wake())
            }
            _ => Changes::none(),
        }
    }
    /// Whether closing now would lose something.
    pub fn unsaved(&self) -> bool {
        let store = self.0.store.get();
        store.is_some_and(|store| store.state() != Kept::Saved)
    }
    /// Whether the person should know of it: a save failed. One under way is
    /// over in a moment, and a mark that came and went with each would move
    /// what is beside it.
    pub fn failed(&self) -> bool {
        let store = self.0.store.get();
        store.is_some_and(|store| matches!(store.state(), Kept::Failed(_)))
    }
    /// Whether the window may close. It may once all is saved; if that fails,
    /// [`Shelf::ask`] asks the person first.
    pub fn may_close(&self) -> bool {
        if self.0.leaving.get() == Leaving::Agreed {
            return true;
        }
        let kept = self.0.store.get().map(Store::finish);
        let failed = matches!(kept, Some(Kept::Failed(_)));
        self.0.leaving.set(match failed {
            true => Leaving::Asked,
            false => Leaving::Not,
        });
        !failed
    }
    /// Asks, over the page, about closing what cannot be saved. For each frame,
    /// after the app's.
    pub fn ask(&self, ctx: &Context<'_>) {
        if let Some(left) = self.0.store.get().and_then(Store::catch_up) {
            ctx.repaint_after(left);
        }
        #[cfg(target_arch = "wasm32")]
        crate::app::browser::ask_before_leaving(self.unsaved());
        if self.0.leaving.get() != Leaving::Asked {
            return;
        }
        let why = match self.store().state() {
            Kept::Failed(why) => why,
            Kept::Saving => String::new(),
            // It went through after all.
            Kept::Saved | Kept::ReadOnly(_) => return self.0.leaving.set(Leaving::Not),
        };
        let prompt = ClosePrompt::new(word(Word::WorkUnsaved))
            .detail(&why)
            .choice(CloseChoice::Save, word(Word::TryAgain))
            .choice(CloseChoice::Discard, word(Word::CloseUnsaved))
            .choice(CloseChoice::Cancel, word(Word::KeepOpen))
            .primary(CloseChoice::Save);
        match ctx.close_question(&prompt) {
            Some(CloseChoice::Save) => {
                if self.may_close() {
                    ctx.close();
                }
            }
            Some(CloseChoice::Discard) => {
                self.0.leaving.set(Leaving::Agreed);
                ctx.close();
            }
            Some(CloseChoice::Cancel) => self.0.leaving.set(Leaving::Not),
            None => {}
        }
    }
    /// Saves what still waits.
    pub fn finish(&self) {
        if let Some(store) = self.0.store.get() {
            store.finish();
        }
    }
}
