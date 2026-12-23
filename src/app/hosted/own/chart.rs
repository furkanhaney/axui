//! A chart of a few series, to the look and by the arithmetic of
//! `components::chart`.
use super::brush::Brush;
use super::core::Kind;
use super::pane::Pane;
use crate::app::hosted::Charted;
use crate::components::chart::{
    band_at, color_of, cumulative, forced_pointer, legend_entries, linspace_ticks, muted,
    nearest_index, resample, tooltip_rows, y_scale, ChartSpec, Mode, TooltipRow,
    HOVERED_HAIRLINE_BRIGHTEN, LEGEND_GAP, LEGEND_LINE, SAMPLES, SWATCH,
};
use crate::design::geometry::Radius;
use crate::design::palette::{self, Color};
use crate::design::typography::Token;
use crate::surface::{Point, Rect};
use crate::text::numerals;

const TEXT: Token = Token::Caption;

fn wide(brush: &Brush<'_>, words: &str) -> f32 {
    brush.lay_out(TEXT.into(), words, None).width
}
/// Writes from a corner and answers the size.
fn write(brush: &Brush<'_>, x: f32, y: f32, words: &str, ink: Color) -> Rect {
    brush.text(Point::new(x, y), (0.0, 0.0), TEXT, words, ink)
}

/// Where the data is on the page.
struct Plot {
    rect: Rect,
    x: (f64, f64),
    top: f64,
}
impl Plot {
    fn x(&self, x: f64) -> f32 {
        let (from, to) = self.x;
        self.rect.x + ((x - from) / (to - from).max(1e-9)) as f32 * self.rect.width
    }
    fn y(&self, y: f64) -> f32 {
        self.rect.bottom() - (y / self.top) as f32 * self.rect.height
    }
}

