//! Text fields in the forms pages ask for, to the look `components::controls`
//! gives them. The typing itself is `editor`'s.
use super::brush::{overlap, Brush, START};
use super::controls::{focus_ring, say, warmth};
use super::core::{id, Id, Kind, Response};
use super::editor::{Edited, Editor, Style};
use super::icons;
use super::pane::Pane;
use super::panels::SEARCHED;
use super::said::Role;
use super::text::Face;
use crate::app::hosted::backend::{Field, Parts as _, Words};
use crate::app::hosted::{Entry, FieldResponse, Find};
use crate::components::action_bar::{SEARCH_MAX_WIDTH, SEARCH_MIN_WIDTH};
use crate::components::controls::SearchSize;
use crate::components::BAND_CONTROL_H;
use crate::design::geometry::{Pad, Radius};
use crate::design::icons::Icon;
use crate::design::{palette, typography::Token};
use crate::surface::{Point, Rect};
use crate::text::strings::Word;
use crate::text::unicode::Presentation;
use std::time::Duration;

const HEIGHT: f32 = BAND_CONTROL_H;
const RADIUS: f32 = HEIGHT / 2.0;

impl From<Edited> for FieldResponse {
    fn from(edited: Edited) -> Self {
        Self {
            changed: edited.changed,
            submitted: edited.submitted,
            left: edited.left,
            focused: edited.focused,
            rect: edited.rect,
        }
    }
}

pub fn line(hint: &str) -> Style<'_> {
    Style {
        face: Token::Body.into(),
        presentation: Presentation::SingleLine,
        hint,
        hint_stays: false,
        limit: None,
        wrap: false,
        tabs: false,
        private: false,
        read_only: false,
        colours: None,
    }
}

pub fn field(pane: &mut Pane<'_>, field: Field<'_>, words: &mut String) -> FieldResponse {
    let edited = match field {
        Field::Labelled { label, limit } => labelled(pane, label, limit, words),
        Field::Search {
            find,
            width: Some(width),
            large,
        } => {
            let size = if large {
                SearchSize::LARGE
            } else {
                SearchSize::BAND
            };
            search(pane, width, size, &find, words)
        }
        Field::Search {
            find, width: None, ..
        } => {
            // In a narrow window it gives way to what follows it.
            let part = id(pane.id, SEARCHED);
            let rest = pane.core.with(|s| s.measured(part).map(|rest| rest[0]));
            let width = pane.flow.breadth() - rest.unwrap_or(0.0);
            let width = width.clamp(SEARCH_MIN_WIDTH, SEARCH_MAX_WIDTH);
            let end = pane.flow.left().x + width;
            let edited = search(pane, width, SearchSize::BAND, &find, words);
            pane.core.with(|s| s.kept.insert(part, end));
            edited
        }
        Field::Plain(entry) => match (entry.lines, entry.prompt) {
            (Some(lines), _) => prose(pane, &entry, lines, words),
            (None, Some(scale)) => {
                let face = Face::scaled(Token::Mono, scale);
                unframed(pane, &entry, face, words)
            }
            (None, None) if entry.title => unframed(pane, &entry, Token::CardTitle.into(), words),
            (None, None) if entry.bare => unframed(pane, &entry, Token::Control.into(), words),
            (None, None) => capsule(pane, &entry, words),
        },
    };
    edited.into()
}

/// Takes the keyboard for a field that asks for it, unless a sheet is over
/// it.
fn ask(pane: &Pane<'_>, own: Id, wanted: bool, response: &Response) {
    if wanted && pane.enabled && !response.focused {
        pane.core.with(|s| {
            // One that the person just left with Tab is not taken back at once.
            if s.in_front() && s.tabbed_from != Some(own) {
                s.focus_on(own);
            }
        });
    }
}

/// Gives `entry` the keyboard if it wants it, with its words chosen if it says so.
fn enter(pane: &Pane<'_>, own: Id, entry: &Entry<'_>, response: &Response, words: &str) {
    ask(pane, own, entry.focus, response);
    if !entry.replace || response.focused {
        return;
    }
    pane.core.with(|s| {
        if s.has_focus(own) {
            let editor = s.fields.entry(own).or_insert_with(|| Editor::new(words));
            editor.select(0, words.len());
        }
    });
}

/// Lets the wheel with the command key set the size of letters in the room.
pub fn wheel_sizes(pane: &Pane<'_>, points: &mut f32) {
    /// The smallest and the largest, as on the desktop.
    const ENDS: (f32, f32) = (10.0, 32.0);
    let room = overlap(pane.flow.room, pane.clip);
    pane.core.with(|s| {
        if s.turned != 0.0 && pane.enabled && s.over(room).is_some() {
            *points = (*points + s.turned.signum()).clamp(ENDS.0, ENDS.1);
            (s.turned, s.zoom) = (0.0, 1.0);
            s.again(Duration::ZERO);
        }
    });
}

