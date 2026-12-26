//! What is typed into a field: caret, selection, undo, clipboard and an input
//! method's unfinished words. The document, its layout and every movement in
//! it are `text::unicode`'s; this gives them the keys and the pointer, and
//! says what to draw.
use super::brush::Brush;
use super::colors;
use super::core::{Heard, Id, Response, State, DOUBLE};
use super::input::{Button, Cursor, Press};
use super::raster::Mask;
use super::said::Script;
use super::text::{Face, Text};
use crate::app::hosted::{Colours, Key};
use crate::design::palette::{self, Color};
use crate::surface::{Ink, Point, Rect};
use crate::text::unicode::{
    keys, wipe, Did, Document, EditKey, EditMods, Layout, LayoutOptions, Look, Presentation, Row,
};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// The most bytes of which all is told to who hears the page; of more only
/// what is around the sight, which the caret takes along.
const MOST_HEARD: usize = 200_000;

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
    /// Whether its lines are broken at its edge.
    pub wrap: bool,
    /// Whether Tab types one.
    pub tabs: bool,
    /// No copy of the words is kept between frames, so nothing can be undone.
    pub private: bool,
    /// The words can be chosen and copied, not changed.
    pub read_only: bool,
    /// What the letters are drawn in, where not all in one ink.
    pub colours: Option<Colours<'a>>,
}

/// What happened to a field this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Edited {
    pub changed: bool,
    pub submitted: bool,
    pub left: bool,
    pub focused: bool,
    /// Where the whole field stands, for one that says.
    pub rect: Rect,
}
impl Edited {
    pub fn on(self, rect: Rect) -> Self {
        Self { rect, ..self }
    }
}

/// The masks last drawn, and what they show.
struct Drawn {
    words: Arc<str>,
    /// Which layout it was, and how often that has scrolled.
    layout: (u64, u64),
    light: bool,
    chosen: Range<usize>,
    ground: Option<Arc<Mask>>,
    ink: Arc<Mask>,
}

/// A layout, and which fonts and options it was made with. The number tells
/// it from the ones before it.
struct Laid {
    fonts: u64,
    options: LayoutOptions,
    number: u64,
    layout: Layout,
    /// The inks its letters have now.
    tinted: Option<Vec<Look>>,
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
    /// It is kept while it is not on the page, and what the page puts in it
    /// can be undone.
    pub stays: bool,
    /// The caret is to be brought into sight.
    sought: bool,
    /// The caret and the anchor in bytes, and the same in characters: there
    /// may be many to count.
    counted: Option<((usize, usize), (usize, usize))>,
    /// Its rows, and what they were made of.
    heard: Option<(Spoken, Rc<Vec<Row>>)>,
}

/// The layout's number and revision, how many of its paragraphs are laid out,
/// and the pixels in a point.
type Spoken = (u64, u64, usize, f32);

impl Editor {
    pub fn new(words: &str) -> Self {
        Self {
            document: Document::new(words),
            laid: None,
            drawn: None,
            had: false,
            choosing: false,
            doubled: None,
            stays: false,
            sought: false,
            counted: None,
            heard: None,
        }
    }

    pub fn text(&self) -> &str {
        self.document.text()
    }

    /// Takes over words the page changed itself.
    pub fn agree(&mut self, words: &str) {
        if self.document.text() != words {
            let caret = self.document.caret();
            if self.stays {
                self.document.cancel_preedit();
                self.document.become_words(words);
            } else {
                self.document = Document::new(words);
            }
            self.document.set_caret(caret, false);
            self.counted = None;
        }
    }