pub fn show(pane: &mut Pane<'_>, height: f32, mode: Mode, spec: &ChartSpec<'_>) -> Charted {
    let rect = pane.flow.place(pane.flow.left().width, height);
    let (_, response) = pane.sense(rect, Kind::Picture, spec.accessible_name, false);
    let pal = palette::current();
    let brush = pane.brush();
    brush.fill(rect, Radius::Surface.pt(), pal.well);
    let mut shown = Charted {
        room: rect,
        sample: None,
        series: None,
        value: None,
    };
    let caption = || {
        if let Some(caption) = spec.caption {
            write(&brush, rect.x + 8.0, rect.y + 4.0, caption, pal.fg);
        }
    };
    let (xs, values) = resample(spec.series, SAMPLES);
    let Some((&x0, &x1)) = xs.first().zip(xs.last()) else {
        caption();
        return shown;
    };

    // Sides for the axes, and a line at the top for the caption and the names
    // of the series, or two where one has no room for both.
    let (side, foot) = if spec.compact {
        (38.0, 14.0)
    } else {
        (60.0, 18.0)
    };
    let legend = legend_entries(spec, mode);
    let item = |name: &str| SWATCH + 6.0 + wide(&brush, name);
    let legend_wide = legend.iter().map(|(name, _)| item(name)).sum::<f32>()
        + 14.0 * legend.len().saturating_sub(1) as f32;
    let caption_wide = spec.caption.map_or(0.0, |words| wide(&brush, words));
    let two_lines =
        !legend.is_empty() && caption_wide + LEGEND_GAP + legend_wide > rect.width - 16.0;
    let head = foot + 16.0 + if two_lines { LEGEND_LINE } else { 0.0 };

    let sums = cumulative(&values);
    let rows = match mode {
        Mode::Stacked => sums.last().map_or(&[][..], std::slice::from_ref),
        Mode::Lines => &values[..],
    };
    let peak = rows.iter().flatten().copied().fold(0.0, f64::max);
    let peak = if peak <= 0.0 { 1.0 } else { peak };
    let (top, y_ticks) = y_scale(peak, if spec.compact { 4 } else { 6 });
    let plot = Plot {
        rect: Rect {
            x: rect.x + side,
            y: rect.y + head,
            width: rect.width - 2.0 * side,
            height: rect.height - head - foot,
        },
        x: (x0, x1),
        top,
    };

    let pointer = forced_pointer()
        .map(|at| Point::new(at.x, at.y))
        .or(response.hover);
    shown.sample = pointer.map(|at| {
        let part = ((at.x - plot.rect.x) / plot.rect.width.max(1.0)).clamp(0.0, 1.0);
        nearest_index(&xs, x0 + (x1 - x0) * f64::from(part))
    });
    if let (Some(at), Some(sample), Mode::Stacked) = (pointer, shown.sample, mode) {
        if plot.rect.contains(at) {
            let up = (plot.rect.bottom() - at.y) / plot.rect.height.max(1.0);
            shown.series = band_at(&sums, sample, f64::from(up.clamp(0.0, 1.0)) * top);
            shown.value = shown.series.map(|series| values[series][sample]);
        }
    }

    // Under the data, which they never cross.
    for value in y_ticks {
        let y = plot.y(value.clamp(0.0, top));
        let (from, to) = (plot.rect.x, plot.rect.right());
        brush.line(Point::new(from, y), Point::new(to, y), 1.0, pal.edge);
        let label = numerals::short_count(value);
        let run = brush.lay_out(TEXT.into(), &label, None);
        let corner = Point::new(rect.x + 4.0, y - run.height / 2.0);
        brush.put(&run, corner, pal.fg_faint);
    }
    match mode {
        Mode::Stacked => bands(&brush, spec, &plot, &xs, &sums, shown.series),
        Mode::Lines => {
            for (k, (series, values)) in spec.series.iter().zip(&values).enumerate() {
                let line = points(&plot, &xs, values);
                brush.path(&bends(&line), false, 1.5, color_of(series, k));
            }
        }
    }

    // Every sample at one place is drawn over the whole width, and still
    // called by that place.
    let mut places = spec.series.iter().flat_map(|series| series.samples);
    let single = places.all(|&(x, _)| x == x0);
    if let (Some(sample), Some(at)) = (shown.sample, pointer) {
        if plot.rect.inset(-4.0).contains(at) {
            let x = plot.x(xs[sample]);
            let (from, to) = (plot.rect.y, plot.rect.bottom());
            brush.line(Point::new(x, from), Point::new(x, to), 1.0, pal.fg_faint);
            for (k, series) in spec.series.iter().enumerate() {
                let own = values[k][sample];
                if own <= 0.0 && mode == Mode::Stacked {
                    continue;
                }
                let y = if mode == Mode::Stacked {
                    sums[k][sample]
                } else {
                    own
                };
                let dot = Point::new(x, plot.y(y));
                brush.disc(dot, 5.0, pal.well);
                brush.disc(dot, 3.5, color_of(series, k));
            }
            let rows = tooltip_rows(spec, mode, &values, sample);
            let title = (spec.x_label)(if single { x0 } else { xs[sample] });
            card(&brush, rect, plot.rect, at, &title, &rows, shown.series);
        }
    }

    caption();
    if !legend.is_empty() {
        let (mut x, y) = if two_lines {
            (rect.x + 8.0, rect.y + 4.0 + LEGEND_LINE)
        } else {
            (rect.right() - 8.0 - legend_wide, rect.y + 4.0)
        };
        for (name, color) in &legend {
            let at = write(&brush, x + SWATCH + 6.0, y, name, pal.fg_dim);
            swatch(&brush, x, at.center().y, *color);
            x += item(name) + 14.0;
        }
    }
    let ticks = match spec.x_ticks {
        Some(given) => given
            .iter()
            .copied()
            .filter(|x| (x0..=x1).contains(x))
            .collect(),
        None if single => vec![x0],
        None => linspace_ticks(x0, x1, if spec.compact { 4 } else { 7 }),
    };
    for x in ticks {
        let run = brush.lay_out(TEXT.into(), &(spec.x_label)(x), None);
        let back = if spec.x_ticks.is_some() {
            run.width / 2.0
        } else {
            0.0
        };
        let most = (rect.right() - run.width).max(rect.x);
        let left = (plot.x(x) - back).clamp(rect.x, most);
        let corner = Point::new(left, rect.bottom() - run.height - 2.0);
        brush.put(&run, corner, pal.fg_faint);
    }
    shown
}

fn points(plot: &Plot, xs: &[f64], ys: &[f64]) -> Vec<Point> {
    let point = |(&x, &y): (&f64, &f64)| Point::new(plot.x(x), plot.y(y));
    xs.iter().zip(ys).map(point).collect()
}

/// The points a line turns at. Between them it is straight, and most of the
/// samples only say so again.
fn bends(line: &[Point]) -> Vec<Point> {
    turns(line).into_iter().map(|i| line[i]).collect()
}
fn turns(line: &[Point]) -> Vec<usize> {
    let mut found: Vec<usize> = Vec::new();
    for (i, &at) in line.iter().enumerate() {
        let straight = match (found.last(), line.get(i + 1)) {
            (Some(&from), Some(next)) => {
                let from = line[from];
                let turn =
                    (at.x - from.x) * (next.y - from.y) - (at.y - from.y) * (next.x - from.x);
                turn.abs() < 0.01
            }
            _ => false,
        };
        if !straight {
            found.push(i);
        }
    }
    found
}

