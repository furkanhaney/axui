//! egui host adapter. Text semantics and layout live in `text::unicode`.
use crate::{
    components::labels::A11y,
    design::typography::Token,
    text::unicode::{wipe, Document, Layout, LayoutOptions, Motion, Presentation, TextSystem},
};
use egui::emath::GuiRounding as _;
use egui::{Color32, Event, Key, Pos2, Rect, Response, Sense, TextureHandle, Vec2};
use std::sync::{Arc, Mutex};

fn bundled_fonts() -> Vec<Vec<u8>> {
    let fonts: Vec<Vec<u8>> = [
        include_bytes!(concat!(env!("OUT_DIR"), "/inter-regular")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/inter-medium")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/inter-semibold")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/inter-bold")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/jetbrains-mono-regular")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/noto-sans-devanagari")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/noto-sans-tamil")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/noto-sans-gurmukhi")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/noto-arabic")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/noto-hebrew")).as_slice(),
    ]
    .into_iter()
    .map(<[u8]>::to_vec)
    .collect();
    fonts
}

pub(crate) fn set_fallback_fonts(ctx: &egui::Context, extra: Vec<Vec<u8>>) {
    ctx.data_mut(|data| {
        data.remove::<Arc<Mutex<TextSystem>>>(egui::Id::new("rasat-unicode-fonts"));
        data.insert_temp(egui::Id::new("axui-fallback-fonts"), Arc::new(extra));
    });
}

fn system(ctx: &egui::Context) -> Arc<Mutex<TextSystem>> {
    ctx.data_mut(|data| {
        let extra = data
            .get_temp::<Arc<Vec<Vec<u8>>>>(egui::Id::new("axui-fallback-fonts"))
            .unwrap_or_default();
        data.get_temp_mut_or_insert_with(egui::Id::new("rasat-unicode-fonts"), || {
            let fonts = bundled_fonts().into_iter().chain(extra.iter().cloned());
            Arc::new(Mutex::new(TextSystem::new(fonts)))
        })
        .clone()
    })
}

#[derive(PartialEq)]
struct PaintKey {
    selection: std::ops::Range<usize>,
    caret: Option<usize>,
    ink: Color32,
    highlight: Color32,
    revision: u64,
}

#[derive(Default)]
struct Surface {
    layout: Option<Layout>,
    key: Option<(String, LayoutOptions, u64)>,
    texture: Option<TextureHandle>,
    painted: Option<PaintKey>,
    full_size: Option<[f32; 2]>,
}
impl Surface {
    fn layout(
        &mut self,
        system: &mut TextSystem,
        text: &str,
        options: LayoutOptions,
    ) -> &mut Layout {
        if self
            .key
            .as_ref()
            .is_none_or(|(old, old_options, generation)| {
                old != text || *old_options != options || *generation != system.generation()
            })
        {
            self.layout = Some(Layout::new(system, text, options));
            self.painted = None;
            self.full_size = None;
            self.key = Some((text.into(), options, system.generation()));
        }
        self.layout.as_mut().unwrap()
    }
    fn paint(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        system: &mut TextSystem,
        selection: std::ops::Range<usize>,
        caret: Option<usize>,
        ink: Color32,
    ) {
        let key = PaintKey {
            selection: selection.clone(),
            caret,
            ink,
            highlight: ui.visuals().selection.bg_fill,
            revision: self.layout.as_ref().unwrap().revision(),
        };
        if self.painted.as_ref() != Some(&key) {
            let raster = self.layout.as_ref().unwrap().raster(
                system,
                selection,
                caret,
                ink.to_srgba_unmultiplied(),
                ui.visuals().selection.bg_fill.to_srgba_unmultiplied(),
            );
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [raster.width, raster.height],
                &raster.pixels,
            );
            if let Some(texture) = &mut self.texture {
                texture.set(image, egui::TextureOptions::LINEAR);
            } else {
                self.texture = Some(ui.ctx().load_texture(
                    "Unicode text",
                    image,
                    egui::TextureOptions::LINEAR,
                ));
            }
            self.painted = Some(key);
        }
        ui.painter()
            .with_clip_rect(rect.intersect(ui.clip_rect()))
            .image(
                self.texture.as_ref().unwrap().id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
    }
}
fn options(size: Vec2, token: Token, scale: f32, wrap: bool) -> LayoutOptions {
    LayoutOptions {
        width: (size.x * scale).clamp(1.0, 4096.0),
        height: (size.y * scale).clamp(1.0, 2048.0),
        font_size: token.spec().size * scale,
        line_height: token.spec().line_height * scale,
        weight: token.spec().weight.value(),
        tracking: token.spec().tracking * scale,
        monospace: token == Token::Mono,
        wrap,
        presentation: Presentation::Paragraphs,
    }
}

