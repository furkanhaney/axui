//! The one action bar: a band across the top of a page's content holding its
//! search and its actions, with a hairline beneath.
//!
//! Layout rule (owner, 2026-12-12): the app's [`Sidebar`](crate::components::Sidebar)
//! runs the full height of the app, and the action bar sits over the content
//! only. Draw the sidebar first and the bar second, before the central panel,
//! and that is what egui gives. The bar belongs to the page: a page with no
//! search and no actions has no bar.
//!
//! Search, when there is one, comes first and stops at [`SEARCH_MAX_WIDTH`]:
//! it does not need the whole band, and stopping keeps bars alike across apps.
//! Actions follow it, left to right, in the order they are added.

use egui::{Pos2, Stroke};

use crate::components::labels::{A11y, ClearLabel, Placeholder, Tooltip};
use crate::components::{ToolbarActionKind, BAND_CONTROL_H};
use crate::design::icons::Icon;

/// The widest a search field grows.
pub const SEARCH_MAX_WIDTH: f32 = 480.0;
/// Below this a search field stops shrinking.
pub const SEARCH_MIN_WIDTH: f32 = 160.0;
/// Space between the bar's controls.
const GAP: f32 = 8.0;

/// The standard action bar. `id` names it, unique within the app.
///
/// ```ignore
/// ActionBar::new("words").show(ctx, |bar| {
///     bar.search(&mut self.query, "Search words");
///     if bar.primary(Icon::Plus, "Add words").clicked() {
///         self.open_add();
///     }
/// });
/// ```
pub struct ActionBar<'a> {
    id: &'a str,
}

impl<'a> ActionBar<'a> {
    #[must_use]
    pub fn new(id: &'a str) -> Self {
        Self { id }
    }

    /// The bar across the top of the context's remaining space: draw it after
    /// the sidebar and before the central panel.
    pub fn show<R>(self, ctx: &egui::Context, add: impl FnOnce(&mut ActionBarUi<'_>) -> R) -> R {
        self.panel().show(ctx, |ui| body(ui, add)).inner
    }

    /// The same bar inside a `Ui` (a gallery preview, a pane).
    pub fn show_inside<R>(
        self,
        ui: &mut egui::Ui,
        add: impl FnOnce(&mut ActionBarUi<'_>) -> R,
    ) -> R {
        self.panel().show_inside(ui, |ui| body(ui, add)).inner
    }

    fn panel(&self) -> egui::TopBottomPanel {
        let pal = crate::design::palette::current();
        egui::TopBottomPanel::top(egui::Id::new(("kit.action-bar", self.id)))
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::NONE
                    .fill(pal.bg)
                    .inner_margin(egui::Margin::symmetric(16, 10)),
            )
    }
}

fn body<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut ActionBarUi<'_>) -> R) -> R {
    let pal = crate::design::palette::current();
    let outer = ui.max_rect().expand2(egui::vec2(16.0, 10.0));
    let inner = ui
        .horizontal(|ui| {
            ui.set_min_height(BAND_CONTROL_H);
            // The bar spaces its own controls: some draw with no spacing of
            // their own, and two gaps must never stack.
            ui.spacing_mut().item_spacing.x = 0.0;
            add(&mut ActionBarUi { ui, started: false })
        })
        .inner;
    let y = ui.min_rect().bottom() + 10.0 - 0.5;
    ui.painter().line_segment(
        [Pos2::new(outer.left(), y), Pos2::new(outer.right(), y)],
        Stroke::new(1.0, pal.edge),
    );
    inner
}

/// What an action bar's contents are added to.
pub struct ActionBarUi<'u> {
    ui: &'u mut egui::Ui,
    started: bool,
}

