//! Things to press that the page draws itself, and the card some sit on.
use super::brush::{Brush, MIDDLE};
use super::controls::{answer, focus_ring, refuse, say, warmth};
use super::core::{id, Kind, Response};
use super::pane::Pane;
use super::said::Role;
use crate::app::hosted::backend::{Draw, Said, Spot};
use crate::app::hosted::{Handled, Row};
use crate::components::menu::Item;
use crate::design::geometry::Radius;
use crate::design::{palette, typography::Token};
use crate::surface::{Canvas, Point, Rect};

/// How far a drawing may pass its room, for a border around it.
pub const BLEED: f32 = 2.0;

/// A raised card that lifts under the pointer.
fn lifted(brush: &Brush<'_>, rect: Rect, response: &Response, t: f32) {
    let radius = Radius::Surface.pt();
    let pal = palette::current();
    let lift = rect.inset(-2.0 * t);
    // Two soft shadows, one inside the other.
    for (out, dark) in [(5.0, 26.0), (2.0, 36.0)] {
        let shade = palette::at_alpha(palette::color([0; 3]), (dark * t) as u8);
        brush.fill(lift.inset(-out), radius + out, shade);
    }
    let (ground, edge) = if response.hover.is_some() {
        (pal.hover_ground(), pal.hover_edge())
    } else {
        (pal.panel, pal.edge)
    };
    brush.fill(lift, radius, ground);
    // Edges lie half inside and half outside.
    let around = lift.inset(-0.5);
    brush.outline(around, radius, 1.0, edge);
    focus_ring(brush, rect, radius, response);
    brush.outline(around, radius, 1.0, pal.accent.gamma_multiply(0.55 * t));
}

/// A card with a picture over its title and explanation.
pub fn picture(
    pane: &mut Pane<'_>,
    (width, height): (f32, f32),
    title: &str,
    about: &str,
    selected: bool,
    paint: &mut dyn FnMut(&mut dyn Canvas, Rect),
) -> bool {
    let rect = pane.flow.place(width, height);
    let (id, response) = pane.sense(rect, Kind::Button, title, false);
    pane.core.with(|s| s.mark(Some(selected)));
    pane.tell(id, |said| said.about = Some(about.to_owned()));
    let t = warmth(pane, id, &response);
    let pal = palette::current();
    let brush = pane.brush();
    lifted(&brush, rect, &response, t);
    if selected {
        let radius = Radius::Surface.pt();
        brush.fill(rect, radius, pal.accent_soft);
        brush.outline(rect.inset(-0.9), radius, 1.8, pal.accent);
        focus_ring(&brush, rect, radius, &response);
    }
    let side = (rect.width * 0.5).min(rect.height - 92.0).max(24.0);
    let middle = Point::new(rect.center().x, rect.y + 14.0 + side / 2.0);
    let art = Rect::centered(middle, side, side);
    paint(&mut brush.within(art.inset(-BLEED)), art);
    let ink = if selected { pal.accent } else { pal.fg };
    let at = Point::new(middle.x, art.bottom() + 22.0);
    brush.text(at, MIDDLE, Token::CardTitle, title, ink);
    let run = brush.lay_out(Token::Metadata.into(), about, Some(rect.width - 24.0));
    let corner = Point::new(middle.x - run.width / 2.0, art.bottom() + 38.0);
    brush.put(&run, corner, pal.fg_dim);
    response.activated()
}

/// A button the page paints, in the flow or over something.
pub fn painted(
    pane: &mut Pane<'_>,
    spot: &Spot<'_>,
    name: &str,
    said: Said,
    paint: &mut dyn FnMut(&mut dyn Canvas, Rect, Row),
) -> Row {
    let (rect, own) = match *spot {
        Spot::Next(width, height)
        | Spot::Card(width, height)
        | Spot::Refusing { width, height, .. } => {
            let rect = pane.flow.place(width, height);
            (rect, pane.next_id())
        }
        // It takes no place in the flow, so it takes none in its order.
        Spot::Over { rect, .. } => (rect, id(pane.id, ("painted over", name))),
    };
    let response = pane.sense_as(own, rect, Kind::Button, name, false);
    let (is, role) = match said {
        Said::Button => (None, None),
        Said::Choice(is) => (Some(is), Some(Role::RadioButton)),
        Said::Toggle(is) => (Some(is), Some(Role::CheckBox)),
    };
    pane.core.with(|s| s.mark(is));
    if role.is_some() {
        pane.tell(own, |said| said.role = role);
    }
    let t = warmth(pane, own, &response);
    let brush = pane.brush();
    match spot {
        Spot::Card(..) => lifted(&brush, rect, &response, t),
        Spot::Over { tooltip, .. } => say(pane, rect, &response, tooltip),
        Spot::Next(..) | Spot::Refusing { .. } => {}
    }
    let row = answer(&response);
    paint(&mut brush.within(rect.inset(-BLEED)), rect, row);
    let radius = match spot {
        Spot::Card(..) => Radius::Surface,
        _ => Radius::Inset,
    };
    focus_ring(&brush, rect, radius.pt(), &response);
    if let Spot::Refusing { why, .. } = *spot {
        refuse(pane, own, rect, &response, why);
    }
    row
}

/// A row that is pressed as a whole, with parts of its own on it.
pub fn handle(
    pane: &mut Pane<'_>,
    height: f32,
    (name, said): (&str, Said),
    menu: &[Item<'_>],
    draw: Draw<'_>,
) -> Handled {
    let rect = pane.flow.place(pane.flow.breadth(), height);
    let (own, response) = pane.sense(rect, Kind::Button, name, false);
    let is = match said {
        Said::Button => None,
        Said::Choice(is) | Said::Toggle(is) => Some(is),
    };
    pane.core.with(|s| s.mark(is));
    if matches!(said, Said::Toggle(_)) {
        pane.tell(own, |said| said.role = Some(Role::CheckBox));
    }
    let chosen = super::menu::context(pane.core, own, &response, menu);
    let flow = super::flow::Flow::new(rect, super::flow::Way::Across, false, &[height]);
    pane.inner(id(own, "on it"), flow.spaced(pane.flow.gap), draw);
    focus_ring(&pane.brush(), rect, Radius::Inset.pt(), &response);
    let mods = pane.core.with(|s| s.mods);
    Handled {
        clicked: response.activated(),
        other_clicked: response.other_click.is_some(),
        shift: mods.shift,
        command: mods.command,
        chosen,
    }
}
