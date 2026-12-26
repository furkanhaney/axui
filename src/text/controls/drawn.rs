//! What of `controls` is drawn with egui, for apps written to egui itself.
use super::*;
use crate::components::labels::A11y;
use crate::design::palette::Color32;
use crate::design::typography::Token;
use crate::text::unicode::press;
use crate::text::unicode::wipe;
use crate::text::unicode::Did;
use crate::text::unicode::Document;
use crate::text::unicode::EditKey;
use crate::text::unicode::EditMods;
use crate::text::unicode::Layout;
use crate::text::unicode::LayoutOptions;
use crate::text::unicode::Presentation;
use crate::text::unicode::TextSystem;
use egui::emath::GuiRounding as _;
use egui::{Event, Key, Pos2, Rect, Response, Sense, TextureHandle, Vec2};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::PoisonError;

pub(crate) fn set_fallback_fonts(ctx: &egui::Context, extra: Vec<Vec<u8>>) {
    ctx.data_mut(|data| {
        data.remove::<Arc<Mutex<TextSystem>>>(egui::Id::new("rasat-unicode-fonts"));
        data.insert_temp(egui::Id::new("axui-fallback-fonts"), Arc::new(extra));
    });
}

pub(super) fn system(ctx: &egui::Context) -> Arc<Mutex<TextSystem>> {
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

#[derive(Default)]
pub(super) struct Surface {
    pub(super) layout: Option<Layout>,
    pub(super) key: Option<(String, LayoutOptions, u64)>,
    pub(super) texture: Option<TextureHandle>,
    pub(super) painted: Option<PaintKey>,
    pub(super) full_size: Option<[f32; 2]>,
}
impl Surface {
    pub(super) fn layout(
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
pub(super) fn options(size: Vec2, token: Token, scale: f32, wrap: bool) -> LayoutOptions {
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
    let mut system = system.lock().unwrap_or_else(PoisonError::into_inner);
    let id = ui.next_auto_id().with("unicode-label");
    let surface = ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_insert_with(id, || Arc::new(Mutex::new(Surface::default())))
            .clone()
    });
    let mut surface = surface.lock().unwrap_or_else(PoisonError::into_inner);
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
                paint(&mut extra.lock().unwrap_or_else(PoisonError::into_inner));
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
pub(super) struct TextKey {
    pub(super) text: String,
    pub(super) token: Token,
    pub(super) scale: f32,
    pub(super) density: f32,
    pub(super) color: Color32,
    pub(super) wrap_width: Option<f32>,
    pub(super) max_rows: usize,
    /// Where each row stands in the wrapping width; it says nothing without one.
    pub(super) side: egui::Align,
}
pub(super) struct PaintedText {
    pub(super) texture: TextureHandle,
    pub(super) size: Vec2,
    pub(super) image_size: Vec2,
    pub(super) bytes: usize,
    pub(super) rows: usize,
    pub(super) shown: String,
    pub(super) truncated: bool,
    pub(super) clipped: bool,
}
#[derive(Clone, Default)]
pub(super) struct TextCache(std::collections::VecDeque<(TextKey, Arc<PaintedText>)>);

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
    pub(super) key: TextKey,
    pub(super) painted: Arc<PaintedText>,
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
        let mut system = system.lock().unwrap_or_else(PoisonError::into_inner);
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
#[cfg(feature = "app")]
pub(crate) fn edits(ctx: &egui::Context, id: egui::Id) -> bool {
    let key = id.with("unicode-editor");
    ctx.data(|d| d.get_temp::<Arc<Mutex<EditorState>>>(key).is_some())
        || egui::text_edit::TextEditState::load(ctx, id).is_some()
}

/// Chooses all the words of the field `id`, whichever of the two it is.
#[cfg(feature = "app")]
pub(crate) fn choose_all(ctx: &egui::Context, id: egui::Id, text: &str) {
    let key = id.with("unicode-editor");
    if let Some(state) = ctx.data(|d| d.get_temp::<Arc<Mutex<EditorState>>>(key)) {
        if let Ok(mut state) = state.lock() {
            state.document.select_all();
        }
        return;
    }
    let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    let ends = [0, text.chars().count()].map(egui::text::CCursor::new);
    let all = egui::text::CCursorRange::two(ends[0], ends[1]);
    state.cursor.set_char_range(Some(all));
    state.store(ctx, id);
}

pub(super) struct EditorState {
    pub(super) document: Document,
    pub(super) surface: Surface,
    pub(super) font_size: f32,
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

pub(super) fn line_with_style(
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

pub(super) fn editor_with_style(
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
    let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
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
    let mut system = system.lock().unwrap_or_else(PoisonError::into_inner);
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
                    } else {
                        key_action(
                            document,
                            surface,
                            &mut system,
                            opts,
                            (*key, capture_tab),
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

/// The key as `text::unicode` knows it, if it edits anything.
pub(super) fn edit_key(key: Key) -> Option<EditKey> {
    Some(match key {
        Key::A => EditKey::A,
        Key::Y => EditKey::Y,
        Key::Z => EditKey::Z,
        Key::Enter => EditKey::Enter,
        Key::Tab => EditKey::Tab,
        Key::Escape => EditKey::Escape,
        Key::Backspace => EditKey::Backspace,
        Key::Delete => EditKey::Delete,
        Key::ArrowLeft => EditKey::Left,
        Key::ArrowRight => EditKey::Right,
        Key::ArrowUp => EditKey::Up,
        Key::ArrowDown => EditKey::Down,
        Key::Home => EditKey::Home,
        Key::End => EditKey::End,
        Key::PageUp => EditKey::PageUp,
        Key::PageDown => EditKey::PageDown,
        _ => return None,
    })
}

/// Gives a key to the document. Answers whether it was used up.
pub(super) fn key_action(
    document: &mut Document,
    surface: &mut Surface,
    system: &mut TextSystem,
    opts: LayoutOptions,
    (key, tabs): (Key, bool),
    modifiers: egui::Modifiers,
    response: &Response,
) -> bool {
    let Some(key) = edit_key(key) else {
        return false;
    };
    let mods = EditMods {
        command: modifiers.command,
        shift: modifiers.shift,
        word: modifiers.ctrl || modifiers.alt,
    };
    let how = opts.presentation;
    let did = press(
        document,
        key,
        mods,
        how,
        tabs,
        |document, motion, extend| {
            let layout = surface.layout(system, document.text(), opts);
            document.navigate(layout, system, motion, extend);
        },
    );
    if matches!(did, Did::Submit | Did::Leave) {
        response.surrender_focus();
    }
    // The host's submit handler must still see Enter.
    matches!(did, Did::Edit | Did::Leave)
}

#[cfg(feature = "accesskit")]
pub(super) fn accessibility_input(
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
pub(super) fn accessibility_output(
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

#[derive(PartialEq)]
pub(super) struct PaintKey {
    pub(super) selection: std::ops::Range<usize>,
    pub(super) caret: Option<usize>,
    pub(super) ink: Color32,
    pub(super) highlight: Color32,
    pub(super) revision: u64,
}

pub(super) struct EditorStyle {
    pub(super) token: Token,
    pub(super) presentation: Presentation,
    pub(super) capture_tab: bool,
    /// Nothing of the text is kept between frames, nor any history to undo.
    pub(super) private: bool,
}
