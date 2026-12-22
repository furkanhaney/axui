//! The parts a page is laid out from: rows, columns, cards, lists, tables and
//! decorative drawings, each over the Axui component of the same purpose.
use super::{color, native, Context, FieldResponse, Painting, Ui};
use crate::components::labels::{A11y, Placeholder, Tooltip};
use crate::components::level::{self, Level};
use crate::components::stat::{self, Stat};
use crate::components::table::{SortValue, Table, TableResponse};
use crate::components::{self, ActionBar, Sidebar, ToolbarActionKind};
use crate::design::geometry::Pad;
use crate::design::icons::Icon;
use crate::design::{palette, typography::Token};
use crate::surface::{Canvas, Ink, Pictures, Point, Rect};
use egui::{Margin, Sense, Vec2, WidgetInfo, WidgetType};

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

/// Where a [`Context::floating`] part sits on the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// This far in from the bottom right corner.
    BottomRight(f32, f32),
    /// Centred on a point.
    Centred(Point),
}

/// Wakes a sleeping page from another thread, when work it waits for is done.
#[derive(Clone)]
pub struct Waker(egui::Context);
impl Waker {
    pub fn wake(&self) {
        self.0.request_repaint();
    }
}

/// What the person does on one row of a list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub clicked: bool,
    /// The pointer or the keyboard's focus is on it.
    pub pointed: bool,
}

