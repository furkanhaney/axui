//! Buttons and the other small parts, to the look `components` gives them on
//! the desktop.
use super::brush::{Brush, MIDDLE, START};
use super::core::{id, Id, Kind, Response};
use super::flow::{Flow, Way, GAP};
use super::icons;
use super::pane::Pane;
use super::said::Role;
use super::text::{Face, Run};
use crate::app::hosted::backend::Look;
use crate::app::hosted::{Chip, Row, SplitPressed, SplitTool};
use crate::components::controls::{SPLIT_GAP, SPLIT_ICON, SPLIT_PAD, SPLIT_SUFFIX_W};
use crate::components::{lerp_color, ChipKind, DialogFooter, ToolbarActionKind};
use crate::components::{BAND_CHIP_COUNT_GAP, BAND_CHIP_PAD, BAND_CONTROL_H};
use crate::design::geometry::{Height, Radius};
use crate::design::icons::Icon;
use crate::design::{palette, typography::Token};
use crate::surface::{Point, Rect};
use std::rc::Rc;

/// Shows a control's tooltip while the pointer rests on it.
pub fn say(pane: &Pane<'_>, rect: Rect, response: &Response, tooltip: &str) {
    pane.core.with(|s| s.about(rect, tooltip));
    if response.hover.is_some() && !tooltip.is_empty() {
        pane.core.with(|s| s.tip(rect, tooltip));
    }
}

/// The mark of the keyboard's focus, inside a control's edge.
pub fn focus_ring(brush: &Brush<'_>, rect: Rect, radius: f32, response: &Response) {
    if response.focused {
        let accent = palette::current().accent;
        brush.outline(rect.inset(1.0), radius, 2.0, accent);
    }
}

pub fn warmth(pane: &Pane<'_>, id: Id, response: &Response) -> f32 {
    let over = response.hover.is_some();
    pane.core.with(|s| s.warmth(id, over))
}

pub fn answer(response: &Response) -> Row {
    Row {
        clicked: response.activated(),
        double_clicked: response.double,
        pointed: response.hover.is_some() || response.focused,
    }
}

pub fn button(pane: &mut Pane<'_>, width: f32, label: &str, primary: bool) -> Row {
    answer(&pressed(pane, width, label, primary).2)
}

fn pressed(pane: &mut Pane<'_>, width: f32, label: &str, primary: bool) -> (Id, Rect, Response) {
    let rect = pane.flow.place(width, Height::Button.pt());
    let radius = rect.height / 2.0;
    let (id, response) = pane.sense(rect, Kind::Button, label, false);
    let t = warmth(pane, id, &response);
    let pal = palette::current();
    let (fill, edge, line) = if primary {
        let warm = pal.accent.gamma_multiply(0.55);
        (lerp_color(pal.accent_soft, warm, t * 0.6), pal.accent, 1.4)
    } else {
        (lerp_color(pal.well, pal.edge, t), pal.edge, 1.0)
    };
    let brush = pane.brush();
    brush.fill(rect, radius, fill);
    brush.outline(rect, radius, line, edge);
    focus_ring(&brush, rect, radius, &response);
    let words = brush.within(rect);
    words.text(rect.center(), MIDDLE, Token::Control, label, pal.fg);
    (id, rect, response)
}

/// A toolbar button, with a word or without.
pub struct Tool<'a> {
    pub icon: Icon,
    pub label: Option<&'a str>,
    /// What a screen reader says.
    pub name: &'a str,
    pub tooltip: &'a str,
    pub kind: ToolbarActionKind,
    /// For one that stays pressed.
    pub on: Option<bool>,
}

