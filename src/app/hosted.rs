//! Axui-owned app interface for desktop pages. The bridge to KitApp lives here.
use crate::app::runtime::hosting::HostContext;
use crate::app::runtime::{self, Harness, KitApp};
use crate::components::labels::{A11y, Primary, Secondary, Tooltip};
use crate::components::{self, menu::Menu, titlebar::Mark, DialogFooter};
use crate::design::geometry::Pad;
use crate::design::icons::Icon;
use crate::design::{palette, theme::Theme, typography::Token};
use crate::surface::{Canvas, Ink, Pictures, Point, Readout, Rect, Surface, Tile, Tone};
use crate::surface::{Pointer, Press, Role, Stroke, Style};
use crate::text::strings::Lang;
use egui::{WidgetInfo, WidgetType};

mod parts;
pub use parts::{Place, Row, Waker};

pub trait App {
    fn frame(&mut self, ctx: &Context<'_>);
    fn menus(&self) -> Vec<Menu<'_>> {
        Vec::new()
    }
    fn on_menu(&mut self, _id: &str) {}
    /// The page came to the front, perhaps after a long time hidden.
    fn on_activate(&mut self, _ctx: &Context<'_>) {}
    /// The picture beside the menus.
    fn mark(&self) -> Mark<'_> {
        Mark::Rasat
    }
    /// Whether closing now would lose something. The host names the app when
    /// it asks.
    fn dirty(&self) -> bool {
        false
    }
    /// The app's own language; None follows the shared one.
    fn language(&self) -> Option<Lang> {
        None
    }
    /// The host is writing what the app wants kept between runs.
    fn save(&self, _saved: &mut Saved<'_>) {}
}

/// Where [`App::save`] puts values. Each app has its own keys, and reads them
/// back with [`HostContext::saved`]. A standalone app needs Axui's `storage`
/// feature for them to outlive the window.
pub struct Saved<'a>(&'a mut dyn eframe::Storage);
impl Saved<'_> {
    pub fn set(&mut self, key: &str, value: String) {
        self.0.set_string(key, value);
    }
}
impl<'a> From<&'a mut dyn eframe::Storage> for Saved<'a> {
    fn from(storage: &'a mut dyn eframe::Storage) -> Self {
        Self(storage)
    }
}
impl HostContext<'_, '_> {
    /// The value this app last saved under `key`.
    pub fn saved(&self, key: &str) -> Option<String> {
        self.storage.and_then(|s| s.get_string(key))
    }
    /// Applies a theme before the first frame.
    pub fn set_theme(&self, theme: Theme) {
        theme.apply(&self.creation.egui_ctx);
    }
}
struct Hosted<A>(A);
impl<A: App> eframe::App for Hosted<A> {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.0.frame(&Context(ctx));
    }
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.0.save(&mut Saved(storage));
    }
}
impl<A: App> KitApp for Hosted<A> {
    fn menus(&self) -> Vec<Menu<'_>> {
        self.0.menus()
    }
    fn on_menu(&mut self, id: &str) {
        self.0.on_menu(id);
    }
    fn on_activate(&mut self, ctx: &egui::Context) {
        self.0.on_activate(&Context(ctx));
    }
    fn mark(&self) -> Mark<'_> {
        self.0.mark()
    }
    fn language(&self) -> Option<Lang> {
        self.0.language()
    }
    fn dirty(&self) -> bool {
        self.0.dirty()
    }
}
pub fn host(app: impl App + 'static) -> Box<dyn KitApp> {
    Box::new(Hosted(app))
}
pub fn run(
    spec: runtime::AppSpec,
    build: impl FnOnce(Harness) -> Box<dyn KitApp> + 'static,
) -> Result<(), String> {
    runtime::run(spec, move |_, h, _| build(h)).map_err(|e| e.to_string())
}
/// [`run`] for an app that reads what it saved or sets its theme on start.
pub fn run_with_host(
    spec: runtime::AppSpec,
    build: impl FnOnce(&HostContext<'_, '_>, Harness) -> Box<dyn KitApp> + 'static,
) -> Result<(), String> {
    runtime::run(spec, move |creation, harness, _| {
        let host = HostContext {
            creation,
            storage: creation.storage,
        };
        build(&host, harness)
    })
    .map_err(|e| e.to_string())
}

