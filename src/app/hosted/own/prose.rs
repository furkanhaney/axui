//! Reading text of several inks, with links, that can be selected: one layout
//! for all of it, drawn in slabs as they come into sight, so its length does
//! not matter.
use super::brush::overlap;
use super::controls::focus_ring;
use super::core::{id, Id, Kind, ShownAt, State};
use super::input::{Button, Cursor};
use super::pane::Pane;
use super::raster::Mask;
use super::said::{Role, Script};
use super::text::{Face, Text, WIDEST};
use crate::app::hosted::{Key, Shortcut, Span};
use crate::design::palette::{self, Color};
use crate::design::typography::{veil, Token};
use crate::surface::{Point, Rect, Side};
use crate::text::unicode::{word_segments, Layout, LayoutOptions, Look, Presentation, Row};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// How tall the pieces it is drawn in are, in pixels.
const SLAB: f32 = 512.0;

/// A stretch of it, as [`Span`] says.
pub struct Piece<'a> {
    pub text: &'a str,
    pub ink: Color,
    pub ground: Option<Color>,
    pub link: Option<usize>,
    pub underline: bool,
    pub strong: bool,
    pub italic: bool,
    /// In the fixed-width face.
    pub mono: bool,
    pub struck: bool,
}
impl<'a> Piece<'a> {
    pub fn plain(text: &'a str, ink: Color) -> Self {
        Self {
            text,
            ink,
            ground: None,
            link: None,
            underline: false,
            strong: false,
            italic: false,
            mono: false,
            struck: false,
        }
    }
}

/// A text laid out, and what it was laid out for.
pub struct Passage {
    made: Made,
    layout: Layout,
    /// Its size in pixels.
    size: [f32; 2],
    slabs: Vec<Option<Arc<Mask>>>,
    /// Its rows, once somebody listened.
    heard: Option<Rc<Vec<Row>>>,
}
#[derive(PartialEq)]
struct Made {
    words: String,
    looks: Vec<Look>,
    options: LayoutOptions,
    fonts: u64,
    /// Where each row stands in a width it wraps to.
    side: Side,
    light: bool,
}

impl Passage {
    fn new(text: &mut Text, mut made: Made) -> Self {
        let mut layout = text.inked(&made.words, made.options, &made.looks);
        made.fonts = text.fonts();
        layout.align(text.system(), super::text::aligned(made.side));
        Self::laid_out(text, made, layout)
    }
    /// This passage made anew, or only broken elsewhere if just its width is
    /// another.
    fn again(mut self, text: &mut Text, made: Made) -> Self {
        let width = made.options.width;
        self.made.options.width = width;
        if self.made != made {
            return Self::new(text, made);
        }
        self.layout.rewrap(text.system(), width);
        Self::laid_out(text, made, self.layout)
    }
    fn laid_out(text: &mut Text, made: Made, mut layout: Layout) -> Self {
        let mut size = layout.total_size(text.system());
        if made.side != Side::Start {
            size[0] = made.options.width;
        }
        let count = (size[1] / SLAB).ceil() as usize;
        Self {
            made,
            layout,
            size,
            slabs: vec![None; count],
            heard: None,
        }
    }
    fn slab(&mut self, text: &mut Text, at: usize) -> Arc<Mask> {
        if let Some(mask) = &self.slabs[at] {
            return mask.clone();
        }
        let from = at as f32 * SLAB;
        let height = (self.size[1] - from).min(SLAB);
        self.layout.viewport(text.system(), height, from);
        let mask = Arc::new(text.painted(&self.layout, self.made.light));
        self.slabs[at] = Some(mask.clone());
        mask
    }
    /// Its rows, for who hears it, with its corner at that of `rect`.
    fn script(&mut self, rect: Rect, scale: f32, chosen: Option<(Id, usize, usize)>) -> Script {
        let layout = &self.layout;
        let rows = self.heard.get_or_insert_with(|| {
            // All of it is laid out, so nothing is guessed.
            let rows = layout.rows(0.0, usize::MAX).into_iter();
            Rc::new(rows.map(|row| row.in_points(scale)).collect())
        });
        Script {
            rows: rows.clone(),
            corner: (rect.x, rect.y),
            chosen: chosen.map(|(_, from, to)| (from, to)),
            chooses: true,
        }
    }
    /// The byte nearest to a place in it, in pixels.
    fn hit(&mut self, text: &mut Text, x: f32, y: f32) -> usize {
        if y < 0.0 {
            return 0;
        }
        if y >= self.size[1] {
            return self.made.words.len();
        }
        let line = self.made.options.line_height;
        let row = (y / line).floor() * line;
        self.layout.viewport(text.system(), line, row);
        self.layout.hit(x, line / 2.0).unwrap_or(0)
    }
}