/// Wrapped Unicode label using the same engine as [`editor`]. Original text is accessible.
pub fn label(ui: &mut egui::Ui, original: &str, token: Token) -> Response {
    let painted = crate::design::typography::veil(original.to_owned());
    let text = painted.as_str();
    let scale = ui.ctx().pixels_per_point();
    let system = system(ui.ctx());
    let mut system = system.lock().unwrap();
    let id = ui.next_auto_id().with("unicode-label");
    let surface = ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_insert_with(id, || Arc::new(Mutex::new(Surface::default())))
            .clone()
    });
    let mut surface = surface.lock().unwrap();
    let bounds = Vec2::new(
        ui.available_width().clamp(1.0, 4096.0 / scale),
        2048.0 / scale,
    );
    let opts = options(bounds, token, scale, true);
    surface.layout(&mut system, text, opts);
    let measured = if let Some(size) = surface.full_size {
        size
    } else {
        let size = surface.layout.as_mut().unwrap().total_size(&mut system);
        surface.full_size = Some(size);
        size
    };
    let size = Vec2::new(
        bounds.x,
        (measured[1] / scale).max(token.spec().line_height),
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let visible = rect.intersect(ui.clip_rect());
    if visible.is_positive() {
        let mut top = visible.top();
        let mut tile = 0;
        while top < visible.bottom() {
            let height = ((visible.bottom() - top) * scale).clamp(1.0, 2048.0);
            let offset = ((top - rect.top()) * scale).max(0.0);
            let paint_rect = Rect::from_min_size(
                Pos2::new(rect.left(), top),
                Vec2::new(rect.width(), height / scale),
            );
            let mut paint = |surface: &mut Surface| {
                surface
                    .layout(&mut system, text, opts)
                    .viewport(&mut system, height, offset);
                surface.paint(
                    ui,
                    paint_rect,
                    &mut system,
                    0..0,
                    None,
                    token.color(crate::design::palette::current()),
                );
            };
            if tile == 0 {
                paint(&mut surface);
            } else {
                // Each visible slice owns a texture: updating one shared texture
                // would make all queued meshes display the final slice.
                let extra = ui.ctx().data_mut(|data| {
                    data.get_temp_mut_or_insert_with(id.with(tile), || {
                        Arc::new(Mutex::new(Surface::default()))
                    })
                    .clone()
                });
                paint(&mut extra.lock().unwrap());
            }
            top += height / scale;
            tile += 1;
        }
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), original)
    });
    response
}

// Immutable painted labels share a bounded context cache rather than one
// per-position surface: moving a dial/readout must not allocate a new texture.
#[derive(Clone, PartialEq)]
struct TextKey {
    text: String,
    token: Token,
    scale: f32,
    density: f32,
    color: Color32,
    wrap_width: Option<f32>,
    max_rows: usize,
    /// Where each row stands in the wrapping width; it says nothing without one.
    side: egui::Align,
}
struct PaintedText {
    texture: TextureHandle,
    size: Vec2,
    image_size: Vec2,
    bytes: usize,
    rows: usize,
    shown: String,
    truncated: bool,
    clipped: bool,
}
#[derive(Clone, Default)]
struct TextCache(std::collections::VecDeque<(TextKey, Arc<PaintedText>)>);

/// Paint a token through the independent core. The returned bounds include ink
/// overhang and stay truthful even if an exceptionally large raster is capped.
pub(crate) fn paint_token(
    painter: &egui::Painter,
    pos: Pos2,
    anchor: egui::Align2,
    text: String,
    token: Token,
    color: Color32,
    scale: f32,
) -> Rect {
    if !scale.is_finite() || scale <= 0.0 {
        return Rect::from_min_size(pos, Vec2::ZERO);
    }
    let run = text_run(
        painter,
        text,
        token,
        color,
        scale,
        None,
        usize::MAX,
        egui::Align::Min,
    );
    let rect = anchor.anchor_size(pos, run.size());
    run.paint(painter, rect.min, color);
    rect
}

