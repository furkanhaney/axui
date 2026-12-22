//! A whole number that is dragged like a slider and typed like a field: a
//! click, or the focus, makes it one.
use super::brush::MIDDLE;
use super::controls::{focus_ring, warmth};
use super::core::{id, Id, Kind};
use super::editor::Editor;
use super::fields::{edit, line};
use super::flow::{Flow, Way};
use super::pane::Pane;
use super::text::Face;
use crate::app::hosted::backend::{Parts as _, Words};
use crate::app::hosted::{Cursor, Key, Shortcut};
use crate::design::geometry::Radius;
use crate::design::{palette, typography::Token};
use crate::surface::Rect;

/// What the desktop's toolkit makes of one.
const LEAST: (f32, f32) = (40.0, 18.0);
const PAD: f32 = 4.0;

/// Its label, then the number and its unit. Answers whether it changed.
pub fn number(
    pane: &mut Pane<'_>,
    label: &str,
    value: &mut i32,
    ends: (i32, i32),
    unit: &str,
) -> bool {
    let own = pane.next_id();
    let known = pane.expected(own);
    let known = match known[..] {
        [width, height] => (width, height),
        _ => (0.0, LEAST.1),
    };
    let room = pane.flow.open(known);
    let flow = Flow::new(room, Way::Across, false, &[known.1]).spaced(pane.flow.gap);
    let mut row = Pane::new(pane.core, own, flow, pane.enabled).clipped(pane.clip);
    row.words(Words::Plain, label);
    let changed = row.number_only(label, value, ends, unit);
    let used = row.flow.used();
    pane.core.with(|s| s.measure(own, vec![used.0, used.1]));
    pane.flow.place(used.0, used.1);
    changed
}

/// What was typed as a number, with the minus sign and the spaces numbers are
/// shown with.
fn read(words: &str) -> Option<i64> {
    let plain = |c: char| if c == '\u{2212}' { '-' } else { c };
    let words: String = words.chars().filter(|c| !c.is_whitespace()).collect();
    let number: f64 = words.chars().map(plain).collect::<String>().parse().ok()?;
    number.is_finite().then_some(number.round() as i64)
}

fn within(value: i64, (least, most): (i32, i32)) -> i32 {
    let (low, high) = (i64::from(least.min(most)), i64::from(most.max(least)));
    i32::try_from(value.clamp(low, high)).unwrap_or(least)
}

impl Pane<'_> {
    /// The number without its label.
    pub fn number_only(
        &mut self,
        label: &str,
        value: &mut i32,
        ends: (i32, i32),
        unit: &str,
    ) -> bool {
        let before = *value;
        let own = self.next_id();
        let shown = |value: i32| {
            if unit.is_empty() {
                value.to_string()
            } else {
                format!("{value} {unit}")
            }
        };
        let name = if unit.is_empty() {
            label.to_owned()
        } else {
            format!("{label} ({unit})")
        };
        let face = Face::plain(Token::Body.spec().size);
        let run = self.brush().lay_out(face, &shown(before), None);
        let width = (run.width + 2.0 * PAD).max(LEAST.0);
        let rect = self.flow.place(width, LEAST.1.max(run.height));
        let typing = self.core.with(|s| s.has_focus(own)) && self.enabled;
        if typing {
            self.typed(own, rect, &name, face, value, ends);
        } else {
            self.core.with(|s| s.fields.remove(&own));
            self.dragged(own, rect, &name, value, ends);
            let pal = palette::current();
            let brush = self.brush();
            let words = shown(*value);
            brush
                .within(rect)
                .text(rect.center(), MIDDLE, face, &words, pal.fg_dim);
        }
        *value != before
    }

    fn dragged(&mut self, own: Id, rect: Rect, name: &str, value: &mut i32, ends: (i32, i32)) {
        let response = self.sense_as(own, rect, Kind::Slider, name, false);
        warmth(self, own, &response);
        self.show_cursor(rect, Cursor::ResizeAcross);
        let part = id(own, "exact");
        self.core.with(|s| {
            if response.activated() {
                s.focus_on(own);
            }
            if response.drag.is_none() {
                s.kept.remove(&part);
                return;
            }
            // Slower with Shift, and never losing the fractions on the way.
            let speed = if s.mods.shift { 0.1 } else { 1.0 };
            let by = (s.moved.0 - s.moved.1) * speed;
            let gone = s.kept.get(&part).copied().unwrap_or(0.0) + by;
            let whole = gone.trunc();
            s.kept.insert(part, gone - whole);
            if whole != 0.0 {
                *value = within(i64::from(*value) + whole as i64, ends);
            }
        });
        let pal = palette::current();
        let ground = if response.drag.is_some() {
            pal.accent_soft
        } else if response.hover.is_some() {
            pal.well
        } else {
            pal.edge
        };
        let brush = self.brush();
        brush.fill(rect, Radius::Inset.pt(), ground);
        focus_ring(&brush, rect, Radius::Inset.pt(), &response);
    }

    fn typed(
        &mut self,
        own: Id,
        rect: Rect,
        name: &str,
        face: Face,
        value: &mut i32,
        ends: (i32, i32),
    ) {
        let (up, down) = self.core.with(|s| {
            let mut count = |key| s.take_keys(&Shortcut::Plain, key) as i64;
            (count(Key::ArrowUp), count(Key::ArrowDown))
        });
        let mut words = self.core.with(|s| {
            let editor = s.fields.entry(own).or_insert_with(|| {
                let words = value.to_string();
                let mut editor = Editor::new(&words);
                editor.select(0, words.chars().count());
                editor
            });
            if up != down {
                *value = within(i64::from(*value) + up - down, ends);
                let words = value.to_string();
                editor.agree(&words);
                editor.select(0, words.chars().count());
            }
            editor.text().to_owned()
        });
        let response = self.sense_as(own, rect, Kind::Field, name, false);
        let pal = palette::current();
        let brush = self.brush();
        brush.fill(rect, Radius::Inset.pt(), pal.well);
        let mut style = line("");
        style.face = face;
        let tall = brush.lay_out(face, "0", None).height;
        style.face.line = Some(tall);
        let lane = Rect::centered(rect.center(), rect.width - 2.0 * PAD, tall);
        let edited = edit(self, own, &response, lane, &style, &mut words);
        focus_ring(&brush, rect, Radius::Inset.pt(), &response);
        if edited.changed {
            if let Some(number) = read(&words) {
                *value = within(number, ends);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_read_as_it_is_shown() {
        assert_eq!(read("\u{2212}1 234"), Some(-1234));
        assert_eq!(read(" 7.6 "), Some(8));
        assert_eq!((read("seven"), read("")), (None, None));
        assert_eq!(within(300, (0, 255)), 255);
        assert_eq!(within(i64::MIN, (i32::MIN, 5)), i32::MIN);
    }
}
