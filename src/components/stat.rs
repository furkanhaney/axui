//! Summary statistics as a ROW, not as loose cells.
//!
//! [`crate::components::stat_value`] paints one figure over one label and owns that pairing's hard
//! parts (the label hangs under the NUMBER, not under the cell; the horizontal-only clip;
//! ellipsis before amputation). What it never owned is the composition around it — and six
//! Studio surfaces each answered that separately: cell division by equal split, by fixed
//! width, by a 2/4 column wrap at a 600 px literal; heights of 38, 42 and 52; gaps of 0, 8
//! and 10; accessibility per cell, once for the row, or not at all; and an `active` rule
//! spelled out at one call site (`value != "0" && !value.ends_with('…')`) and passed in as a
//! bare `true` at another.
//!
//! This module decides those once. A caller supplies statistics; it places nothing.

use egui::{Pos2, Rect, Sense, Stroke};

use crate::design::typography::Token;

/// `stat_value`'s vertical rhythm, owned here because the strip's height is derived from it
/// and the two must not be able to disagree.
pub(crate) const VALUE_RISE: f32 = 7.0;
pub(crate) const LABEL_DROP: f32 = 12.0;

/// A reading that was not taken. The same mark [`crate::components::dial`] paints for no reading, for the
/// same reason: an empty cell reads as a missing widget, and a "0" claims a measurement.
pub const NO_READING: &str = "—";

/// One statistic in a strip.
#[derive(Clone, Copy, Debug)]
pub struct Stat<'a> {
    value: &'a str,
    pub(crate) label: &'a str,
    active: Option<bool>,
}

impl<'a> Stat<'a> {
    /// A statistic whose emphasis the strip decides from the value itself.
    pub fn new(value: &'a str, label: &'a str) -> Self {
        Self {
            value,
            label,
            active: None,
        }
    }

    /// Override the emphasis where the value alone cannot say it — a personal best of zero is
    /// still a real reading, an unreached target is not.
    #[must_use]
    pub fn active(mut self, active: bool) -> Self {
        self.active = Some(active);
        self
    }

    pub(crate) fn is_active(&self) -> bool {
        self.active
            .unwrap_or_else(|| reads_as_a_measurement(self.value))
    }

    pub(crate) fn shown(&self) -> &str {
        let trimmed = self.value.trim();
        if trimmed.is_empty() {
            NO_READING
        } else {
            self.value
        }
    }
}

/// Whether a value claims a measurement that was actually taken.
///
/// Empty, an em dash, or a still-arriving value ("counting…") is not one. Neither is a figure
/// whose digits are all zero: "0", "0.0 %", "0 B" are the same statement as no reading, and a
/// column of them at full emphasis is noise before the eye finds the live cell. Anything else
/// — including a purely textual value like a machine name — is a reading.
fn reads_as_a_measurement(value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() || value == NO_READING || value.ends_with('…') {
        return false;
    }
    let mut digits = value.chars().filter(char::is_ascii_digit).peekable();
    if digits.peek().is_none() {
        return true;
    }
    digits.any(|digit| digit != '0')
}

/// The strip's height, derived from the type scale rather than quoted: the figure rises by
/// `VALUE_RISE` and the label drops by `LABEL_DROP` from the cell's centre, each carrying
/// half its own line box. Change a token's line height and the strip follows.
pub fn height() -> f32 {
    let above = VALUE_RISE + Token::SectionTitle.spec().line_height * 0.5;
    let below = LABEL_DROP + Token::Overline.spec().line_height * 0.5;
    above.max(below) * 2.0
}

