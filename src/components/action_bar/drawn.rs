//! What of `action_bar` is drawn with egui, for apps written to egui itself.
use super::*;
use crate::components::labels::{A11y, ClearLabel, Placeholder, Tooltip};
use crate::components::{ToolbarActionKind, BAND_CONTROL_H};
use crate::design::icons::Icon;
use egui::{Pos2, Stroke};

/// Space between the bar's controls.
pub(crate) const GAP: f32 = 8.0;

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
    pub(super) id: &'a str,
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

pub(super) fn body<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut ActionBarUi<'_>) -> R) -> R {
    let pal = crate::design::palette::current();
    let outer = ui.max_rect().expand2(egui::vec2(16.0, 10.0));
    let inner = ui
        .horizontal(|ui| {
            ui.set_min_height(BAND_CONTROL_H);
            // The bar spaces its own controls: some draw with no spacing of
            // their own, and two gaps must never stack.
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.data_mut(|d| d.remove::<f32>(searched(ui.id())));
            let added = add(&mut ActionBarUi { ui, started: false });
            keep_rest(ui);
            added
        })
        .inner;
    let y = ui.min_rect().bottom() + 10.0 - 0.5;
    ui.painter().line_segment(
        [Pos2::new(outer.left(), y), Pos2::new(outer.right(), y)],
        Stroke::new(1.0, pal.edge),
    );
    inner
}

/// Where the bar's search ended this frame.
pub(super) fn searched(bar: egui::Id) -> egui::Id {
    bar.with("kit.action-bar.searched")
}

/// How wide what follows the search was when the bar was last drawn.
pub(super) fn rest(bar: egui::Id) -> egui::Id {
    bar.with("kit.action-bar.rest")
}

/// Notes how much room the actions took, for the search to leave them.
pub(super) fn keep_rest(ui: &egui::Ui) {
    let Some(end) = ui.data(|d| d.get_temp::<f32>(searched(ui.id()))) else {
        return;
    };
    let after = (ui.min_rect().right() - end).max(0.0);
    let before = ui.data(|d| d.get_temp::<f32>(rest(ui.id())));
    if before.is_none_or(|before| (before - after).abs() > 0.5) {
        ui.data_mut(|d| d.insert_temp(rest(ui.id()), after));
        crate::components::draw_again(ui.ctx(), "the search makes room for the actions");
    }
}

/// How wide a search drawn here may be.
pub(crate) fn search_width(ui: &egui::Ui) -> f32 {
    let rest = ui.data(|d| d.get_temp::<f32>(rest(ui.id())));
    (ui.available_width() - rest.unwrap_or(0.0)).clamp(SEARCH_MIN_WIDTH, SEARCH_MAX_WIDTH)
}

/// Says that the search drawn here ends at `right`, with the actions after it.
pub(crate) fn search_ends(ui: &egui::Ui, right: f32) {
    ui.data_mut(|d| d.insert_temp(searched(ui.id()), right));
}

/// What an action bar's contents are added to.
pub struct ActionBarUi<'u> {
    pub(super) ui: &'u mut egui::Ui,
    pub(super) started: bool,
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
        let width = search_width(self.ui);
        let field = crate::components::search_field(
            self.ui,
            query,
            width,
            A11y(label),
            ClearLabel(crate::text::strings::Word::ClearSearch.text()),
            Placeholder(label),
        );
        search_ends(self.ui, field.rect.right());
        field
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
