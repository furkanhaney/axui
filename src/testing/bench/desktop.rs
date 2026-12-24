//! The bench on the desktop's toolkit, and how any backend's description of
//! the page becomes [`Part`]s.
use super::{
    rect_of, Act, Did, Drawn, Driver, Guest, Kind, Layer, Mouse, Painted, Part, Picture, Seen,
    Values,
};
use crate::app::hosted::{App, Host, Hosted, Image, Key, Registration, Shortcut};
use crate::app::runtime::hosting::{HostContext, HostedApp};
use crate::app::runtime::{AppSpec, Harness, KitApp, Shelled};
use crate::components::menu::Item;
use crate::components::titlebar::Mark;
use crate::design::icons::{logical, Icon};
use crate::design::theme::Theme;
use crate::design::typography::Token;
use crate::surface::Rect;
use egui::accesskit::{Action, ActionRequest, Node, NodeId, Role, Toggled, TreeUpdate};
use std::any::Any;
use std::collections::BTreeMap;
use std::ffi::OsString;

struct Kept(Values);
impl eframe::Storage for Kept {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }
    fn flush(&mut self) {}
}

enum Window {
    Page(Box<dyn KitApp>),
    Barred(Box<Shelled>),
}
impl Window {
    fn page(&self) -> &dyn KitApp {
        match self {
            Self::Page(page) => &**page,
            Self::Barred(bar) => bar.page(),
        }
    }
    fn page_mut(&mut self) -> &mut dyn KitApp {
        match self {
            Self::Page(page) => &mut **page,
            Self::Barred(bar) => bar.page_mut(),
        }
    }
}

pub(super) struct Desktop {
    ctx: egui::Context,
    frame: eframe::Frame,
    window: Window,
    kept: Kept,
    guest: Guest,
    pointer: egui::Pos2,
    focused: bool,
    files_over: usize,
    fullscreen: bool,
}

/// How large a picture any graphics card of today takes, on a side.
const MOST_PIXELS: usize = 16_384;

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    // What a window gets before its app. The language stays the test's.
    crate::design::typography::install_fonts(&ctx);
    crate::design::theme::Theme::default().apply(&ctx);
    crate::components::scroll::install_style(&ctx);
    ctx
}

fn desktop(ctx: egui::Context, window: Window, kept: Kept) -> Desktop {
    Desktop {
        ctx,
        frame: eframe::Frame::_new_kittest(),
        window,
        kept,
        guest: Guest(()),
        pointer: egui::Pos2::ZERO,
        focused: true,
        files_over: 0,
        fullscreen: false,
    }
}

pub(super) fn start<A: App + 'static>(
    saved: Values,
    window: Option<AppSpec>,
    make: impl FnOnce(&Host<'_>) -> A,
) -> Desktop {
    let (ctx, kept) = (context(), Kept(saved));
    let creation = eframe::CreationContext::_new_kittest(ctx.clone());
    let context = HostContext {
        creation: &creation,
        storage: Some(&kept),
    };
    let spec = window.unwrap_or_default();
    let nothing = (Harness::default(), Vec::new());
    let app = Hosted::start(&context, &spec, nothing.0, nothing.1, |host, _, _| {
        make(host)
    });
    let page: Box<dyn KitApp> = Box::new(app);
    let window = match window {
        Some(spec) => Window::Barred(Box::new(Shelled::on_a_bench(&spec, page))),
        None => Window::Page(page),
    };
    desktop(ctx, window, kept)
}

pub(super) fn open(
    saved: Values,
    registration: Registration,
    harness: Harness,
    args: Vec<OsString>,
) -> Result<Desktop, String> {
    let (ctx, kept) = (context(), Kept(saved));
    let mut creation = eframe::CreationContext::_new_kittest(ctx.clone());
    creation.storage = Some(&kept);
    let guest = HostedApp::create(registration, &creation, harness, args)?;
    Ok(desktop(ctx, Window::Page(Box::new(guest)), kept))
}