/// Measured, shaped text backed by the platform core. Measurement and pixels
/// share one immutable run; no egui font database or Galley is involved.
#[derive(Clone)]
pub struct TextRun {
    key: TextKey,
    painted: Arc<PaintedText>,
}
impl TextRun {
    pub fn size(&self) -> Vec2 {
        self.painted.size
    }
    pub fn text(&self) -> &str {
        &self.key.text
    }
    pub fn displayed_text(&self) -> &str {
        &self.painted.shown
    }
    pub fn row_count(&self) -> usize {
        self.painted.rows
    }
    pub fn truncated(&self) -> bool {
        self.painted.truncated
    }
    /// Whether the physical raster cap omitted ink.
    pub fn clipped(&self) -> bool {
        self.painted.clipped
    }
    pub fn paint(&self, painter: &egui::Painter, pos: Pos2, color: Color32) -> Rect {
        if color != self.key.color || painter.ctx().pixels_per_point() != self.key.density {
            return text_run(
                painter,
                self.key.text.clone(),
                self.key.token,
                color,
                self.key.scale,
                self.key.wrap_width,
                self.key.max_rows,
                self.key.side,
            )
            .paint(painter, pos, color);
        }
        // A picture between two pixels is blurred, and its letters look paler.
        let on_pixels = pos.round_to_pixels(self.key.density);
        painter.image(
            self.painted.texture.id(),
            Rect::from_min_size(on_pixels, self.painted.image_size),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        Rect::from_min_size(pos, self.size())
    }
}

pub(crate) fn text_run(
    painter: &egui::Painter,
    text: String,
    token: Token,
    color: Color32,
    scale: f32,
    wrap_width: Option<f32>,
    max_rows: usize,
    side: egui::Align,
) -> TextRun {
    let ctx = painter.ctx();
    let density = ctx.pixels_per_point();
    let key = TextKey {
        text,
        token,
        scale,
        density,
        color,
        wrap_width,
        max_rows,
        side,
    };
    let cache_id = egui::Id::new("rasat-unicode-painted-text");
    let cached = ctx.data_mut(|d| {
        let cache = d.get_temp_mut_or_default::<TextCache>(cache_id);
        let index = cache.0.iter().position(|(k, _)| k == &key)?;
        let item = cache.0.remove(index)?;
        let run = item.1.clone();
        cache.0.push_back(item);
        Some(run)
    });
    let run = cached.unwrap_or_else(|| {
        let system = system(ctx);
        let mut system = system.lock().unwrap();
        let mut opts = options(
            Vec2::new(4096.0 / density, 2048.0 / density),
            token,
            density * scale,
            wrap_width.is_some(),
        );
        opts.width = wrap_width.map_or(4096.0, |width| (width * density).clamp(1.0, 4096.0));
        opts.height = 2048.0;
        let (measure, truncated) = if wrap_width.is_some() {
            let fitted = Layout::fitted(&mut system, &key.text, opts, max_rows);
            (fitted.layout, fitted.truncated)
        } else {
            (Layout::new(&mut system, &key.text, opts), false)
        };
        let shown = measure.text().to_owned();
        let rows = measure.row_count();
        // Align within the original wrapping width. Reflowing at the measured
        // advance width would move trailing spaces and can introduce extra rows.
        let mut layout = measure;
        use crate::text::backend::Align;
        let wrapped = wrap_width.filter(|_| side != egui::Align::Min);
        layout.align(
            &mut system,
            match side {
                egui::Align::Center if wrapped.is_some() => Align::Center,
                egui::Align::Max if wrapped.is_some() => Align::Right,
                _ => Align::Left,
            },
        );
        let image = layout.text_image(&mut system, color.to_srgba_unmultiplied());
        let mut size = Vec2::new(
            image.bounds[2] - image.bounds[0],
            image.bounds[3] - image.bounds[1],
        ) / density;
        // Rows with a side of their own take the whole width.
        size.x = size.x.max(wrapped.unwrap_or(0.0));
        let image_size = Vec2::new(image.raster.width as f32, image.raster.height as f32) / density;
        let bytes = image.raster.pixels.len();
        let clipped = image.clipped;
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [image.raster.width, image.raster.height],
            &image.raster.pixels,
        );
        let run = Arc::new(PaintedText {
            texture: ctx.load_texture("Unicode painted text", image, egui::TextureOptions::LINEAR),
            size,
            image_size,
            bytes,
            rows,
            shown,
            truncated,
            clipped,
        });
        drop(system);
        ctx.data_mut(|d| {
            let cache = d.get_temp_mut_or_default::<TextCache>(cache_id);
            while !cache.0.is_empty()
                && (cache.0.len() >= 128
                    || cache.0.iter().map(|(_, r)| r.bytes).sum::<usize>() + bytes
                        > 16 * 1024 * 1024)
            {
                cache.0.pop_front();
            }
            if bytes <= 16 * 1024 * 1024 {
                cache.0.push_back((key.clone(), run.clone()));
            }
        });
        run
    });
    TextRun { key, painted: run }
}