/// What [`super::super::Ui::prose`] draws.
pub fn prose(pane: &mut Pane<'_>, style: Token, spans: &[Span<'_>], reveal: bool) -> Option<usize> {
    show(pane, reading(style), &pieces(spans), reveal)
}

/// How wide that is on one line.
pub fn width(pane: &Pane<'_>, style: Token, spans: &[Span<'_>]) -> f32 {
    let face = reading(style);
    pane.core.with(|s| {
        let options = options(s, face, None);
        let (words, looks, _) = looks(&pieces(spans), options.font_size);
        s.text.width(&words, options, &looks) / s.scale
    })
}

fn reading(style: Token) -> Face {
    let mut face = Face::from(style);
    face.line = Some(face.size * 1.45);
    face.tracking = 0.0;
    face
}

/// What a program printed.
pub fn output(pane: &mut Pane<'_>, scale: f32, spans: &[Span<'_>]) {
    let mut face = Face::scaled(Token::Mono, scale);
    face.line = None;
    face.tracking = 0.0;
    // Its links are not followed.
    let mut pieces = pieces(spans);
    for piece in &mut pieces {
        piece.link = None;
        (piece.mono, piece.struck) = (false, false);
    }
    show(pane, face, &pieces, false);
}

fn pieces<'a>(spans: &[Span<'a>]) -> Vec<Piece<'a>> {
    let page = palette::current().bg;
    spans
        .iter()
        .map(|span| Piece {
            text: span.text,
            ink: super::colors::over(page, span.ink),
            ground: span.ground.map(super::colors::of),
            link: span.link,
            underline: span.underline || span.link.is_some(),
            strong: span.strong,
            italic: span.italic,
            mono: span.mono,
            struck: span.struck,
        })
        .collect()
}

