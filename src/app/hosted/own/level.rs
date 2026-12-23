//! A game's level and how far it has come, to the look of
//! `components::level`.
use super::controls::{focus_ring, say, warmth};
use super::core::Kind;
use super::icons;
use super::pane::Pane;
use super::said::{Number, Role};
use crate::components::level::{
    count_text, Level, Step, ARROW, ARROW_GAP, BAR_MAX, BAR_MIN, BAR_THICK, HEIGHT, PAD,
};
use crate::design::icons::Icon;
use crate::design::{palette, typography::Token};
use crate::surface::{Point, Rect};

/// Answers its place, and which way an arrow asked to go.
pub fn capsule(pane: &mut Pane<'_>, room: Rect, level: &Level<'_>) -> (Rect, Option<i32>) {
    let brush = pane.brush();
    let label = brush.lay_out(Token::Overline.into(), level.label, None);
    let number = level.level.to_string();
    let number = brush.lay_out(Token::SectionTitle.into(), &number, None);
    let count = brush.lay_out(Token::Body.into(), &count_text(level), None);
    let arrows = if level.steps.is_some() {
        2.0 * (ARROW + ARROW_GAP)
    } else {
        0.0
    };
    let words = label.width + 7.0 + arrows + number.width;
    let fixed = PAD + words + PAD + 1.0 + PAD + 10.0 + count.width + PAD;
    let bar = (room.width - fixed).clamp(BAR_MIN, BAR_MAX);
    let rect = Rect {
        x: room.x,
        y: room.center().y - HEIGHT / 2.0,
        width: fixed + bar,
        height: HEIGHT,
    };
    let (own, _) = pane.sense(rect, Kind::Value, level.accessible_name, true);
    pane.tell(own, |said| {
        said.role = Some(Role::ProgressIndicator);
        said.number = Some(Number {
            now: f64::from(level.done),
            least: 0.0,
            most: f64::from(level.total),
            step: 0.0,
        });
    });
    let pal = palette::current();
    brush.fill(rect, HEIGHT / 2.0, pal.panel);
    brush.outline(rect, HEIGHT / 2.0, 1.0, pal.edge);
    let y = rect.center().y;
    let mut x = rect.x + PAD;
    let brush = pane.brush();
    brush.put(&label, Point::new(x, y - label.height / 2.0), pal.fg_dim);
    x += label.width + 7.0;
    let mut asked = None;
    if let Some([back, _]) = level.steps {
        let at = Point::new(x + ARROW / 2.0, y);
        if arrow(pane, at, back, Icon::Back) {
            asked = Some(-1);
        }
        x += ARROW + ARROW_GAP;
    }
    brush.put(&number, Point::new(x, y - number.height / 2.0), pal.fg);
    x += number.width;
    if let Some([_, on]) = level.steps {
        x += ARROW_GAP;
        let at = Point::new(x + ARROW / 2.0, y);
        if arrow(pane, at, on, Icon::Forward) {
            asked = Some(1);
        }
        x += ARROW;
    }
    x += PAD;
    brush.line(
        Point::new(x, y - 8.0),
        Point::new(x, y + 8.0),
        1.0,
        pal.edge,
    );
    x += 1.0 + PAD;
    let track = Rect {
        x,
        y: y - BAR_THICK / 2.0,
        width: bar,
        height: BAR_THICK,
    };
    steps(pane, track, level.done, level.total);
    x += bar + 10.0;
    brush.put(&count, Point::new(x, y - count.height / 2.0), pal.fg_dim);
    (rect, asked)
}

fn arrow(pane: &mut Pane<'_>, middle: Point, step: Step<'_>, icon: Icon) -> bool {
    let rect = Rect::centered(middle, ARROW, ARROW);
    let pal = palette::current();
    if !step.open {
        // It is shut, and still says why.
        let (own, response) = pane.sense(rect, Kind::Label, step.label, false);
        pane.tell(own, |said| {
            said.role = Some(Role::Button);
            said.off = true;
        });
        say(pane, rect, &response, step.label);
        let ink = pal.fg_faint.gamma_multiply(0.5);
        icons::draw(&pane.brush(), rect.inset(3.0), icon, ink);
        return false;
    }
    let (own, response) = pane.sense(rect, Kind::Button, step.label, false);
    warmth(pane, own, &response);
    say(pane, rect, &response, step.label);
    let hot = response.hover.is_some();
    let brush = pane.brush();
    if hot {
        brush.disc(middle, ARROW / 2.0, pal.edge);
    }
    let ink = if hot { pal.fg } else { pal.fg_dim };
    icons::draw(&brush, rect.inset(3.0), icon, ink);
    focus_ring(&brush, rect, ARROW / 2.0, &response);
    response.activated()
}

/// A cell for each step while they can be told apart, then a plain bar.
fn steps(pane: &Pane<'_>, rect: Rect, done: u32, total: u32) {
    let pal = palette::current();
    let brush = pane.brush();
    let total = total.max(1);
    let done = done.min(total);
    let count = total as f32;
    let gap = if rect.width / count > 5.0 { 2.0 } else { 1.0 };
    let cell = (rect.width - gap * (count - 1.0)) / count;
    if cell < 2.0 {
        let radius = rect.height / 2.0;
        brush.fill(rect, radius, pal.edge);
        if done > 0 {
            let width = rect.width * done as f32 / count;
            brush.fill(Rect { width, ..rect }, radius, pal.fg_dim);
        }
        return;
    }
    for step in 0..total {
        let at = Rect {
            x: rect.x + step as f32 * (cell + gap),
            width: cell,
            ..rect
        };
        let ink = if step < done { pal.fg_dim } else { pal.edge };
        brush.fill(at, 2.0, ink);
    }
}