impl Desktop {
    fn give(&mut self, act: Act, input: &mut egui::RawInput) {
        let modifiers = input.modifiers;
        let ask = |action, own| {
            egui::Event::AccessKitActionRequest(ActionRequest {
                action,
                target: NodeId(own),
                data: None,
            })
        };
        let event = match act {
            Act::Point(at) => {
                self.pointer = egui::pos2(at.x, at.y);
                egui::Event::PointerMoved(self.pointer)
            }
            Act::Leave => egui::Event::PointerGone,
            Act::Button(button, pressed) => egui::Event::PointerButton {
                pos: self.pointer,
                button: match button {
                    Mouse::Main => egui::PointerButton::Primary,
                    Mouse::Other => egui::PointerButton::Secondary,
                    Mouse::Middle => egui::PointerButton::Middle,
                    Mouse::Back => egui::PointerButton::Extra1,
                    Mouse::Forward => egui::PointerButton::Extra2,
                },
                pressed,
                modifiers,
            },
            Act::Finger(at, down) => {
                // A window tells of a finger, and of the pointer it stands for.
                self.pointer = egui::pos2(at.x, at.y);
                let pos = self.pointer;
                input.events.push(egui::Event::Touch {
                    device_id: egui::TouchDeviceId(0),
                    id: egui::TouchId(0),
                    phase: if down {
                        egui::TouchPhase::Start
                    } else {
                        egui::TouchPhase::End
                    },
                    pos,
                    force: None,
                });
                input.events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: down,
                    modifiers,
                });
                if down {
                    return;
                }
                egui::Event::PointerGone
            }
            Act::Wheel(x, y) => egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(x, y),
                modifiers,
            },
            Act::Key(key, pressed) => return self.strike(key, pressed, input),
            Act::Text(text) => egui::Event::Text(text),
            Act::Paste(text) => egui::Event::Paste(text),
            Act::Hold(held) => {
                input.modifiers = self::modifiers(held);
                return;
            }
            Act::Pinch(factor) => egui::Event::Zoom(factor),
            Act::Press(own) => ask(Action::Click, own),
            Act::Reveal(own) => ask(Action::ScrollIntoView, own),
            Act::Focus(own) => ask(Action::Focus, own),
            Act::Drop(files) => {
                let dropped = files.into_iter().map(|path| egui::DroppedFile {
                    path: Some(path),
                    ..Default::default()
                });
                input.dropped_files = dropped.collect();
                self.files_over = 0;
                input.hovered_files.clear();
                return;
            }
            Act::Over(count) => {
                self.files_over = count;
                input.hovered_files = vec![egui::HoveredFile::default(); count];
                return;
            }
            Act::Activate | Act::Deactivate => {
                self.focused = matches!(act, Act::Activate);
                input.focused = self.focused;
                egui::Event::WindowFocused(self.focused)
            }
            Act::Fullscreen(on) => {
                self.fullscreen = on;
                let root = input.viewports.entry(egui::ViewportId::ROOT).or_default();
                root.fullscreen = Some(on);
                return;
            }
            Act::AskToClose => {
                let root = input.viewports.entry(egui::ViewportId::ROOT).or_default();
                root.events.push(egui::ViewportEvent::Close);
                return;
            }
        };
        input.events.push(event);
    }

    /// A window gives copying and cutting as events of their own.
    fn strike(&self, key: Key, pressed: bool, input: &mut egui::RawInput) {
        let modifiers = input.modifiers;
        let whole = match key {
            Key::C if modifiers.command_only() => Some(egui::Event::Copy),
            Key::X if modifiers.command_only() => Some(egui::Event::Cut),
            _ => None,
        };
        if let Some(event) = whole {
            if pressed {
                input.events.push(event);
            }
            return;
        }
        let found = egui::Key::ALL.iter().find(|&&k| Key::from(k) == key);
        let key = *found.unwrap_or_else(|| panic!("no keyboard has {key:?}"));
        input.events.push(egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers,
        });
    }
}

fn modifiers(held: Shortcut) -> egui::Modifiers {
    use egui::Modifiers as M;
    match held {
        Shortcut::Plain => M::NONE,
        Shortcut::Shift => M::SHIFT,
        Shortcut::Alt => M::ALT,
        Shortcut::Command => M::COMMAND | M::CTRL,
        Shortcut::CommandShift => M::COMMAND | M::CTRL | M::SHIFT,
        Shortcut::CommandAlt => M::COMMAND | M::CTRL | M::ALT,
    }
}

fn screen(size: (f32, f32)) -> egui::Rect {
    egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size.0, size.1))
}

/// What leaves a page of this size, or is on top of something else.
pub(super) fn fit_faults(tree: &TreeUpdate, size: (f32, f32)) -> Vec<String> {
    use crate::testing::accessibility::{fits_screen_faults, text_fits_screen_faults};
    let mut faults = fits_screen_faults(tree, logical(screen(size)));
    faults.extend(text_fits_screen_faults(tree, logical(screen(size))));
    faults
}