/// Whether `id` is a text field, this module's or egui's own.
pub(crate) fn edits(ctx: &egui::Context, id: egui::Id) -> bool {
    let key = id.with("unicode-editor");
    ctx.data(|d| d.get_temp::<Arc<Mutex<EditorState>>>(key).is_some())
        || egui::text_edit::TextEditState::load(ctx, id).is_some()
}

struct EditorState {
    document: Document,
    surface: Surface,
    font_size: f32,
}

/// Resize only the text under the pointer with Ctrl+wheel (Command on macOS).
/// Call before the containing scroll area handles input. Ordinary scrolling is
/// untouched; sizing is view state and never edits the document or global zoom.
pub fn wheel_font_size(ui: &egui::Ui, rect: Rect, font_size: &mut f32) {
    if !ui.is_enabled() || !ui.rect_contains_pointer(rect.intersect(ui.clip_rect())) {
        return;
    }
    let delta = ui.input_mut(|input| {
        let mut delta = 0.0;
        input.events.retain(|event| {
            if let egui::Event::MouseWheel {
                delta: wheel,
                modifiers,
                ..
            } = event
            {
                if (modifiers.ctrl || modifiers.command) && wheel.y != 0.0 {
                    delta += wheel.y;
                    return false;
                }
            }
            true
        });
        if delta != 0.0 {
            input.raw_scroll_delta.y = 0.0;
            input.smooth_scroll_delta.y = 0.0;
        }
        delta
    });
    if delta != 0.0 {
        *font_size = (*font_size + delta.signum()).clamp(10.0, 32.0);
    }
}

struct EditorStyle {
    token: Token,
    presentation: Presentation,
    capture_tab: bool,
    /// Nothing of the text is kept between frames, nor any history to undo.
    private: bool,
}

/// A multiline prose editor. Text, clipboard and undo retain exact logical UTF-8.
pub fn editor(
    ui: &mut egui::Ui,
    text: &mut String,
    size: Vec2,
    token: Token,
    name: A11y<'_>,
    placeholder: &str,
) -> Response {
    editor_with_style(
        ui,
        text,
        size,
        name,
        placeholder,
        EditorStyle {
            token,
            presentation: Presentation::Paragraphs,
            capture_tab: false,
            private: false,
        },
    )
}

/// [`editor`] for body text, in which Tab may be typed.
pub(crate) fn prose_editor(
    ui: &mut egui::Ui,
    text: &mut String,
    size: Vec2,
    name: A11y<'_>,
    placeholder: &str,
    tabs: bool,
) -> Response {
    let style = EditorStyle {
        token: Token::Body,
        presentation: Presentation::Paragraphs,
        capture_tab: tabs,
        private: false,
    };
    editor_with_style(ui, text, size, name, placeholder, style)
}

/// Multiline source editing, including literal Tab and atomic Shift-Tab outdent.
pub fn code_editor(ui: &mut egui::Ui, text: &mut String, size: Vec2, name: A11y<'_>) -> Response {
    editor_with_style(
        ui,
        text,
        size,
        name,
        "",
        EditorStyle {
            token: Token::Mono,
            presentation: Presentation::Paragraphs,
            capture_tab: true,
            private: false,
        },
    )
}

/// Single-line field inside a caller-owned capsule. Existing source stays exact.
/// New hard separators become spaces; passwords paint one bullet per grapheme.
/// A password keeps no copy of its text between frames, so it cannot be undone.
pub fn single_line(
    ui: &mut egui::Ui,
    text: &mut String,
    rect: Rect,
    token: Token,
    name: A11y<'_>,
    placeholder: &str,
    password: bool,
) -> Response {
    let presentation = if password {
        Presentation::Password
    } else {
        Presentation::SingleLine
    };
    let style = EditorStyle {
        token,
        presentation,
        capture_tab: false,
        private: password,
    };
    line_with_style(ui, text, rect, name, placeholder, style)
}

/// [`single_line`] for a secret that is shown as it is.
pub(crate) fn revealed_line(
    ui: &mut egui::Ui,
    text: &mut String,
    rect: Rect,
    token: Token,
    name: A11y<'_>,
    placeholder: &str,
) -> Response {
    let style = EditorStyle {
        token,
        presentation: Presentation::SingleLine,
        capture_tab: false,
        private: true,
    };
    line_with_style(ui, text, rect, name, placeholder, style)
}

fn line_with_style(
    ui: &mut egui::Ui,
    text: &mut String,
    rect: Rect,
    name: A11y<'_>,
    placeholder: &str,
    style: EditorStyle,
) -> Response {
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| editor_with_style(ui, text, rect.size(), name, placeholder, style),
    )
    .inner
}