/// Each series on top of the ones before, and a line between two.
fn bands(
    brush: &Brush<'_>,
    spec: &ChartSpec<'_>,
    plot: &Plot,
    xs: &[f64],
    sums: &[Vec<f64>],
    pointed: Option<usize>,
) {
    let pal = palette::current();
    let mut below = points(plot, xs, &vec![0.0; xs.len()]);
    let mut tops = Vec::new();
    for (k, series) in spec.series.iter().enumerate() {
        let full = color_of(series, k);
        let ink = if pointed.is_none_or(|at| at == k) {
            full
        } else {
            muted(full, pal.well)
        };
        let top = points(plot, xs, &sums[k]);
        // As wide as they can be: the soft edges of slivers add up to more
        // than there is.
        let mut corners = turns(&below);
        corners.extend(turns(&top));
        corners.sort_unstable();
        corners.dedup();
        let mut triangles = Vec::new();
        for side in corners.windows(2) {
            let (from, to) = (side[0], side[1]);
            triangles.push([below[from], top[from], below[to]]);
            triangles.push([top[from], top[to], below[to]]);
        }
        brush.triangles(&triangles, ink);
        below.clone_from(&top);
        tops.push(top);
    }
    for (k, top) in tops.iter().enumerate() {
        let ink = if pointed == Some(k) {
            palette::lerp_color(pal.well, pal.fg, HOVERED_HAIRLINE_BRIGHTEN)
        } else {
            pal.well
        };
        brush.path(&bends(top), false, 1.0, ink);
    }
}

fn swatch(brush: &Brush<'_>, x: f32, middle: f32, color: Color) {
    let at = Point::new(x + SWATCH / 2.0, middle);
    brush.fill(Rect::centered(at, SWATCH, SWATCH), 2.0, color);
}

/// What every series is where the pointer is, beside it.
fn card(
    brush: &Brush<'_>,
    rect: Rect,
    plot: Rect,
    pointer: Point,
    title: &str,
    rows: &[TooltipRow],
    pointed: Option<usize>,
) {
    const PAD: (f32, f32) = (10.0, 8.0);
    const APART: f32 = 14.0;
    let pal = palette::current();
    let line = TEXT.spec().line_height + 3.0;
    let number = |row: &TooltipRow| numerals::short_count(row.value);
    let names = rows.iter().map(|row| wide(brush, &row.name));
    let names = names.fold(0.0, f32::max);
    let numbers = rows.iter().map(|row| wide(brush, &number(row)));
    let numbers = numbers.fold(0.0, f32::max);
    let body = SWATCH + 6.0 + names + 16.0 + numbers;
    let width = body.max(wide(brush, title)) + 2.0 * PAD.0;
    let height = line * (rows.len() + 1) as f32 + 2.0 * PAD.1;
    let x = if pointer.x + APART + width <= rect.right() - 4.0 {
        pointer.x + APART
    } else {
        (pointer.x - APART - width).max(rect.x + 4.0)
    };
    let lowest = (rect.bottom() - height).max(plot.y);
    let at = Rect {
        x,
        y: (pointer.y - height / 2.0).clamp(plot.y, lowest),
        width,
        height,
    };
    brush.fill(at, Radius::Surface.pt(), pal.bg);
    brush.outline(at, Radius::Surface.pt(), 1.0, pal.edge);
    let left = at.x + PAD.0;
    let mut y = at.y + PAD.1;
    write(brush, left, y, title, pal.fg);
    for row in rows {
        y += line;
        let ink = if row.series.is_some() && row.series == pointed {
            pal.fg
        } else {
            pal.fg_dim
        };
        let name = write(brush, left + SWATCH + 6.0, y, &row.name, ink);
        if let Some(color) = row.color {
            swatch(brush, left, name.center().y, color);
        }
        let number = number(row);
        let end = at.right() - PAD.0 - wide(brush, &number);
        write(brush, end, y, &number, pal.fg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_points_a_line_turns_at_are_kept() {
        let at = |(x, y): (f32, f32)| Point::new(x, y);
        let flat = [(0.0, 5.0), (1.0, 5.0), (2.0, 5.0), (3.0, 1.0), (4.0, 1.0)].map(at);
        let found = bends(&flat);
        assert_eq!(
            found,
            [(0.0, 5.0), (2.0, 5.0), (3.0, 1.0), (4.0, 1.0)].map(at)
        );
        assert_eq!(bends(&flat[..1]).len(), 1);
        assert!(bends(&[]).is_empty());
    }
}