impl Desktop {
    fn input(&self, size: (f32, f32), now: f64) -> egui::RawInput {
        let mut input = egui::RawInput {
            screen_rect: Some(screen(size)),
            time: Some(now),
            predicted_dt: 1.0 / 60.0,
            focused: self.focused,
            hovered_files: vec![egui::HoveredFile::default(); self.files_over],
            max_texture_side: Some(MOST_PIXELS),
            ..Default::default()
        };
        let root = input.viewports.entry(egui::ViewportId::ROOT).or_default();
        root.fullscreen = Some(self.fullscreen);
        input
    }
}

impl<A: 'static> Driver<A> for Desktop {
    fn frame(&mut self, acts: Vec<Act>, held: Shortcut, size: (f32, f32), now: f64) -> Seen {
        let mut input = self.input(size, now);
        input.modifiers = modifiers(held);
        let asked = acts.iter().any(|act| matches!(act, Act::AskToClose));
        for act in acts {
            self.give(act, &mut input);
        }
        let (window, frame) = (&mut self.window, &mut self.frame);
        let out = self.ctx.run(input, |ctx| match window {
            Window::Page(page) => page.update(ctx, frame),
            Window::Barred(bar) => eframe::App::update(&mut **bar, ctx, frame),
        });
        seen(&self.ctx, out, asked)
    }
    fn behind(&mut self, size: (f32, f32), now: f64) -> Seen {
        let input = self.input(size, now);
        let page = self.window.page_mut();
        let out = self.ctx.run(input, |ctx| page.background_tick(ctx));
        seen(&self.ctx, out, false)
    }
    fn in_front(&mut self) {
        self.window.page_mut().on_activate(&self.ctx);
    }
    fn exit(&mut self) {
        match &mut self.window {
            Window::Page(page) => page.on_exit(None),
            Window::Barred(bar) => eframe::App::on_exit(&mut **bar, None),
        }
    }
    fn wear(&mut self, theme: Theme) {
        theme.apply(&self.ctx);
    }
    fn app(&self) -> &A {
        let guest: &dyn Any = &self.guest;
        let held = self.window.page().held().unwrap_or(guest);
        held.downcast_ref().expect("the app it was started with")
    }
    fn app_mut(&mut self) -> &mut A {
        let guest: &mut dyn Any = &mut self.guest;
        let held = self.window.page_mut().held_mut().unwrap_or(guest);
        held.downcast_mut().expect("the app it was started with")
    }
    fn save(&mut self) -> Values {
        let mut kept = Kept(std::mem::take(&mut self.kept.0));
        self.window.page_mut().save(&mut kept);
        self.kept = kept;
        self.kept.0.clone()
    }
    fn menu(&mut self, id: &str) {
        self.window.page_mut().on_menu(id);
    }
    fn menus(&self) -> Vec<String> {
        let menus = self.window.page().menus();
        let items = menus.iter().flat_map(|menu| &menu.items);
        let named = items.filter_map(|item| match item {
            Item::Action { id, .. } | Item::Toggle { id, .. } => Some(id.to_string()),
            Item::Row(row) => Some(row.id.to_owned()),
            Item::Separator | Item::Heading(_) | Item::More(..) => None,
        });
        named.collect()
    }
    fn has_letter(&self, style: Token, letter: char) -> bool {
        let font = style.font_id();
        self.ctx.fonts_mut(|fonts| fonts.has_glyph(&font, letter))
    }
    fn font_families(&self) -> BTreeMap<String, Vec<String>> {
        let families = self
            .ctx
            .fonts_mut(|fonts| fonts.definitions().families.clone());
        let named = families.into_iter().map(|(family, fonts)| {
            let name = match family {
                egui::FontFamily::Proportional => "Proportional".to_owned(),
                egui::FontFamily::Monospace => "Monospace".to_owned(),
                egui::FontFamily::Name(name) => name.to_string(),
            };
            (name, fonts)
        });
        named.collect()
    }
    fn dirty(&self) -> bool {
        self.window.page().dirty()
    }
    fn mark(&self) -> Option<Icon> {
        match self.window.page().mark() {
            Mark::Icon(icon) => Some(icon),
            _ => None,
        }
    }
}