/// The edge a [`Context::band`] is pinned to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
}

pub struct Context<'a>(&'a egui::Context);
impl<'a> From<&'a egui::Context> for Context<'a> {
    fn from(ctx: &'a egui::Context) -> Self {
        Self(ctx)
    }
}
pub enum Shortcut {
    Command,
    CommandShift,
    Shift,
    Alt,
    Plain,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Enter,
    Backspace,
    Escape,
    Delete,
    Equals,
    Period,
    Comma,
    Plus,
    Minus,
    Slash,
    Digit(u8),
    Space,
    Question,
    F1,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Home,
    End,
    Other,
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
}
impl From<egui::Key> for Key {
    fn from(k: egui::Key) -> Self {
        use egui::Key as K;
        match k {
            K::Enter => Self::Enter,
            K::Backspace => Self::Backspace,
            K::Escape => Self::Escape,
            K::Delete => Self::Delete,
            K::Equals => Self::Equals,
            K::Comma => Self::Comma,
            K::Period => Self::Period,
            K::Plus => Self::Plus,
            K::Minus => Self::Minus,
            K::Slash => Self::Slash,
            K::Space => Self::Space,
            K::Questionmark => Self::Question,
            K::A => Self::A,
            K::B => Self::B,
            K::C => Self::C,
            K::D => Self::D,
            K::E => Self::E,
            K::F => Self::F,
            K::G => Self::G,
            K::H => Self::H,
            K::I => Self::I,
            K::J => Self::J,
            K::K => Self::K,
            K::L => Self::L,
            K::M => Self::M,
            K::N => Self::N,
            K::O => Self::O,
            K::P => Self::P,
            K::Q => Self::Q,
            K::R => Self::R,
            K::S => Self::S,
            K::T => Self::T,
            K::U => Self::U,
            K::V => Self::V,
            K::W => Self::W,
            K::X => Self::X,
            K::Y => Self::Y,
            K::Z => Self::Z,
            K::F1 => Self::F1,
            K::ArrowUp => Self::ArrowUp,
            K::ArrowDown => Self::ArrowDown,
            K::ArrowLeft => Self::ArrowLeft,
            K::ArrowRight => Self::ArrowRight,
            K::Home => Self::Home,
            K::End => Self::End,
            K::Num0 => Self::Digit(0),
            K::Num1 => Self::Digit(1),
            K::Num2 => Self::Digit(2),
            K::Num3 => Self::Digit(3),
            K::Num4 => Self::Digit(4),
            K::Num5 => Self::Digit(5),
            K::Num6 => Self::Digit(6),
            K::Num7 => Self::Digit(7),
            K::Num8 => Self::Digit(8),
            K::Num9 => Self::Digit(9),
            _ => Self::Other,
        }
    }
}
pub enum Input {
    Character(char),
    Press(Key),
}
impl Context<'_> {
    pub fn consume(&self, modifier: Shortcut, key: Key) -> bool {
        use egui::Modifiers as M;
        let m = match modifier {
            Shortcut::Command => M::COMMAND,
            Shortcut::CommandShift => M::COMMAND | M::SHIFT,
            Shortcut::Shift => M::SHIFT,
            Shortcut::Alt => M::ALT,
            Shortcut::Plain => M::NONE,
        };
        if key == Key::Other {
            return false;
        }
        egui::Key::ALL
            .iter()
            .find(|&&k| Key::from(k) == key)
            .is_some_and(|&k| self.0.input_mut(|i| i.consume_key(m, k)))
    }
    /// Whether the window has the person's attention.
    pub fn focused(&self) -> bool {
        self.0.input(|i| i.focused)
    }
    /// Asks for another frame after `delay`, or sooner if something happens.
    pub fn repaint_after(&self, delay: std::time::Duration) {
        self.0.request_repaint_after(delay);
    }
    pub fn set_theme(&self, theme: Theme) {
        theme.apply(self.0);
    }
    /// A strip across the page, as tall as its content. Draw bands before the
    /// body, which takes the room they leave.
    pub fn band(&self, id: &str, edge: Edge, draw: impl FnOnce(&mut Ui<'_>)) {
        let id = id.to_owned();
        let panel = match edge {
            Edge::Top => egui::TopBottomPanel::top(id),
            Edge::Bottom => egui::TopBottomPanel::bottom(id),
        };
        let frame = egui::Frame::NONE
            .fill(palette::gray_tier(palette::current(), 0x0f))
            .inner_margin(Pad::by(Pad::Panel, Pad::Snug));
        panel.frame(frame).show(self.0, |ui| draw(&mut Ui(ui)));
    }
    pub fn close(&self) {
        self.0.send_viewport_cmd(egui::ViewportCommand::Close);
    }
    pub fn input(&self) -> Vec<Input> {
        let focused = self.0.memory(|m| m.focused().is_some());
        self.0.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Text(s) if s.chars().count() == 1 => {
                        s.chars().next().map(Input::Character)
                    }
                    egui::Event::Key {
                        key, pressed: true, ..
                    } => match Key::from(*key) {
                        Key::Enter if focused => None,
                        k @ (Key::Enter | Key::Backspace | Key::Escape | Key::Delete) => {
                            Some(Input::Press(k))
                        }
                        _ => None,
                    },
                    _ => None,
                })
                .collect()
        })
    }
    pub fn body(&self, disabled: bool, draw: impl FnOnce(&mut Ui<'_>)) {
        components::page::body_framed(
            self.0,
            egui::Frame::NONE.fill(palette::current().bg),
            |ui| {
                if disabled {
                    ui.disable();
                }
                draw(&mut Ui(ui))
            },
        );
    }
    pub fn scroll(&self, id: &str, disabled: bool, draw: impl FnOnce(&mut Ui<'_>)) {
        components::page::scroll_body(self.0, id, None, |ui| {
            if disabled {
                ui.disable();
            }
            draw(&mut Ui(ui))
        });
    }
    pub fn sheet(&self, id: &str, title: &str, open: &mut bool, draw: impl FnOnce(&mut Ui<'_>)) {
        components::sheet::show(self.0, id, title, open, |ui| draw(&mut Ui(ui)));
    }
    pub fn capture(&self, h: &mut Harness) -> bool {
        h.capture(self.0)
    }
    /// [`Context::capture`] that waits until the page is worth looking at.
    pub fn capture_when(&self, h: &mut Harness, ready: bool) -> bool {
        h.capture_when(self.0, ready)
    }
}
pub struct Ui<'a>(&'a mut egui::Ui);
pub struct FieldResponse {
    pub changed: bool,
    pub submitted: bool,
}
impl Ui<'_> {
    pub fn label(&mut self, s: impl AsRef<str>) {
        self.0.label(s.as_ref());
    }
    pub fn heading(&mut self, s: &str) {
        self.0.heading(s);
    }
    pub fn guide_title(&mut self, s: &str) {
        self.0
            .heading(s)
            .widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, s));
    }
    pub fn title(&mut self, s: &str) {
        self.0
            .label(egui::RichText::new(s).font(Token::ScreenTitle.font_id()));
    }
    pub fn warning(&mut self, s: String) {
        self.0.colored_label(palette::current().warn, s);
    }
    pub fn horizontal_wrapped(&mut self, draw: impl FnOnce(&mut Ui<'_>)) {
        self.0.horizontal_wrapped(|ui| draw(&mut Ui(ui)));
    }
    /// Lays `draw` out in one row that does not wrap.
    pub fn row(&mut self, draw: impl FnOnce(&mut Ui<'_>)) {
        self.0.horizontal(|ui| draw(&mut Ui(ui)));
    }
    /// Lays `draw` out from the row's far end, so its first item is outermost.
    pub fn trailing(&mut self, draw: impl FnOnce(&mut Ui<'_>)) {
        let layout = egui::Layout::right_to_left(egui::Align::Center);
        self.0.with_layout(layout, |ui| draw(&mut Ui(ui)));
    }
    /// Draws a part that cannot be used, and looks it, when `on` is false.
    pub fn enabled(&mut self, on: bool, draw: impl FnOnce(&mut Ui<'_>)) {
        self.0.add_enabled_ui(on, |ui| draw(&mut Ui(ui)));
    }
    /// A line of text in one of the design system's styles.
    pub fn text(&mut self, style: Token, s: impl Into<String>) {
        self.0.label(style.rich(s, palette::current()));
    }
    pub fn separator(&mut self) {
        self.0.separator();
    }
    pub fn space(&mut self, points: f32) {
        self.0.add_space(points);
    }
    /// A toolbar button. `label` is also its accessible name.
    pub fn tool_button(&mut self, icon: Icon, label: &str, tooltip: &str) -> bool {
        components::toolbar_action(
            self.0,
            icon,
            label,
            A11y(label),
            Tooltip(tooltip),
            components::ToolbarActionKind::Neutral,
        )
        .clicked()
    }
    pub fn button(&mut self, width: f32, label: &str) -> bool {
        components::button_secondary(self.0, width, label).clicked()
    }
    /// A dialog's two closing buttons, in the shared order.
    pub fn footer(&mut self, secondary: &str, primary: &str) -> DialogFooter {
        self.0
            .horizontal(|ui| components::dialog_footer(ui, Secondary(secondary), Primary(primary)))
            .inner
    }
    /// A sheet's list of keys and what they do.
    pub fn shortcuts(&mut self, rows: &[(&str, &str)]) {
        components::sheet::shortcut_list(self.0, rows);
    }
    pub fn chip(&mut self, label: &str, selected: bool) -> bool {
        components::band_chip(self.0, label, selected)
    }
    pub fn copy_text(&self, value: String) {
        self.0.ctx().copy_text(value);
    }
    pub fn field(&mut self, label: &str, text: &mut String, limit: usize) -> FieldResponse {
        self.label(format!("{label}:"));
        let mut r = self.0.add(
            egui::TextEdit::singleline(text)
                .desired_width(f32::INFINITY)
                .char_limit(limit),
        );
        components::a11y_text_field(self.0, &mut r, label, text);
        if let Some((i, _)) = text.char_indices().nth(limit) {
            text.truncate(i);
        }
        FieldResponse {
            changed: r.changed(),
            submitted: r.lost_focus() && self.0.input(|i| i.key_pressed(egui::Key::Enter)),
        }
    }
}

fn native(r: Rect) -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(r.x, r.y), egui::vec2(r.width, r.height))
}
impl Surface for Ui<'_> {
    fn bounds(&self) -> Rect {
        let r = self.0.max_rect();
        Rect {
            x: r.left(),
            y: r.top(),
            width: r.width(),
            height: r.height(),
        }
    }
    fn readout(&mut self, r: Rect, d: Readout<'_>) {
        let rect = native(r);
        let pal = palette::current();
        let resp = self.0.allocate_rect(rect, egui::Sense::hover());
        resp.widget_info(|| WidgetInfo {
            label: Some(d.name.into()),
            current_text_value: Some(d.value.into()),
            ..WidgetInfo::new(WidgetType::Other)
        });
        let p = self.0.painter();
        p.rect(
            rect,
            d.radius,
            pal.well,
            egui::Stroke::new(1., pal.edge),
            egui::StrokeKind::Inside,
        );
        let mut size = d.font_size;
        let galley = loop {
            let g = p.layout_no_wrap(d.value.into(), egui::FontId::proportional(size), pal.fg);
            if g.size().x <= rect.width() - 2. * d.inset || size <= d.min_font_size {
                break g;
            }
            size = (size - 2.).max(d.min_font_size);
        };
        // Past the smallest size the value loses its beginning, not its end.
        let room = rect.shrink2(egui::vec2(d.inset, 0.));
        p.with_clip_rect(room.intersect(p.clip_rect())).galley(
            rect.right_bottom() - egui::vec2(d.inset, 18.) - galley.size(),
            galley,
            pal.fg,
        );
    }
    fn tile(&mut self, r: Rect, t: Tile<'_>) -> bool {
        let rect = native(r);
        let pal = palette::current();
        let resp = self.0.allocate_rect(rect, egui::Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, t.label));
        let (fill, ink) = match t.tone {
            Tone::Neutral => (palette::gray_tier(pal, 0x26), pal.fg),
            Tone::Quiet => (palette::gray_tier(pal, 0x1c), pal.fg_dim),
            Tone::Accent => (pal.accent_soft, pal.accent),
            Tone::Primary => (pal.accent, pal.on_accent),
        };
        let fill = if resp.is_pointer_button_down_on() {
            fill.gamma_multiply(0.75)
        } else if resp.hovered() || t.selected {
            fill.gamma_multiply(1.25)
        } else {
            fill
        };
        let p = self.0.painter();
        p.rect_filled(rect, t.radius, fill);
        if resp.has_focus() {
            p.rect_stroke(
                rect.expand(2.),
                t.radius + 2.,
                egui::Stroke::new(2., pal.accent),
                egui::StrokeKind::Outside,
            );
        }
        p.with_clip_rect(rect.intersect(p.clip_rect())).text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            t.label,
            egui::FontId::proportional(t.font_size),
            ink,
        );
        resp.clicked()
    }
}