/// Types in the field `own` and draws its words in `rect`.
pub fn edit(
    pane: &Pane<'_>,
    own: Id,
    response: &Response,
    rect: Rect,
    style: &Style<'_>,
    words: &mut String,
) -> Edited {
    let core = pane.core;
    let kept = core.with(|s| s.fields.remove(&own));
    let mut editor = kept.unwrap_or_else(|| Editor::new(words));
    let edited = core.with(|s| editor.update(s, own, response, rect, style, words));
    editor.draw(&pane.brush(), own, rect, style);
    let script = core.with(|s| s.heard_out.then(|| editor.script(rect, s.scale)));
    if style.private {
        editor.forget();
    }
    core.with(|s| s.fields.insert(own, editor));
    core.with(|s| {
        let heard = s.heard_out;
        s.say(own, |said| {
            said.hint = (!style.hint.is_empty()).then(|| style.hint.to_owned());
            said.fixed = style.read_only;
            said.script = script;
            if style.presentation == Presentation::Password {
                said.role = Some(Role::PasswordInput);
                said.value = Some("\u{2022}".repeat(words.chars().count()));
            } else if style.presentation == Presentation::Paragraphs {
                said.role = Some(Role::MultilineTextInput);
            }
            let secret = said.role == Some(Role::PasswordInput);
            if heard && !secret {
                // Not for nothing: words may be long, or kept from others.
                said.value = Some(words.clone());
            }
        });
    });
    edited
}

/// A line of words in the middle of a field's height.
fn lane(rect: Rect, face: Face, left: f32, right: f32) -> Rect {
    let height = face.line.unwrap_or(rect.height).min(rect.height);
    Rect {
        x: rect.x + left,
        y: rect.center().y - height / 2.0,
        width: (rect.width - left - right).max(1.0),
        height,
    }
}

/// The capsule, round at its ends whatever its height.
fn shell(brush: &Brush<'_>, rect: Rect, hovered: bool) {
    let radius = rect.height / 2.0;
    let pal = palette::current();
    let edge = if hovered { pal.hover_edge() } else { pal.edge };
    brush.fill(rect, radius, pal.panel);
    brush.outline(rect, radius, 1.0, edge);
}

fn capsule(pane: &mut Pane<'_>, entry: &Entry<'_>, words: &mut String) -> Edited {
    const PAD: f32 = 12.0;
    let rect = pane.flow.place(entry.width.max(0.0), HEIGHT);
    let (own, response) = pane.sense(rect, Kind::Field, entry.label, false);
    enter(pane, own, entry, &response, words);
    let brush = pane.brush();
    shell(&brush, rect, response.hover.is_some());
    let mut style = line(entry.hint);
    if entry.secret {
        style.presentation = Presentation::Password;
    } else if entry.mono || entry.revealed {
        style.face = Token::Mono.into();
    }
    style.private = entry.secret || entry.revealed;
    let lane = lane(rect, style.face, PAD, PAD);
    let edited = edit(pane, own, &response, lane, &style, words);
    focus_ring(&brush, rect, RADIUS, &response);
    edited.on(rect)
}

/// A search, with a cross that empties it.
pub fn search(
    pane: &mut Pane<'_>,
    width: f32,
    size: SearchSize,
    find: &Find<'_>,
    words: &mut String,
) -> Edited {
    let rect = pane.flow.place(width, size.height);
    let (own, response) = pane.sense(rect, Kind::Field, find.label, false);
    ask(pane, own, find.focus, &response);
    let pal = palette::current();
    let brush = pane.brush();
    shell(&brush, rect, response.hover.is_some());
    let middle = rect.center().y;
    let glass = Point::new(rect.x + size.left + size.icon / 2.0, middle);
    let ink = if response.focused {
        pal.accent
    } else {
        pal.fg_faint
    };
    icons::draw(
        &brush,
        Rect::centered(glass, size.icon, size.icon),
        Icon::Search,
        ink,
    );
    // Before the words, so that they are drawn as it leaves them.
    let filled = !words.is_empty();
    let mut cleared = false;
    if filled {
        let place = Point::new(rect.right() - size.right - size.clear / 2.0, middle);
        let cross = Rect::centered(place, size.clear, size.height - 6.0);
        let part = id(own, "clear");
        let label = find.clear.unwrap_or(Word::ClearSearch.text());
        let over = pane.sense_as(part, cross, Kind::Button, label, false);
        let t = warmth(pane, part, &over);
        say(pane, cross, &over, label);
        brush.fill(cross, Radius::Inset.pt(), pal.edge.gamma_multiply(t));
        let arm = |x: f32| (place.offset(-x, -3.5), place.offset(x, 3.5));
        for (from, to) in [arm(3.5), arm(-3.5)] {
            brush.line(from, to, 1.5, pal.fg_dim);
        }
        focus_ring(&brush, cross, Radius::Inset.pt(), &over);
        if over.activated() {
            words.clear();
            cleared = true;
            pane.core.with(|s| s.focus_on(own));
        }
    }
    let style = Style {
        face: size.token.into(),
        ..line(find.hint)
    };
    let right = size.right + if filled { size.clear } else { 0.0 };
    let lane = lane(rect, style.face, size.left + size.icon + size.gap, right);
    let mut edited = edit(pane, own, &response, lane, &style, words);
    edited.changed |= cleared;
    focus_ring(&brush, rect, size.height / 2.0, &response);
    edited.on(rect)
}

