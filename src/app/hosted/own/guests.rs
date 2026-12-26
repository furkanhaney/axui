//! What an app asks while it starts, and other apps inside its window.
//!
//! A `Registration` makes an app that can be drawn here. The older
//! `AppRegistration` makes one for the desktop's toolkit: if it is written to
//! `crate::app::hosted` it can be had back out of that, and if it draws with the
//! toolkit itself it cannot.
use super::core::{Core, Remembered, State};
use crate::app::hosted::backend::{Keep, Resident, Start, Window};
use crate::app::hosted::caught::{never_started, stopped};
use crate::app::hosted::desktop::Through;
use crate::app::hosted::{listed, started, App, Context, Host, Maker, Registration, Saved, Shelf};
use crate::app::runtime::hosting::{create_unseen, HostedApp};
use crate::app::runtime::{Harness, KitApp, Renderer};
use crate::components::menu::Menu;
#[cfg(feature = "accesskit")]
use crate::components::titlebar::Mark;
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
    pub values: &'a dyn eframe::Storage,
}
impl Start for Starting<'_> {
    fn saved(&self, key: &str) -> Option<String> {
        self.values.get_string(key)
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
        let shelf = Shelf::of(&spec, &harness, self.core.waker.clone());
        let mut memory = Remembered::default();
        let mut made = Err(String::new());
        let make = |stored: Option<&dyn eframe::Storage>| match registration.create {
            Maker::Toolkit(create) => create_unseen(create, stored, harness, args),
            Maker::Neutral(create) => {
                let nothing = Stored(&BTreeMap::new());
                let start = Starting {
                    core: self.core,
                    values: stored.unwrap_or(&nothing),
                };
                let host = Host(&start, shelf.clone());
                let app = started(&registration.spec, create, &host, harness, args);
                Ok(listed(app?))
            }
        };
        let failed = apart(self.core, &mut memory, || {
            let enter = || {
                made = HostedApp::enter(registration, shelf.clone(), Some(self.values), make);
            };
            self.core.guarded(enter)
        });
        if let Some(why) = failed {
            return Err(never_started(spec.name, &why));
        }
        let mut app = made?;
        if app.neutral().is_none() {
            return Err(format!(
                "{} draws with egui, which this window does not have",
                spec.name
            ));
        }
        Ok(Lodger {
            app,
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
    app: HostedApp,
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
        match self.app.mark() {
            Mark::Icon(icon) => Some(icon),
            _ => None,
        }
    }
    fn visit(&mut self, act: impl FnOnce(&Core, &mut dyn App)) {
        if self.failed.borrow().is_some() {
            return;
        }
        let Self {
            app, memory, core, ..
        } = self;
        let Some(app) = app.neutral() else { return };
        let failed = apart(core, memory, || core.guarded(|| act(core, app)));
        if failed.is_some() {
            self.failed.replace(failed);
        }
    }
    /// What the app answers, or nothing if it failed.
    fn asked<'a, R: Default>(&'a self, ask: impl FnOnce(&'a HostedApp) -> R) -> R {
        let mut answer = R::default();
        if self.failed.borrow().is_none() {
            let failed = self.core.guarded(|| answer = ask(&self.app));
            if failed.is_some() {
                self.failed.replace(failed);
            }
        }
        answer
    }
    fn told(&mut self, tell: impl FnOnce(&mut HostedApp)) {
        if self.failed.borrow().is_none() {
            let failed = self.core.guarded(|| tell(&mut self.app));
            if failed.is_some() {
                self.failed.replace(failed);
            }
        }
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
            stopped(&ctx, self.app.spec().name, why);
        }
    }
    fn dirty(&self) -> bool {
        self.asked(KitApp::dirty)
    }
    fn shows_dirty(&self) -> bool {
        self.asked(KitApp::shows_dirty)
    }
    fn language(&self) -> Option<Lang> {
        self.asked(KitApp::language)
    }
    fn menus(&self) -> Vec<Menu<'_>> {
        self.asked(KitApp::menus)
    }
    fn on_menu(&mut self, id: &str) {
        self.told(|app| app.on_menu(id));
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
        self.told(|app| eframe::App::save(app, &mut Through(saved)));
    }
    fn on_exit(&mut self) {
        self.told(|app| eframe::App::on_exit(app, None));
        if self.failed.borrow().is_some() {
            // What it gave to be stored before it failed.
            self.app.finish();
        }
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
pub struct Stored<'a>(pub &'a BTreeMap<String, String>);
impl eframe::Storage for Stored<'_> {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    /// An app only reads while it starts.
    fn set_string(&mut self, _: &str, _: String) {}
    fn flush(&mut self) {}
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
