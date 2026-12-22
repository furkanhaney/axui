//! What is typed into a field: caret, selection, undo, clipboard and an input
//! method's unfinished words. The document, its layout and every movement in
//! it are `text::unicode`'s; this gives them the keys and the pointer, and
//! says what to draw.
use super::brush::Brush;
use super::core::{Heard, Id, Response, State, DOUBLE};
use super::input::{Button, Cursor, Press};
use super::raster::Mask;
use super::text::{Face, Text};
use crate::app::hosted::Key;
use crate::design::palette::{self, Color};
use crate::surface::{Point, Rect};
use crate::text::unicode::{Document, Layout, LayoutOptions, Motion, Presentation};
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

/// How a field shows and takes its words.
#[derive(Clone, Copy)]
pub struct Style<'a> {
    pub face: Face,
    pub presentation: Presentation,
    pub hint: &'a str,
    /// The hint stays while the empty field has the keyboard.
    pub hint_stays: bool,
    /// The most characters it takes.
    pub limit: Option<usize>,
}

/// What happened to a field this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Edited {
    pub changed: bool,
    pub submitted: bool,
    pub left: bool,
}

/// What a key did.
#[derive(PartialEq, Eq)]
enum Did {
    /// Nothing here: the page may still want it.
    Nothing,
    Edit,
    /// It ends the typing, and the page hears it too.
    Submit,
    /// It ends the typing.
    Leave,
}

/// The masks last drawn, and what they show.
struct Drawn {
    words: String,
    /// Which layout it was, and how often that has scrolled.
    layout: (u64, u64),
    chosen: Range<usize>,
    ground: Option<Rc<Mask>>,
    ink: Rc<Mask>,
}

/// A layout, and which fonts and options it was made with. The number tells
/// it from the ones before it.
struct Laid {
    fonts: u64,
    options: LayoutOptions,
    number: u64,
    layout: Layout,
}

/// What a field keeps from one frame to the next.
pub struct Editor {
    document: Document,
    laid: Option<Laid>,
    drawn: Option<Drawn>,
    /// Whether it had the keyboard the frame before.
    had: bool,
    /// The pointer is choosing words.
    choosing: bool,
    /// When a double click chose a word; a third click then chooses all.
    doubled: Option<f64>,
}

impl Editor {
    pub fn new(words: &str) -> Self {
        Self {
            document: Document::new(words),
            laid: None,
            drawn: None,
            had: false,
            choosing: false,
            doubled: None,
        }
    }

    /// Takes over words the page changed itself.
    fn agree(&mut self, words: &str) {
        if self.document.text() != words {
            let caret = self.document.caret();
            self.document = Document::new(words);
            self.document.set_caret(caret, false);
        }
    }