fn editor_with_style(
    ui: &mut egui::Ui,
    text: &mut String,
    size: Vec2,
    name: A11y<'_>,
    placeholder: &str,
    style: EditorStyle,
) -> Response {
    let EditorStyle {
        token,
        presentation,
        capture_tab,
        private,
    } = style;
    let scale = ui.ctx().pixels_per_point();
    let size = Vec2::new(
        size.x.clamp(1.0, 4096.0 / scale),
        size.y.clamp(1.0, 2048.0 / scale),
    );
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let single_line = presentation != Presentation::Paragraphs;
    let password = presentation == Presentation::Password;
    let paint_rect = if single_line {
        Rect::from_center_size(
            rect.center(),
            Vec2::new(rect.width(), token.spec().line_height.min(rect.height())),
        )
    } else {
        rect
    };
    let state = ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_insert_with(response.id.with("unicode-editor"), || {
            Arc::new(Mutex::new(EditorState {
                document: Document::new(text.clone()),
                surface: Surface::default(),
                font_size: token.spec().size,
            }))
        })
        .clone()
    });
    let mut state = state.lock().unwrap();
    if private {
        state.document.remember(text);
    } else if state.document.text() != text {
        state.document = Document::new(text.clone());
    }
    let EditorState {
        document,
        surface,
        font_size,
    } = &mut *state;
    if !single_line {
        wheel_font_size(ui, rect, font_size);
    }
    #[cfg(feature = "accesskit")]
    if ui.is_enabled() {
        accessibility_input(ui, response.id, document, presentation);
    }
    let system = system(ui.ctx());
    let mut system = system.lock().unwrap();
    let mut opts = options(paint_rect.size(), token, scale, !single_line);
    if !single_line {
        let zoom = *font_size / token.spec().size;
        opts.font_size *= zoom;
        opts.line_height *= zoom;
    }
    opts.presentation = presentation;
    if response.clicked() || response.drag_started() {
        document.cancel_preedit();
    }
    let layout = surface.layout(&mut system, &document.display_text(), opts);
    if response.clicked() || response.drag_started() {
        response.request_focus();
        document.cancel_preedit();
        if let Some(pos) = response.interact_pointer_pos() {
            if let Some(byte) = layout.hit(
                (pos.x - paint_rect.min.x) * scale,
                ((pos.y - paint_rect.min.y) * scale).clamp(0.0, opts.height - 0.1),
            ) {
                document.set_caret(byte, ui.input(|i| i.modifiers.shift));
                if response.double_clicked() {
                    document.select_word(byte);
                }
                if response.triple_clicked() {
                    document.select_all();
                }
            }
        }
    }
    if response.dragged() {
        if let Some(pos) = response.interact_pointer_pos() {
            if let Some(byte) = layout.hit(
                (pos.x - paint_rect.min.x) * scale,
                ((pos.y - paint_rect.min.y) * scale).clamp(0.0, opts.height - 0.1),
            ) {
                document.set_caret(byte, true);
            }
        }
    }
    let mut reveal = false;
    if response.has_focus() && ui.is_enabled() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                response.id,
                egui::EventFilter {
                    tab: capture_tab,
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            );
        });
        let events = ui.input(|i| i.events.clone());
        for event in events {
            if !response.has_focus() {
                break;
            }
            let consumed = match &event {
                Event::Copy => {
                    if !password && !document.selection().is_empty() {
                        ui.ctx().copy_text(document.selected_text().into());
                    }
                    true
                }
                Event::Cut if !document.composing() => {
                    if !password {
                        ui.ctx().copy_text(document.selected_text().into());
                    }
                    document.insert("");
                    reveal = true;
                    true
                }
                Event::Paste(value) | Event::Text(value) if !document.composing() => {
                    document.insert(&presentation.prepare_input(value));
                    reveal = true;
                    true
                }
                Event::Ime(ime) => {
                    match ime {
                        egui::ImeEvent::Enabled => document.set_preedit(""),
                        egui::ImeEvent::Preedit(s) => {
                            document.set_preedit(&presentation.prepare_input(s));
                        }
                        egui::ImeEvent::Commit(s) => {
                            document.commit_preedit(&presentation.prepare_input(s));
                        }
                        egui::ImeEvent::Disabled => document.cancel_preedit(),
                    }
                    reveal = true;
                    true
                }
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    let result = if document.composing() {
                        if *key == Key::Escape {
                            document.cancel_preedit();
                        }
                        true
                    } else if capture_tab && *key == Key::Tab {
                        if modifiers.shift {
                            document.unindent();
                        } else {
                            document.insert("\t");
                        }
                        true
                    } else {
                        key_action(
                            document,
                            surface,
                            &mut system,
                            opts,
                            *key,
                            *modifiers,
                            &response,
                        )
                    };
                    reveal |= result;
                    result
                }
                _ => false,
            };
            if consumed {
                ui.input_mut(|i| {
                    if let Some(index) = i.events.iter().position(|e| *e == event) {
                        i.events.remove(index);
                    }
                });
            }
        }
    } else {
        document.cancel_preedit();
    }
    if document.text() != text {
        if private {
            wipe(text);
        }
        *text = document.text().into();
        response.mark_changed();
    }
    let display = document.display_text();
    let is_placeholder = display.is_empty() && !response.has_focus();
    let layout = surface.layout(
        &mut system,
        if is_placeholder {
            placeholder
        } else {
            &display
        },
        if is_placeholder {
            LayoutOptions {
                presentation: Presentation::SingleLine,
                ..opts
            }
        } else {
            opts
        },
    );
    if reveal || (single_line && response.has_focus()) {
        layout.reveal(&mut system, document.display_caret());
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
        let delta = ui.input(|i| i.smooth_scroll_delta.y);
        if !single_line && delta != 0.0 {
            layout.scroll(&mut system, -delta * scale);
            ui.input_mut(|i| i.smooth_scroll_delta.y = 0.0);
        }
    }
    if response.has_focus() {
        let caret = layout.caret_rect(document.display_caret()).unwrap_or([
            0.0,
            0.0,
            1.0,
            opts.line_height,
        ]);
        let cursor_rect = Rect::from_min_size(
            paint_rect.min + Vec2::new(caret[0], caret[1]) / scale,
            Vec2::new(caret[2], caret[3]) / scale,
        );
        ui.output_mut(|o| {
            o.ime = Some(egui::output::IMEOutput { rect, cursor_rect });
            o.mutable_text_under_cursor = true;
        });
    }
    let ink = if is_placeholder {
        crate::design::palette::current().fg_faint
    } else {
        crate::design::palette::current().fg
    };
    surface.paint(
        ui,
        paint_rect,
        &mut system,
        if document.composing() {
            0..0
        } else {
            document.selection()
        },
        response.has_focus().then_some(document.display_caret()),
        ink,
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, ui.is_enabled(), name.0)
    });
    #[cfg(feature = "accesskit")]
    accessibility_output(ui, &response, document, presentation);
    if private {
        document.forget();
        *surface = Surface::default();
    }
    response
}

