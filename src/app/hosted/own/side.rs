//! A pane down the left side that every app has at one width, and that can be
//! dragged, folded and hidden: the sidebar and the Explorer. Its width and
//! mode are the ones `components::pane` keeps, in the same file.
use super::brush::Brush;
use super::core::{id, Core, Id, Kind, Response};
use super::flow::Flow;
use super::menu;
use super::pane::Pane;
use super::said::Role;
use crate::app::hosted::backend::Parts as _;
use crate::app::hosted::Cursor;
use crate::app::hosted::Wall;
use crate::components::menu::Item;
use crate::components::pane::{
    change_mode, load, shown_again, PaneDrag, PaneMode, PaneSpec, HANDLE,
};
use crate::design::icons::no_icons;
use crate::design::palette;
use crate::surface::{Point, Rect};
use std::path::Path;

/// Takes the pane's strip and draws what is in it, unless it is hidden. `path`
/// is where its state is kept, `key` the app's own. Answers its mode.
pub fn show(
    core: &Core,
    spec: &PaneSpec,
    path: &Path,
    key: &str,
    draw: &mut dyn FnMut(&mut Pane<'_>, PaneMode),
) -> PaneMode {
    let own = id(0, (spec.role, key));
    let mut layout = load(spec, path, core.with(|s| s.now));
    let drag = core.with(|s| s.pane_drag.filter(|(on, _)| *on == own));
    let (mode, width) = drag.map_or((layout.mode(key), layout.width), |(_, d)| (d.mode, d.width));
    let rect = core.take(Wall::Left, spec.panel_width(mode, width).round());
    Brush::new(core, rect).fill(rect, 0.0, palette::current().bg);
    let mut pane = Pane::new(core, own, Flow::down(rect), true);
    // Under what is in it and the edge, for the menu of what the pane can be.
    let (rail, ground) = pane.sense(rect, Kind::Label, "", false);
    if mode != PaneMode::Hidden {
        pane.tell(rail, |said| said.role = Some(Role::Pane));
        core.inside(rail, || draw(&mut pane, mode));
    }

    let (edge, handle) = edge(&mut pane, own, spec.role, mode);
    let mut to = None;
    if let Some(at) = handle.drag {
        core.with(|s| {
            let begun = || (own, PaneDrag::start(spec, mode, layout.width));
            let (_, drag) = s.pane_drag.get_or_insert_with(begun);
            // A press alone does not move it to the pointer.
            if s.moved != (0.0, 0.0) {
                drag.to(at.x - rect.x);
            }
        });
    } else if let Some((_, drag)) = core.with(|s| s.pane_drag.take_if(|(on, _)| *on == own)) {
        layout.width = drag.width;
        to = Some(drag.mode);
    }
    // The end of a drag that hid it is no click on the strip.
    let was_hidden = layout.mode(key) == PaneMode::Hidden;
    if was_hidden && mode == PaneMode::Hidden && handle.click.is_some() {
        to = Some(shown_again(path, key));
    }
    let modes = spec.modes();
    let items: Vec<Item<'_>> = modes
        .iter()
        .map(|m| Item::Toggle {
            id: m.menu_id(),
            label: spec.label(*m),
            on: *m == mode,
        })
        .collect();
    let picked = menu::context(core, rail, &ground, &items)
        .or_else(|| menu::context(core, edge, &handle, &items));
    if let Some(picked) = picked {
        to = modes.iter().copied().find(|m| m.menu_id() == picked);
    }
    let Some(to) = to else { return mode };
    change_mode(path, &mut layout, key, to);
    core.with(|s| s.out.unsettled = true);
    to
}

/// The line between the pane and the page, and the place to drag it by.
/// Hidden, the whole strip is that place.
fn edge(pane: &mut Pane<'_>, own: Id, role: &str, mode: PaneMode) -> (Id, Response) {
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
    let id = id(own, "edge");
    let name = format!("Resize {role}");
    let handle = pane.sense_as(id, grab, Kind::Label, &name, false);
    pane.tell(id, |said| {
        said.role = Some(Role::Splitter);
        said.presses = mode == PaneMode::Hidden;
    });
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
            let words = format!("Click or drag to show the {role}");
            pane.core.with(|s| s.tip(grab, &words));
        }
    }
    (id, handle)
}