    /// The layout of what the field shows now.
    fn lay_out<'l>(
        laid: &'l mut Option<Laid>,
        text: &mut Text,
        words: &str,
        options: LayoutOptions,
    ) -> &'l mut Layout {
        let before = laid.take();
        let number = before.as_ref().map_or(0, |laid| laid.number);
        let same = before.filter(|laid| {
            laid.fonts == text.fonts() && laid.options == options && laid.layout.text() == words
        });
        let laid = laid.insert(same.unwrap_or_else(|| {
            let layout = text.editable(words, options);
            Laid {
                fonts: text.fonts(),
                options,
                number: number + 1,
                layout,
            }
        }));
        &mut laid.layout
    }
    fn layout(&mut self, text: &mut Text, options: LayoutOptions) -> &mut Layout {
        Self::lay_out(&mut self.laid, text, &self.document.display_text(), options)
    }

    /// Lets the pointer and the keyboard at `words`, which are drawn in
    /// `rect`. `id` names the field.
    pub fn update(
        &mut self,
        s: &mut State,
        id: Id,
        response: &Response,
        rect: Rect,
        style: &Style<'_>,
        words: &mut String,
    ) -> Edited {
        self.agree(words);
        let options = options(rect, style, s.scale);
        if response.hover.is_some() || self.choosing {
            s.out.cursor = Cursor::Text;
        }
        self.point(s, response, rect, options);
        let mut edited = Edited::default();
        if response.focused {
            edited.submitted = self.listen(s, id, options, style);
        } else {
            self.document.cancel_preedit();
        }
        if self.document.text() != words {
            self.document.text().clone_into(words);
            edited.changed = true;
            s.again(Duration::ZERO);
        }
        let has = s.has_focus(id);
        edited.left = self.had && !has;
        self.had = has;
        edited
    }

    fn point(&mut self, s: &mut State, response: &Response, rect: Rect, options: LayoutOptions) {
        let began = response.began;
        if let Some((Button::Primary, _)) = began {
            self.choosing = true;
        }
        self.choosing &= response.drag.is_some();
        let place = match (began, response.click) {
            (Some((_, at)), _) if self.choosing => at,
            (_, Some(at)) => at,
            _ => match response.drag.filter(|_| self.choosing) {
                Some(at) => at,
                None => return,
            },
        };
        self.document.cancel_preedit();
        let scale = s.scale;
        let x = (place.x - rect.x) * scale;
        let y = ((place.y - rect.y) * scale).clamp(0.0, options.height - 0.1);
        let Some(byte) = self.layout(&mut s.text, options).hit(x, y) else {
            return;
        };
        if response.click.is_none() {
            // The press puts the caret, and what follows chooses from there.
            let extends = began.is_none() || s.mods.shift;
            self.document.set_caret(byte, extends);
        } else if response.double {
            self.document.select_word(byte);
            self.doubled = Some(s.now);
        } else if self.doubled.take().is_some_and(|at| s.now - at < DOUBLE) {
            self.document.select_all();
        }
    }

    /// Takes what was typed. Answers whether that was Enter in a single line.
    fn listen(&mut self, s: &mut State, id: Id, options: LayoutOptions, style: &Style<'_>) -> bool {
        let mut submitted = false;
        // Whether the caret is to be brought into sight.
        let mut moved = false;
        let mut typed = String::new();
        let mut left = Vec::new();
        for event in std::mem::take(&mut s.heard) {
            let press = match event {
                _ if !s.has_focus(id) => {
                    left.push(event);
                    continue;
                }
                Heard::Text(c) => {
                    typed.push(c);
                    moved = true;
                    continue;
                }
                Heard::Key(press) => press,
            };
            if !s.preedit.is_empty() {
                // The input method has it, but for giving up on it.
                if press.key == Key::Escape {
                    s.preedit.clear();
                }
                continue;
            }
            // In the order they were typed.
            self.insert(&std::mem::take(&mut typed), style);
            match self.press(s, press, options, style) {
                Did::Nothing => left.push(event),
                Did::Edit => moved = true,
                Did::Submit => {
                    submitted = true;
                    left.push(event);
                    s.drop_focus();
                }
                Did::Leave => s.drop_focus(),
            }
        }
        s.heard = left;
        self.insert(&typed, style);
        if s.preedit.is_empty() {
            self.document.cancel_preedit();
        } else {
            let words = style.presentation.prepare_input(&s.preedit);
            self.document.set_preedit(&words);
        }
        moved |= !s.preedit.is_empty();
        if moved {
            let caret = self.document.display_caret();
            let moved = self.layout(&mut s.text, options);
            moved.reveal(s.text.system(), caret);
        }
        submitted
    }

    fn insert(&mut self, words: &str, style: &Style<'_>) {
        if words.is_empty() {
            return;
        }
        let words = style.presentation.prepare_input(words);
        let most = style.limit.map_or(usize::MAX, |limit| {
            let kept = self.document.text().chars().count();
            let gone = self.document.selected_text().chars().count();
            limit.saturating_sub(kept - gone)
        });
        let end = words.char_indices().nth(most).map_or(words.len(), |c| c.0);
        self.document.cancel_preedit();
        if end > 0 {
            self.document.insert(&words[..end]);
        }
    }

    fn press(
        &mut self,
        s: &mut State,
        press: Press,
        options: LayoutOptions,
        style: &Style<'_>,
    ) -> Did {
        let (key, mods) = (press.key, press.mods);
        let document = &mut self.document;
        let secret = style.presentation == Presentation::Password;
        let line = style.presentation != Presentation::Paragraphs;
        if mods.command {
            match key {
                Key::A => document.select_all(),
                Key::Z if mods.shift => {
                    document.redo();
                }
                Key::Z => {
                    document.undo();
                }
                Key::Y => {
                    document.redo();
                }
                Key::Home => document.set_caret(0, mods.shift),
                Key::End => document.set_caret(document.text().len(), mods.shift),
                Key::C | Key::X => {
                    // A secret can be cut, but nobody gets to read it.
                    if !secret && !document.selection().is_empty() {
                        s.clipboard.copy(document.selected_text().to_owned());
                    }
                    if key == Key::X {
                        document.insert("");
                    }
                }
                Key::V => {
                    let words = s.clipboard.paste();
                    self.insert(&words, style);
                }
                _ => return self.walk(s, press, options, secret, line),
            }
            return Did::Edit;
        }
        self.walk(s, press, options, secret, line)
    }

    /// The keys that move or delete, by a word with Ctrl or Alt.
    fn walk(
        &mut self,
        s: &mut State,
        press: Press,
        options: LayoutOptions,
        secret: bool,
        line: bool,
    ) -> Did {
        let (key, mods) = (press.key, press.mods);
        let word = mods.alt || (mods.command && !cfg!(target_os = "macos"));
        let motion = match key {
            Key::Enter if line => return Did::Submit,
            Key::Escape => return Did::Leave,
            // These do nothing in one line, so the page may use them.
            Key::ArrowUp | Key::ArrowDown | Key::PageUp | Key::PageDown if line => {
                return Did::Nothing;
            }
            Key::Enter => {
                self.document.insert("\n");
                return Did::Edit;
            }
            Key::Backspace | Key::Delete => {
                let forward = key == Key::Delete;
                if word {
                    self.document.delete_word(forward);
                } else {
                    self.document.delete(forward);
                }
                return Did::Edit;
            }
            // Where its words begin and end is the secret's own business.
            Key::ArrowLeft | Key::ArrowRight if word && secret => {
                self.document.move_word(key == Key::ArrowRight, mods.shift);
                return Did::Edit;
            }
            Key::ArrowLeft if word => Motion::LeftWord,
            Key::ArrowRight if word => Motion::RightWord,
            Key::ArrowLeft => Motion::Left,
            Key::ArrowRight => Motion::Right,
            Key::ArrowUp => Motion::Up,
            Key::ArrowDown => Motion::Down,
            Key::PageUp => Motion::PageUp,
            Key::PageDown => Motion::PageDown,
            Key::Home => Motion::Home,
            Key::End => Motion::End,
            _ => return Did::Nothing,
        };
        let words = self.document.display_text();
        let layout = Self::lay_out(&mut self.laid, &mut s.text, &words, options);
        self.document
            .navigate(layout, s.text.system(), motion, mods.shift);
        Did::Edit
    }

    /// Draws the words in `rect`.
    pub fn draw(&mut self, brush: &Brush<'_>, id: Id, rect: Rect, style: &Style<'_>) {
        let core = brush.core;
        let (has, scale) = core.with(|s| (s.has_focus(id), s.scale));
        let pal = palette::current();
        let shown = self.document.display_text();
        let mut options = options(rect, style, scale);
        let hint = shown.is_empty() && (style.hint_stays || !has);
        if hint {
            options.presentation = Presentation::SingleLine;
        }
        let words = if hint { style.hint } else { &shown };
        let caret = self.document.display_caret();
        core.with(|s| {
            let layout = Self::lay_out(&mut self.laid, &mut s.text, words, options);
            if has && style.presentation != Presentation::Paragraphs && !hint {
                layout.reveal(s.text.system(), caret);
            }
            if style.presentation == Presentation::Paragraphs && !hint {
                turn(s, layout, rect, brush.clip, options.height);
            }
        });
        let chosen = if self.document.composing() || hint {
            0..0
        } else {
            self.document.selection()
        };
        self.redraw(brush, chosen, words);
        let Some((laid, drawn)) = self.laid.as_ref().zip(self.drawn.as_ref()) else {
            return;
        };
        let corner = Point::new(rect.x, rect.y);
        // The words of a secret are nowhere in the picture's list either.
        let read: Rc<str> = match style.presentation {
            Presentation::Password if !hint => "\u{2022}".repeat(words.chars().count()).into(),
            _ => words.into(),
        };
        let inside = brush.within(rect);
        if let Some(ground) = &drawn.ground {
            inside.stamp(ground, corner, "".into(), pal.accent_soft);
        }
        let ink = if hint { pal.fg_faint } else { pal.fg };
        inside.stamp(&drawn.ink, corner, read, ink);
        if !has {
            return;
        }
        let place = |byte: usize| {
            let at = if hint {
                None
            } else {
                laid.layout.caret_rect(byte)
            };
            let [x, y, _, height] = at.unwrap_or([0.0, 0.0, 1.0, options.line_height]);
            Rect {
                x: rect.x + x / scale,
                y: rect.y + y / scale,
                width: 1.0 / scale,
                height: height / scale,
            }
        };
        let at = place(caret);
        if self.document.composing() {
            unfinished(&inside, place(self.document.selection().start), at, pal.fg);
        }
        // It may stand right after the last pixel of the words.
        brush.fill(at, 0.0, pal.fg);
        let secret = style.presentation == Presentation::Password;
        core.with(|s| s.out.typing = Some(Typing { id, at, secret }));
    }

    /// Makes the masks anew when they no longer show what the field does.
    fn redraw(&mut self, brush: &Brush<'_>, chosen: Range<usize>, words: &str) {
        let Some(laid) = &self.laid else { return };
        let layout = (laid.number, laid.layout.revision());
        let same = self.drawn.as_ref().is_some_and(|drawn| {
            drawn.layout == layout && drawn.chosen == chosen && drawn.words == words
        });
        if same {
            return;
        }
        let (ground, ink) = brush.core.with(|s| s.text.masks(&laid.layout, &chosen));
        self.drawn = Some(Drawn {
            words: words.to_owned(),
            layout,
            chosen,
            ground,
            ink,
        });
    }
}