fn seen(ctx: &egui::Context, out: egui::FullOutput, asked: bool) -> Seen {
    let mut copied = None;
    let mut did = Vec::new();
    for command in out.platform_output.commands {
        did.push(match command {
            egui::OutputCommand::CopyText(text) => Did::Copied(text),
            egui::OutputCommand::CopyImage(image) => {
                let pixels = image.pixels.iter().flat_map(|p| p.to_srgba_unmultiplied());
                copied = Image::new(image.width(), image.height(), pixels.collect());
                Did::CopiedImage(image.width(), image.height())
            }
            egui::OutputCommand::OpenUrl(open) => Did::Opened(open.url),
        });
    }
    let root = out.viewport_output.get(&egui::ViewportId::ROOT);
    let mut stays = false;
    let mut closes = asked;
    for command in root.map_or(&[][..], |root| &root.commands) {
        match command {
            egui::ViewportCommand::Close => closes = true,
            egui::ViewportCommand::CancelClose => stays = true,
            egui::ViewportCommand::Fullscreen(on) => did.push(Did::Fullscreen(*on)),
            egui::ViewportCommand::StartDrag => did.push(Did::DraggedWindow),
            egui::ViewportCommand::Title(title) => did.push(Did::Titled(title.clone())),
            egui::ViewportCommand::Screenshot(_) => did.push(Did::AskedForPicture),
            _ => {}
        }
    }
    if stays {
        did.push(Did::StayedOpen);
    } else if closes {
        did.push(Did::Closed);
    }
    let (mut drawn, mut painted, mut layers) = (Vec::new(), Vec::new(), Vec::new());
    let mut pictures = Vec::new();
    for egui::epaint::ClippedShape { clip_rect, shape } in &out.shapes {
        words(shape, *clip_rect, &mut drawn);
        images(ctx, shape, *clip_rect, painted.len(), &mut pictures);
        boxes(shape, *clip_rect, &mut painted);
        cover(shape, *clip_rect, &mut layers);
    }
    let tree = out.platform_output.accesskit_update;
    Seen {
        parts: tree.as_ref().map(parts).unwrap_or_default(),
        drawn,
        painted,
        pictures,
        copied,
        layers,
        tree,
        did,
        again: root
            .map(|root| root.repaint_delay)
            .filter(|delay| *delay != std::time::Duration::MAX),
    }
}

fn place(r: egui::Rect) -> Rect {
    rect_of(r.min.x, r.min.y, r.width(), r.height())
}

fn boxes(shape: &egui::Shape, clip: egui::Rect, painted: &mut Vec<Painted>) {
    match shape {
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| boxes(shape, clip, painted)),
        egui::Shape::Rect(shape) if shape.brush.is_none() => {
            let ink = |color: egui::Color32| Some(color.to_srgba_unmultiplied());
            let filled = shape.fill != egui::Color32::TRANSPARENT;
            painted.push(Painted {
                rect: place(shape.rect),
                clip: place(clip),
                fill: ink(shape.fill).filter(|_| filled),
                line: ink(shape.stroke.color)
                    .filter(|_| !shape.stroke.is_empty())
                    .map(|color| (color, shape.stroke.width)),
            });
        }
        // The edge of a round one lies outside its radius. A disc without one
        // is a dot, as in a chart.
        egui::Shape::Circle(round) if !round.stroke.is_empty() => {
            let ink = |color: egui::Color32| Some(color.to_srgba_unmultiplied());
            let across = 2. * (round.radius + round.stroke.width);
            let whole = egui::Rect::from_center_size(round.center, egui::Vec2::splat(across));
            painted.push(Painted {
                rect: place(whole),
                clip: place(clip),
                fill: ink(round.fill).filter(|_| round.fill != egui::Color32::TRANSPARENT),
                line: ink(round.stroke.color).map(|color| (color, round.stroke.width)),
            });
        }
        _ => {}
    }
}

fn images(
    ctx: &egui::Context,
    shape: &egui::Shape,
    clip: egui::Rect,
    above: usize,
    found: &mut Vec<Picture>,
) {
    let (texture, rect) = match shape {
        egui::Shape::Vec(shapes) => {
            let each = shapes.iter();
            return each.for_each(|shape| images(ctx, shape, clip, above, found));
        }
        egui::Shape::Mesh(mesh) => (mesh.texture_id, mesh.calc_bounds()),
        egui::Shape::Rect(shape) if shape.brush.is_some() => (shape.fill_texture_id(), shape.rect),
        _ => return,
    };
    let textures = ctx.tex_manager();
    let textures = textures.read();
    let image = textures.meta(texture);
    if let Some(image) = image.filter(|image| image.name == "axui-image") {
        found.push(Picture {
            own: match texture {
                egui::TextureId::Managed(id) | egui::TextureId::User(id) => id,
            },
            rect: place(rect),
            clip: place(clip),
            crisp: image.options.magnification == egui::TextureFilter::Nearest,
            above,
        });
    }
}

fn cover(shape: &egui::Shape, clip: egui::Rect, layers: &mut Vec<Layer>) {
    if let egui::Shape::Vec(shapes) = shape {
        shapes.iter().for_each(|shape| cover(shape, clip, layers));
        return;
    }
    let visible = shape.visual_bounding_rect().intersect(clip);
    if visible.is_positive() {
        let clear = |shape: &egui::epaint::RectShape| shape.fill == egui::Color32::TRANSPARENT;
        layers.push(Layer {
            rect: place(visible),
            hollow: matches!(shape, egui::Shape::Rect(shape) if clear(shape)),
        });
    }
}

