//! What an app asks while it starts, and other apps inside its window.
//!
//! Hosts list their guests as `AppRegistration`s, which make an app for the
//! desktop's toolkit. One written to `crate::app::hosted` can be had back out of
//! that and drawn here; one that draws with the toolkit itself cannot.
use super::core::{Core, Remembered, State};
use crate::app::hosted::backend::{Keep, Resident, Start, Window};
use crate::app::hosted::desktop::Through;
use crate::app::hosted::{App, Context, Saved};
use crate::app::runtime::hosting::{AppRegistration, HostedApp};
use crate::app::runtime::{Harness, KitApp};
use crate::components::menu::Menu;
use crate::design::{palette, theme::Theme};
use crate::text::strings::Lang;
use std::any::Any;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::rc::Rc;

/// The window as an app finds it when it starts.
pub struct Starting<'a> {
    pub core: &'a Rc<Core>,
    /// What was saved the last time.
    pub values: &'a BTreeMap<String, String>,
}
impl Start for Starting<'_> {
    fn saved(&self, key: &str) -> Option<String> {
        self.values.get(key).cloned()
    }
    fn set_theme(&self, theme: Theme) {
        palette::set_current_theme(theme.id());
    }
    fn admit(
        &self,
        registration: AppRegistration,
        harness: Harness,
        args: Vec<OsString>,
    ) -> Result<Box<dyn Resident>, String> {
        let spec = registration.spec;
        for face in spec.fonts {
            let bytes = face.bytes.to_vec();
            self.core.with(|s| s.text.add_face(face.family, bytes));
        }
        // A registration wants a window of the toolkit's to start in. This one
        // is never shown: only the app is taken from it.
        let mut creation = eframe::CreationContext::_new_kittest(egui::Context::default());
        let stored = Stored(self.values);
        creation.storage = Some(&stored);
        let mut memory = Remembered::default();
        let mut app = apart(self.core, &mut memory, || {
            HostedApp::create(registration, &creation, harness, args)
        })?;
        if app.neutral().is_none() {
            return Err(format!(
                "{} draws with egui, which this window does not have",
                spec.name
            ));
        }
        Ok(Box::new(Lodger {
            app,
            memory,
            core: self.core.clone(),
        }))
    }
}

/// Runs `act` with what the page's parts remember swapped for `memory`.
fn apart<R>(core: &Core, memory: &mut Remembered, act: impl FnOnce() -> R) -> R {
    core.with(|s| s.swap(memory));
    let result = act();
    core.with(|s| s.swap(memory));
    result
}

struct Lodger {
    app: HostedApp,
    memory: Remembered,
    core: Rc<Core>,
}
impl Lodger {
    fn visit(&mut self, act: impl FnOnce(&Core, &mut dyn App)) {
        let Self { app, memory, core } = self;
        let Some(app) = app.neutral() else { return };
        apart(core, memory, || act(core, app));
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
    }
    fn dirty(&self) -> bool {
        self.app.dirty()
    }
    fn language(&self) -> Option<Lang> {
        self.app.language()
    }
    fn menus(&self) -> Vec<Menu<'_>> {
        self.app.menus()
    }
    fn on_menu(&mut self, id: &str) {
        self.app.on_menu(id);
    }
    fn on_activate(&mut self) {
        self.visit(|core, app| app.on_activate(&Context(core, None)));
    }
    /// An app here has nothing to let go of then: `App` does not hear of it.
    fn on_close(&mut self) {}
    fn background(&mut self) {
        self.visit(|core, app| app.background(&Context(core, None)));
    }
    fn open_args(&mut self, args: Vec<OsString>) {
        self.visit(|_, app| app.open_args(args));
    }
    fn save(&mut self, saved: &mut Saved<'_>) {
        eframe::App::save(&mut self.app, &mut Through(saved));
    }
    fn on_exit(&mut self) {
        eframe::App::on_exit(&mut self.app, None);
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
struct Stored<'a>(&'a BTreeMap<String, String>);
impl eframe::Storage for Stored<'_> {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    /// An app only reads while it starts.
    fn set_string(&mut self, _: &str, _: String) {}
    fn flush(&mut self) {}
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