impl Pictures for Ui<'_> {
    fn picture(&mut self, r: Rect, name: &str, paint: &mut dyn FnMut(&mut dyn Canvas)) {
        let rect = native(r);
        let on = self.0.is_enabled();
        self.0
            .allocate_rect(rect, egui::Sense::hover())
            .widget_info(|| WidgetInfo::labeled(WidgetType::Other, on, name));
        self.paint(r, paint);
    }
    fn target(&mut self, r: Rect, name: &str) -> Pointer {
        let on = self.0.is_enabled();
        let resp = self.0.allocate_rect(native(r), egui::Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Other, on, name));
        let at = |p: egui::Pos2| Point::new(p.x, p.y);
        let pressed = resp.interact_pointer_pos().map(at);
        Pointer {
            hover: resp.hover_pos().map(at),
            held: pressed.filter(|_| resp.is_pointer_button_down_on()),
            click: pressed.filter(|_| resp.clicked()),
            other_click: pressed.filter(|_| resp.secondary_clicked()),
        }
    }
    fn stroke_target(&mut self, r: Rect, name: &str) -> Stroke {
        let on = self.0.is_enabled();
        let resp = self
            .0
            .allocate_rect(native(r), egui::Sense::click_and_drag());
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Other, on, name));
        let (pressed, down, primary, pos) = self.0.input(|i| {
            let p = &i.pointer;
            let primary = p.button_down(egui::PointerButton::Primary);
            (p.any_pressed(), p.any_down(), primary, p.interact_pos())
        });
        let point = |p: egui::Pos2| Point::new(p.x, p.y);
        let here = pos.map(point).filter(|_| on);
        Stroke {
            hover: resp.hover_pos().map(point),
            pressed: here
                .filter(|_| pressed && resp.contains_pointer())
                .map(|at| Press {
                    at,
                    other: !primary,
                }),
            held: here.filter(|_| down),
        }
    }
    fn part(&mut self, r: Rect, name: &str) {
        let on = self.0.is_enabled();
        let resp = self.0.allocate_rect(native(r), egui::Sense::hover());
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Label, on, name));
        resp.on_hover_text(name);
    }
    fn paint(&mut self, r: Rect, paint: &mut dyn FnMut(&mut dyn Canvas)) {
        let rect = native(r);
        let p = self.0.painter();
        paint(&mut Painting(
            p.with_clip_rect(rect.intersect(p.clip_rect())),
        ));
    }
}

