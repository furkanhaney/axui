//! The parts a page is laid out from: rows, columns, cards, lists, tables and
//! decorative drawings, each over the Axui component of the same purpose.
use super::{color, native, Context, Painting, Ui};
use crate::components::labels::{A11y, Tooltip};
use crate::components::stat::{self, Stat};
use crate::components::table::{SortValue, Table, TableResponse};
use crate::components::{self, ActionBar, Sidebar, ToolbarActionKind};
use crate::design::geometry::Pad;
use crate::design::icons::Icon;
use crate::design::{palette, typography::Token};
use crate::surface::{Canvas, Ink, Rect};
use egui::{Margin, Sense, Vec2};

/// How far a drawing may reach past its room, for a border around it.
const BLEED: f32 = 2.;

fn panel_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(palette::current().panel)
        .inner_margin(Pad::by(Pad::Panel, Pad::Panel))
}

fn logical(r: egui::Rect) -> Rect {
    Rect {
        x: r.left(),
        y: r.top(),
        width: r.width(),
        height: r.height(),
    }
}

impl Context<'_> {
    /// The width of the whole page, to choose between layouts.
    pub fn width(&self) -> f32 {
        self.0.content_rect().width()
    }
    /// The app's places, in the shared sidebar. Answers a clicked one.
    pub fn sidebar<T: Copy + PartialEq>(
        &self,
        app_id: &str,
        current: T,
        places: &[(T, &str, Icon)],
    ) -> Option<T> {
        Sidebar::new(app_id)
            .show(self.0, current, |rows| {
                for &(place, label, icon) in places {
                    rows.item(place, label, icon);
                }
            })
            .clicked
    }
    /// The page's actions, over its content.
    pub fn action_bar(&self, id: &str, draw: impl FnOnce(&mut Ui<'_>)) {
        ActionBar::new(id).show(self.0, |bar| draw(&mut Ui(bar.ui())));
    }
    /// A panel of fixed width down the right side.
    pub fn side_panel(&self, id: &str, width: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        egui::SidePanel::right(id.to_owned())
            .exact_width(width)
            .resizable(false)
            .frame(panel_frame())
            .show(self.0, |ui| draw(&mut Ui(ui)));
    }
    /// [`Context::side_panel`]'s place on a page too narrow for one.
    pub fn bottom_panel(&self, id: &str, draw: impl FnOnce(&mut Ui<'_>)) {
        egui::TopBottomPanel::bottom(id.to_owned())
            .resizable(false)
            .frame(panel_frame())
            .show(self.0, |ui| draw(&mut Ui(ui)));
    }
    /// A scrolling body whose content is at most `width` wide.
    pub fn scroll_column(&self, id: &str, width: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        components::page::scroll_body(self.0, id, Some(width), |ui| draw(&mut Ui(ui)));
    }
}

/// Layout.
impl Ui<'_> {
    /// The room left on this line.
    pub fn width(&self) -> f32 {
        self.0.available_width()
    }
    /// The room left below.
    pub fn height(&self) -> f32 {
        self.0.available_height()
    }
    /// A row whose parts hang from its top.
    pub fn row_top(&mut self, draw: impl FnOnce(&mut Ui<'_>)) {
        self.0.horizontal_top(|ui| draw(&mut Ui(ui)));
    }
    /// A row that wraps, with `gap` between its parts both ways.
    pub fn wrapped(&mut self, gap: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        self.0.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(gap);
            draw(&mut Ui(ui));
        });
    }
    /// Parts one under another, as wide as they need.
    pub fn stack(&mut self, draw: impl FnOnce(&mut Ui<'_>)) {
        self.0.vertical(|ui| draw(&mut Ui(ui)));
    }
    /// Parts one under another in a column of fixed width.
    pub fn column(&mut self, width: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        self.0.vertical(|ui| {
            ui.set_width(width);
            draw(&mut Ui(ui));
        });
    }
    pub fn centered(&mut self, draw: impl FnOnce(&mut Ui<'_>)) {
        self.0.vertical_centered(|ui| draw(&mut Ui(ui)));
    }
    /// A part of a set size, laid out from its top left.
    pub fn region(&mut self, width: f32, height: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        let down = egui::Layout::top_down(egui::Align::Min);
        self.0
            .allocate_ui_with_layout(Vec2::new(width, height), down, |ui| draw(&mut Ui(ui)));
    }
    /// A part `x` in from the sides and `y` from above and below, on a tinted
    /// ground when given one.
    pub fn inset(&mut self, x: i8, y: i8, ground: Option<Ink>, draw: impl FnOnce(&mut Ui<'_>)) {
        egui::Frame::NONE
            .fill(ground.map_or(egui::Color32::TRANSPARENT, color))
            .corner_radius(6.)
            .inner_margin(Margin::symmetric(x, y))
            .show(self.0, |ui| draw(&mut Ui(ui)));
    }
    /// Makes the part being drawn take the whole width it was offered.
    pub fn fill_width(&mut self) {
        self.0.set_width(self.0.available_width());
    }
    /// A raised card as wide as its room.
    pub fn card(&mut self, draw: impl FnOnce(&mut Ui<'_>)) {
        components::panel::raised_surface(self.0, |ui| draw(&mut Ui(ui)));
    }
    /// A part that scrolls when its content is taller than `height`.
    pub fn scroll(&mut self, id: &str, height: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        egui::ScrollArea::vertical()
            .id_salt(id)
            .auto_shrink([false, false])
            .max_height(height)
            .show(self.0, |ui| draw(&mut Ui(ui)));
    }
    /// Asks for the next frame at once, while something moves.
    pub fn repaint(&self) {
        self.0.ctx().request_repaint();
    }
}

/// Text and controls.
impl Ui<'_> {
    /// [`Ui::text`] in a given ink.
    pub fn text_in(&mut self, style: Token, s: impl Into<String>, ink: Ink) {
        self.0
            .label(style.rich(s, palette::current()).color(color(ink)));
    }
    /// The heading of a group of settings or figures.
    pub fn section(&mut self, title: &str) {
        components::section_header(self.0, title);
    }
    /// The page's main action.
    pub fn primary(&mut self, width: f32, label: &str) -> bool {
        components::button_primary(self.0, width, label).clicked()
    }
    /// A toolbar button without words; `label` is its accessible name.
    pub fn icon_button(&mut self, icon: Icon, label: &str, tooltip: &str) -> bool {
        let kind = ToolbarActionKind::Neutral;
        components::toolbar_icon_action(self.0, icon, A11y(label), Tooltip(tooltip), kind).clicked()
    }
    /// [`Ui::icon_button`] that stays pressed while `on`.
    pub fn icon_toggle(&mut self, icon: Icon, label: &str, tooltip: &str, on: bool) -> bool {
        components::toolbar_icon_toggle(self.0, icon, A11y(label), Tooltip(tooltip), on).clicked()
    }
    /// The rule between two groups of toolbar buttons.
    pub fn group_rule(&mut self) {
        components::band_group_rule(self.0);
    }
    /// A choice among a few, each with whether it is in effect. Answers the
    /// index of a clicked one.
    pub fn segments(&mut self, options: &[(&str, bool)]) -> Option<usize> {
        components::settings::seg_pick(self.0, options)
    }
    /// One line of a list of places or things.
    pub fn list_item(&mut self, label: &str, selected: bool) -> bool {
        components::list_item_icon(self.0, label, None, selected, 0.).clicked()
    }
    pub fn stats(&mut self, stats: &[Stat<'_>]) {
        stat::strip(self.0, stats);
    }
    /// Draws a [`Table`]; see [`Table::show`] for `key` and `cell`.
    pub fn table(
        &mut self,
        table: Table<'_>,
        rows: usize,
        key: impl FnMut(usize, usize) -> SortValue,
        mut cell: impl FnMut(&mut Ui<'_>, usize, usize),
    ) -> TableResponse {
        table.show(self.0, rows, key, |ui, row, col| {
            cell(&mut Ui(ui), row, col);
        })
    }
}

/// Drawings in the flow of a page.
impl Ui<'_> {
    /// A decorative drawing of a set size. It has no accessible name, so the
    /// words beside it must say what it shows.
    pub fn drawing(&mut self, width: f32, height: f32, paint: impl FnOnce(&mut dyn Canvas, Rect)) {
        let (rect, _) = self
            .0
            .allocate_exact_size(Vec2::new(width, height), Sense::hover());
        let p = self.0.painter();
        let clip = rect.expand(BLEED).intersect(p.clip_rect());
        paint(&mut Painting(p.with_clip_rect(clip)), logical(rect));
    }
    /// A selectable card with a picture over its title and explanation.
    /// `paint` gets the picture's room and the ink that shows selection.
    pub fn picture_card(
        &mut self,
        size: (f32, f32),
        title: &str,
        about: &str,
        selected: bool,
        paint: impl FnOnce(&mut dyn Canvas, Rect, Ink),
    ) -> bool {
        let ink = if selected { Ink::ACCENT } else { Ink::FAINT };
        let size = Vec2::new(size.0, size.1);
        components::picture_card(self.0, size, title, about, selected, |p, rect, _| {
            let room = logical(rect);
            let clip = native(room).expand(BLEED).intersect(p.clip_rect());
            paint(&mut Painting(p.with_clip_rect(clip)), room, ink);
        })
    }
}