pub fn tool(pane: &mut Pane<'_>, tool: &Tool<'_>) -> Row {
    const ICON: f32 = 15.0;
    const PAD: f32 = 9.0;
    const SPACE: f32 = 7.0;
    let height = Height::Control.pt();
    let width = tool.label.map_or(height, |label| {
        let words = pane.brush().lay_out(Token::Control.into(), label, None);
        2.0 * PAD + ICON + SPACE + words.width
    });
    let rect = pane.flow.place(width, height);
    let radius = height / 2.0;
    let (id, response) = pane.sense(rect, Kind::Button, tool.name, false);
    pane.core.with(|s| s.mark(tool.on));
    let t = warmth(pane, id, &response);
    say(pane, rect, &response, tool.tooltip);
    let pal = palette::current();
    let (fill, ring, ink) = match tool.kind {
        ToolbarActionKind::Neutral => (
            lerp_color(pal.panel, pal.edge, t),
            pal.edge,
            lerp_color(pal.fg_dim, pal.fg, t),
        ),
        ToolbarActionKind::Selected => (
            lerp_color(pal.accent_soft, pal.accent.gamma_multiply(0.28), t),
            lerp_color(pal.accent.gamma_multiply(0.72), pal.accent, t),
            pal.fg,
        ),
        ToolbarActionKind::Danger => (
            lerp_color(pal.panel, pal.danger.gamma_multiply(0.20), t),
            lerp_color(pal.edge, pal.danger.gamma_multiply(0.82), t),
            lerp_color(pal.fg_dim, pal.danger, t),
        ),
    };
    let brush = pane.brush();
    brush.fill(rect, radius, fill);
    brush.outline(rect, radius, 1.0, ring);
    focus_ring(&brush, rect, radius, &response);
    let middle = match tool.label {
        Some(_) => Point::new(rect.x + PAD + ICON / 2.0, rect.center().y),
        None => rect.center(),
    };
    icons::draw(&brush, Rect::centered(middle, ICON, ICON), tool.icon, ink);
    if let Some(label) = tool.label {
        let at = middle.offset(ICON / 2.0 + SPACE, 0.0);
        brush.text(at, START, Token::Control, label, ink);
    }
    answer(&response)
}

/// Two joined buttons in one capsule.
pub fn split(pane: &mut Pane<'_>, tool: SplitTool<'_>) -> SplitPressed {
    let height = Height::Control.pt();
    let words = pane
        .brush()
        .lay_out(Token::Control.into(), tool.label, None);
    let needed = 2.0 * SPLIT_PAD + SPLIT_ICON + SPLIT_GAP + words.width;
    let main_width = tool.least.max(needed);
    let rect = pane.flow.place(main_width + SPLIT_SUFFIX_W, height);
    let main = Rect {
        width: main_width,
        ..rect
    };
    let end = Rect {
        x: main.right(),
        width: SPLIT_SUFFIX_W,
        ..rect
    };
    let radius = height / 2.0;
    let pal = palette::current();
    pane.brush().fill(rect, radius, pal.panel);
    let mut half = |part: Rect, name: &str, tooltip: &str| {
        let (id, response) = pane.sense(part, Kind::Button, name, false);
        let t = warmth(pane, id, &response);
        say(pane, part, &response, tooltip);
        // The whole capsule, cut to this half, so only the outer end is round.
        let brush = pane.brush().within(part);
        if t > 0.0 {
            brush.fill(rect, radius, lerp_color(pal.panel, pal.edge, t));
        }
        focus_ring(&brush, rect, radius, &response);
        response.activated()
    };
    let (icon, name, tooltip) = tool.end;
    let pressed = SplitPressed {
        main: half(main, tool.name, tool.tooltip),
        end: half(end, name, tooltip),
    };
    let brush = pane.brush();
    brush.outline(rect, radius, 1.0, pal.edge);
    let rule = Rect {
        x: end.x - 0.5,
        y: rect.y + 6.0,
        width: 1.0,
        height: height - 12.0,
    };
    brush.fill(rule, 0.0, pal.edge);
    let picture = |middle| Rect::centered(middle, SPLIT_ICON, SPLIT_ICON);
    let first = Point::new(rect.x + SPLIT_PAD + SPLIT_ICON / 2.0, rect.center().y);
    icons::draw(&brush, picture(first), tool.icon, pal.fg_dim);
    let at = first.offset(SPLIT_ICON / 2.0 + SPLIT_GAP, 0.0);
    brush.text(at, START, Token::Control, tool.label, pal.fg);
    icons::draw(&brush, picture(end.center()), icon, pal.fg_dim);
    pressed
}