struct Painting(egui::Painter);
fn color(ink: Ink) -> egui::Color32 {
    let pal = palette::current();
    let full = match ink.role {
        Role::Page => pal.bg,
        Role::Well => pal.well,
        Role::Panel => pal.panel,
        Role::Edge => pal.edge,
        Role::Strong => pal.fg,
        Role::Dim => pal.fg_dim,
        Role::Faint => pal.fg_faint,
        Role::Accent => pal.accent,
        Role::AccentSoft => pal.accent_soft,
        Role::OnAccent => pal.on_accent,
        Role::Warn => pal.warn,
        Role::Good => pal.ok,
        Role::Danger => pal.danger,
        Role::DangerSoft => pal.danger_wash,
        Role::Own(r, g, b) => egui::Color32::from_rgb(r, g, b),
    };
    if ink.alpha == u8::MAX {
        full
    } else {
        palette::at_alpha(full, ink.alpha)
    }
}
fn at(p: Point) -> egui::Pos2 {
    egui::pos2(p.x, p.y)
}
impl Canvas for Painting {
    fn fill(&mut self, rect: Rect, radius: f32, ink: Ink) {
        self.0.rect_filled(native(rect), radius, color(ink));
    }
    fn outline(&mut self, rect: Rect, radius: f32, width: f32, ink: Ink) {
        self.0.rect_stroke(
            native(rect),
            radius,
            egui::Stroke::new(width, color(ink)),
            egui::StrokeKind::Inside,
        );
    }
    fn disc(&mut self, center: Point, radius: f32, ink: Ink) {
        self.0.circle_filled(at(center), radius, color(ink));
    }
    fn ring(&mut self, center: Point, radius: f32, width: f32, ink: Ink) {
        let stroke = egui::Stroke::new(width, color(ink));
        self.0.circle_stroke(at(center), radius, stroke);
    }
    fn line(&mut self, from: Point, to: Point, width: f32, ink: Ink) {
        let stroke = egui::Stroke::new(width, color(ink));
        self.0.line_segment([at(from), at(to)], stroke);
    }
    fn shape(&mut self, corners: &[Point], ink: Ink) {
        let corners = corners.iter().map(|&p| at(p)).collect();
        let fill = egui::Shape::convex_polygon(corners, color(ink), egui::Stroke::NONE);
        self.0.add(fill);
    }
    fn shape_edge(&mut self, corners: &[Point], width: f32, ink: Ink) {
        let corners = corners.iter().map(|&p| at(p)).collect();
        let stroke = egui::Stroke::new(width, color(ink));
        self.0.add(egui::Shape::closed_line(corners, stroke));
    }
    fn text(&mut self, center: Point, size: f32, text: &str, ink: Ink) {
        let font = egui::FontId::proportional(size);
        let middle = egui::Align2::CENTER_CENTER;
        self.0.text(at(center), middle, text, font, color(ink));
    }
    fn text_before(&mut self, end: Point, size: f32, text: &str, ink: Ink) {
        let font = egui::FontId::proportional(size);
        let before = egui::Align2::RIGHT_CENTER;
        self.0.text(at(end), before, text, font, color(ink));
    }
    fn text_after(&mut self, start: Point, size: f32, text: &str, ink: Ink) {
        let font = egui::FontId::proportional(size);
        let after = egui::Align2::LEFT_CENTER;
        self.0.text(at(start), after, text, font, color(ink));
    }
    fn styled(&mut self, center: Point, style: Style, scale: f32, text: &str, ink: Ink) {
        let token = match style {
            Style::Display => Token::Display,
            Style::Title => Token::ScreenTitle,
            Style::Heading => Token::CardTitle,
            Style::Note => Token::Metadata,
            Style::Caption => Token::Caption,
        };
        let middle = egui::Align2::CENTER_CENTER;
        token.paint_scaled(&self.0, at(center), middle, text, color(ink), scale);
    }
    fn title(&mut self, center: Point, text: &str, ink: Ink) {
        self.styled(center, Style::Title, 1.0, text, ink);
    }
}

impl<'a> From<&'a mut egui::Ui> for Ui<'a> {
    fn from(ui: &'a mut egui::Ui) -> Self {
        Self(ui)
    }
}