fn key_action(
    document: &mut Document,
    surface: &mut Surface,
    system: &mut TextSystem,
    opts: LayoutOptions,
    key: Key,
    modifiers: egui::Modifiers,
    response: &Response,
) -> bool {
    if modifiers.command {
        match key {
            Key::A => {
                document.select_all();
                return true;
            }
            Key::Z => {
                if modifiers.shift {
                    document.redo();
                } else {
                    document.undo();
                }
                return true;
            }
            Key::Y => {
                document.redo();
                return true;
            }
            Key::Home => {
                document.set_caret(0, modifiers.shift);
                return true;
            }
            Key::End => {
                document.set_caret(document.text().len(), modifiers.shift);
                return true;
            }
            _ => (),
        }
    }
    let single_line = opts.presentation != Presentation::Paragraphs;
    if single_line && key == Key::Enter {
        response.surrender_focus();
        return false; // The host's submit handler must still see Enter.
    }
    if single_line
        && matches!(
            key,
            Key::ArrowUp | Key::ArrowDown | Key::PageUp | Key::PageDown
        )
    {
        return false;
    }
    let word = modifiers.ctrl || modifiers.alt;
    let motion = match key {
        Key::ArrowLeft => Some(if word { Motion::LeftWord } else { Motion::Left }),
        Key::ArrowRight => Some(if word {
            Motion::RightWord
        } else {
            Motion::Right
        }),
        Key::ArrowUp => Some(Motion::Up),
        Key::ArrowDown => Some(Motion::Down),
        Key::Home => Some(Motion::Home),
        Key::End => Some(Motion::End),
        Key::PageUp => Some(Motion::PageUp),
        Key::PageDown => Some(Motion::PageDown),
        _ => None,
    };
    if let Some(motion) = motion {
        if opts.presentation == Presentation::Password
            && word
            && matches!(key, Key::ArrowLeft | Key::ArrowRight)
        {
            document.move_word(key == Key::ArrowRight, modifiers.shift);
            return true;
        }
        let layout = surface.layout(system, document.text(), opts);
        document.navigate(layout, system, motion, modifiers.shift);
        return true;
    }
    match key {
        Key::Backspace if word => document.delete_word(false),
        Key::Delete if word => document.delete_word(true),
        Key::Backspace => document.delete(false),
        Key::Delete => document.delete(true),
        Key::Enter => document.insert("\n"),
        Key::Escape => response.surrender_focus(),
        _ => return false,
    }
    true
}