/// A round icon button over a picture.
pub fn over(pane: &mut Pane<'_>, at: Point, icon: Icon, label: &str, tooltip: &str) -> Row {
    let side = Height::Chip.pt();
    let rect = Rect {
        x: at.x,
        y: at.y,
        width: side,
        height: side,
    };
    let id = id(pane.id, ("over", label));
    let response = pane.sense_as(id, rect, Kind::Button, label, false);
    let t = warmth(pane, id, &response);
    say(pane, rect, &response, tooltip);
    let pal = palette::current();
    let brush = pane.brush();
    let ring = lerp_color(pal.edge, pal.accent.gamma_multiply(0.5), t);
    brush.fill(rect, side / 2.0, lerp_color(pal.panel, pal.edge, t));
    brush.outline(rect, side / 2.0, 1.0, ring);
    focus_ring(&brush, rect, side / 2.0, &response);
    let ink = lerp_color(pal.fg_dim, pal.fg, t);
    icons::draw(&brush, rect.inset(7.0), icon, ink);
    answer(&response)
}

/// A capsule that is one of several, of which one may be chosen.
pub fn chip(pane: &mut Pane<'_>, chip: Chip<'_>, selected: bool) -> Row {
    let height = BAND_CONTROL_H;
    let words = pane
        .brush()
        .lay_out(Token::Control.into(), chip.label, None);
    let count = chip
        .count
        .map(|count| pane.brush().lay_out(Token::Metadata.into(), count, None));
    let beside = |run: &Rc<Run>| BAND_CHIP_COUNT_GAP + run.width;
    let wide = words.width + count.as_ref().map_or(0.0, beside);
    let rect = pane.flow.place(wide + BAND_CHIP_PAD, height);
    let (id, response) = pane.sense(rect, Kind::Button, &chip.heard(), false);
    pane.core.with(|s| s.mark(Some(selected)));
    let t = warmth(pane, id, &response);
    let pal = palette::current();
    let brush = pane.brush();
    let radius = height / 2.0;
    let (fill, width, ring, ink) = if selected {
        (pal.accent_soft, 1.4, pal.accent, pal.fg)
    } else {
        let ring = lerp_color(pal.edge, pal.accent.gamma_multiply(0.5), t);
        (lerp_color(pal.panel, pal.edge, t), 1.0, ring, pal.fg_dim)
    };
    brush.fill(rect, radius, fill);
    // Half of the edge is outside.
    brush.outline(rect.inset(-width / 2.0), radius, width, ring);
    focus_ring(&brush, rect, radius, &response);
    let middle = rect.center();
    let left = middle.x - wide / 2.0;
    let corner = |x: f32, run: &Run| Point::new(x, middle.y - run.height / 2.0);
    brush.put(&words, corner(left, &words), ink);
    if let Some(count) = &count {
        let dim = if selected { pal.fg_dim } else { pal.fg_faint };
        let x = left + words.width + BAND_CHIP_COUNT_GAP;
        brush.put(count, corner(x, count), dim);
    }
    answer(&response)
}

/// A small button that says how grave it is.
pub fn act(pane: &mut Pane<'_>, label: &str, name: &str, kind: ChipKind) -> Row {
    answer(&acted(pane, label, name, kind).2)
}

/// One that cannot act now, and says why.
pub fn refusing(pane: &mut Pane<'_>, look: Look, label: &str, why: &str) -> Row {
    let (id, rect, response) = match look {
        Look::Primary(width) => pressed(pane, width, label, true),
        Look::Act(kind) => acted(pane, label, label, kind),
    };
    refuse(pane, id, rect, &response, why);
    answer(&response)
}

/// Shows that a part put on the page refuses, and `why` once somebody tries it.
/// It can still be reached, for who wants to know.
pub fn refuse(pane: &Pane<'_>, id: Id, rect: Rect, response: &Response, why: &str) {
    pane.tell(id, |said| said.off = true);
    let (pal, brush) = (palette::current(), pane.brush());
    let radius = rect.height / 2.0;
    brush.fill(rect, radius, pal.bg.gamma_multiply(0.55));
    if response.held.is_some() || response.activated() {
        brush.outline(rect, radius, 1.4, pal.danger.gamma_multiply(0.85));
    }
    say(pane, rect, response, why);
    if response.activated() {
        pane.core.with(|s| s.focus_on(id));
    }
    if response.focused {
        pane.core.with(|s| s.explain(rect, why));
    }
}