/// The narrowest cell that can still carry these statistics: the widest value or label in the
/// set, plus breathing room on both sides. Wrapping is decided by MEASUREMENT, not by a screen
/// width — a strip of one-digit counts stays on one row where a strip of byte capacities does
/// not, and neither needs a literal.
fn cell_min_width(painter: &egui::Painter, stats: &[Stat<'_>]) -> f32 {
    const BREATHING_ROOM: f32 = 20.0;
    let widest = stats
        .iter()
        .map(|stat| {
            let value = Token::SectionTitle
                .layout_no_wrap(painter, stat.shown().to_owned(), egui::Color32::WHITE)
                .size()
                .x;
            let label = Token::Overline
                .layout_no_wrap(painter, stat.label.to_owned(), egui::Color32::WHITE)
                .size()
                .x;
            value.max(label)
        })
        .fold(0.0_f32, f32::max);
    widest + BREATHING_ROOM
}

/// Paint one contiguous row of statistics into an explicit rect: equal cells, a hairline
/// between neighbours, nothing outside. For surfaces that already own their geometry (a band
/// measured inside a card). Callers that have a `Ui` want [`strip`], which also allocates the
/// space, wraps when cells would be too narrow, and speaks the row.
pub fn strip_in(painter: &egui::Painter, rect: Rect, stats: &[Stat<'_>]) {
    if stats.is_empty() {
        return;
    }
    let cell_width = rect.width() / stats.len() as f32;
    for (index, stat) in stats.iter().enumerate() {
        let cell = Rect::from_min_size(
            Pos2::new(rect.left() + cell_width * index as f32, rect.top()),
            egui::Vec2::new(cell_width, rect.height()),
        );
        crate::components::stat_value(
            painter,
            cell,
            crate::components::labels::Value(stat.shown()),
            stat.label,
            stat.is_active(),
        );
        if index > 0 {
            separator(painter, cell.left(), rect);
        }
    }
}

/// The hairline between two neighbouring cells: three fifths of the strip, centred, so it
/// reads as a division between figures rather than as a full-height table rule.
fn separator(painter: &egui::Painter, x: f32, rect: Rect) {
    let half = rect.height() * 0.3;
    painter.line_segment(
        [
            Pos2::new(x, rect.center().y - half),
            Pos2::new(x, rect.center().y + half),
        ],
        Stroke::new(1.0, crate::design::palette::current().edge),
    );
}

/// A row of statistics across the available width, wrapping to further rows when the cells
/// would be too narrow to read rather than squeezing figures into illegible fragments.
///
/// The whole strip is ONE accessible object: a reader hears "LABEL: VALUE, LABEL: VALUE",
/// once, in order — not one announcement per cell, and not silence, which is what three of
/// the six hand-rolled versions offered.
pub fn strip(ui: &mut egui::Ui, stats: &[Stat<'_>]) -> egui::Response {
    let width = ui.available_width();
    if stats.is_empty() {
        return ui.allocate_rect(
            Rect::from_min_size(ui.cursor().min, egui::Vec2::ZERO),
            Sense::hover(),
        );
    }
    let minimum = cell_min_width(ui.painter(), stats);
    let columns = ((width / minimum).floor() as usize).clamp(1, stats.len());
    let rows: Vec<&[Stat<'_>]> = stats.chunks(columns).collect();
    let row_height = height();
    let (rect, response) = ui.allocate_exact_size(
        egui::Vec2::new(width, row_height * rows.len() as f32),
        Sense::hover(),
    );
    for (index, row) in rows.iter().enumerate() {
        let band = Rect::from_min_size(
            Pos2::new(rect.left(), rect.top() + row_height * index as f32),
            egui::Vec2::new(rect.width(), row_height),
        );
        strip_in(ui.painter(), band, row);
    }
    let words = spoken(stats);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &words));
    response
}

/// What a screen reader hears for the whole strip: every statistic, labelled, in order.
pub(crate) fn spoken(stats: &[Stat<'_>]) -> String {
    stats
        .iter()
        .map(|stat| format!("{}: {}", stat.label, stat.shown()))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw_input(width: f32, height: f32) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                egui::Vec2::new(width, height),
            )),
            ..Default::default()
        }
    }

    /// An empty strip must occupy nothing and say nothing. Both entry points guard it: the
    /// painter form returns before drawing a hairline into a row that has no cells, and the
    /// `Ui` form still allocates — a zero-size rect — because a caller that laid out around
    /// a response cannot be handed nothing at all.
    #[test]
    fn an_empty_strip_paints_nothing_and_allocates_nothing() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        // Differential: the same frame with and without the empty-strip calls. The panel
        // paints its own ground either way, so the only honest question is whether the
        // strip ADDED anything.
        let bare = ctx.run(raw_input(300.0, 120.0), |ctx| {
            egui::CentralPanel::default().show(ctx, |_ui| {});
        });
        let allocated = std::cell::Cell::new(Rect::NOTHING);
        let with_empty = ctx.run(raw_input(300.0, 120.0), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let painter = ui.painter().clone();
                strip_in(
                    &painter,
                    Rect::from_min_size(Pos2::ZERO, egui::Vec2::new(300.0, 40.0)),
                    &[],
                );
                allocated.set(strip(ui, &[]).rect);
            });
        });
        assert_eq!(
            allocated.get().size(),
            egui::Vec2::ZERO,
            "an empty strip must take no space"
        );
        assert_eq!(
            with_empty.shapes.len(),
            bare.shapes.len(),
            "an empty strip must add no shape to the frame"
        );
    }

    /// The height follows the type scale, not one of the three numbers the hand-rolled bands
    /// each picked (38, 42, 52). It is exactly the room `stat_value`'s own rhythm needs, so a
    /// token whose line box grows carries the strip with it instead of clipping inside it.
    #[test]
    fn the_strip_height_is_derived_from_the_tokens_it_paints() {
        let value_box = Token::SectionTitle.spec().line_height;
        let label_box = Token::Overline.spec().line_height;
        let expected = (VALUE_RISE + value_box * 0.5).max(LABEL_DROP + label_box * 0.5) * 2.0;
        assert_eq!(height(), expected);
        assert!(
            height() >= VALUE_RISE + value_box * 0.5 + LABEL_DROP + label_box * 0.5,
            "both line boxes must fit inside the cell they are painted in"
        );
    }

    /// The `active` rule, decided once. A figure whose digits are all zero says the same thing
    /// as no reading at all; a value that is still arriving is not a reading either; and a
    /// value with no digits (a name, a state) is one.
    #[test]
    fn a_figure_of_all_zeros_is_not_a_reading() {
        for quiet in [
            "",
            "   ",
            "0",
            "0.0",
            "0 %",
            "0.00 %",
            "0 B",
            "—",
            "counting…",
        ] {
            assert!(
                !Stat::new(quiet, "LABEL").is_active(),
                "{quiet:?} must read as no measurement"
            );
        }
        for live in ["1", "0.1 %", "128", "10 GB", "atlas-ci", "Never"] {
            assert!(
                Stat::new(live, "LABEL").is_active(),
                "{live:?} must read as a measurement"
            );
        }
    }

    /// The rule is a default, not a verdict: a personal best of zero is a real reading, and a
    /// live-looking figure can still be a placeholder the host knows about.
    #[test]
    fn an_explicit_emphasis_overrides_the_value_rule() {
        assert!(Stat::new("0", "PERSONAL BEST").active(true).is_active());
        assert!(!Stat::new("42", "TARGET").active(false).is_active());
    }

    /// An absent value shows the same mark as a dial with no reading, never an empty cell.
    #[test]
    fn an_absent_value_shows_the_no_reading_mark() {
        assert_eq!(Stat::new("", "WPM").shown(), NO_READING);
        assert_eq!(Stat::new("62", "WPM").shown(), "62");
    }

    /// Cells divide equally and ONLY the inner boundaries carry a hairline — a rule at the
    /// outer edge would double the container's own border.
    #[test]
    fn only_the_inner_boundaries_carry_a_hairline() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let output = ctx.run(raw_input(900.0, 200.0), |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    strip(
                        ui,
                        &[
                            Stat::new("128", "CURRENT STREAK"),
                            Stat::new("128", "PERSONAL BEST"),
                            Stat::new("62", "WPM"),
                        ],
                    );
                });
        });
        let rules = output
            .shapes
            .iter()
            .filter(|clipped| matches!(clipped.shape, egui::Shape::LineSegment { .. }))
            .count();
        assert_eq!(rules, 2, "three cells have two inner boundaries");
    }

    /// A shape COUNT is not a position: a `separator` that ignores its `x` argument and always
    /// draws at `rect.center().x` paints the same number of `LineSegment`s as the real thing,
    /// so it slips past a count-only witness undetected. This test reads the hairlines' actual
    /// X coordinates back out of the paint list and checks them against boundaries computed BY
    /// HAND from the same division `strip_in` uses (`rect.width() / stats.len()`), independent
    /// of the source. The fixture's centre (460.0) is deliberately off both real boundaries
    /// (310.0, 610.0), so a specimen that collapses every rule onto the centre is convicted
    /// directly rather than by accident.
    #[test]
    fn separator_x_is_the_hand_computed_cell_boundary_not_the_row_centre() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let rect = Rect::from_min_size(Pos2::new(10.0, 5.0), egui::Vec2::new(900.0, 200.0));
        let stats = [
            Stat::new("128", "CURRENT STREAK"),
            Stat::new("128", "PERSONAL BEST"),
            Stat::new("62", "WPM"),
        ];
        let output = ctx.run(raw_input(1000.0, 300.0), |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    let painter = ui.painter().clone();
                    strip_in(&painter, rect, &stats);
                });
        });

        let cell_width = rect.width() / stats.len() as f32;
        let mut expected: Vec<f32> = (1..stats.len())
            .map(|index| rect.left() + cell_width * index as f32)
            .collect();
        expected.sort_by(f32::total_cmp);

        let mut xs: Vec<f32> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::LineSegment { points, .. } => Some(points[0].x),
                _ => None,
            })
            .collect();
        xs.sort_by(f32::total_cmp);

        assert_eq!(xs.len(), expected.len(), "one hairline per inner boundary");
        for (actual, wanted) in xs.iter().zip(expected.iter()) {
            assert!(
                (actual - wanted).abs() < 0.01,
                "hairline drawn at {actual}, the real boundary is {wanted}"
            );
        }
        let centre = rect.center().x;
        assert!(
            expected
                .iter()
                .all(|boundary| (boundary - centre).abs() > 1.0),
            "fixture must keep the row's centre ({centre}) off every real boundary"
        );
        for x in &xs {
            assert!(
                (x - centre).abs() > 1.0,
                "hairline at the row's centre ({centre}) — every rule painted at `rect.center().x` \
                 is the centre-collapse specimen, not the boundary between two cells"
            );
        }
    }

    /// With three or more cells a specimen that always paints at `rect.center().x` draws every
    /// hairline at the SAME point, so the paint list holds one distinct X value where the real
    /// row holds several. Five cells give four inner boundaries to tell apart.
    #[test]
    fn separators_are_at_distinct_x_positions_with_more_than_two_cells() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let rect = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::Vec2::new(1000.0, 200.0));
        let stats = [
            Stat::new("1", "A"),
            Stat::new("2", "B"),
            Stat::new("3", "C"),
            Stat::new("4", "D"),
            Stat::new("5", "E"),
        ];
        let output = ctx.run(raw_input(1000.0, 300.0), |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    let painter = ui.painter().clone();
                    strip_in(&painter, rect, &stats);
                });
        });

        let xs: Vec<f32> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::LineSegment { points, .. } => Some(points[0].x),
                _ => None,
            })
            .collect();
        assert_eq!(
            xs.len(),
            stats.len() - 1,
            "four inner boundaries for five cells"
        );

        let mut distinct: Vec<f32> = Vec::new();
        for x in &xs {
            if !distinct.iter().any(|seen: &f32| (seen - x).abs() < 0.01) {
                distinct.push(*x);
            }
        }
        assert_eq!(
            distinct.len(),
            xs.len(),
            "every inner boundary must land at its own X — a specimen collapsing them onto \
             one point (the row's centre) would report far fewer distinct values here: {xs:?}"
        );
    }

    /// The hairline is three fifths of the strip, centred on the cell's mid-height — not the
    /// full height (a table rule) and not a zero-height point (a specimen that got the extent
    /// right but the position wrong could still slip a degenerate segment past a count).
    #[test]
    fn separator_y_extent_is_three_tenths_of_the_row_height_each_way_from_centre() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let rect = Rect::from_min_size(Pos2::new(0.0, 20.0), egui::Vec2::new(600.0, 180.0));
        let stats = [
            Stat::new("128", "CURRENT STREAK"),
            Stat::new("128", "PERSONAL BEST"),
            Stat::new("62", "WPM"),
        ];
        let output = ctx.run(raw_input(700.0, 300.0), |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    let painter = ui.painter().clone();
                    strip_in(&painter, rect, &stats);
                });
        });

        let expected_half = rect.height() * 0.3;
        let expected_top = rect.center().y - expected_half;
        let expected_bottom = rect.center().y + expected_half;

        let segments: Vec<[Pos2; 2]> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::LineSegment { points, .. } => Some(*points),
                _ => None,
            })
            .collect();
        assert_eq!(segments.len(), 2, "three cells have two inner boundaries");
        for [top, bottom] in segments {
            let (top, bottom) = if top.y <= bottom.y {
                (top, bottom)
            } else {
                (bottom, top)
            };
            assert!(
                (top.y - expected_top).abs() < 0.01,
                "hairline top at {}, expected {expected_top} (30% above centre)",
                top.y
            );
            assert!(
                (bottom.y - expected_bottom).abs() < 0.01,
                "hairline bottom at {}, expected {expected_bottom} (30% below centre)",
                bottom.y
            );
        }
    }

    /// Wrapping is decided by measurement: the same three statistics stay on one row where
    /// they fit and fall to further rows where they would be squeezed into fragments. The
    /// hand-rolled version switched at a literal 600 px regardless of what it was showing.
    #[test]
    fn a_strip_wraps_rather_than_squeezing_its_figures() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let stats = [
            Stat::new("1,284,006", "CORRECT CHARACTERS"),
            Stat::new("99.4 %", "SESSION ACCURACY"),
            Stat::new("4h 12m", "ACTIVE TIME"),
        ];
        let measure = |width: f32| {
            let mut rows = 0.0;
            let _ = ctx.run(raw_input(width, 400.0), |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        rows = strip(ui, &stats).rect.height() / height();
                    });
            });
            rows.round() as usize
        };
        assert_eq!(measure(900.0), 1, "three cells fit a wide strip");
        assert!(
            measure(260.0) > 1,
            "a strip too narrow for legible cells wraps instead of shrinking them"
        );
    }

    /// One accessible object, one sentence, in order — not one announcement per cell, and not
    /// the silence three of the six hand-rolled bands offered.
    #[test]
    fn the_row_is_spoken_once_in_order() {
        let spoken = spoken(&[
            Stat::new("128", "CURRENT STREAK"),
            Stat::new("", "PERSONAL BEST"),
        ]);
        assert_eq!(
            spoken,
            format!("CURRENT STREAK: 128, PERSONAL BEST: {NO_READING}")
        );
    }
}
