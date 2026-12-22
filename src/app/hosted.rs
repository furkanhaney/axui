//! Axui-owned app interface for desktop pages. The bridge to KitApp lives here.
use crate::app::runtime::{self, Harness, KitApp};
use crate::components::{self, menu::Menu};
use crate::design::{palette, typography::Token};
use crate::surface::{Readout, Rect, Surface, Tile, Tone};
use egui::{WidgetInfo, WidgetType};

pub trait App {
    fn frame(&mut self, ctx: &Context<'_>);
    fn menus(&self) -> Vec<Menu<'_>> {
        Vec::new()
    }
    fn on_menu(&mut self, _id: &str) {}
}
struct Hosted<A>(A);
impl<A: App> eframe::App for Hosted<A> {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.0.frame(&Context(ctx));
    }
}
impl<A: App> KitApp for Hosted<A> {
    fn menus(&self) -> Vec<Menu<'_>> {
        self.0.menus()
    }
    fn on_menu(&mut self, id: &str) {
        self.0.on_menu(id);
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

pub struct Context<'a>(&'a egui::Context);
impl<'a> From<&'a egui::Context> for Context<'a> {
    fn from(ctx: &'a egui::Context) -> Self {
        Self(ctx)
    }
}
pub enum Shortcut {
    Command,
    CommandShift,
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
    N,
    W,
    Z,
    Y,
    F1,
    ArrowUp,
    ArrowDown,
    Other,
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
            K::N => Self::N,
            K::W => Self::W,
            K::Z => Self::Z,
            K::Y => Self::Y,
            K::F1 => Self::F1,
            K::ArrowUp => Self::ArrowUp,
            K::ArrowDown => Self::ArrowDown,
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

impl<'a> From<&'a mut egui::Ui> for Ui<'a> {
    fn from(ui: &'a mut egui::Ui) -> Self {
        Self(ui)
    }
}
