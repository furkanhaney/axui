//! What an app asks while it starts, and other apps inside its window.
//!
//! A `Registration` makes an app that can be drawn here. The older
//! `AppRegistration` makes one for the desktop's toolkit, which this window does
//! not have, so it is refused.
use super::core::{Core, Remembered, State};
use crate::app::hosted::backend::{Keep, Resident, Start, Window};
use crate::app::hosted::caught::{never_started, stopped};
use crate::app::hosted::names::{migration_key, storage_key};
use crate::app::hosted::{started, App, Context, Host, Maker, Registration, Saved, Shelf};
use crate::app::runtime::{AppSpec, Harness, Renderer};
use crate::components::menu::Menu;
#[cfg(feature = "accesskit")]
use crate::design::icons::Icon;
use crate::design::{palette, theme::Theme};
use crate::text::strings::Lang;
use std::any::Any;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::rc::Rc;

/// The window as an app finds it when it starts.
pub struct Starting<'a> {
    pub core: &'a Rc<Core>,
    /// What was saved the last time.
    pub values: &'a dyn Kept,
}
impl Start for Starting<'_> {
    fn saved(&self, key: &str) -> Option<String> {
        self.values.kept(key)
    }
    #[cfg(feature = "wgpu")]
    fn gpu(&self) -> Option<crate::app::hosted::Gpu> {
        self.core
            .with(|s| s.scenes.as_ref().map(|scenes| scenes.gpu.clone()))
    }
    fn set_theme(&self, theme: Theme) {
        palette::set_current_theme(theme.id());
    }
    fn admit(
        &self,
        registration: Registration,
        harness: Harness,
        args: Vec<OsString>,
    ) -> Result<Box<dyn Resident>, String> {
        Ok(Box::new(self.lodge(registration, harness, args)?))
    }
}
impl Starting<'_> {
    pub fn lodge(
        &self,
        registration: Registration,
        harness: Harness,
        args: Vec<OsString>,
    ) -> Result<Lodger, String> {
        let spec = registration.spec;
        #[cfg(feature = "wgpu")]
        let device = self.core.with(|s| s.scenes.is_some());
        #[cfg(not(feature = "wgpu"))]
        let device = false;
        if spec.renderer == Renderer::Wgpu && !device {
            return Err(format!("{} requires a Wgpu host", spec.name));
        }
        for face in spec.fonts {
            let bytes = face.bytes.to_vec();
            self.core.with(|s| s.text.add_face(face.family, bytes));
        }
        if spec.app_id.is_empty() {
            return Err("hosted application requires a stable app_id".into());
        }
        let create = match registration.create {
            Maker::Neutral(create) => create,
            #[cfg(feature = "egui")]
            Maker::Toolkit(_) => {
                return Err(format!(
                    "{} is made for egui, which this window does not have",
                    spec.name
                ))
            }
        };
        if let Some(palettes) = spec.host_palettes {
            palette::install_host_palettes(palettes);
        }
        let shelf = Shelf::of(&spec, &harness, self.core.waker.clone());
        let values = Inherited {
            app_id: spec.app_id,
            values: self.values,
            legacy: match self.values.kept(&migration_key(spec.app_id)) {
                Some(_) => &[],
                None => registration.legacy_keys,
            },
        };
        let mut memory = Remembered::default();
        let mut made = Err(String::new());
        let failed = apart(self.core, &mut memory, || {
            self.core.guarded(|| {
                let start = Starting {
                    core: self.core,
                    values: &values,
                };
                let host = Host(&start, shelf.clone());
                made = started(&spec, create, &host, harness, args);
            })
        });
        if let Some(why) = failed {
            return Err(never_started(spec.name, &why));
        }
        let older = |key: &&str| Some(((*key).to_owned(), self.values.kept(key)?));
        Ok(Lodger {
            app: made?,
            spec,
            older: values.legacy.iter().filter_map(older).collect(),
            shelf,
            failed: RefCell::new(None),
            memory,
            core: self.core.clone(),
        })
    }
}

/// Runs `act` with what the page's parts remember swapped for `memory`.
fn apart<R>(core: &Core, memory: &mut Remembered, act: impl FnOnce() -> R) -> R {
    core.with(|s| s.swap(memory));
    let result = act();
    core.with(|s| s.swap(memory));
    result
}