fn words(shape: &egui::Shape, clip: egui::Rect, drawn: &mut Vec<Drawn>) {
    match shape {
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| words(shape, clip, drawn)),
        egui::Shape::Text(text) => drawn.push(Drawn {
            words: text.galley.text().to_owned(),
            rect: place(text.visual_bounding_rect()),
            clip: place(clip),
        }),
        _ => {}
    }
}

/// What a screen reader hears, in the page's order.
pub(super) fn parts(tree: &TreeUpdate) -> Vec<Part> {
    let nodes: BTreeMap<NodeId, &Node> = tree.nodes.iter().map(|(id, node)| (*id, node)).collect();
    let mut found = Vec::new();
    let mut waiting = Vec::new();
    waiting.extend(tree.tree.as_ref().map(|tree| tree.root));
    let mut met = std::collections::BTreeSet::new();
    while let Some(id) = waiting.pop() {
        let Some(node) = nodes.get(&id).filter(|_| met.insert(id)) else {
            continue;
        };
        waiting.extend(node.children().iter().rev());
        if !node.is_hidden() {
            let mut part = part(id, node, &nodes, tree.focus);
            // The window has it when nothing on the page does.
            part.focused &= !matches!(node.role(), Role::Window);
            found.push(part);
        }
    }
    found
}

fn part(id: NodeId, node: &Node, nodes: &BTreeMap<NodeId, &Node>, focus: NodeId) -> Part {
    let kind = kind(node.role());
    let written = matches!(kind, Kind::Words | Kind::Heading);
    let owned = |words: Option<&str>| words.map(str::to_owned);
    let labels = || {
        let labels = node.labelled_by().iter().filter_map(|id| nodes.get(id));
        let words = labels.filter_map(|label| label.value().or(label.label()));
        words.collect::<Vec<_>>().join(" ")
    };
    let named_by_it = written && node.label().is_none();
    let name = match node.label() {
        Some(name) => name.to_owned(),
        None if written => node.value().unwrap_or_default().to_owned(),
        None => labels(),
    };
    let on = match node.toggled() {
        Some(is) => Some(is == Toggled::True),
        None => node.is_selected(),
    };
    let rect = node.bounds().map_or(rect_of(0.0, 0.0, 0.0, 0.0), |b| {
        let (width, height) = (b.x1 - b.x0, b.y1 - b.y0);
        rect_of(b.x0 as f32, b.y0 as f32, width as f32, height as f32)
    });
    Part {
        own: id.0,
        kind,
        name,
        value: owned(node.value()).filter(|_| !named_by_it),
        number: node.numeric_value(),
        about: owned(node.description()),
        keys: owned(node.keyboard_shortcut()),
        rect,
        on,
        open: node.is_expanded(),
        focused: id == focus,
        off: node.is_disabled(),
        modal: node.is_modal(),
        level: node.level(),
    }
}

fn kind(role: Role) -> Kind {
    match role {
        Role::Button | Role::DefaultButton | Role::DisclosureTriangle => Kind::Button,
        Role::RadioButton | Role::MenuItemRadio => Kind::Choice,
        Role::CheckBox | Role::Switch | Role::MenuItemCheckBox => Kind::Check,
        Role::Link => Kind::Link,
        Role::TextInput
        | Role::MultilineTextInput
        | Role::PasswordInput
        | Role::SearchInput
        | Role::Document => Kind::Field,
        Role::ComboBox | Role::EditableComboBox => Kind::Picker,
        Role::Slider | Role::ScrollBar | Role::Splitter => Kind::Slider,
        Role::SpinButton => Kind::Number,
        Role::Tab => Kind::Tab,
        Role::ListItem | Role::ListBoxOption | Role::TreeItem => Kind::Entry,
        Role::MenuItem => Kind::MenuItem,
        Role::Label | Role::Paragraph | Role::Status | Role::Alert => Kind::Words,
        Role::Heading => Kind::Heading,
        Role::Image => Kind::Image,
        Role::ProgressIndicator | Role::Meter => Kind::Meter,
        Role::Row => Kind::Row,
        Role::Cell | Role::ColumnHeader | Role::RowHeader => Kind::Cell,
        Role::Table | Role::Grid | Role::TreeGrid => Kind::Table,
        Role::Dialog | Role::AlertDialog => Kind::Dialog,
        _ => Kind::Other,
    }
}
