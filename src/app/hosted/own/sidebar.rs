//! The app's places down the left side.
use super::core::{id, Core, Id, Response};
use super::flow::Flow;
use super::lists::{row, Line};
use super::pane::Pane;
use super::scroll::{self, Bar, Ways};
use super::side;
use crate::app::hosted::backend::Words;
use crate::app::hosted::{Key, Shortcut, Thing};
use crate::components::pane::{toggle_hidden, PaneMode};
use crate::components::sidebar::SIDEBAR;
use crate::design::typography::Token;
use crate::surface::Rect;
use std::path::PathBuf;

/// Where the modes and the width are kept.
fn file(core: &Core) -> PathBuf {
    core.with(|s| s.sidebar_file.clone())
        .unwrap_or_else(|| SIDEBAR.file())
}

/// Hides the sidebar or brings it back. Answers whether it now shows.
pub fn toggle(core: &Core, app_id: &str) -> bool {
    toggle_hidden(&SIDEBAR, &file(core), app_id) != PaneMode::Hidden
}

/// How far a thing is set in for each one it is under.
const STEP: f32 = 18.0;

/// Answers a chosen one. `empty` is said where there are none.
pub fn show(
    core: &Core,
    app_id: &str,
    current: Option<usize>,
    things: &[Thing<'_>],
    empty: &str,
) -> Option<usize> {
    let mut rows = Vec::new();
    let mut draw = |pane: &mut Pane<'_>, mode: PaneMode| {
        let folded = mode == PaneMode::Icons;
        let (own, room) = (id(pane.id, "rows"), pane.flow.room);
        let ways = Ways::down(Bar::Hidden);
        scroll::show(pane, own, room, ways, &mut |pane| {
            if things.is_empty() && !folded {
                nothing(pane, empty);
            }
            for (i, thing) in things.iter().enumerate() {
                let line = Line {
                    icon: Some(thing.icon),
                    label: thing.label,
                    indent: f32::from(thing.depth) * STEP,
                    note: "",
                    selected: current == Some(i),
                    folded,
                    fills: false,
                };
                rows.push(row(pane, &line));
            }
        });
    };
    side::show(core, &SIDEBAR, &file(core), app_id, &mut draw);
    let chosen = rows.iter().position(|(_, response)| response.activated());
    arrows(core, &rows).or(chosen)
}

/// A quiet line where the rows would be.
fn nothing(pane: &mut Pane<'_>, words: &str) {
    const PAD: (f32, f32) = (12.0, 10.0);
    if words.is_empty() {
        return;
    }
    let left = pane.flow.left();
    let room = Rect {
        x: left.x + PAD.0,
        y: left.y + PAD.1,
        width: (left.width - 2.0 * PAD.0).max(0.0),
        ..left
    };
    let own = pane.next_id();
    let used = pane.inner(own, Flow::down(room), &mut |parts| {
        parts.words(Words::Styled(Token::Metadata, None), words);
    });
    pane.flow.place(left.width, used.used().1 + 2.0 * PAD.1);
}

/// With the focus on a row, Up, Down, Home and End go to another and choose it.
fn arrows(core: &Core, rows: &[(Id, Response)]) -> Option<usize> {
    let at = rows.iter().position(|(_, response)| response.focused)?;
    let last = rows.len() - 1;
    let ways = [
        (Key::ArrowUp, at.saturating_sub(1)),
        (Key::ArrowDown, (at + 1).min(last)),
        (Key::Home, 0),
        (Key::End, last),
    ];
    core.with(|s| {
        let took = |&(key, _): &(Key, usize)| s.take_key(&Shortcut::Plain, key);
        let (_, to) = ways.into_iter().find(took)?;
        s.focus_on(rows[to].0);
        (to != at).then_some(to)
    })
}
