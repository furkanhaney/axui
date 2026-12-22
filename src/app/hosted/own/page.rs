//! One window's page: [`Page`] over [`Core`], and what an app asks while it
//! starts.
use super::core::{id, Core, Shot};
use super::{notices, sheet, sidebar};
use crate::app::close_guard::{CloseChoice, ClosePrompt};
use crate::app::hosted::backend::{Draw, Field, Page, Panel, Start};
use crate::app::hosted::{Input, Key, KeyMove, Notice, Shortcut, Waker};
use crate::app::runtime::Harness;
use crate::components::search;
use crate::components::shell::{Facet, ShellEvent, ShellState};
use crate::design::icons::Icon;
use crate::design::{palette, theme::Theme};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

impl Page for Core {
    fn width(&self) -> f32 {
        self.with(|s| s.size.0)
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
    fn control_focused(&self) -> bool {
        self.with(|s| s.focused() && !s.typing())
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
    fn repaint_after(&self, delay: Duration) {
        self.with(|s| s.again(delay));
    }
    fn waker(&self) -> Waker {
        self.waker.clone()
    }
    fn set_theme(&self, theme: Theme) {
        palette::set_current_theme(theme.id());
        self.with(|s| s.again(Duration::ZERO));
    }
    fn close(&self) {
        self.with(|s| s.out.close = true);
    }
    fn notice(&self, notice: &Notice<'_>) -> bool {
        notices::notice(self, notice)
    }
    fn filter_band(
        &self,
        _mark: Icon,
        _facets: &[Facet],
        _state: &mut ShellState,
        _search: &search::Context,
    ) -> ShellEvent {
        self.missing("filter_band");
        ShellEvent::None
    }
    fn set_fullscreen(&self, on: bool) {
        self.with(|s| s.out.fullscreen = Some(on));
    }
    fn set_title(&self, title: &str) {
        self.with(|s| s.out.title = Some(title.to_owned()));
    }
    fn dropped_files(&self) -> Vec<PathBuf> {
        self.with(|s| std::mem::take(&mut s.dropped))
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
                s.out.close = true;
                return true;
            }
            if matches!(s.shot, Shot::None) && harness.shot_due(ready) {
                s.shot = harness.shot.clone().map_or(Shot::None, Shot::Due);
            }
            false
        })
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
            parts.field(Field::Search { label, focus }, query);
        });
    }
    fn dialog(&self, id: &str, width: f32, draw: Draw<'_>) -> bool {
        sheet::dialog(self, id, width, draw)
    }
    fn sidebar(
        &self,
        app_id: &str,
        current: Option<usize>,
        places: &[(&str, Icon)],
    ) -> Option<usize> {
        sidebar::show(self, app_id, current, places)
    }
}

/// What the app saved the last time it ran.
pub struct Starting<'a>(pub &'a BTreeMap<String, String>);
impl Start for Starting<'_> {
    fn saved(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set_theme(&self, theme: Theme) {
        palette::set_current_theme(theme.id());
    }
}