/// The words of all pieces, how each is drawn when a letter is `size` pixels,
/// and where each is among them.
fn looks(pieces: &[Piece<'_>], size: f32) -> (String, Vec<Look>, Vec<Range<usize>>) {
    let (mut words, mut looks, mut ranges) = (String::new(), Vec::new(), Vec::new());
    let mono = Token::Mono.spec().size / Token::Body.spec().size;
    for piece in pieces {
        let from = words.len();
        words += &veil(piece.text.to_owned());
        let [r, g, b, _] = super::colors::paint(piece.ink);
        looks.push(Look {
            to: words.len(),
            ink: [r, g, b],
            strong: piece.strong,
            italic: piece.italic,
            mono: piece.mono.then_some(size * mono),
        });
        ranges.push(from..words.len());
    }
    (words, looks, ranges)
}

/// Answers the number of the link that was followed.
pub fn show(pane: &mut Pane<'_>, face: Face, pieces: &[Piece<'_>], reveal: bool) -> Option<usize> {
    show_on(pane, face, Side::Start, pieces, reveal)
}
/// [`show`] with every row on one side of the room.
pub fn show_on(
    pane: &mut Pane<'_>,
    face: Face,
    side: Side,
    pieces: &[Piece<'_>],
    reveal: bool,
) -> Option<usize> {
    let core = pane.core;
    let own = pane.next_id();
    let size = (face.size * core.with(|s| s.scale)).max(1.0);
    let (words, looks, ranges) = looks(pieces, size);
    let brush = pane.brush();
    let wrap = pane
        .flow
        .wrap(|| brush.lay_out(face, &words, None).width)
        .filter(|width| width.is_finite());
    let light = palette::current().is_light;
    let (mut passage, scale) = core.with(|s| {
        let made = Made {
            words,
            looks,
            options: options(s, face, wrap),
            fonts: s.text.fonts(),
            // Without a width to stand in, a side says nothing.
            side: wrap.map_or(Side::Start, |_| side),
            light,
        };
        let passage = match s.passages.remove(&own) {
            Some(kept) if kept.made == made => kept,
            Some(kept) => kept.again(&mut s.text, made),
            None => Passage::new(&mut s.text, made),
        };
        (passage, s.scale)
    });
    let [width, height] = passage.size.map(|v| v / scale);
    let rect = pane.flow.place(width, height);
    if reveal {
        core.with(|s| (s.reveal, s.shown_at) = (Some(rect), ShownAt::Middle));
    }

    let whole: String = pieces.iter().map(|piece| piece.text).collect();
    let response = pane.sense_as(own, rect, Kind::Text, &whole, false);
    let chosen = core.with(|s| choose(s, own, &mut passage, rect, &response));

    let place = |[x, y, width, height]: [f32; 4]| Rect {
        x: rect.x + x / scale,
        y: rect.y + y / scale,
        width: width / scale,
        height: height / scale,
    };
    let brush = pane.brush();
    for (piece, range) in pieces.iter().zip(&ranges) {
        let Some(ground) = piece.ground else { continue };
        for part in passage.layout.stretches(range) {
            brush.fill(place(part).inset(-1.0), 0.0, ground);
        }
    }
    let pal = palette::current();
    for part in passage.layout.stretches(&chosen) {
        brush.fill(place(part), 0.0, pal.accent_soft);
    }
    letters(pane, &mut passage, face, rect);
    for (piece, range) in pieces.iter().zip(&ranges) {
        if !piece.underline && !piece.struck {
            continue;
        }
        for part in passage.layout.stretches(range) {
            let part = place(part);
            let (from, to) = (part.x, part.right());
            let under = piece.underline.then(|| part.bottom());
            let through = piece.struck.then(|| part.center().y);
            for y in under.into_iter().chain(through) {
                brush.line(Point::new(from, y), Point::new(to, y), 1.0, piece.ink);
            }
        }
    }
    let linked = pieces.iter().any(|piece| piece.link.is_some());
    // One with links is heard piece by piece.
    core.with(|s| {
        if s.heard_out && !linked {
            let script = passage.script(rect, s.scale, s.selected.filter(|on| on.0 == own));
            s.say(own, |said| said.script = Some(script));
        }
    });
    let followed = core.inside(own, || links(pane, own, pieces, &ranges, &passage, &place));
    core.with(|s| s.passages.insert(own, passage));
    followed
}

/// How high words are when they wrap to `width`, however many there are.
pub fn height(pane: &Pane<'_>, face: Face, words: &str, width: f32) -> f32 {
    let run = pane.brush().lay_out(face, words, Some(width));
    if !run.cut {
        return run.height;
    }
    pane.core.with(|s| {
        let made = options(s, face, Some(width));
        let words = veil(words.to_owned());
        let mut layout = s.text.editable(&words, made);
        layout.total_size(s.text.system())[1] / s.scale
    })
}

fn options(s: &State, face: Face, wrap: Option<f32>) -> LayoutOptions {
    let size = (face.size * s.scale).max(1.0);
    let line = face
        .line
        .map_or_else(|| s.text.natural(face, s.scale), |line| line);
    LayoutOptions {
        // A hair over, so that what was measured before wraps where it did.
        width: wrap.map_or(WIDEST, |w| (w * s.scale + 0.5).clamp(1.0, WIDEST)),
        height: SLAB,
        font_size: size,
        line_height: (line * s.scale).round().max(1.0),
        weight: face.weight,
        tracking: face.tracking * s.scale,
        monospace: face.mono,
        wrap: wrap.is_some(),
        presentation: Presentation::Paragraphs,
    }
}

/// Draws the slabs that are in sight.
fn letters(pane: &Pane<'_>, passage: &mut Passage, face: Face, rect: Rect) {
    let brush = pane.brush();
    let clip = overlap(brush.clip, rect.inset(-4.0));
    if clip.width <= 0.0 || clip.height <= 0.0 {
        return;
    }
    let scale = pane.core.with(|s| s.scale);
    let options = passage.made.options;
    // As in a label: the engine centres letters in a line taller than they
    // are, and the desktop hangs them from its top.
    let (up, down) = pane.core.with(|s| s.text.metrics(face.mono));
    let natural = (up + down) * options.font_size;
    let ascent = up * options.font_size;
    let drawn = ((options.line_height - natural) / 2.0 + ascent).trunc();
    let top = (rect.y * scale + ascent).round() - drawn;
    let first = ((clip.y * scale - top) / SLAB).floor().max(0.0) as usize;
    let white = palette::color([255; 3]);
    for at in first..passage.slabs.len() {
        let y = top + at as f32 * SLAB;
        if y > clip.bottom() * scale {
            break;
        }
        let mask = pane.core.with(|s| passage.slab(&mut s.text, at));
        let words: Arc<str> = if at == 0 {
            passage.made.words.as_str().into()
        } else {
            "".into()
        };
        let corner = Point::new(rect.x, y / scale);
        brush.stamp(&mask, corner, words, white);
    }
}

/// Lets the pointer choose words, and Copy take them. Answers which are
/// chosen.
fn choose(
    s: &mut State,
    own: Id,
    passage: &mut Passage,
    rect: Rect,
    response: &super::core::Response,
) -> Range<usize> {
    if response.hover.is_some() || response.drag.is_some() {
        s.out.cursor = Cursor::Text;
    }
    let mut at = |s: &mut State, at: Point| {
        let (x, y) = ((at.x - rect.x) * s.scale, (at.y - rect.y) * s.scale);
        passage.hit(&mut s.text, x, y)
    };
    let began = match response.began {
        Some((Button::Primary, began)) => Some(began),
        _ => None,
    };
    if let Some(began) = began {
        let byte = at(s, began);
        let from = s.selected.filter(|_| s.mods.shift).map_or(byte, |c| c.1);
        s.selected = Some((own, from, byte));
    }
    if let (true, Some(place)) = (response.double, response.click) {
        let byte = at(s, place);
        let words = &passage.made.words;
        let word = word_segments(words).find(|word| word.contains(&byte));
        if let Some(word) = word {
            s.selected = Some((own, word.start, word.end));
        }
    } else if let Some(place) = response
        .drag
        .filter(|_| began.is_none() && s.moved != (0.0, 0.0))
    {
        let byte = at(s, place);
        if let Some((_, _, to)) = s.selected.as_mut().filter(|c| c.0 == own) {
            *to = byte;
        }
    }
    if let Some((from, to)) = s.asked_selection(own) {
        s.selected = Some((own, from, to));
    }
    let Some((_, from, to)) = s.selected.filter(|c| c.0 == own) else {
        return 0..0;
    };
    let words = &passage.made.words;
    // The page may have put a shorter text here.
    let end = |byte: usize| {
        let byte = byte.min(words.len());
        (0..=byte).rev().find(|&b| words.is_char_boundary(b))
    };
    let (from, to) = (end(from).unwrap_or(0), end(to).unwrap_or(0));
    let chosen = from.min(to)..from.max(to);
    if !chosen.is_empty() && !s.typing() && s.take_key(&Shortcut::Command, Key::C) {
        s.clipboard.copy(words[chosen.clone()].to_owned());
        s.again(Duration::ZERO);
    }
    chosen
}

/// The least that holds both.
fn around(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect {
        x,
        y,
        width: a.right().max(b.right()) - x,
        height: a.bottom().max(b.bottom()) - y,
    }
}

/// Every row of a link is pressed as the whole; Tab stops at it once.
fn links(
    pane: &Pane<'_>,
    own: Id,
    pieces: &[Piece<'_>],
    ranges: &[Range<usize>],
    passage: &Passage,
    place: &dyn Fn([f32; 4]) -> Rect,
) -> Option<usize> {
    let mut followed = None;
    let mut at = 0;
    let linked = pieces.iter().any(|piece| piece.link.is_some());
    if linked {
        pane.tell(own, |said| said.role = Some(Role::Paragraph));
    }
    for run in pieces.chunk_by(|a, b| a.link == b.link) {
        let range = ranges[at].start..ranges[at + run.len() - 1].end;
        at += run.len();
        let name: String = run.iter().map(|piece| piece.text).collect();
        let Some(link) = run[0].link else {
            // The paragraph is heard piece by piece, for its links.
            if linked {
                let part = id(own, ("words", range.start));
                let rows = passage.layout.stretches(&range);
                let Some(rect) = rows.into_iter().map(place).reduce(around) else {
                    continue;
                };
                pane.sense_as(part, rect, Kind::Label, &name, true);
            }
            continue;
        };
        for (row, part) in passage.layout.stretches(&range).into_iter().enumerate() {
            let kind = if row == 0 { Kind::Button } else { Kind::Label };
            let part = place(part);
            let id = id(own, ("link", range.start, row));
            let response = pane.sense_as(id, part, kind, &name, false);
            pane.tell(id, |said| {
                said.role = Some(Role::Link);
                said.unheard = row > 0;
            });
            if response.hover.is_some() {
                pane.core.with(|s| s.out.cursor = Cursor::Hand);
            }
            focus_ring(&pane.brush(), part, 0.0, &response);
            if response.activated() {
                followed = Some(link);
            }
        }
    }
    followed
}
