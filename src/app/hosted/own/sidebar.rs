//! The app's places down the left side. Its width and mode are the ones
//! `components::pane` keeps for every app's sidebar, in the same file.
use super::brush::{Brush, Wall};
use super::core::{id, Core, Id, Kind, Response};
use super::flow::Flow;
use super::lists::{row, Line};
use super::menu;
use super::pane::Pane;
use super::scroll::{self, Bar, Ways};
use crate::app::hosted::backend::{Parts as _, Words};
use crate::app::hosted::{Cursor, Key, Shortcut, Thing};
use crate::components::menu::Item;
use crate::components::pane::{
    change_mode, load, shown_again, toggle_hidden, PaneDrag, PaneMode, HANDLE,
};
use crate::components::sidebar::SIDEBAR;
use crate::design::icons::no_icons;
use crate::design::{palette, typography::Token};
use crate::surface::{Point, Rect};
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
    let own = id(0, ("sidebar", app_id));
    let path = file(core);
    let mut layout = load(&SIDEBAR, &path, core.with(|s| s.now));
    let drag = core.with(|s| s.pane_drag);
    let (mode, width) = drag.map_or((layout.mode(app_id), layout.width), |d| (d.mode, d.width));
    let rect = core.take(Wall::Left, SIDEBAR.panel_width(mode, width).round());
    Brush::new(core, rect).fill(rect, 0.0, palette::current().bg);
    let mut pane = Pane::new(core, own, Flow::down(rect), true);
    // Under the rows and the edge, for the menu of what the pane can be.
    let (rail, ground) = pane.sense(rect, Kind::Label, "", false);
    let mut chosen = None;
    if mode != PaneMode::Hidden {
        let folded = mode == PaneMode::Icons;
        let mut rows = Vec::new();
        let list = id(own, "rows");
        scroll::show(
            &mut pane,
            list,
            rect,
            Ways::down(Bar::Hidden),
            &mut |pane| {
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
            },
        );
        chosen = rows.iter().position(|(_, response)| response.activated());
        chosen = arrows(core, &rows).or(chosen);
    }

    let (edge, handle) = edge(&mut pane, mode);
    let mut to = None;
    if let Some(at) = handle.drag {
        core.with(|s| {
            let begun = || PaneDrag::start(&SIDEBAR, mode, layout.width);
            let drag = s.pane_drag.get_or_insert_with(begun);
            // A press alone does not move it to the pointer.
            if s.moved != (0.0, 0.0) {
                drag.to(at.x - rect.x);
            }
        });
    } else if let Some(drag) = core.with(|s| s.pane_drag.take()) {
        layout.width = drag.width;
        to = Some(drag.mode);
    }
    // The end of a drag that hid it is no click on the strip.
    let was_hidden = layout.mode(app_id) == PaneMode::Hidden;
    if was_hidden && mode == PaneMode::Hidden && handle.click.is_some() {
        to = Some(shown_again(&path, app_id));
    }
    let modes = SIDEBAR.modes();
    let items: Vec<Item<'_>> = modes
        .iter()
        .map(|m| Item::Toggle {
            id: m.menu_id(),
            label: SIDEBAR.label(*m),
            on: *m == mode,
        })
        .collect();
    let picked = menu::context(core, rail, &ground, &items)
        .or_else(|| menu::context(core, edge, &handle, &items));
    if let Some(picked) = picked {
        to = modes.iter().copied().find(|m| m.menu_id() == picked);
    }
    if let Some(to) = to {
        change_mode(&path, &mut layout, app_id, to);
        core.with(|s| s.out.unsettled = true);
    }
    chosen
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

/// The line between the sidebar and the page, and the place to drag it by.
/// Hidden, the whole strip is that place.
fn edge(pane: &mut Pane<'_>, mode: PaneMode) -> (Id, Response) {
    let rect = pane.flow.room;
    let grab = if mode == PaneMode::Hidden {
        rect
    } else {
        Rect {
            x: rect.right() - HANDLE,
            width: HANDLE,
            ..rect
        }
    };
    let (id, handle) = pane.sense(grab, Kind::Label, "Resize sidebar", false);
    let hot = handle.hover.is_some() || handle.drag.is_some();
    let pal = palette::current();
    let brush = pane.brush();
    let x = rect.right() - 0.5;
    let (width, ink) = if hot {
        (2.0, pal.accent)
    } else {
        (1.0, pal.edge)
    };
    brush.line(
        Point::new(x, rect.y),
        Point::new(x, rect.bottom()),
        width,
        ink,
    );
    if hot {
        pane.show_cursor(grab, Cursor::ResizeAcross);
    }
    if mode == PaneMode::Hidden {
        if !no_icons() {
            let c = rect.center();
            let arrow = [
                c.offset(-1.75, -3.5),
                c.offset(1.75, 0.0),
                c.offset(-1.75, 3.5),
            ];
            let ink = if hot { pal.accent } else { pal.fg_dim };
            brush.path(&arrow, false, 1.5, ink);
        }
        if handle.hover.is_some() {
            let words = "Click or drag to show the sidebar";
            pane.core.with(|s| s.tip(grab, words));
        }
    }
    (id, handle)
}