#[cfg(feature = "accesskit")]
fn accessibility_input(
    ui: &egui::Ui,
    id: egui::Id,
    document: &mut Document,
    presentation: Presentation,
) {
    use egui::accesskit::{Action, ActionData};
    let replacement = ui.input(|i| {
        i.accesskit_action_requests(id, Action::SetValue)
            .find_map(|r| match &r.data {
                Some(ActionData::Value(s)) => Some(s.clone()),
                _ => None,
            })
    });
    if let Some(value) = replacement {
        document.cancel_preedit();
        document.select_all();
        document.insert(&presentation.prepare_input(&value));
    }
    let selection = ui.input(|i| {
        i.accesskit_action_requests(id, Action::SetTextSelection)
            .find_map(|r| match &r.data {
                Some(ActionData::SetTextSelection(s)) => Some(*s),
                _ => None,
            })
    });
    if let Some(selection) = selection {
        let child = egui::accesskit::NodeId(egui::Id::new(id.with("unicode-content")).value());
        if selection.anchor.node == child && selection.focus.node == child {
            let byte = |character: usize| {
                if presentation == Presentation::Password {
                    return crate::text::unicode::graphemes(document.text())
                        .nth(character)
                        .map_or(document.text().len(), |r| r.start);
                }
                document
                    .text()
                    .char_indices()
                    .nth(character)
                    .map_or(document.text().len(), |(i, _)| i)
            };
            let anchor = byte(selection.anchor.character_index);
            let focus = byte(selection.focus.character_index);
            document.set_caret(anchor, false);
            document.set_caret(focus, true);
        }
    }
}

#[cfg(feature = "accesskit")]
fn accessibility_output(
    ui: &mut egui::Ui,
    response: &Response,
    document: &Document,
    presentation: Presentation,
) {
    use egui::accesskit::{Action, Role, TextPosition, TextSelection};
    let password = presentation == Presentation::Password;
    let accessible_text = if password {
        "•".repeat(crate::text::unicode::graphemes(document.text()).count())
    } else {
        document.text().to_owned()
    };
    let child_ui = ui.new_child(
        egui::UiBuilder::new()
            .id(response.id.with("unicode-content"))
            .max_rect(response.rect)
            .accessibility_parent(response.id),
    );
    let child = child_ui.id();
    ui.ctx().accesskit_node_builder(child, |node| {
        node.set_role(Role::TextRun);
        node.set_value(accessible_text.as_str());
        node.set_character_lengths(
            accessible_text
                .chars()
                .map(|c| c.len_utf8() as u8)
                .collect::<Vec<_>>(),
        );
        node.set_bounds(egui::accesskit::Rect {
            x0: response.rect.min.x.into(),
            y0: response.rect.min.y.into(),
            x1: response.rect.max.x.into(),
            y1: response.rect.max.y.into(),
        });
    });
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(match presentation {
            Presentation::Paragraphs => Role::MultilineTextInput,
            Presentation::SingleLine => Role::TextInput,
            Presentation::Password => Role::PasswordInput,
        });
        if ui.is_enabled() {
            node.add_action(Action::SetValue);
        }
        node.set_value(accessible_text.as_str());
        node.add_action(Action::SetTextSelection);
        let position = |byte| TextPosition {
            node: egui::accesskit::NodeId(child.value()),
            character_index: if password {
                crate::text::unicode::graphemes(&document.text()[..byte]).count()
            } else {
                document.text()[..byte].chars().count()
            },
        };
        node.set_text_selection(TextSelection {
            anchor: position(document.anchor()),
            focus: position(document.caret()),
        });
    });
}

#[cfg(test)]
mod zoom_tests {
    use super::*;

