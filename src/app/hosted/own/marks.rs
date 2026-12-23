//! Small parts: a box to tick, a ring that turns, and a heading that folds
//! what is under it.
use super::brush::{overlap, END, START};
use super::controls::{focus_ring, refuse, warmth};
use super::core::{id, Kind};
use super::flow::ROW;
use super::pane::Pane;
use super::said::{Number, Role};
use super::text::Face;
use crate::app::hosted::backend::Reading;
use crate::design::geometry::Radius;
use crate::design::{palette, typography::Token};
use crate::surface::{Point, Rect};
use std::time::Duration;

/// Answers whether it changed.
pub fn checkbox(pane: &mut Pane<'_>, label: &str, why: Option<&str>, on: &mut bool) -> bool {
    /// The desktop toolkit's own.
    const BOX: f32 = 14.0;
    const APART: f32 = 4.0;
    let face = Face::plain(Token::Body.spec().size);
    let run = pane.brush().lay_out(face, label, None);
    let rect = pane
        .flow
        .place(BOX + APART + run.width, ROW.max(run.height));
    let (own, response) = pane.sense(rect, Kind::Button, label, false);
    pane.core.with(|s| s.mark(Some(*on)));
    pane.tell(own, |said| said.role = Some(Role::CheckBox));
    let t = warmth(pane, own, &response);
    let changed = why.is_none() && response.activated();
    *on ^= changed;
    let pal = palette::current();
    let brush = pane.brush();
    let middle = Point::new(rect.x + BOX / 2.0, rect.center().y);
    let tick = Rect::centered(middle, BOX, BOX);
    brush.fill(tick, 2.0, pal.edge);
    if t > 0.0 {
        brush.outline(tick, 2.0, 1.0, pal.fg_dim.gamma_multiply(t));
    }
    if *on {
        let path = [
            middle.offset(-4.0, 0.0),
            middle.offset(0.0, 4.0),
            middle.offset(4.0, -4.0),
        ];
        brush.path(&path, false, 1.0, pal.fg);
    }
    let words = Point::new(tick.right() + APART, rect.center().y - run.height / 2.0);
    brush.put(&run, words, pal.fg_dim);
    if let Some(why) = why {
        refuse(pane, own, rect, &response, why);
    }
    focus_ring(&brush, rect, Radius::Inset.pt(), &response);
    changed
}

pub fn spinner(pane: &mut Pane<'_>, label: &str) {
    const POINTS: usize = 20;
    let rect = pane.flow.place(ROW, ROW);
    let (own, _) = pane.sense(rect, Kind::Label, label, true);
    pane.tell(own, |said| said.role = Some(Role::ProgressIndicator));
    let time = pane.core.with(|s| {
        s.again(Duration::from_millis(16));
        s.now
    });
    let from = time * std::f64::consts::TAU;
    let long = 240.0_f64.to_radians() * time.sin();
    let radius = ROW / 2.0 - 2.0;
    let arc: Vec<Point> = (0..POINTS)
        .map(|i| {
            let part = i as f64 / (POINTS - 1) as f64;
            let (sin, cos) = (from + part * long).sin_cos();
            rect.center()
                .offset(radius * cos as f32, radius * sin as f32)
        })
        .collect();
    let ink = palette::current().fg;
    pane.brush().path(&arc, false, 3.0, ink);
}

/// Answers whether it is open now.
pub fn fold(pane: &mut Pane<'_>, title: &str, status: Option<&str>, open: &mut bool) -> bool {
    let rect = pane.flow.place(pane.flow.breadth(), ROW);
    let (own, response) = pane.sense(rect, Kind::Button, title, false);
    pane.tell(own, |said| {
        said.open = Some(*open);
        said.about = status.map(str::to_owned);
    });
    let t = warmth(pane, own, &response);
    let pal = palette::current();
    let brush = pane.brush();
    let radius = Radius::Inset.pt();
    brush.fill(rect, radius, pal.hover_ground().gamma_multiply(t));
    focus_ring(&brush, rect, radius, &response);
    let ink = if response.hover.is_some() {
        pal.fg_dim
    } else {
        pal.fg_faint
    };
    const S: f32 = 3.5;
    let c = Point::new(rect.x + 6.0, rect.center().y);
    let arrow = if *open {
        [(-S, -S * 0.6), (S, -S * 0.6), (0.0, S)]
    } else {
        [(-S * 0.6, -S), (S, 0.0), (-S * 0.6, S)]
    };
    brush.shape(&arrow.map(|(x, y)| c.offset(x, y)), ink);
    let words = Point::new(rect.x + 15.0, rect.center().y);
    brush.text(words, START, Token::Overline, title, ink);
    if let Some(status) = status {
        let end = Point::new(rect.right() - 2.0, rect.center().y);
        brush.text(end, END, Token::Metadata, status, pal.fg_faint);
    }
    *open ^= response.activated();
    *open
}

/// Names something drawn. The pointer goes through it to what is under it, and
/// resting on a meter says what it means.
pub fn read_out(pane: &Pane<'_>, reading: &Reading<'_>) {
    let rect = reading.rect;
    let part = id(pane.id, (reading.name, rect.x.to_bits(), rect.y.to_bits()));
    let kind = match reading.measured {
        Some(_) => Kind::Value,
        None => Kind::Label,
    };
    pane.sense_as(part, rect, kind, reading.name, true);
    if let Some((now, full, about)) = reading.measured {
        pane.tell(part, |said| {
            said.role = Some(Role::Meter);
            said.number = Some(Number {
                now,
                least: 0.0,
                most: full,
                step: 0.0,
            });
            said.about = (!about.is_empty()).then(|| about.to_owned());
        });
        if pane.enabled {
            tip_at(pane, rect, about);
        }
    }
}

/// Shows `tip` while the pointer rests on `rect`, and leaves the pointer to
/// what is under it.
pub fn tip_at(pane: &Pane<'_>, rect: Rect, tip: &str) {
    let seen = overlap(rect, pane.clip);
    pane.core.with(|s| {
        s.about_at(rect, tip);
        if !tip.is_empty() && s.over(seen).is_some() {
            s.tip(rect, tip);
        }
    });
}
