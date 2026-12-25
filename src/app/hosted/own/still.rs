//! A page without its window, for `crate::testing::bench`: what a window does
//! around the page, for whoever has the events and wants to read the frames.
use super::core::{Core, Output};
use super::guests::{self, Here, Lodger, Starting, Stored, Values};
use super::shell::{self, Shell};
use super::text::Text;
use crate::app::hosted::backend::Resident;
use crate::app::hosted::{App, Context, Host, Registration, Saved, Shelf, Waker};
use crate::app::prefs::Store;
use crate::app::runtime::{AppSpec, Harness};
use crate::components::menu::Menu;
use crate::design::icons::Icon;
use crate::design::theme::{fleet_schema, Theme};
use crate::design::{palette, typography::Token};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::rc::Rc;
use std::sync::Arc;

/// What the app saved, by its keys.
type Kept = BTreeMap<String, String>;

/// What stands in the window.
pub trait Runs<A> {
    fn draw(&mut self, core: &Core);
    /// A frame while another page is in front.
    fn behind(&mut self, core: &Core);
    /// The window comes to the front.
    fn activate(&mut self, core: &Core);
    /// The host brings the page to the front of its window.
    fn return_to(&mut self, core: &Core);
    fn may_close(&mut self) -> bool;
    /// The window ends.
    fn exit(&mut self);
    fn app(&self) -> &A;
    fn app_mut(&mut self) -> &mut A;
    fn save(&mut self, values: &mut Kept);
    fn menus(&self) -> Vec<Menu<'_>>;
    fn menu(&mut self, id: &str);
    fn dirty(&self) -> bool;
    fn mark(&self) -> Option<Icon>;
}

/// An app of its own, with the title bar if the test wants one.
struct Alone<A> {
    app: A,
    shell: Option<Shell>,
    shelf: Shelf,
}
impl<A: App> Runs<A> for Alone<A> {
    fn draw(&mut self, core: &Core) {
        match &mut self.shell {
            Some(shell) => shell.frame(core, &mut self.app),
            None => {
                self.app.frame(&Context(core, Some(&Here)));
                self.shelf.ask(&Context(core, None));
                shell::zoom_keys(core);
                shell::over_page(core);
            }
        }
    }
    fn behind(&mut self, core: &Core) {
        self.app.background(&Context(core, None));
    }
    fn activate(&mut self, core: &Core) {
        self.app.on_activate(&Context(core, None));
    }
    fn return_to(&mut self, core: &Core) {
        self.activate(core);
    }
    fn may_close(&mut self) -> bool {
        self.app.may_close() && self.shelf.may_close()
    }
    fn exit(&mut self) {
        self.app.on_exit();
        self.shelf.finish();
    }
    fn app(&self) -> &A {
        &self.app
    }
    fn app_mut(&mut self) -> &mut A {
        &mut self.app
    }
    fn save(&mut self, values: &mut Kept) {
        guests::save(&mut self.app, values);
        self.shelf.finish();
    }
    fn menus(&self) -> Vec<Menu<'_>> {
        self.app.menus()
    }
    fn menu(&mut self, id: &str) {
        self.app.on_menu(id);
    }
    fn dirty(&self) -> bool {
        self.app.dirty() || self.shelf.unsaved()
    }
    fn mark(&self) -> Option<Icon> {
        match self.app.draw_mark() {
            Some(_) => None,
            None => self.app.mark(),
        }
    }
}

