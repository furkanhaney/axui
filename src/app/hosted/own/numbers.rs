//! A number that is dragged like a slider and typed like a field: a click, or
//! the focus, makes it one.
use super::brush::MIDDLE;
use super::controls::{focus_ring, warmth};
use super::core::{Id, Kind};
use super::editor::Editor;
use super::fields::{edit, line};
use super::flow::{Flow, Way};
use super::pane::Pane;
use super::said::{Number, Role};
use super::text::Face;
use crate::app::hosted::backend::{Parts as _, Quantity, Words};
use crate::app::hosted::{Cursor, Key, Shortcut};
use crate::design::geometry::Radius;
use crate::design::{palette, typography::Token};
use crate::surface::Rect;

/// What the desktop's toolkit makes of one.
const LEAST: (f32, f32) = (40.0, 18.0);
const PAD: f32 = 4.0;
/// The most digits shown after the point.
const FINEST: usize = 12;

/// Its label, then the number and its unit. Answers whether it changed.
pub fn quantity(pane: &mut Pane<'_>, shown: &Quantity<'_>, value: &mut f64) -> bool {
    if shown.alone {
        return pane.number_only(shown, value);
    }
    let own = pane.next_id();
    let known = pane.expected(own);
    let known = match known[..] {
        [width, height] => (width, height),
        _ => (0.0, LEAST.1),
    };
    let room = pane.flow.open(known);
    let flow = Flow::new(room, Way::Across, false, &[known.1]).spaced(pane.flow.gap);
    let mut row = Pane::new(pane.core, own, flow, pane.enabled).clipped(pane.clip);
    row.words(Words::Plain, shown.label);
    let changed = row.number_only(shown, value);
    let used = row.flow.used();
    pane.core.with(|s| s.measure(own, vec![used.0, used.1]));
    pane.flow.place(used.0, used.1);
    changed
}

/// [`quantity`] for a whole number.
pub fn number(
    pane: &mut Pane<'_>,
    label: &str,
    value: &mut i32,
    ends: (i32, i32),
    unit: &str,
) -> bool {
    let shown = Quantity {
        label,
        least: f64::from(ends.0),
        most: f64::from(ends.1),
        step: 1.0,
        unit,
        wording: None,
        alone: false,
    };
    let mut exact = f64::from(*value);
    quantity(pane, &shown, &mut exact);
    // It is in the range of whole numbers, as both ends are.
    let next = exact.round() as i32;
    std::mem::replace(value, next) != next
}

/// What was typed as a number, with the minus sign and the spaces numbers are
/// shown with.
fn read(words: &str) -> Option<f64> {
    let plain = |c: char| if c == '\u{2212}' { '-' } else { c };
    let words: String = words.chars().filter(|c| !c.is_whitespace()).collect();
    let number: f64 = words.chars().map(plain).collect::<String>().parse().ok()?;
    number.is_finite().then_some(number)
}

/// The number as its field shows it, without the unit.
fn worded(value: f64, shown: &Quantity<'_>) -> String {
    match shown.wording {
        Some(wording) => (wording.show)(value),
        None => written(value, shown.step),
    }
}

/// The number nearest to `value` that the field takes.
fn within(value: f64, shown: &Quantity<'_>) -> f64 {
    let (least, most) = (shown.least.min(shown.most), shown.most.max(shown.least));
    value.clamp(least, most)
}

/// How many digits after the point a step of this size needs.
fn places(step: f64) -> usize {
    (1.0 / step.abs()).log10().ceil().clamp(0.0, 12.0) as usize
}

/// A number with as many digits as it needs, and no fewer than its step does.
fn written(value: f64, step: f64) -> String {
    let same = |words: &str| {
        let near = words.parse::<f64>().unwrap_or(f64::NAN) - value;
        near.abs() <= value.abs() * 2e-6 || near.abs() <= 2e-6
    };
    let digits = |count: usize| format!("{value:.count$}");
    let short = (places(step)..FINEST).map(digits).find(|words| same(words));
    short.unwrap_or_else(|| digits(FINEST))
}

/// `value` on a whole number of the step's last digit.
fn rounded(value: f64, step: f64) -> f64 {
    let scale = 10_f64.powi(places(step) as i32);
    (value * scale).round() / scale
}