impl ActionBarUi<'_> {
    /// The gap before every control but the first, measured from the right
    /// edge of what is drawn: a control that places an inner widget (the search
    /// field's editor) can leave egui's cursor short of its own edge.
    fn next(&mut self) {
        if self.started {
            let want = self.ui.min_rect().right() + GAP;
            let at = self.ui.cursor().min.x;
            self.ui.add_space((want - at).max(0.0));
        }
        self.started = true;
    }

    /// The search field, first in the bar. `label` names it for screen
    /// readers and is shown while it is empty ("Search words").
    pub fn search(&mut self, query: &mut String, label: &str) -> egui::Response {
        self.next();
        let width = self
            .ui
            .available_width()
            .clamp(SEARCH_MIN_WIDTH, SEARCH_MAX_WIDTH);
        crate::components::search_field(
            self.ui,
            query,
            width,
            A11y(label),
            ClearLabel(crate::text::strings::Word::ClearSearch.text()),
            Placeholder(label),
        )
    }

    /// An ordinary action.
    pub fn action(&mut self, icon: Icon, label: &str) -> egui::Response {
        self.button(icon, label, ToolbarActionKind::Neutral)
    }

    /// The page's main action ("Add words"), marked with the accent. One per bar.
    pub fn primary(&mut self, icon: Icon, label: &str) -> egui::Response {
        self.button(icon, label, ToolbarActionKind::Selected)
    }

    fn button(&mut self, icon: Icon, label: &str, kind: ToolbarActionKind) -> egui::Response {
        self.next();
        crate::components::toolbar_action(self.ui, icon, label, A11y(label), Tooltip(label), kind)
    }

    /// The bar's own `Ui`, for a control the bar has no method for (a checkbox,
    /// a spinner). It flows left to right with the rest.
    pub fn ui(&mut self) -> &mut egui::Ui {
        self.next();
        self.ui
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(width: f32, mut draw: impl FnMut(&egui::Context)) -> egui::FullOutput {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut out = None;
        for i in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(width, 400.0),
                )),
                time: Some(f64::from(i) * 0.05),
                ..Default::default()
            };
            out = Some(ctx.run(input, |ctx| {
                draw(ctx);
                egui::CentralPanel::default().show(ctx, |_| {});
            }));
        }
        out.unwrap()
    }

    #[test]
    fn search_comes_first_stops_at_its_widest_and_actions_follow_it() {
        let mut query = String::new();
        let (mut search, mut action) = (egui::Rect::NOTHING, egui::Rect::NOTHING);
        run(1400.0, |ctx| {
            ActionBar::new("t").show(ctx, |bar| {
                search = bar.search(&mut query, "Search words").rect;
                action = bar.primary(Icon::Plus, "Add words").rect;
            });
        });
        assert_eq!(search.width(), SEARCH_MAX_WIDTH);
        assert_eq!(search.left(), 16.0);
        assert!(
            (action.left() - search.right() - GAP).abs() < 0.5,
            "the action sits right after the search, not at the far end: {search:?} {action:?}"
        );
    }

    #[test]
    fn a_narrow_bar_shrinks_the_search_but_not_past_its_narrowest() {
        let mut query = String::new();
        let mut search = egui::Rect::NOTHING;
        run(300.0, |ctx| {
            ActionBar::new("t").show(ctx, |bar| {
                search = bar.search(&mut query, "Search").rect;
            });
        });
        assert!(search.width() < SEARCH_MAX_WIDTH);
        assert!(search.width() >= SEARCH_MIN_WIDTH);
    }

    #[test]
    fn the_bar_sits_beside_a_sidebar_not_above_it() {
        let mut query = String::new();
        let mut search = egui::Rect::NOTHING;
        let file = std::env::temp_dir().join(format!(
            "axui-action-bar-{}-{:?}.toml",
            std::process::id(),
            std::thread::current().id()
        ));
        run(1000.0, |ctx| {
            crate::components::Sidebar::new("t")
                .file(&file)
                .show(ctx, 0, |rows| {
                    rows.item(0, "Home", Icon::House);
                });
            ActionBar::new("t").show(ctx, |bar| {
                search = bar.search(&mut query, "Search").rect;
            });
        });
        assert!(search.left() > crate::components::sidebar::DEFAULT_WIDTH);
        assert!(
            search.top() < 20.0,
            "the bar starts at the top, beside the sidebar"
        );
    }
}