/// A guest, as a host shows it.
struct Lodged<G> {
    resident: Lodger,
    /// What the bench gives for the app it cannot name.
    guest: G,
}
impl<G> Runs<G> for Lodged<G> {
    fn draw(&mut self, core: &Core) {
        self.resident.show(&mut Here);
        shell::zoom_keys(core);
        shell::over_page(core);
    }
    fn behind(&mut self, _: &Core) {
        self.resident.background();
    }
    /// It is told as it is shown.
    fn activate(&mut self, _: &Core) {}
    fn return_to(&mut self, _: &Core) {
        self.resident.on_activate();
    }
    /// The window is not a guest's to keep.
    fn may_close(&mut self) -> bool {
        true
    }
    fn exit(&mut self) {
        self.resident.on_exit();
    }
    fn app(&self) -> &G {
        &self.guest
    }
    fn app_mut(&mut self) -> &mut G {
        &mut self.guest
    }
    fn save(&mut self, values: &mut Kept) {
        self.resident.save(&mut Saved(Box::new(Values(values))));
    }
    fn menus(&self) -> Vec<Menu<'_>> {
        self.resident.menus()
    }
    fn menu(&mut self, id: &str) {
        self.resident.on_menu(id);
    }
    fn dirty(&self) -> bool {
        self.resident.dirty()
    }
    fn mark(&self) -> Option<Icon> {
        self.resident.mark()
    }
}

pub struct Still<A> {
    pub core: Rc<Core>,
    pub inside: Box<dyn Runs<A>>,
    kept: Kept,
}

/// A page that thinks its window is in front and is heard. The clipboard is
/// its own, as nothing connects it to the person's.
fn core() -> Rc<Core> {
    palette::set_current_theme(Theme::default().id());
    let core = Core::new(Text::new(), Waker(Arc::new(|| {})));
    core.with(|s| (s.front, s.heard_out, s.keeps_unseen) = (true, true, true));
    Rc::new(core)
}

impl<A> Still<A> {
    pub fn start(saved: Kept, window: Option<AppSpec>, make: impl FnOnce(&Host<'_>) -> A) -> Self
    where
        A: App + 'static,
    {
        let core = core();
        for face in window.map_or(&[][..], |spec| spec.fonts) {
            core.with(|s| s.text.add_face(face.family, face.bytes.to_vec()));
        }
        let spec = window.unwrap_or_default();
        let shelf = Shelf::of(&spec, &Harness::default(), core.waker.clone());
        let start = Starting {
            core: &core,
            values: &Stored(&saved),
        };
        let app = make(&Host(&start, shelf.clone()));
        // The bar follows none of the person's settings.
        let shell = window.map(|spec| {
            let mut shell = Shell::new(spec, Store::ephemeral(fleet_schema()), true);
            shell.shelf = Some(shelf.clone());
            shell
        });
        Self {
            core,
            inside: Box::new(Alone { app, shell, shelf }),
            kept: saved,
        }
    }
    /// Starts a guest. `guest` stands for the app that nobody here can name.
    pub fn open(
        saved: Kept,
        registration: Registration,
        harness: Harness,
        args: Vec<OsString>,
        guest: A,
    ) -> Result<Self, String>
    where
        A: 'static,
    {
        let core = core();
        let values = &Stored(&saved);
        let start = Starting {
            core: &core,
            values,
        };
        let resident = start.lodge(registration, harness, args)?;
        Ok(Self {
            core,
            inside: Box::new(Lodged { resident, guest }),
            kept: saved,
        })
    }
    pub fn frame(&mut self, size: (f32, f32), now: f64) -> Output {
        let inside = &mut self.inside;
        self.core.settled(size, 1.0, now, |core| inside.draw(core))
    }
    pub fn families(&self) -> BTreeMap<String, Vec<String>> {
        self.core.with(|s| s.text.families())
    }
    pub fn behind(&mut self, size: (f32, f32), now: f64) -> Output {
        let inside = &mut self.inside;
        self.core
            .settled(size, 1.0, now, |core| inside.behind(core))
    }
    /// Whether a font at hand has the letter.
    pub fn has_letter(&self, style: Token, letter: char) -> bool {
        let words = letter.to_string();
        self.core
            .with(|s| !s.text.run(&words, style.into(), None, 1.0, false).missing)
    }
    pub fn activate(&mut self) {
        self.inside.activate(&self.core);
    }
    pub fn return_to(&mut self) {
        self.inside.return_to(&self.core);
    }
    pub fn save(&mut self) -> Kept {
        self.inside.save(&mut self.kept);
        self.kept.clone()
    }
}
