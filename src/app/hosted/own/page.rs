//! One window's page: [`Page`] over [`Core`].
use super::brush::Brush;
use super::core::{id, layer, Core, Kind, Shot};
use super::{explorer, filters, notices, pictures, sheet, sidebar, tabs};
use crate::app::close_guard::{CloseChoice, ClosePrompt};
use crate::app::hosted::backend::{Draw, Field, Page, Panel};
use crate::app::hosted::{
    Find, Held, Image, Input, Key, KeyMove, Notice, OpenTab, Place, Shortcut, Strip, Thing,
    Touched, Typed, Waker,
};
use crate::app::runtime::{Film, Harness};
use crate::components::explorer::{Explorer, ExplorerResponse};
use crate::components::menu::Item;
use crate::components::search;
use crate::components::shell::{Facet, ShellEvent, ShellState};
use crate::components::tabs::{TabMenu, TabRailResponse};
use crate::design::icons::Icon;
use crate::design::{palette, theme::Theme};
use crate::surface::{Canvas, Rect};
use std::path::PathBuf;
use std::time::Duration;

impl Page for Core {
    fn width(&self) -> f32 {
        self.with(|s| s.size.0)
    }
    fn height(&self) -> f32 {
        self.with(|s| s.size.1)
    }
    fn image_side(&self) -> usize {
        // There is no card whose memory it has to fit.
        usize::MAX
    }
    fn prepare_image(&self, image: &Image) {
        pictures::picture_of(image);
    }
    fn focused(&self) -> bool {
        self.with(|s| s.front)
    }
    fn typing(&self) -> bool {
        self.with(|s| s.typing())
    }
    fn menu_open(&self) -> bool {
        self.with(|s| s.menu_open())
    }
    fn modal_open(&self) -> bool {
        self.with(|s| s.modal_open())
    }
    fn copy_text(&self, value: String) {
        self.with(|s| s.clipboard.copy(value));
    }
    fn copy_image(&self, image: &Image) {
        // One that was handed over has none.
        if image.pixels().is_empty() {
            return;
        }
        let (width, height) = image.size();
        let pixels = image.pixels().to_vec();
        self.with(|s| s.clipboard.copy_image(width, height, pixels));
    }
    fn release_keyboard(&self) {
        self.with(|s| s.drop_focus());
    }
    fn control_focused(&self) -> bool {
        self.with(|s| s.focused() && !s.typing() && !s.focus_is(Kind::Target))
    }
    fn focus_within(&self, rect: Rect) -> bool {
        self.with(|s| s.focus_within(rect))
    }
    fn key_moves(&self) -> Vec<KeyMove> {
        self.with(|s| s.key_moves.clone())
    }
    fn consume(&self, modifier: Shortcut, key: Key) -> bool {
        key != Key::Other && self.with(|s| s.take_key(&modifier, key))
    }
    fn input(&self) -> Vec<Input> {
        self.with(|s| s.typed())
    }
    fn typed(&self) -> Vec<Typed> {
        self.with(|s| s.written.clone())
    }
    fn repaint_after(&self, delay: Duration) {
        self.with(|s| s.again(delay));
    }
    fn waker(&self) -> Waker {
        self.waker.clone()
    }
    fn set_theme(&self, theme: Theme) {
        // The end of the frame sees whether this changed anything.
        palette::set_current_theme(theme.id());
    }
    fn set_palette(&self, id: u8) {
        palette::set_current_theme(id);
    }
    fn zoom(&self) -> f32 {
        self.with(|s| s.times)
    }
    fn set_zoom(&self, times: f32) {
        // One that is no size at all would leave no window to undo it in.
        if times.is_finite() && times > 0.0 {
            self.with(|s| {
                s.times = times;
                s.again(Duration::ZERO);
            });
        }
    }
    fn density(&self) -> f32 {
        self.with(|s| s.scale)
    }
    /// The name tells one such picture from another where they have layers of
    /// their own; here the later one is over the earlier.
    fn paint_over(&self, _id: &str, paint: &mut dyn FnMut(&mut dyn Canvas)) {
        let window = self.with(|s| s.window());
        self.on_layer(layer::OVER, || paint(&mut Brush::new(self, window)));
    }
    fn close(&self) {
        self.with(|s| s.out.close = true);
    }
    fn notices(&self, _id: &str, notices: &[Notice<'_>]) -> Option<usize> {
        notices::stack(self, notices)
    }
    fn filter_band(
        &self,
        // The desktop's own title bar shows it already.
        _mark: Icon,
        facets: &[Facet],
        state: &mut ShellState,
        // What a search over other apps is about, and there is none here.
        _search: &search::Context,
    ) -> ShellEvent {
        filters::band(self, facets, state)
    }
    fn set_fullscreen(&self, on: bool) {
        self.with(|s| s.out.fullscreen = Some(on));
    }
    fn fullscreen(&self) -> bool {
        self.with(|s| s.fullscreen)
    }
    fn add_face(&self, name: &str, bytes: Vec<u8>) -> bool {
        self.with(|s| {
            s.again(Duration::ZERO);
            s.text.add_face(name, bytes)
        })
    }
    fn set_window_size(&self, width: f32, height: f32) {
        self.with(|s| s.out.size = Some((width, height)));
    }
    fn now(&self) -> f64 {
        self.with(|s| s.now)
    }
    fn key_held(&self, key: Key) -> bool {
        key != Key::Other && self.with(|s| s.keys_held.contains(&key))
    }
    fn held(&self) -> Held {
        let mods = self.with(|s| s.mods);
        Held {
            shift: mods.shift,
            command: mods.command,
            alt: mods.alt,
        }
    }
    fn wheel(&self) -> f32 {
        self.with(|s| s.rolled)
    }
    fn pointer_down(&self) -> bool {
        self.with(|s| s.buttons[0])
    }
    fn touched(&self) -> bool {
        self.with(|s| s.touched)
    }
    fn set_title(&self, title: &str) {
        self.with(|s| {
            if s.title.as_deref() != Some(title) {
                s.title = Some(title.to_owned());
                s.out.title = s.title.clone();
            }
        });
    }
    fn dropped_files(&self) -> Vec<PathBuf> {
        self.with(|s| std::mem::take(&mut s.dropped))
    }
    fn files_over(&self) -> usize {
        self.with(|s| s.files_over)
    }
    fn close_question(&self, prompt: &ClosePrompt<'_>) -> Option<CloseChoice> {
        notices::close_question(self, prompt)
    }
    /// Leaves the picture to the window, which has the pixels.
    fn capture(&self, harness: &mut Harness, ready: bool) -> bool {
        if harness.shot.is_none() {
            // It notes that the app gets here, which a watch asks for.
            return harness.shot_due(ready);
        }
        self.with(|s| {
            s.again(Duration::ZERO);
            if matches!(s.shot, Shot::Written) {
                if let Some(path) = &harness.shot {
                    eprintln!("wrote {}", path.display());
                }
                s.out.close = true;
                return true;
            }
            if matches!(s.shot, Shot::None) && harness.shot_due(ready) {
                s.shot = harness.shot.clone().map_or(Shot::None, Shot::Due);
            }
            false
        })
    }

    fn record(&self, harness: &mut Harness, seek: &mut dyn FnMut(f64)) -> bool {
        let landed = self.with(|s| {
            if matches!(s.shot, Shot::Written) {
                s.shot = Shot::None;
                return true;
            }
            false
        });
        let film = harness.film(landed, seek);
        let done = matches!(film, Film::Done);
        self.with(|s| match film {
            Film::Off => {}
            Film::Waiting => s.again(Duration::ZERO),
            Film::Next(path) => {
                s.shot = Shot::Due(path);
                s.again(Duration::ZERO);
            }
            Film::Done => s.out.close = true,
        });
        done
    }

    fn floating(&self, name: &str, place: Place, draw: Draw<'_>) -> Rect {
        let page = self.with(|s| s.free);
        self.fitted(id(0, ("floating", name)), page, place, draw)
    }
    fn strip(&self, name: &str, strip: Strip, draw: Draw<'_>) -> Option<f32> {
        self.pulled(id(0, ("strip", name)), strip, draw)
    }
    fn panel(&self, panel: Panel<'_>, draw: Draw<'_>) {
        self.divide(panel, draw);
    }
    fn sheet(&self, id: &str, title: &str, open: &mut bool, draw: Draw<'_>) {
        sheet::show(self, id, title, open, draw);
    }
    fn search_bar(&self, name: &str, query: &mut String, label: &str) {
        self.actions(id(0, ("actions", name)), &mut |parts| {
            let focus = false;
            let find = Find {
                focus,
                ..Find::new(label)
            };
            let search = Field::Search {
                find,
                width: None,
                large: false,
            };
            parts.field(search, query);
        });
    }
    fn dialog(&self, id: &str, title: &str, width: f32, draw: Draw<'_>) -> bool {
        sheet::dialog(self, id, title, width, draw)
    }
    fn sidebar(
        &self,
        app_id: &str,
        current: Option<usize>,
        places: &[(&str, Icon)],
    ) -> Option<usize> {
        let things: Vec<_> = places
            .iter()
            .map(|&(label, icon)| Thing {
                label,
                icon,
                depth: 0,
            })
            .collect();
        sidebar::show(self, app_id, current, &things, &[], "")
            .filter(|(_, touched)| touched.clicked)
            .map(|(i, _)| i)
    }
    fn sidebar_touched(
        &self,
        app_id: &str,
        current: Option<usize>,
        things: &[Thing<'_>],
        menus: &[&[Item<'_>]],
        empty: &str,
    ) -> Option<(usize, Touched)> {
        sidebar::show(self, app_id, current, things, menus, empty)
    }
    fn toggle_sidebar(&self, app_id: &str) -> bool {
        self.with(|s| s.again(Duration::ZERO));
        sidebar::toggle(self, app_id)
    }
    fn document_tabs(
        &self,
        name: &str,
        tabs: &[OpenTab<'_>],
        add: Option<&str>,
        menu: TabMenu,
    ) -> TabRailResponse {
        tabs::show(self, name, tabs, add, menu)
    }
    fn explorer(&self, tree: &mut Explorer) -> ExplorerResponse {
        explorer::show(self, tree)
    }
    fn sidebar_file(&self, path: &std::path::Path) {
        self.with(|s| s.sidebar_file = Some(path.to_path_buf()));
    }
}