    /// Leaves no copy of the words behind, only where the caret is.
    pub fn forget(&mut self) {
        self.document.forget();
        (self.laid, self.drawn, self.counted) = (None, None, None);
        self.heard = None;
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
        let fits = |laid: &Laid| laid.fonts == text.fonts() && laid.options == options;
        let kept = match before {
            Some(mut laid) if fits(&laid) => {
                if laid.layout.text() != words {
                    text.change(&mut laid.layout, words);
                    // Another system of fonts may have come in with them.
                    laid.fonts = text.fonts();
                    laid.tinted = None;
                }
                laid
            }
            before => {
                let mut layout = text.editable(words, options);
                if let Some(before) = before {
                    layout.keep_place(text.system(), &before.layout);
                }
                Laid {
                    fonts: text.fonts(),
                    options,
                    number: number + 1,
                    layout,
                    tinted: None,
                }
            }
        };
        &mut laid.insert(kept).layout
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
        if style.private {
            self.document.remember(words);
        } else {
            self.agree(words);
        }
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
        if let Some(asked) = s.asked_selection(id) {
            if style.private {
                self.layout(&mut s.text, options);
            }
            self.choose(asked);
        }
        if let Some((given, all)) = s.asked_words(id) {
            if all {
                self.document.select_all();
            }
            self.replace(&given, style);
        }
        if self.document.text() != words {
            if style.private {
                wipe(words);
            }
            self.document.text().clone_into(words);
            self.counted = None;
            edited.changed = true;
            s.again(Duration::ZERO);
        }
        let has = s.has_focus(id);
        edited.left = self.had && !has;
        edited.focused = has;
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
        if began.is_none() && response.click.is_none() && options.wrap | self.stays {
            self.drag_past(s, rect, place);
        }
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

    /// Scrolls while words are chosen past the edge.
    fn drag_past(&mut self, s: &mut State, rect: Rect, at: Point) {
        /// The most it goes in one frame.
        const STEP: f32 = 24.0;
        let past = |at: f32, from: f32, to: f32| (at - at.clamp(from, to)).clamp(-STEP, STEP);
        let by = [
            past(at.x, rect.x, rect.right()),
            past(at.y, rect.y, rect.bottom()),
        ];
        if by != [0.0; 2] && self.scroll_by(s, rect, by) {
            s.again(Duration::ZERO);
        }
    }
    /// Scrolls as far as there are words. Answers whether it did.
    fn scroll_by(&mut self, s: &mut State, rect: Rect, by: [f32; 2]) -> bool {
        let Some((size, at)) = self.reach(s.scale) else {
            return false;
        };
        let to = |at: f32, by: f32, size: f32, room: f32| {
            // It may be a little past the end, for a caret there.
            (at + by).clamp(0.0, (size - room).max(at))
        };
        let next = [
            to(at[0], by[0], size[0], rect.width),
            to(at[1], by[1], size[1], rect.height),
        ];
        let moves = next != at;
        if moves {
            self.scroll_to(s, next);
        }
        moves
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
                Heard::Text(_) if style.read_only => {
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
                Did::Leave => {
                    // The sheet that the field is in closes with it.
                    left.push(event);
                    s.drop_focus();
                }
            }
        }
        s.heard = left;
        self.insert(&typed, style);
        if s.preedit.is_empty() || style.read_only {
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

    /// Puts `words` in place of the chosen ones, also where they are none.
    fn replace(&mut self, words: &str, style: &Style<'_>) {
        if words.is_empty() && !style.read_only {
            self.document.insert("");
        }
        self.insert(words, style);
    }

    fn insert(&mut self, words: &str, style: &Style<'_>) {
        if words.is_empty() || style.read_only {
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
        let mods = press.mods;
        let document = &mut self.document;
        if mods.command {
            match press.key {
                Key::C | Key::X => {
                    // A secret can be cut, but nobody gets to read it.
                    let secret = style.presentation == Presentation::Password;
                    if !secret && !document.selection().is_empty() {
                        s.clipboard.copy(document.selected_text().to_owned());
                    }
                    if press.key == Key::X && !style.read_only {
                        document.insert("");
                    }
                    return Did::Edit;
                }
                Key::V => {
                    let words = s.clipboard.paste();
                    self.insert(&words, style);
                    return Did::Edit;
                }
                _ => {}
            }
        }
        let Some(key) = edit_key(press.key) else {
            return Did::Nothing;
        };
        if style.read_only && changes(key) {
            return Did::Nothing;
        }
        let held = EditMods {
            command: mods.command,
            shift: mods.shift,
            word: mods.alt || (mods.command && !cfg!(target_os = "macos")),
        };
        let laid = &mut self.laid;
        let navigate = |document: &mut Document, motion, extend| {
            let words = document.display_text();
            let layout = Self::lay_out(laid, &mut s.text, &words, options);
            document.navigate(layout, s.text.system(), motion, extend);
        };
        keys::press(
            document,
            key,
            held,
            style.presentation,
            style.tabs,
            navigate,
        )
    }

    /// Where the caret is and where the words it chose end, in characters.
    pub fn caret(&mut self) -> (usize, usize) {
        let document = &self.document;
        let (at, from) = (document.caret(), document.anchor());
        if let Some((known, counted)) = self.counted {
            if known == (at, from) {
                return counted;
            }
        }
        let count = |byte| document.text()[..byte].chars().count();
        let counted = (count(at), count(from));
        self.counted = Some(((at, from), counted));
        counted
    }
    /// Chooses the words between two characters and shows the second.
    pub fn select(&mut self, from: usize, at: usize) {
        let text = self.document.text();
        let byte = |n: usize| text.char_indices().nth(n).map_or(text.len(), |c| c.0);
        let (from, at) = (byte(from), byte(at));
        self.document.cancel_preedit();
        self.document.set_caret(from, false);
        self.document.set_caret(at, true);
        self.sought = true;
    }

    /// How large the words are, near enough, and how far they are scrolled,
    /// in points.
    pub fn reach(&self, scale: f32) -> Option<([f32; 2], [f32; 2])> {
        let Laid {
            layout, options, ..
        } = self.laid.as_ref()?;
        let letter = letter(options);
        let points = |size: [f32; 2]| size.map(|v| v / scale);
        Some((points(layout.extent(letter)), points(layout.offset(letter))))
    }
    /// What it shows, for who hears it, with its corner at that of `rect`. Call
    /// it once the words are drawn, and before they are forgotten.
    pub fn script(&mut self, rect: Rect, scale: f32) -> Script {
        // What an empty one shows is its hint, and no words of its own.
        let empty = self.document.display_text().is_empty();
        let laid = self.laid.as_ref().filter(|_| !empty);
        let Some(Laid {
            layout,
            options,
            number,
            ..
        }) = laid
        else {
            let row = Row::plain("", 0, [0.0, 0.0, 0.0, rect.height]);
            return Script {
                rows: Rc::new(vec![row]),
                corner: (rect.x, rect.y),
                chosen: Some((0, 0)),
                chooses: true,
            };
        };
        let letter = letter(options);
        let [across, down] = layout.offset(letter);
        let made_of = (*number, layout.revision(), layout.laid_out(), scale);
        let kept = self.heard.take().filter(|(of, _)| *of == made_of);
        let rows = kept.map_or_else(
            || {
                let rows = layout.rows(letter, MOST_HEARD).into_iter();
                Rc::new(rows.map(|row| row.in_points(scale)).collect())
            },
            |(_, rows)| rows,
        );
        self.heard = Some((made_of, rows.clone()));
        let shown = |byte| layout.shown(byte);
        let caret = shown(self.document.display_caret());
        // An input method's words replace the chosen ones.
        let from = if self.document.composing() {
            caret
        } else {
            shown(self.document.anchor())
        };
        Script {
            rows,
            corner: (rect.x - across / scale, rect.y - down / scale),
            chosen: Some((from, caret)),
            chooses: true,
        }
    }
    /// Chooses the words between two bytes of what it shows.
    fn choose(&mut self, (from, at): (usize, usize)) {
        let Some(laid) = &self.laid else { return };
        let (from, at) = (laid.layout.source(from), laid.layout.source(at));
        self.document.cancel_preedit();
        self.document.set_caret(from, false);
        self.document.set_caret(at, true);
        self.sought = true;
    }

    /// Scrolls to a place answered by [`Editor::reach`].
    pub fn scroll_to(&mut self, s: &mut State, to: [f32; 2]) {
        if let Some(Laid {
            layout, options, ..
        }) = &mut self.laid
        {
            let to = to.map(|v| v * s.scale);
            layout.go_to(s.text.system(), to, letter(options));
        }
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
        let inks = style.colours.filter(|_| !hint).map(|colours| {
            // The page's own, which may ask anything of it.
            looks(&colours(&shown), shown.len())
        });
        core.with(|s| {
            let layout = Self::lay_out(&mut self.laid, &mut s.text, words, options);
            let line = style.presentation != Presentation::Paragraphs;
            let sought = std::mem::take(&mut self.sought);
            if !hint && (sought || has && line) {
                layout.reveal(s.text.system(), caret);
            }
            if !line && !hint {
                self.turn(s, rect, brush.clip);
            }
            if let (Some(inks), Some(laid)) = (inks, &mut self.laid) {
                if laid.tinted.as_ref() != Some(&inks) {
                    laid.layout.tint(s.text.system(), &inks);
                    laid.tinted = Some(inks);
                }
            }
        });
        let chosen = if self.document.composing() || hint {
            0..0
        } else {
            self.document.selection()
        };
        let ink = if hint { pal.fg_faint } else { pal.fg };
        // The desktop weighs the letters of a whole document for the ground they
        // are on, as it does a label's, and those of a field for their own ink.
        let light = if style.tabs {
            pal.is_light
        } else {
            super::text::dark(ink)
        };
        self.redraw(brush, chosen, words, light);
        let Some((laid, drawn)) = self.laid.as_ref().zip(self.drawn.as_ref()) else {
            return;
        };
        let corner = Point::new(rect.x, rect.y);
        // The words of a secret are nowhere in the picture's list either.
        let read: Arc<str> = if style.private && !hint {
            "\u{2022}".repeat(words.chars().count()).into()
        } else {
            drawn.words.clone()
        };
        let inside = brush.within(rect);
        if let Some(ground) = &drawn.ground {
            inside.stamp(ground, corner, "".into(), pal.accent_soft);
        }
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
        let secret = style.private;
        if !style.read_only {
            core.with(|s| s.out.typing = Some(Typing { id, at, secret }));
        }
    }

    /// Takes what the wheel turned, where there is somewhere to go; the rest is
    /// the page's.
    fn turn(&mut self, s: &mut State, rect: Rect, clip: Rect) {
        let seen = super::brush::overlap(rect, clip);
        let (across, down) = s.wheel;
        if (across, down) == (0.0, 0.0) || s.over(seen).is_none() {
            return;
        }
        let long = self
            .reach(s.scale)
            .is_some_and(|(size, _)| size[1] > rect.height + 0.5);
        self.scroll_by(s, rect, [-across, -down]);
        if long {
            s.wheel.1 = 0.0;
        }
    }

    /// Makes the masks anew when they no longer show what the field does.
    fn redraw(&mut self, brush: &Brush<'_>, chosen: Range<usize>, words: &str, light: bool) {
        let Some(laid) = &self.laid else { return };
        let layout = (laid.number, laid.layout.revision());
        let inked = laid.tinted.is_some();
        let same = self.drawn.as_ref().is_some_and(|drawn| {
            drawn.layout == layout
                && drawn.light == light
                && drawn.chosen == chosen
                && *drawn.words == *words
        });
        if same {
            return;
        }
        let (ground, ink) = brush
            .core
            .with(|s| s.text.masks(&laid.layout, &chosen, light, inked));
        self.drawn = Some(Drawn {
            words: words.into(),
            layout,
            light,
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

/// How wide a letter is taken to be where none has been shaped yet: as wide as
/// one of the fixed-width face.
fn letter(options: &LayoutOptions) -> f32 {
    options.font_size * 0.6
}

/// The inks of a text `length` bytes long. What is past the last is plain.
fn looks(runs: &[(usize, Ink)], length: usize) -> Vec<Look> {
    let page = palette::current().bg;
    let rest = [(length, Ink::STRONG)];
    let mut to = 0;
    let runs = runs.iter().chain(&rest).map(|&(bytes, ink)| {
        to = length.min(to + bytes);
        let [r, g, b, _] = colors::paint(colors::over(page, ink));
        Look {
            to,
            ink: [r, g, b],
            strong: false,
            italic: false,
            mono: None,
        }
    });
    runs.collect()
}

/// Whether a key changes the words rather than moves in them.
fn changes(key: EditKey) -> bool {
    matches!(
        key,
        EditKey::Enter
            | EditKey::Tab
            | EditKey::Backspace
            | EditKey::Delete
            | EditKey::Y
            | EditKey::Z
    )
}

fn edit_key(key: Key) -> Option<EditKey> {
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
        height: (rect.height * scale).clamp(1.0, super::text::WIDEST),
        font_size: size * scale,
        line_height: line.unwrap_or(size * 1.25) * scale,
        weight,
        tracking: tracking * scale,
        monospace: mono,
        wrap: style.wrap,
        presentation: style.presentation,
    }
}