/// The field being typed in, for the window to place an input method by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Typing {
    pub id: Id,
    /// Where the caret is.
    pub at: Rect,
    pub secret: bool,
}

/// Underlines what an input method has not finished, when it is on one line.
fn unfinished(brush: &Brush<'_>, from: Rect, to: Rect, ink: Color) {
    if from.y == to.y {
        let y = to.bottom() - 1.0;
        brush.line(Point::new(from.x, y), Point::new(to.x, y), 1.0, ink);
    }
}

/// Scrolls prose longer than its room; shorter leaves the wheel to the page.
fn turn(s: &mut State, layout: &mut Layout, rect: Rect, clip: Rect, height: f32) {
    let seen = super::brush::overlap(rect, clip);
    if s.wheel.1 == 0.0 || s.over(seen).is_none() {
        return;
    }
    if layout.total_size(s.text.system())[1] > height + 0.5 {
        let by = std::mem::take(&mut s.wheel.1);
        layout.scroll(s.text.system(), -by * s.scale);
    }
}

fn options(rect: Rect, style: &Style<'_>, scale: f32) -> LayoutOptions {
    let Face {
        weight,
        size,
        line,
        tracking,
        mono,
    } = style.face;
    LayoutOptions {
        width: (rect.width * scale).clamp(1.0, super::text::WIDEST),
        height: (rect.height * scale).clamp(1.0, super::text::TALLEST),
        font_size: size * scale,
        line_height: line.unwrap_or(size * 1.25) * scale,
        weight,
        tracking: tracking * scale,
        monospace: mono,
        wrap: style.presentation == Presentation::Paragraphs,
        presentation: style.presentation,
    }
}