    /// A password can be typed over several frames, with the caret kept, while
    /// neither its text nor a history of it stays behind; other text undoes.
    #[test]
    fn a_password_leaves_no_copy_between_frames() {
        for private in [true, false] {
            let ctx = egui::Context::default();
            crate::design::typography::install_fonts(&ctx);
            let mut text = String::new();
            let mut id = None;
            let mut frame = |events: Vec<Event>| {
                let input = egui::RawInput {
                    events,
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let rect =
                            Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(200.0, 30.0));
                        let name = A11y("Secret");
                        let r = single_line(ui, &mut text, rect, Token::Body, name, "", private);
                        r.request_focus();
                        id = Some(r.id);
                    });
                });
                text.clone()
            };
            let press = |key, modifiers| Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            };
            frame(Vec::new());
            frame(vec![Event::Text("hut".into())]);
            frame(vec![press(Key::ArrowLeft, egui::Modifiers::NONE)]);
            assert_eq!(frame(vec![Event::Text("n".into())]), "hunt");
            let undone = frame(vec![press(Key::Z, egui::Modifiers::COMMAND)]);
            assert_eq!(undone, if private { "hunt" } else { "hut" });
            let key = id.unwrap().with("unicode-editor");
            let state = ctx.data(|d| d.get_temp::<Arc<Mutex<EditorState>>>(key));
            let state = state.unwrap();
            let kept = state.lock().unwrap().document.clone();
            assert_eq!(kept.text().is_empty(), private);
            assert_eq!(format!("{kept:?}").contains("hu"), !private);
        }
    }

    #[test]
    fn replacing_fallback_fonts_invalidates_cached_layouts() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let original = system(&ctx);
        let mut surface = Surface::default();
        let opts = options(Vec2::new(200.0, 100.0), Token::Body, 1.0, true);
        surface.layout(&mut original.lock().unwrap(), "hello", opts);
        let first_generation = surface.key.as_ref().unwrap().2;
        crate::design::typography::install_fonts_with_fallbacks(
            &ctx,
            [include_bytes!(concat!(env!("OUT_DIR"), "/inter-regular")).to_vec()],
        );
        let replacement = system(&ctx);
        assert!(!Arc::ptr_eq(&original, &replacement));
        surface.layout(&mut replacement.lock().unwrap(), "hello", opts);
        assert_ne!(surface.key.as_ref().unwrap().2, first_generation);
    }

    #[test]
    fn wheel_resizes_only_hovered_multiline_and_preserves_document() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut text = "first\nsecond".to_owned();
        let mut other = text.clone();
        let mut field = "single".to_owned();
        let mut rects = [Rect::NOTHING; 3];
        let mut sizes = [0.0; 3];
        let mut frame = |pointer, delta, modifiers| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 500.0))),
                    modifiers,
                    events: vec![
                        egui::Event::PointerMoved(pointer),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Line,
                            delta: Vec2::new(0.0, delta),
                            modifiers,
                        },
                    ],
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let a = editor(
                            ui,
                            &mut text,
                            Vec2::new(400.0, 100.0),
                            Token::Body,
                            A11y("A"),
                            "",
                        );
                        let b = code_editor(ui, &mut other, Vec2::new(400.0, 100.0), A11y("B"));
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::new(400.0, 40.0), Sense::hover());
                        let c =
                            single_line(ui, &mut field, rect, Token::Body, A11y("C"), "", false);
                        for (i, response) in [a, b, c].iter().enumerate() {
                            rects[i] = response.rect;
                            sizes[i] = ctx.data(|d| {
                                d.get_temp::<Arc<Mutex<EditorState>>>(
                                    response.id.with("unicode-editor"),
                                )
                                .unwrap()
                                .lock()
                                .unwrap()
                                .font_size
                            });
                        }
                    });
                },
            );
            (rects, sizes)
        };
        let (rects, initial) = frame(Pos2::ZERO, 0.0, egui::Modifiers::NONE);
        let (_, enlarged) = frame(rects[0].center(), 1.0, egui::Modifiers::CTRL);
        assert_eq!(enlarged, [initial[0] + 1.0, initial[1], initial[2]]);
        let (_, restored) = frame(rects[0].center(), -1.0, egui::Modifiers::CTRL);
        assert_eq!(restored, initial);
        assert_eq!(
            frame(rects[0].center(), 1.0, egui::Modifiers::NONE).1,
            initial
        );
        assert_eq!(
            frame(rects[2].center(), 1.0, egui::Modifiers::CTRL).1,
            initial
        );
        assert_eq!(
            frame(rects[1].center(), 1.0, egui::Modifiers::CTRL).1,
            [initial[0], initial[1] + 1.0, initial[2]]
        );
        for _ in 0..50 {
            frame(rects[0].center(), 1.0, egui::Modifiers::CTRL);
        }
        assert_eq!(
            frame(rects[0].center(), 1.0, egui::Modifiers::CTRL).1[0],
            32.0
        );
        for _ in 0..50 {
            frame(rects[0].center(), -1.0, egui::Modifiers::CTRL);
        }
        assert_eq!(
            frame(rects[0].center(), -1.0, egui::Modifiers::CTRL).1[0],
            10.0
        );
        assert_eq!(text, "first\nsecond");
        assert_eq!(other, text);
        assert_eq!(field, "single");
        assert_eq!(ctx.zoom_factor(), 1.0);
    }
}