pub struct Lodger {
    app: Box<dyn App>,
    spec: AppSpec,
    /// What the app kept under names of its own in a host before this one. It
    /// is saved once under the ones it has here.
    older: Vec<(String, String)>,
    shelf: Shelf,
    memory: Remembered,
    core: Rc<Core>,
    /// What it said when it failed. It is left alone from then on, since nobody knows
    /// what state it is in.
    failed: RefCell<Option<String>>,
}
impl Lodger {
    /// The picture beside its menus, in a window of its own.
    #[cfg(feature = "accesskit")]
    pub fn mark(&self) -> Option<Icon> {
        match self.app.draw_mark() {
            Some(_) => None,
            None => self.app.mark(),
        }
    }
    fn visit(&mut self, act: impl FnOnce(&Core, &mut dyn App)) {
        if self.failed.borrow().is_some() {
            return;
        }
        let Self {
            app, memory, core, ..
        } = self;
        let failed = apart(core, memory, || core.guarded(|| act(core, &mut **app)));
        if failed.is_some() {
            self.failed.replace(failed);
        }
    }
    /// What the app answers, or nothing if it failed.
    fn asked<'a, R: Default>(&'a self, ask: impl FnOnce(&'a Self) -> R) -> R {
        let mut answer = R::default();
        if self.failed.borrow().is_none() {
            let failed = self.core.guarded(|| answer = ask(self));
            if failed.is_some() {
                self.failed.replace(failed);
            }
        }
        answer
    }
}
impl Resident for Lodger {
    fn show(&mut self, window: &mut dyn Any) {
        if !window.is::<Here>() {
            return;
        }
        self.visit(|core, app| {
            if core.with(|s| s.returned) {
                app.on_activate(&Context(core, None));
            }
            app.frame(&Context(core, Some(&Here)));
            core.with(State::tidy);
        });
        if let Some(why) = &*self.failed.borrow() {
            let ctx = Context(&*self.core, Some(&Here));
            stopped(&ctx, self.spec.name, why);
        }
    }
    fn dirty(&self) -> bool {
        self.asked(|guest| guest.app.dirty() || guest.shelf.unsaved())
    }
    fn shows_dirty(&self) -> bool {
        self.asked(|guest| guest.app.shows_dirty() || guest.shelf.failed())
    }
    fn language(&self) -> Option<Lang> {
        self.asked(|guest| guest.app.language())
    }
    fn menus(&self) -> Vec<Menu<'_>> {
        self.asked(|guest| guest.app.menus())
    }
    fn on_menu(&mut self, id: &str) {
        self.visit(|_, app| app.on_menu(id));
    }
    fn on_activate(&mut self) {
        self.visit(|core, app| app.on_activate(&Context(core, None)));
    }
    fn on_close(&mut self) {
        self.visit(|_, app| app.on_close());
    }
    fn background(&mut self) {
        self.visit(|core, app| app.background(&Context(core, None)));
    }
    fn open_args(&mut self, args: Vec<OsString>) {
        self.visit(|_, app| app.open_args(args));
    }
    fn save(&mut self, saved: &mut Saved<'_>) {
        let app_id = self.spec.app_id;
        for (key, value) in self.older.drain(..) {
            let key = storage_key(app_id, &key);
            if saved.0.get(&key).is_none() {
                saved.set(&key, value);
            }
        }
        self.visit(|_, app| {
            let mut own = Saved(Box::new(Among { app_id, saved }));
            app.save(&mut own);
            for guest in app.guests() {
                guest.save(&mut own);
            }
        });
        saved.set(&migration_key(app_id), "v1".into());
        self.shelf.finish();
    }
    fn on_exit(&mut self) {
        self.visit(|_, app| {
            for guest in app.guests() {
                guest.on_exit();
            }
            app.on_exit();
        });
        // Also what it gave to be stored before it failed.
        self.shelf.finish();
    }
}

/// The window a guest is shown in. It has the page itself since it was
/// admitted, so there is nothing to lend but the fact.
pub struct Here;
impl Window for Here {
    fn lend(&self, show: &mut dyn FnMut(&mut dyn Any)) {
        show(&mut Self);
    }
}

/// Saved values, for an app that starts.
pub trait Kept {
    fn kept(&self, key: &str) -> Option<String>;
}
impl Kept for BTreeMap<String, String> {
    fn kept(&self, key: &str) -> Option<String> {
        self.get(key).cloned()
    }
}
/// A guest's among its host's.
struct Inherited<'a> {
    app_id: &'a str,
    values: &'a dyn Kept,
    /// What it may still read by names of its own.
    legacy: &'static [&'static str],
}
impl Kept for Inherited<'_> {
    fn kept(&self, key: &str) -> Option<String> {
        let own = self.values.kept(&storage_key(self.app_id, key));
        own.or_else(|| {
            self.values
                .kept(self.legacy.iter().find(|own| **own == key)?)
        })
    }
}
/// A guest's values being saved among its host's.
struct Among<'a, 'b> {
    app_id: &'a str,
    saved: &'a mut Saved<'b>,
}
impl Keep for Among<'_, '_> {
    fn get(&self, key: &str) -> Option<String> {
        self.saved.0.get(&storage_key(self.app_id, key))
    }
    fn set(&mut self, key: &str, value: String) {
        self.saved.set(&storage_key(self.app_id, key), value);
    }
}

/// Has an app save over `values`, and the guests in it.
pub fn save(app: &mut impl App, values: &mut BTreeMap<String, String>) {
    let mut saved = Saved(Box::new(Values(values)));
    app.save(&mut saved);
    for guest in app.guests() {
        guest.save(&mut saved);
    }
}

/// Values being saved, over the ones from before.
pub struct Values<'a>(pub &'a mut BTreeMap<String, String>);
impl Keep for Values<'_> {
    fn get(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }
}