/// Several lines on a well; Enter begins a new one.
fn prose(pane: &mut Pane<'_>, entry: &Entry<'_>, lines: usize, words: &mut String) -> Edited {
    // The edge is outside the padding.
    let pad = f32::from(Pad::Card.pt()) + 1.0;
    let style = Style {
        presentation: Presentation::Paragraphs,
        wrap: true,
        tabs: entry.tabs,
        ..line(entry.hint)
    };
    let tall = style.face.line.unwrap_or(style.face.size) * lines.max(1) as f32;
    let kind = if entry.tabs {
        Kind::Document
    } else {
        Kind::Field
    };
    let width = entry.width.min(pane.flow.breadth()).max(0.0);
    let rect = pane.flow.place(width, tall + 2.0 * pad);
    let (own, response) = pane.sense(rect, kind, entry.label, false);
    enter(pane, own, entry, &response, words);
    let pal = palette::current();
    let brush = pane.brush();
    brush.fill(rect, Radius::Surface.pt(), pal.well);
    brush.outline(rect, Radius::Surface.pt(), 1.0, pal.edge);
    let inside = rect.inset(pad);
    let edited = edit(pane, own, &response, inside, &style, words);
    focus_ring(&brush, inside, Radius::Inset.pt(), &response);
    edited.on(rect)
}

/// A line without a frame: a place for commands, or words changed where they
/// stand.
fn unframed(pane: &mut Pane<'_>, entry: &Entry<'_>, face: Face, words: &mut String) -> Edited {
    const PAD: f32 = 2.0;
    let side = if entry.title { 0.0 } else { 4.0 };
    let style = Style {
        face,
        hint_stays: true,
        private: entry.secret || entry.revealed,
        presentation: if entry.secret {
            Presentation::Password
        } else {
            Presentation::SingleLine
        },
        ..line(entry.hint)
    };
    let tall = style.face.line.unwrap_or(style.face.size);
    let width = entry.width.min(pane.flow.breadth());
    let rect = pane.flow.place(width, tall + 2.0 * PAD);
    let (own, response) = pane.sense(rect, Kind::Field, entry.label, false);
    enter(pane, own, entry, &response, words);
    let lane = lane(rect, style.face, side, side);
    edit(pane, own, &response, lane, &style, words).on(rect)
}

/// Its label, then a field as wide as what is left.
fn labelled(pane: &mut Pane<'_>, label: &str, limit: usize, words: &mut String) -> Edited {
    const PAD: f32 = 8.0;
    pane.words(Words::Plain, &format!("{label}:"));
    let rect = pane.flow.place(pane.flow.breadth(), 24.0);
    let (own, response) = pane.sense(rect, Kind::Field, label, false);
    let pal = palette::current();
    let brush = pane.brush();
    let radius = Radius::Inset.pt();
    brush.fill(rect, radius, pal.well);
    brush.outline(rect, radius, 1.0, pal.edge);
    let style = Style {
        limit: Some(limit),
        ..line("")
    };
    let lane = lane(rect, style.face, PAD, PAD);
    let mut edited = edit(pane, own, &response, lane, &style, words);
    // The page may have put more in it than it may hold.
    if let Some((end, _)) = words.char_indices().nth(limit) {
        words.truncate(end);
        edited.changed = true;
    }
    focus_ring(&brush, rect, radius, &response);
    edited.on(rect)
}

/// The frame of a field that is chosen rather than typed, and its words.
pub fn closed(brush: &Brush<'_>, rect: Rect, response: &Response, words: &str, known: bool) {
    const PAD: f32 = 12.0;
    let pal = palette::current();
    shell(brush, rect, response.hover.is_some() || response.focused);
    focus_ring(brush, rect, RADIUS, response);
    let tip = Point::new(rect.right() - PAD - 4.0, rect.center().y);
    let path = [
        tip.offset(-4.0, -2.0),
        tip.offset(0.0, 2.0),
        tip.offset(4.0, -2.0),
    ];
    brush.path(&path, false, 1.5, pal.fg_dim);
    let from = Point::new(rect.x + PAD, rect.center().y);
    let room = (tip.x - 4.0 - PAD / 2.0 - from.x).max(0.0);
    let (run, _) = brush.shortened(Token::Body.into(), words, room, 1);
    let ink = if known { pal.fg } else { pal.fg_faint };
    brush.text(from, START, Token::Body, &run.words, ink);
}