fn acted(pane: &mut Pane<'_>, label: &str, name: &str, kind: ChipKind) -> (Id, Rect, Response) {
    let height = Height::Chip.pt();
    let radius = height / 2.0;
    let words = pane.brush().lay_out(Token::Control.into(), label, None);
    let rect = pane.flow.place(words.width + 22.0, height);
    let (id, response) = pane.sense(rect, Kind::Button, name, false);
    let t = warmth(pane, id, &response);
    let pal = palette::current();
    let (fill, ring, ink) = match kind {
        ChipKind::Neutral => (
            lerp_color(pal.panel, pal.edge, t),
            lerp_color(pal.edge, pal.accent.gamma_multiply(0.5), t),
            lerp_color(pal.fg_dim, pal.fg, t),
        ),
        ChipKind::Success => (
            pal.ok.gamma_multiply(0.22 + 0.1 * t),
            lerp_color(pal.ok.gamma_multiply(0.72), pal.ok, t),
            lerp_color(pal.ok, pal.fg, t),
        ),
        ChipKind::Danger => (
            lerp_color(pal.panel, pal.danger.gamma_multiply(0.22), t),
            lerp_color(pal.edge, pal.danger.gamma_multiply(0.7), t),
            lerp_color(pal.fg_dim, pal.danger, t),
        ),
    };
    let brush = pane.brush();
    brush.fill(rect, radius, fill);
    brush.outline(rect, radius, 1.0, ring);
    focus_ring(&brush, rect, radius, &response);
    brush.text(rect.center(), MIDDLE, Token::Control, label, ink);
    (id, rect, response)
}

/// Words that open a page in the person's browser.
pub fn link(pane: &mut Pane<'_>, label: &str, url: &str) -> Row {
    let brush = pane.brush();
    let wrap = pane
        .flow
        .wrap(|| brush.lay_out(Token::Body.into(), label, None).width);
    let run = brush.lay_out(Token::Body.into(), label, wrap);
    let rect = pane.flow.place(run.width, run.height);
    let (id, response) = pane.sense(rect, Kind::Button, label, false);
    pane.tell(id, |said| said.role = Some(Role::Link));
    warmth(pane, id, &response);
    say(pane, rect, &response, url);
    let accent = palette::current().accent;
    brush.put(&run, Point::new(rect.x, rect.y), accent);
    // Around the words and not over them.
    focus_ring(&brush, rect.inset(-3.0), Radius::Inset.pt(), &response);
    if response.hover.is_some() {
        let y = rect.bottom() - 1.5;
        let (from, to) = (Point::new(rect.x, y), Point::new(rect.right(), y));
        brush.line(from, to, 1.0, accent);
    }
    if response.activated() {
        pane.core.with(|s| s.out.links.push(url.to_owned()));
    }
    answer(&response)
}

/// A few choices in one capsule. Answers a clicked one that was not chosen.
pub fn segments(pane: &mut Pane<'_>, options: &[(&str, bool)]) -> Option<usize> {
    const PAD: f32 = 16.0;
    const HEIGHT: f32 = crate::components::settings::SEG_PICK_HEIGHT;
    const RADIUS: f32 = HEIGHT / 2.0;
    let pal = palette::current();
    let brush = pane.brush();
    let widths: Vec<f32> = options
        .iter()
        .map(|(label, _)| brush.lay_out(Token::Control.into(), label, None).width + 2.0 * PAD)
        .collect();
    let strip = pane.flow.place(widths.iter().sum(), HEIGHT);
    let mut x = strip.x;
    let mut clicked = None;
    for (i, (&(label, selected), &width)) in options.iter().zip(&widths).enumerate() {
        let rect = Rect { x, width, ..strip };
        x += width;
        let (id, response) = pane.sense(rect, Kind::Button, label, false);
        pane.core.with(|s| s.mark(Some(selected)));
        let t = warmth(pane, id, &response);
        // A piece of the whole capsule, so only its ends are round. The chosen
        // one has it too, behind the corners of its own capsule.
        let warm = if selected { 0.0 } else { t };
        let ground = lerp_color(pal.panel, pal.edge, warm);
        brush.within(rect).fill(strip, RADIUS, ground);
        if selected {
            brush.fill(rect, RADIUS, pal.accent_soft);
        }
        let ink = if selected { pal.accent } else { pal.fg_dim };
        brush.text(rect.center(), MIDDLE, Token::Control, label, ink);
        focus_ring(&brush, rect, RADIUS, &response);
        if response.activated() && !selected {
            clicked = Some(i);
        }
    }
    // Over the grounds of both neighbours, so after all of them.
    let mut x = strip.x;
    for (pair, width) in options.windows(2).zip(&widths) {
        x += width;
        if pair.iter().all(|(_, selected)| !selected) {
            let (from, to) = (strip.y + 5.0, strip.bottom() - 5.0);
            brush.line(Point::new(x, from), Point::new(x, to), 1.0, pal.edge);
        }
    }
    brush.outline(strip, RADIUS, 1.0, pal.edge);
    clicked
}

