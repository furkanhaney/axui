//! A plain text that fills its room, in letters of one width. Its rows are
//! laid out as they come into sight, so a long one opens at once.
use super::core::{id, Kind};
use super::editor::{Editor, Style};
use super::fields::{edit, line};
use super::pane::Pane;
use super::scroll::{rails, Bar};
use super::text::Face;
use crate::app::hosted::{Caret, Colours, Document};
use crate::components::scroll::BAR_WIDTH;
use crate::surface::Rect;
use crate::text::unicode::Presentation;

/// The space around the words.
const PAD: (f32, f32) = (10.0, 8.0);

pub fn show(
    pane: &mut Pane<'_>,
    shown: &Document<'_>,
    words: &mut String,
    caret: &mut Caret,
    colours: Option<Colours<'_>>,
) -> bool {
    let core = pane.core;
    let own = id(0, ("document", shown.id));
    let (width, height) = {
        let left = pane.left();
        (left.width, left.height)
    };
    let room = pane.flow.place(width, height);
    let mut face = Face::plain(shown.points);
    face.mono = true;
    // The desktop's lines: the font's own, on whole pixels.
    face.line = Some(core.with(|s| s.text.natural(face, s.scale)));
    let style = Style {
        face,
        presentation: Presentation::Paragraphs,
        wrap: shown.wrap,
        tabs: true,
        read_only: shown.read_only,
        colours,
        ..line("")
    };

    let (mut editor, scale) = core.with(|s| {
        let kept = s.fields.remove(&own);
        let opened = || {
            // Who opens a text reads it from the top.
            let mut editor = Editor::new(words);
            editor.select(0, 0);
            editor
        };
        (kept.unwrap_or_else(opened), s.scale)
    });
    editor.stays = true;
    if let Some((before, from, at)) = caret.before.take() {
        // The page's change is a step of its own: undo goes back to this.
        editor.agree(&before);
        editor.select(from, at);
        editor.agree(words);
    }
    let moved = std::mem::take(&mut caret.moved);
    if moved {
        editor.agree(words);
        editor.select(caret.from, caret.at);
    }
    let size = editor.reach(scale).map_or([0.0; 2], |(size, _)| size);
    core.with(|s| s.fields.insert(own, editor));

    let bar = BAR_WIDTH;
    let tall = |height: f32| size[1] > height - 2.0 * PAD.1 + 0.5;
    let wide = |width: f32| !shown.wrap && size[0] > width - 2.0 * PAD.0 + 0.5;
    let across = wide(room.width - if tall(room.height) { bar } else { 0.0 });
    let down = tall(room.height - if across { bar } else { 0.0 });
    let view = Rect {
        width: (room.width - if down { bar } else { 0.0 }).max(0.0),
        height: (room.height - if across { bar } else { 0.0 }).max(0.0),
        ..room
    };
    let inside = Rect {
        x: view.x + PAD.0,
        y: view.y + PAD.1,
        width: (view.width - 2.0 * PAD.0).max(1.0),
        height: (view.height - 2.0 * PAD.1).max(1.0),
    };
    // Tab types in one that can be changed, and leaves another.
    let kind = if shown.read_only {
        Kind::Field
    } else {
        Kind::Document
    };
    let response = pane.sense_as(own, view, kind, shown.label, false);
    let edited = edit(pane, own, &response, inside, &style, words);
    if moved {
        // Only now: the key that moved it, such as Enter in a search, is still
        // among this frame's and must not be typed here.
        core.with(|s| s.focus_on(own));
    }

    let Some(mut editor) = core.with(|s| s.fields.remove(&own)) else {
        return edited.changed;
    };
    if let Some((size, at)) = editor.reach(scale) {
        let most = |size: f32, room: f32| (size - room).max(0.0);
        let mut to = at;
        if down {
            let rail = Rect {
                x: view.right(),
                width: bar,
                ..view
            };
            let most = most(size[1], inside.height);
            let bar = Bar::Plain;
            to[1] = rails(pane, own, rail, true, bar, most, inside.height, at[1]);
        }
        if across {
            let rail = Rect {
                y: view.bottom(),
                height: bar,
                ..view
            };
            let most = most(size[0], inside.width);
            let bar = Bar::Plain;
            to[0] = rails(pane, own, rail, false, bar, most, inside.width, at[0]);
        }
        core.with(|s| {
            if to != at {
                editor.scroll_to(s, to);
                s.out.unsettled = true;
            }
            // Whether there is room for all of it is only known now.
            s.measure(own, vec![f32::from(size[1] > inside.height), size[0]]);
        });
    }
    (caret.at, caret.from) = editor.caret();
    caret.focused = core.with(|s| {
        s.fields.insert(own, editor);
        s.has_focus(own)
    });
    edited.changed
}
