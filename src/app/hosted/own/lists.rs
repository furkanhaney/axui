//! The rows of a list or a sidebar, edge to edge, to the look of
//! `components::navigation`.
use super::brush::END;
use super::controls::{focus_ring, warmth};
use super::core::{Id, Kind, Response};
use super::icons;
use super::pane::Pane;
use super::text::Face;
use crate::components::{lerp_color, NAV_LABEL_SCALE};
use crate::design::geometry::Height;
use crate::design::icons::Icon;
use crate::design::{palette, typography::Token};
use crate::surface::{Point, Rect};

/// The space from a row's edge to what is in it.
const INSET: f32 = 10.0;
const ICON: f32 = 16.0;

pub struct Line<'a> {
    pub icon: Option<Icon>,
    pub label: &'a str,
    pub note: &'a str,
    /// How far its words are set in, if more than the usual.
    pub indent: f32,
    pub selected: bool,
    /// Only the icon shows, and the label is its tooltip.
    pub folded: bool,
    /// Its ground goes on to the panel's edges.
    pub fills: bool,
}

pub fn row(pane: &mut Pane<'_>, line: &Line<'_>) -> (Id, Response) {
    let inner = pane.flow.place(pane.flow.left().width, Height::Row.pt());
    let mut rect = inner;
    if line.fills {
        (rect.x, rect.width) = (pane.clip.x, pane.clip.width);
    }
    // The next row touches this one.
    pane.flow.space(-pane.flow.gap.1);
    let (id, response) = pane.sense(rect, Kind::Button, line.label, false);
    pane.core.with(|s| s.mark(Some(line.selected)));
    if !line.note.is_empty() {
        pane.tell(id, |said| said.about = Some(line.note.to_owned()));
    }
    let t = warmth(pane, id, &response);
    let pal = palette::current();
    let brush = pane.brush();
    let (ground, edge) = if line.selected {
        (pal.panel, pal.fg_faint.gamma_multiply(0.42))
    } else {
        let edge = pal.fg_faint.gamma_multiply(0.16 + 0.42 * t);
        (pal.panel.gamma_multiply(t), edge)
    };
    brush.fill(rect, 0.0, ground);
    if line.selected {
        brush.outline(rect, 0.0, 1.0, edge);
    } else {
        let y = rect.bottom() - 0.5;
        brush.line(
            Point::new(rect.x, y),
            Point::new(rect.right(), y),
            1.0,
            edge,
        );
    }
    focus_ring(&brush, rect, 0.0, &response);
    let ink = if line.selected {
        pal.fg
    } else {
        lerp_color(pal.fg_faint, pal.fg_dim, t)
    };
    let mut at = Point::new(inner.x + INSET.max(line.indent), rect.center().y);
    if line.folded {
        at.x = inner.center().x - ICON / 2.0;
    }
    if let Some(icon) = line.icon {
        let middle = at.offset(ICON / 2.0, 0.0);
        icons::draw(&brush, Rect::centered(middle, ICON, ICON), icon, ink);
        at.x += ICON + 10.0;
    }
    let mut cut = line.folded;
    if !line.folded {
        let room = (inner.right() - INSET - at.x).max(0.0);
        let face = Face::scaled(Token::Control, NAV_LABEL_SCALE);
        let (run, short) = brush.shortened(face, line.label, room, 1);
        brush.put(&run, at.offset(0.0, -run.height / 2.0), ink);
        cut = short;
        let end = Point::new(inner.right() - 12.0, rect.center().y);
        brush.text(end, END, Token::Caption, line.note, pal.fg_dim);
    }
    if cut && response.hover.is_some() {
        pane.core.with(|s| s.tip(rect, line.label));
    }
    (id, response)
}
