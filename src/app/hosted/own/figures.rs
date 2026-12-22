//! Parts that say something and are not pressed: headings, figures and facts.
use super::brush::MIDDLE;
use super::core::Kind;
use super::pane::Pane;
use super::text::Face;
use crate::app::hosted::backend::Nest;
use crate::components::stat::{self, Stat, LABEL_DROP, VALUE_RISE};
use crate::components::LABEL_SHARE;
use crate::design::{palette, typography::Token};
use crate::surface::{Point, Rect};

/// A group's heading behind a short bar. A long one goes on below.
pub fn section(pane: &mut Pane<'_>, title: &str, long: bool) {
    let row = if long { Nest::RowTop } else { Nest::Row };
    let mut title = Some(title);
    pane.lay(row, &mut |parts| {
        let bar = parts.claim(3.0, 13.0);
        parts.paint(bar, &mut |canvas| {
            canvas.fill(bar, 1.0, crate::surface::Ink::ACCENT);
        });
        let Some(title) = title.take() else { return };
        let words = crate::app::hosted::backend::Words::Styled(Token::Overline, None);
        if long {
            let nest = Nest::Column(parts.left().0);
            let mut words = Some(words);
            parts.nest(nest, &mut |parts| {
                if let Some(words) = words.take() {
                    parts.words(words, title);
                }
            });
        } else {
            parts.words(words, title);
        }
    });
    if !long {
        pane.flow.space(2.0);
    }
}

/// Figures over their names, side by side, on as many rows as they need.
pub fn stats(pane: &mut Pane<'_>, stats: &[Stat<'_>]) {
    /// The least space between two of them.
    const APART: f32 = 20.0;
    if stats.is_empty() {
        return;
    }
    let brush = pane.brush();
    let wide = |token: Token, words: &str| brush.lay_out(token.into(), words, None).width;
    let widest = stats
        .iter()
        .map(|s| wide(Token::SectionTitle, s.shown()).max(wide(Token::Overline, s.label)))
        .fold(0.0, f32::max);
    let width = pane.flow.left().width;
    let columns = ((width / (widest + APART)).floor() as usize).clamp(1, stats.len());
    let height = stat::height();
    let rows = stats.len().div_ceil(columns);
    let rect = pane.flow.place(width, height * rows as f32);
    pane.sense(rect, Kind::Value, &stat::spoken(stats), true);
    let pal = palette::current();
    for (row, stats) in stats.chunks(columns).enumerate() {
        let cell = width / stats.len() as f32;
        for (i, stat) in stats.iter().enumerate() {
            let place = Rect {
                x: rect.x + i as f32 * cell,
                y: rect.y + row as f32 * height,
                width: cell,
                height,
            };
            let ink = if stat.is_active() {
                pal.fg
            } else {
                pal.fg_faint
            };
            let middle = place.center();
            let inside = brush.within(place);
            let value = middle.offset(0.0, -VALUE_RISE);
            inside.text(value, MIDDLE, Token::SectionTitle, stat.shown(), ink);
            let (name, _) = brush.shortened(Token::Overline.into(), stat.label, cell, 1);
            let corner = Point::new(
                middle.x - name.width / 2.0,
                middle.y + LABEL_DROP - name.height / 2.0,
            );
            inside.put(&name, corner, pal.fg_faint);
            if i > 0 {
                let half = height * 0.3;
                let (from, to) = (
                    Point::new(place.x, middle.y - half),
                    Point::new(place.x, middle.y + half),
                );
                brush.line(from, to, 1.0, pal.edge);
            }
        }
    }
}

/// What something is called, then what it is, each wrapped in its column.
pub fn fact(pane: &mut Pane<'_>, label: &str, value: &str) {
    let gap = pane.flow.gap.0;
    let room = pane.flow.left().width;
    let usable = (room - gap).max(0.0);
    let first = usable * LABEL_SHARE;
    let brush = pane.brush();
    let face = Face::from(Token::Body);
    let name = brush.lay_out(face, label, Some(first));
    let words = brush.lay_out(face, value, Some(usable - first));
    let rect = pane.flow.place(room, name.height.max(words.height));
    pane.sense(rect, Kind::Label, &format!("{label}: {value}"), true);
    let pal = palette::current();
    let corner = Point::new(rect.x, rect.y);
    brush.put(&name, corner, pal.fg_faint);
    brush.put(&words, corner.offset(name.width + gap, 0.0), pal.fg);
}

/// Words in a place outside the flow.
pub fn text_at(
    pane: &mut Pane<'_>,
    rect: Rect,
    style: Token,
    words: &str,
    ink: palette::Color,
    (lines, middle): (usize, bool),
) {
    let brush = pane.brush();
    let face = Face::from(style);
    let natural = brush.lay_out(face, words, None);
    let run = if natural.width <= rect.width {
        natural
    } else {
        brush.shortened(face, words, rect.width, lines.max(1)).0
    };
    let drop = if middle {
        (rect.height - run.height) / 2.0
    } else {
        0.0
    };
    let at = Rect {
        y: rect.y + drop,
        width: run.width,
        height: run.height,
        ..rect
    };
    pane.sense(at, Kind::Label, words, true);
    brush.put(&run, Point::new(at.x, at.y), ink);
}

/// Words in the letters of an added face, or nothing where there is none of
/// that name.
pub fn text_in_face(pane: &mut Pane<'_>, name: &str, style: Token, words: &str) {
    let face = Face::plain(style.spec().size);
    let brush = pane.brush();
    let light = palette::current().is_light;
    let lay = |wrap: Option<f32>| {
        pane.core.with(|s| {
            let scale = s.scale;
            let there = s.text.has_face(name);
            there.then(|| s.text.set(words, face, name, wrap, scale, light))
        })
    };
    let wrap = pane
        .flow
        .wrap(|| lay(None).map_or(0.0, |run| run.width))
        .filter(|width| width.is_finite());
    let Some(run) = lay(wrap) else { return };
    let rect = pane.flow.place(run.width, run.height);
    pane.sense(rect, Kind::Label, words, true);
    brush.put(&run, Point::new(rect.x, rect.y), palette::current().fg);
}
