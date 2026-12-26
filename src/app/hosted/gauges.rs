//! Drawings with a meaning of their own: dials, and the pictures of files.
use super::Ui;
use crate::components::dial::{self, Dial};
use crate::design::file_icons::{FileIcon, FileMark};
use crate::surface::{Canvas, Ink, Pictures, Point, Rect, Side, Style};
use std::f32::consts::{FRAC_PI_2, TAU};

/// Between a dial's name and its ring.
const LABEL_GAP: f32 = 8.0;
/// Between its lowest words and the end of its room.
const FOOT: f32 = 5.0;

impl Ui<'_> {
    /// A ring that shows how much of something is in use, as wide as its room
    /// and `height` tall. The ring shrinks where there is no room for it.
    pub fn dial(&mut self, height: f32, dial: &Dial<'_>) {
        let rect = self.claim(self.width(), height);
        let (shown, percent) = dial::reading(dial.fraction, dial.primary);
        let read = if shown == percent {
            percent
        } else {
            format!("{shown}, {percent}")
        };
        let name = match dial.accessible_label.or(dial.label) {
            Some(label) => format!("{label}, {read}"),
            None => read,
        };
        self.picture(rect, &name, &mut |canvas| paint(canvas, rect, dial, shown));
    }
    /// The picture of a file or folder in the middle of `rect`, in its own
    /// colour. Its name belongs beside it: the picture is not read aloud.
    pub fn file_icon_at(&mut self, rect: Rect, icon: FileIcon) {
        self.file_icon_in(rect, icon, icon.tone.ink());
    }
    /// [`Ui::file_icon_at`] in an ink of the page's, as for a row that is greyed.
    pub fn file_icon_in(&mut self, rect: Rect, icon: FileIcon, ink: Ink) {
        let side = rect.width.min(rect.height);
        let square = Rect::centered(rect.center(), side, side);
        match icon.mark {
            FileMark::Icon(icon) => self.icon_at(square, icon, ink),
            FileMark::Badge(letters) => {
                if crate::design::icons::no_icons() {
                    return;
                }
                let size = side * FileIcon::badge_scale(letters);
                self.paint(square, &mut |canvas| {
                    canvas.text(square.center(), size, letters, ink);
                });
            }
        }
    }
}

/// Words no larger than `scale`, and small enough to fit in `width`.
fn fitted(canvas: &mut dyn Canvas, at: Point, scale: f32, width: f32, text: &str) {
    let (wide, _) = canvas.measure(Style::Code, text);
    let scale = if wide > 0.0 {
        scale.min(width.max(1.0) / wide)
    } else {
        scale
    };
    let middle = (Side::Middle, Side::Middle);
    canvas.write(at, middle, Style::Code, scale, text, Ink::STRONG);
}

fn paint(canvas: &mut dyn Canvas, rect: Rect, dial: &Dial<'_>, shown: &str) {
    let thick = dial.size.of(dial::STROKE);
    let mut top = rect.y;
    if let Some(label) = dial.label {
        let (wide, high) = canvas.measure(Style::Control, label);
        let scale = (rect.width / wide.max(1.0)).min(1.0);
        let at = Point::new(rect.center().x, rect.y);
        let sides = (Side::Middle, Side::Start);
        canvas.write(at, sides, Style::Control, scale, label, Ink::STRONG);
        top += high * scale + LABEL_GAP;
    }
    let banded = dial.capacity.is_some() || dial.reserve_capacity_band;
    let bound = dial::bound_scale();
    let (half, reach) = if banded {
        let high = canvas.measure_scaled(Style::Code, bound, "0").1;
        (high / 2.0, 1.0 + dial::CAPACITY_OFFSET)
    } else {
        (0.0, 2.0)
    };
    let down = rect.bottom() - FOOT - half - top - thick / 2.0;
    let radius = (dial.size.of(dial::DIAMETER) / 2.0)
        .min((rect.width - thick - 2.0) / 2.0)
        .min(down / reach)
        .max(0.0);
    let center = Point::new(rect.center().x, top + thick / 2.0 + radius);

    let start = FRAC_PI_2 + dial::GAP / 2.0;
    let sweep = TAU - dial::GAP;
    let on_ring = |share: f32, radius: f32| {
        let (sin, cos) = (start + sweep * share).sin_cos();
        center.offset(cos * radius, sin * radius)
    };
    let arc = |share: f32| -> Vec<Point> {
        (0..=dial::SEGMENTS)
            .map(|step| on_ring(share * step as f32 / dial::SEGMENTS as f32, radius))
            .collect()
    };
    let share = dial.fraction.unwrap_or(0.0).clamp(0.0, 1.0);
    let hot = share > dial::THRESHOLD;
    canvas.path(&arc(1.0), thick, Ink::EDGE);
    let mark = match share {
        _ if hot => Ink::DANGER,
        0.0 => Ink::FAINT,
        _ => Ink::DIM,
    };
    let from = on_ring(dial::THRESHOLD, radius - thick * 0.9);
    let to = on_ring(dial::THRESHOLD, radius + thick * 0.9);
    canvas.line(from, to, 1.4, mark);
    if share > 0.0 {
        let ink = if hot { Ink::DANGER } else { Ink::STRONG };
        canvas.path(&arc(share), thick, ink);
    }
    let inner = radius * 2.0 - thick * 2.0 - 4.0;
    fitted(canvas, center, dial::metric_scale(), inner, shown);
    if let Some(capacity) = dial.capacity {
        let at = center.offset(0.0, radius * dial::CAPACITY_OFFSET);
        fitted(canvas, at, bound, rect.width - 4.0, capacity);
    }
}