/// The rule between two groups of a band's buttons.
pub fn group_rule(pane: &mut Pane<'_>) {
    // As far from its neighbours whatever the row's own gap.
    let apart = (10.0 - pane.flow.gap.0).max(0.0);
    pane.flow.space(apart);
    let rect = pane.flow.place(1.0, 16.0);
    pane.brush().fill(rect, 0.0, palette::current().edge);
    pane.flow.space(apart);
}

/// A dialog's closing buttons at its right, the main one outermost, each as
/// wide as its label asks.
pub fn footer(pane: &mut Pane<'_>, secondary: &str, primary: &str) -> DialogFooter {
    let height = Height::Button.pt();
    let left = pane.flow.left();
    let room = pane.flow.place(left.width, height);
    let id = pane.next_id();
    let flow = Flow::new(room, Way::Back, false, &[height]);
    let mut row = Pane::new(pane.core, id, flow, pane.enabled).clipped(pane.clip);
    let width = |label: &str, row: &Pane<'_>| {
        let words = row.brush().lay_out(Token::Control.into(), label, None);
        (words.width + 44.0).max(96.0)
    };
    let wide = width(primary, &row);
    let primary = button(&mut row, wide, primary, true);
    row.flow.space(GAP.0);
    let wide = width(secondary, &row);
    let secondary = button(&mut row, wide, secondary, false);
    DialogFooter {
        primary_clicked: primary.clicked,
        secondary_clicked: secondary.clicked,
    }
}

/// Keys and what they do: the keys in a column as wide as the widest, or over
/// what they do where there is no room for two columns.
pub fn shortcuts(pane: &mut Pane<'_>, rows: &[(&str, &str)]) {
    const COLUMN: f32 = 16.0;
    const LEAST: f32 = 140.0;
    let (mono, body) = (Face::from(Token::Mono), Face::from(Token::Body));
    let pal = palette::current();
    let brush = pane.brush();
    let keys = rows
        .iter()
        .map(|(keys, _)| brush.lay_out(mono, keys, None).width)
        .fold(0.0, f32::max);
    let room = pane.flow.breadth();
    let stacked = room < keys + COLUMN + LEAST;
    for (i, (chord, action)) in rows.iter().enumerate() {
        if i > 0 {
            pane.flow.space(if stacked { 8.0 } else { 4.0 });
        }
        let name = format!("{chord}: {action}");
        if stacked {
            let met = pane.core.with(|s| s.regions.len());
            pane.write(mono, chord, Token::Mono.color(pal));
            pane.write(body, action, pal.fg_dim);
            if let Some(rect) = pane.core.with(|s| s.as_one(met)) {
                pane.sense(rect, Kind::Label, &name, true);
            }
            continue;
        }
        let action_room = room - keys - COLUMN;
        let words = brush.lay_out(body, action, Some(action_room));
        let chord_run = brush.lay_out(mono, chord, None);
        let rect = pane.flow.place(room, words.height.max(chord_run.height));
        pane.sense(rect, Kind::Label, &name, true);
        let corner = Point::new(rect.x, rect.y);
        brush.put(&chord_run, corner, Token::Mono.color(pal));
        brush.put(&words, corner.offset(keys + COLUMN, 0.0), pal.fg_dim);
    }
}