impl Pane<'_> {
    /// The number without its label.
    fn number_only(&mut self, shown: &Quantity<'_>, value: &mut f64) -> bool {
        let before = *value;
        let own = self.next_id();
        let words = |value: f64| {
            let number = worded(value, shown);
            if shown.unit.is_empty() {
                number
            } else {
                format!("{number} {}", shown.unit)
            }
        };
        let name = if shown.unit.is_empty() {
            shown.label.to_owned()
        } else {
            format!("{} ({})", shown.label, shown.unit)
        };
        let face = Face::plain(Token::Body.spec().size);
        let run = self.brush().lay_out(face, &words(before), None);
        let width = (run.width + 2.0 * PAD).max(LEAST.0);
        let rect = self.flow.place(width, LEAST.1.max(run.height));
        self.core.with(|s| {
            if let Some(to) = s.asked_number(own, *value, shown.step) {
                *value = within(rounded(to, shown.step), shown);
                if let Some(editor) = s.fields.get_mut(&own) {
                    editor.agree(&worded(*value, shown));
                }
            }
        });
        let typing = self.core.with(|s| s.has_focus(own)) && self.enabled;
        if typing {
            self.typed(own, rect, &name, face, shown, value);
        } else {
            self.core.with(|s| s.fields.remove(&own));
            self.dragged(own, rect, &name, shown, value);
            let pal = palette::current();
            let words = words(*value);
            self.brush()
                .within(rect)
                .text(rect.center(), MIDDLE, face, &words, pal.fg_dim);
        }
        self.tell(own, |said| {
            said.role = Some(Role::SpinButton);
            said.value = Some(words(*value));
            said.number = Some(Number {
                now: *value,
                least: shown.least,
                most: shown.most,
                step: shown.step,
            });
        });
        *value != before
    }

    fn dragged(&mut self, own: Id, rect: Rect, name: &str, shown: &Quantity<'_>, value: &mut f64) {
        let response = self.sense_as(own, rect, Kind::Slider, name, false);
        warmth(self, own, &response);
        self.show_cursor(rect, Cursor::ResizeAcross);
        self.core.with(|s| {
            if response.activated() {
                s.focus_on(own);
            }
            if response.drag.is_none() {
                s.exact.remove(&own);
                return;
            }
            // Slower with Shift, and never losing the fractions on the way.
            let speed = if s.mods.shift { 0.1 } else { 1.0 };
            let by = f64::from((s.moved.0 - s.moved.1) * speed) * shown.step;
            let exact = s.exact.get(&own).copied().unwrap_or(*value) + by;
            let exact = exact.clamp(shown.least.min(shown.most), shown.most.max(shown.least));
            s.exact.insert(own, exact);
            // Untouched it stays as the page gave it, whatever that is.
            if by != 0.0 {
                *value = within(rounded(exact, shown.step), shown);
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
        shown: &Quantity<'_>,
        value: &mut f64,
    ) {
        let (up, down) = self.core.with(|s| {
            let mut count = |key| s.take_keys(&Shortcut::Plain, key) as f64;
            (count(Key::ArrowUp), count(Key::ArrowDown))
        });
        let mut words = self.core.with(|s| {
            let editor = s.fields.entry(own).or_insert_with(|| {
                let words = worded(*value, shown);
                let mut editor = Editor::new(&words);
                editor.select(0, words.chars().count());
                editor
            });
            if up != down {
                let next = *value + (up - down) * shown.step;
                *value = within(rounded(next, shown.step), shown);
                let words = worded(*value, shown);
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
            // Words as they were shown stand for the value itself, which they
            // may have rounded.
            let same = words == worded(*value, shown);
            let number = match shown.wording {
                _ if same => None,
                Some(wording) => (wording.read)(&words).filter(|number| number.is_finite()),
                None => read(&words),
            };
            if let Some(number) = number {
                *value = within(number, shown);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_read_as_it_is_shown() {
        assert_eq!(read("\u{2212}1 234"), Some(-1234.0));
        assert_eq!(
            (read(" 7.6 "), read("seven"), read("")),
            (Some(7.6), None, None)
        );
    }

    #[test]
    fn it_has_as_many_digits_as_its_step_needs() {
        let shown = |step| Quantity {
            label: "",
            least: 0.0,
            most: 255.0,
            step,
            unit: "",
            wording: None,
            alone: false,
        };
        assert_eq!(within(300.0, &shown(1.0)), 255.0);
        assert_eq!((places(1.0), places(0.5), places(0.01)), (0, 1, 2));
        assert_eq!(written(7.0, 1.0), "7");
        assert_eq!(written(7.25, 0.5), "7.25");
        assert_eq!(written(0.1 + 0.2, 0.01), "0.30");
        assert_eq!(rounded(1.26, 0.1), 1.3);
    }
}