impl Context<'_> {
    pub fn waker(&self) -> Waker {
        Waker(self.0.clone())
    }
    /// Whether a text field is taking what is typed, so the page's own keys
    /// should keep out of it.
    pub fn typing(&self) -> bool {
        self.0.wants_keyboard_input()
    }
    /// A part over the page, as large as its content. Draw it after the body.
    pub fn floating(&self, id: &str, place: Place, draw: impl FnOnce(&mut Ui<'_>)) {
        let area = egui::Area::new(egui::Id::new(id)).order(egui::Order::Foreground);
        let area = match place {
            Place::BottomRight(x, y) => area.anchor(egui::Align2::RIGHT_BOTTOM, [-x, -y]),
            Place::Centred(p) => area
                .pivot(egui::Align2::CENTER_CENTER)
                .fixed_pos([p.x, p.y]),
        };
        area.show(self.0, |ui| draw(&mut Ui(ui)));
    }
    /// An action bar holding only a search for the page's content.
    pub fn search_bar(&self, id: &str, query: &mut String, label: &str) {
        ActionBar::new(id).show(self.0, |bar| {
            bar.search(query, label);
        });
    }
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
    /// The room left, both ways.
    pub fn room(&self) -> Rect {
        logical(self.0.available_rect_before_wrap())
    }
    /// The space the layout puts between two neighbours on a line.
    pub fn gap(&self) -> f32 {
        self.0.spacing().item_spacing.x
    }
    /// Parts side by side, each with the whole height left.
    pub fn beside(&mut self, draw: impl FnOnce(&mut Ui<'_>)) {
        let across = egui::Layout::left_to_right(egui::Align::Min);
        self.0.with_layout(across, |ui| draw(&mut Ui(ui)));
    }
    /// A row of a set size, its parts centred on its height.
    pub fn line(&mut self, width: f32, height: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        let across = egui::Layout::left_to_right(egui::Align::Center);
        self.0
            .allocate_ui_with_layout(Vec2::new(width, height), across, |ui| draw(&mut Ui(ui)));
    }
    /// `count` columns of equal width. `draw` gets each one's index.
    pub fn columns(&mut self, count: usize, mut draw: impl FnMut(&mut Ui<'_>, usize)) {
        self.0.columns(count, |columns| {
            for (i, column) in columns.iter_mut().enumerate() {
                // A column justifies its content, which spreads a line's words;
                // `vertical` lays them out plainly.
                column.vertical(|ui| draw(&mut Ui(ui), i));
            }
        });
    }
    /// Cells in `columns` columns, each as wide as its widest cell. End a row
    /// with [`Ui::next_row`].
    pub fn grid(
        &mut self,
        id: &str,
        columns: usize,
        gap: (f32, f32),
        draw: impl FnOnce(&mut Ui<'_>),
    ) {
        egui::Grid::new(id)
            .num_columns(columns)
            .spacing(gap)
            .show(self.0, |ui| draw(&mut Ui(ui)));
    }
    pub fn next_row(&mut self) {
        self.0.end_row();
    }
    /// One line that slides sideways when it is wider than its room.
    pub fn sliding(&mut self, id: &str, draw: impl FnOnce(&mut Ui<'_>)) {
        egui::ScrollArea::horizontal()
            .id_salt(id)
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(self.0, |ui| draw(&mut Ui(ui)));
    }
    /// A framed card for [`Context::floating`], `padding` inside its edge.
    pub fn popup(&mut self, padding: i8, draw: impl FnOnce(&mut Ui<'_>)) {
        let pal = palette::current();
        egui::Frame::new()
            .fill(pal.panel)
            .stroke(egui::Stroke::new(1., pal.edge))
            .corner_radius(10.)
            .inner_margin(padding)
            .show(self.0, |ui| draw(&mut Ui(ui)));
    }
    /// Says `tip` while the pointer rests on what `draw` puts here.
    pub fn tip(&mut self, tip: &str, draw: impl FnOnce(&mut Ui<'_>)) {
        self.0
            .scope(|ui| draw(&mut Ui(ui)))
            .response
            .on_hover_text(tip);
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
    /// Makes the part being drawn this tall.
    pub fn set_height(&mut self, height: f32) {
        self.0.set_height(height);
    }
    /// The page's clock, in seconds. Only differences mean anything.
    pub fn now(&self) -> f64 {
        self.0.input(|i| i.time)
    }
    /// Asks for another frame after `seconds`, or sooner if something happens.
    pub fn repaint_after(&self, seconds: f32) {
        self.0.ctx().request_repaint_after_secs(seconds);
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
    /// [`Ui::section`] for a phrase that may need a second line.
    pub fn section_long(&mut self, title: &str) {
        let pal = palette::current();
        self.0.horizontal_top(|ui| {
            let (bar, _) = ui.allocate_exact_size(Vec2::new(3., 13.), Sense::hover());
            ui.painter().rect_filled(bar, 1., pal.accent);
            ui.add(egui::Label::new(Token::Overline.rich(title, pal)).wrap());
        });
    }
    /// Text in a place of its own, outside the page's flow: wrapped to `rect`,
    /// cut after `lines`, and centred on its height when `middle`.
    pub fn text_at(
        &mut self,
        rect: Rect,
        style: Token,
        s: &str,
        ink: Ink,
        lines: usize,
        middle: bool,
    ) {
        let (rect, ink) = (native(rect), color(ink));
        let galley = style.layout_wrapped(self.0.painter(), s, ink, rect.width(), lines);
        let mut at = egui::Rect::from_min_size(rect.min, galley.size());
        if middle {
            at = at.translate(Vec2::new(0., (rect.height() - at.height()) / 2.));
        }
        self.0.painter().galley(at.min, galley, ink);
        let id = self
            .0
            .id()
            .with(("text_at", rect.min.x as i32, rect.min.y as i32));
        self.0
            .interact(at, id, Sense::hover())
            .widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, s));
    }
    /// A game's [`Level`] badge at the left of `rect`. Answers its place, and
    /// the arrow clicked: -1 for the level before, 1 for the one after.
    pub fn level(&mut self, rect: Rect, level: &Level<'_>) -> (Rect, Option<i32>) {
        let shown = level::capsule_in(self.0, native(rect), level);
        (logical(shown.response.rect), shown.step)
    }
    /// A small word that stays lit while `on`. Answers whether it changed.
    pub fn switch(&mut self, label: &str, tooltip: &str, on: &mut bool) -> bool {
        let words = Token::Caption.rich(label, palette::current());
        self.0
            .toggle_value(on, words)
            .on_hover_text(tooltip)
            .changed()
    }
    /// A place on a line of `last` + 1 steps. Answers whether it moved.
    pub fn slider(&mut self, label: &str, at: &mut usize, last: usize) -> bool {
        let slider = egui::Slider::new(at, 0..=last)
            .show_value(false)
            .text(label);
        self.0.add(slider).changed()
    }
    /// A text field that shows `hint` while empty. `label` is its accessible
    /// name; nothing draws it.
    pub fn entry(
        &mut self,
        width: f32,
        text: &mut String,
        label: &str,
        hint: &str,
    ) -> FieldResponse {
        let r = components::text_field(self.0, text, width, A11y(label), Placeholder(hint));
        FieldResponse {
            changed: r.changed(),
            submitted: r.lost_focus() && self.0.input(|i| i.key_pressed(egui::Key::Enter)),
        }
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
        self.list_row(label, selected).clicked
    }
    /// [`Ui::list_item`] that also says when it is pointed at, for a page that
    /// previews what the row would do.
    pub fn list_row(&mut self, label: &str, selected: bool) -> Row {
        let r = components::list_item_icon(self.0, label, None, selected, 0.);
        Row {
            clicked: r.clicked(),
            pointed: r.hovered() || r.has_focus(),
        }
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
    /// Takes a part of the flow for a [`Pictures`] call, and says where.
    pub fn claim(&mut self, width: f32, height: f32) -> Rect {
        logical(self.0.allocate_space(Vec2::new(width, height)).1)
    }
    /// A [`Pictures::picture`] of a set size, in the flow of the page. Like
    /// [`Ui::drawing`], it may reach 2 points past its room.
    pub fn figure(
        &mut self,
        width: f32,
        height: f32,
        name: &str,
        paint: impl FnOnce(&mut dyn Canvas, Rect),
    ) {
        let room = self.claim(width, height);
        self.picture(room, name, &mut |_| {});
        let p = self.0.painter();
        let clip = native(room).expand(BLEED).intersect(p.clip_rect());
        paint(&mut Painting(p.with_clip_rect(clip)), room);
    }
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
