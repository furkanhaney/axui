//! An app that holds others, each a page of its own window. Most apps need
//! nothing from here.
use super::backend::Resident;
use super::{Context, OpenTab, Saved};
use crate::app::runtime::AppSpec;
use crate::components::menu::Menu;
use crate::components::tabs::TabMenu;
use crate::design::icons::Icon;
use crate::surface::{Ink, Role};
use crate::text::strings::Lang;
use std::ffi::OsString;

/// Another app inside this one's window, from [`super::Host::admit`]. What it
/// remembers between frames is kept apart from every other guest's. Name it in
/// [`super::App::guests`], so that it is saved, and ended, with the window.
pub struct Guest {
    pub(super) spec: AppSpec,
    pub(super) resident: Box<dyn Resident>,
}
impl Guest {
    pub fn spec(&self) -> &AppSpec {
        &self.spec
    }
    pub fn dirty(&self) -> bool {
        self.resident.dirty()
    }
    /// Whether its tab has the mark of unsaved work: [`Guest::dirty`], less what
    /// the store is about to save by itself.
    pub fn shows_dirty(&self) -> bool {
        self.resident.shows_dirty()
    }
    pub fn language(&self) -> Option<Lang> {
        self.resident.language()
    }
    pub fn menus(&self) -> Vec<Menu<'_>> {
        self.resident.menus()
    }
    pub fn on_menu(&mut self, id: &str) {
        self.resident.on_menu(id);
    }
    /// Draws its page, which fills the room the window has left. Only in
    /// [`super::App::frame`].
    pub fn show(&mut self, ctx: &Context<'_>) {
        debug_assert!(ctx.1.is_some(), "a guest is shown by a window's frame");
        if let Some(window) = ctx.1 {
            window.lend(&mut |window| self.resident.show(window));
        }
    }
    /// It came to the front.
    pub fn on_activate(&mut self) {
        self.resident.on_activate();
    }
    /// Its tab was closed. It stays, and may be shown again, but lets go of
    /// what another program may want.
    pub fn on_close(&mut self) {
        self.resident.on_close();
    }
    /// Once each frame that it is not shown.
    pub fn background(&mut self) {
        self.resident.background();
    }
    pub fn open_args(&mut self, args: Vec<OsString>) {
        self.resident.open_args(args);
    }
    pub(super) fn save(&mut self, saved: &mut Saved<'_>) {
        self.resident.save(saved);
    }
    pub(super) fn on_exit(&mut self) {
        self.resident.on_exit();
    }
}

/// The tabs a window has in its title bar, for [`super::App::window_tabs`].
pub struct WindowTabs<'a> {
    pub tabs: Vec<OpenTab<'a>>,
    /// The name of the button after them that adds one.
    pub add: Option<&'a str>,
    pub menu: TabMenu,
}

/// An app that can be opened from the title bar's list, for
/// [`super::App::applications`].
#[derive(Clone, Copy, Debug)]
pub struct Offered<'a> {
    pub id: u64,
    pub label: &'a str,
    pub icon: Icon,
    /// It is the one being shown.
    pub current: bool,
}

/// The colour an app's icon has wherever apps are listed.
pub fn application_ink(name: &str) -> Ink {
    let [r, g, b, _] = crate::design::palette::application_icon_ink(name).to_array();
    Ink::of(Role::Own(r, g, b))
}
