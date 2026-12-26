//! What of `chart` is drawn with egui, for apps written to egui itself.
use super::*;
use crate::design::geometry::Radius;
use crate::design::typography::Token;
use crate::text::numerals;
use egui::{Color32, Pos2, Rect, Sense, Stroke, Vec2};

/// What painting a chart hands back: the allocated [`egui::Response`] plus, when the
/// pointer is over it, the index into each series' resampled grid nearest the pointer — a
/// caller can build a readout of its own from this, beside the chart's own crosshair and
/// tooltip.
pub struct ChartResponse {
    pub response: egui::Response,
    pub hovered_sample: Option<usize>,
    /// The index into `spec.series` of the band the pointer sits over — the stacked
    /// cumulative interval containing the pointer's data-space y at `hovered_sample`. Only
    /// ever `Some` in [`Mode::Stacked`] (a [`Mode::Lines`] chart has no filled interval a
    /// point can be "inside"); `None` when the pointer is outside the plot rect, or over it
    /// but above the tallest band at that sample (real headroom the chart's own `y_max`
    /// reserves for a taller sample elsewhere). The hovered band is the one `paint` keeps
    /// at full colour, muting every other band toward the plot background.
    pub hovered_series: Option<usize>,
    /// `spec.series[hovered_series]`'s OWN resampled value (not the cumulative stack
    /// height) at `hovered_sample` — the number a caller's hover caption reads out, e.g.
    /// "research · 118,402 lines". The kit computes the number; the words stay the
    /// caller's, same as [`ChartSpec::caption`].
    pub hovered_value: Option<f64>,
}

/// Paint a stacked-area chart: opaque bands, cumulative sum, in `spec.series` order.
pub fn stacked_area(ui: &mut egui::Ui, height: f32, spec: &ChartSpec<'_>) -> ChartResponse {
    paint(ui, height, spec, Mode::Stacked)
}

/// Paint an unstacked line chart: one opaque polyline per series, one shared y scale.
pub fn lines(ui: &mut egui::Ui, height: f32, spec: &ChartSpec<'_>) -> ChartResponse {
    paint(ui, height, spec, Mode::Lines)
}

pub(super) fn paint(
    ui: &mut egui::Ui,
    height: f32,
    spec: &ChartSpec<'_>,
    mode: Mode,
) -> ChartResponse {
    let pal = palette::current();
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, Radius::Surface.pt(), pal.well);

    // A picture with a name: there is nothing to press.
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Image, true, spec.accessible_name)
    });

    let (xs, values) = resample(spec.series, SAMPLES);
    if xs.is_empty() {
        // Nothing to plot: the caption (if any) is the only other furniture there is room
        // for, painted straight onto the background.
        if let Some(caption) = spec.caption {
            let g = Token::Caption.text_run(painter, caption, pal.fg);
            g.paint(
                painter,
                Pos2::new(rect.left() + 8.0, rect.top() + 4.0),
                pal.fg,
            );
        }
        return ChartResponse {
            response,
            hovered_sample: None,
            hovered_series: None,
            hovered_value: None,
        };
    }

    let margin_x = if spec.compact { 38.0 } else { 60.0 };
    let margin_bottom = if spec.compact { 14.0 } else { 18.0 };
    // Extra headroom beyond the bottom margin: the corner caption lives here, clear of the
    // topmost y tick rather than printed over it.
    let mut margin_top = margin_bottom + 16.0;
    // The legend: from two series up, so identity never rests on colour alone. It shares
    // the caption's line when both fit, and takes a line of its own when they don't.
    let legend = legend_entries(spec, mode);
    let legend_width = legend_width(painter, &legend);
    let caption_width = spec.caption.map_or(0.0, |c| {
        Token::Caption.text_run(painter, c, pal.fg).size().x
    });
    let legend_own_line =
        !legend.is_empty() && caption_width + LEGEND_GAP + legend_width > rect.width() - 16.0;
    if legend_own_line {
        margin_top += LEGEND_LINE;
    }
    let plot = Rect::from_min_max(
        Pos2::new(rect.left() + margin_x, rect.top() + margin_top),
        Pos2::new(rect.right() - margin_x, rect.bottom() - margin_bottom),
    );
    let x0 = xs[0];
    let x1 = *xs.last().unwrap_or(&x0);
    // Every sample at one x: `resample` widened the grid to draw it, but the axis and the
    // tooltip name only that one real x.
    let single_x = spec
        .series
        .iter()
        .flat_map(|s| s.samples.iter())
        .all(|&(x, _)| x == x0);
    let shown_x = |x: f64| if single_x { x0 } else { x };
    let cum = cumulative(&values);
    let mut y_max = match mode {
        Mode::Stacked => cum
            .last()
            .map_or(0.0, |top| top.iter().copied().fold(0.0, f64::max)),
        Mode::Lines => values
            .iter()
            .flat_map(|v| v.iter().copied())
            .fold(0.0, f64::max),
    };
    if y_max <= 0.0 {
        y_max = 1.0;
    }
    // The scale ends on the last nice tick, not at the data's peak: a tick above the
    // peak used to be clamped onto the top edge and printed over the one below it
    // ("50" over "40" for data peaking at 48).
    let y_tick_count = if spec.compact { 4 } else { 6 };
    let (top, y_ticks) = y_scale(y_max, y_tick_count);
    y_max = top;
    let x_at = |x: f64| plot.left() + ((x - x0) / (x1 - x0).max(1e-9)) as f32 * plot.width();
    let y_at = |y: f64| plot.bottom() - (y / y_max) as f32 * plot.height();

    // Hover, computed once, before any painting: `response` already reflects THIS frame's
    // pointer, so hit-testing here costs nothing extra in lag and lets the band loop below
    // pick each band's colour (full for the hovered one, muted for the rest) in the same
    // pass it already walks. O(bands) — `band_at` is a linear scan of `cum`, no re-resample
    // or re-stack.
    //
    // `RASAT_CHART_HOVER=x,y` stands in for the real pointer when set — the one screenshot
    // seam for this widget, beside the app runner's own `RASAT_SHOT`. It lives HERE, not in
    // a consuming app, because Xvfb's headless capture path never delivers a real X11
    // pointer motion to a captured window (measured, `lines`, 2026-09-22): every consumer
    // that ever needs a hover screenshot shares this one env var instead of each growing
    // its own app-side pointer-injection plumbing.
    let pointer = forced_pointer()
        .map(crate::components::painting::at)
        .or_else(|| response.hover_pos());
    let hovered_sample = pointer.map(|pos| {
        let frac = ((pos.x - plot.left()) / plot.width().max(1.0)).clamp(0.0, 1.0);
        nearest_index(&xs, x0 + (x1 - x0) * f64::from(frac))
    });
    let hovered_series = match mode {
        // Lines mode has no filled interval a point is "inside" — only Stacked bands do.
        Mode::Lines => None,
        Mode::Stacked => hovered_sample.and_then(|sample| {
            let pos = pointer?;
            if !plot.contains(pos) {
                return None;
            }
            let frac = ((plot.bottom() - pos.y) / plot.height().max(1.0)).clamp(0.0, 1.0);
            band_at(&cum, sample, f64::from(frac) * y_max)
        }),
    };
    let hovered_value = hovered_series
        .zip(hovered_sample)
        .and_then(|(k, sample)| values.get(k)?.get(sample).copied());

    // Y ticks FIRST: 4-6 "nice" values (1/2/5 x 10^k), horizontal gridlines in the kit's
    // hairline colour. Painted before any band so a gridline never crosses filled data —
    // the owner's "no vertical marks" rule applied to the other axis: a gridline drawn OVER
    // a band is the same defect as a vertical mark, just rotated (owner, 2026-09-22,
    // `desk-kit.png`: "the y gridlines at 200k and 400k cross the filled pink and blue
    // bands"). No vertical gridline anywhere — see the module doc.
    for value in y_ticks {
        let frac = (value / y_max).clamp(0.0, 1.0) as f32;
        let y = plot.bottom() - frac * plot.height();
        painter.line_segment(
            [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
            Stroke::new(1.0, pal.edge),
        );
        let label = numerals::short_count(value);
        let g = Token::Caption.text_run(painter, &label, pal.fg_faint);
        g.paint(
            painter,
            Pos2::new(rect.left() + 4.0, y - g.size().y / 2.0),
            pal.fg_faint,
        );
    }

    match mode {
        Mode::Stacked => {
            // Cumulative sums on the shared grid: band `k`'s bottom is row `k - 1` (zero
            // below the first band) and its top is row `k`, so adjacent bands share a
            // boundary exactly rather than two independently-drawn edges.
            //
            // Every band's mesh paints BEFORE any boundary hairline (two passes, not one
            // mesh-then-hairline loop): a hairline drawn between two mesh passes could,
            // once the y-gridlines above are already down, still end up sandwiched under a
            // later band's opaque fill if painted too early. Painting every mesh first and
            // every hairline last guarantees a hairline is always the topmost thing at its
            // own boundary.
            let mut below = vec![0.0; xs.len()];
            let mut tops: Vec<Vec<Pos2>> = Vec::with_capacity(spec.series.len());
            for (k, s) in spec.series.iter().enumerate() {
                // The hovered band keeps its full colour; every other band desaturates in
                // place (hue unchanged — see `muted`'s own doc for why a blend toward one
                // shared ground colour was wrong).
                let full = color_of(s, k);
                // With none pointed at there is nothing to set apart, and all keep theirs.
                let color = if hovered_series.is_none_or(|h| h == k) {
                    full
                } else {
                    muted(full, pal.well)
                };
                let top: Vec<Pos2> = (0..xs.len())
                    .map(|i| Pos2::new(x_at(xs[i]), y_at(cum[k][i])))
                    .collect();
                let bottom: Vec<Pos2> = (0..xs.len())
                    .map(|i| Pos2::new(x_at(xs[i]), y_at(below[i])))
                    .collect();
                // ONE mesh for the whole band: egui feathers every shape's own edges, so
                // hundreds of individually-antialiased quads drew a fine vertical hatch
                // where adjacent quads met. A single mesh has no seam inside itself.
                painter.add(egui::Shape::mesh(band_mesh(&top, &bottom, color)));
                below.clone_from(&cum[k]);
                tops.push(top);
            }
            // This band's own top edge is the boundary the next band's bottom is drawn
            // from: one hairline in the plot's background colour, so opaque adjacent bands
            // read as separate rather than fused — painted only now, after every mesh, so
            // it is never itself painted over by a later band. The hovered band's own top
            // edge brightens a touch, never adding a vertical edge (it is the same
            // horizontal-only boundary every band already carries).
            for (k, top) in tops.iter().enumerate() {
                let hairline = if hovered_series.is_some_and(|h| h == k) {
                    palette::lerp_color(pal.well, pal.fg, HOVERED_HAIRLINE_BRIGHTEN)
                } else {
                    pal.well
                };
                painter.add(egui::Shape::line(top.clone(), Stroke::new(1.0, hairline)));
            }
        }
        Mode::Lines => {
            for (k, (s, v)) in spec.series.iter().zip(values.iter()).enumerate() {
                let color = color_of(s, k);
                let pts: Vec<Pos2> = xs
                    .iter()
                    .zip(v.iter())
                    .map(|(&x, &y)| Pos2::new(x_at(x), y_at(y)))
                    .collect();
                painter.add(egui::Shape::line(pts, Stroke::new(1.5, color)));
            }
        }
    }

    // The hover layer: a crosshair at the hovered sample, a ringed dot where it meets each
    // series, and a tooltip reading every series there. It is the one vertical mark the
    // chart draws, and only while the pointer is over the plot.
    if let (Some(sample), Some(pos)) = (hovered_sample, pointer) {
        if plot.expand(4.0).contains(pos) {
            let x = x_at(xs[sample]);
            painter.line_segment(
                [Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())],
                Stroke::new(1.0, pal.fg_faint),
            );
            for (k, s) in spec.series.iter().enumerate() {
                let own = values[k][sample];
                if own <= 0.0 && mode == Mode::Stacked {
                    continue;
                }
                let y = match mode {
                    Mode::Stacked => cum[k][sample],
                    Mode::Lines => own,
                };
                let at = Pos2::new(x, y_at(y));
                painter.circle_filled(at, 5.0, pal.well);
                painter.circle_filled(at, 3.5, color_of(s, k));
            }
            let rows = tooltip_rows(spec, mode, &values, sample);
            let title = (spec.x_label)(shown_x(xs[sample]));
            paint_tooltip(painter, rect, plot, pos, &title, &rows, hovered_series);
        }
    }

    // Caption and x tick labels LAST: text over data still reads, the way it always has —
    // only the horizontal gridlines needed to move beneath the bands.
    if let Some(caption) = spec.caption {
        let g = Token::Caption.text_run(painter, caption, pal.fg);
        g.paint(
            painter,
            Pos2::new(rect.left() + 8.0, rect.top() + 4.0),
            pal.fg,
        );
    }

    if !legend.is_empty() {
        let (y, right) = if legend_own_line {
            (
                rect.top() + 4.0 + LEGEND_LINE,
                rect.left() + 8.0 + legend_width,
            )
        } else {
            (rect.top() + 4.0, rect.right() - 8.0)
        };
        paint_legend(painter, &legend, Pos2::new(right - legend_width, y));
    }

    // X ticks: evenly spaced label positions, no tick mark, formatted by the caller.
    let x_tick_count = if spec.compact { 4 } else { 7 };
    let centred = spec.x_ticks.is_some();
    let ticks = match spec.x_ticks {
        Some(given) => given
            .iter()
            .copied()
            .filter(|&x| x >= x0 && x <= x1)
            .collect(),
        None if single_x => vec![x0],
        None => linspace_ticks(x0, x1, x_tick_count),
    };
    for x in ticks {
        let label = (spec.x_label)(x);
        let g = Token::Caption.text_run(painter, &label, pal.fg_faint);
        let shift = if centred { g.size().x / 2.0 } else { 0.0 };
        let px = (x_at(x) - shift).clamp(rect.left(), rect.right() - g.size().x);
        g.paint(
            painter,
            Pos2::new(px, rect.bottom() - g.size().y - 2.0),
            pal.fg_faint,
        );
    }

    ChartResponse {
        response,
        hovered_sample,
        hovered_series,
        hovered_value,
    }
}

pub(super) fn legend_item_width(painter: &egui::Painter, name: &str) -> f32 {
    SWATCH
        + 6.0
        + Token::Caption
            .text_run(painter, name, Color32::WHITE)
            .size()
            .x
}

pub(super) fn legend_width(painter: &egui::Painter, entries: &[(&str, Color32)]) -> f32 {
    let items: f32 = entries
        .iter()
        .map(|(name, _)| legend_item_width(painter, name))
        .sum();
    items + 14.0 * entries.len().saturating_sub(1) as f32
}

pub(super) fn paint_legend(painter: &egui::Painter, entries: &[(&str, Color32)], at: Pos2) {
    let pal = palette::current();
    let mut x = at.x;
    for (name, color) in entries {
        let g = Token::Caption.text_run(painter, *name, pal.fg_dim);
        let mid = at.y + g.size().y / 2.0;
        painter.rect_filled(
            Rect::from_center_size(Pos2::new(x + SWATCH / 2.0, mid), Vec2::splat(SWATCH)),
            2.0,
            *color,
        );
        let width = g.size().x;
        g.paint(painter, Pos2::new(x + SWATCH + 6.0, at.y), pal.fg_dim);
        x += SWATCH + 6.0 + width + 14.0;
    }
}

/// The tooltip: the hovered x as its title, then one row per series — swatch, name, value
/// in text inks (the swatch carries identity, never the text). Beside the crosshair, on
/// whichever side has room, kept inside the chart.
pub(super) fn paint_tooltip(
    painter: &egui::Painter,
    rect: Rect,
    plot: Rect,
    pointer: Pos2,
    title: &str,
    rows: &[TooltipRow],
    hovered: Option<usize>,
) {
    let pal = palette::current();
    let pad = Vec2::new(10.0, 8.0);
    let line = Token::Caption.spec().line_height + 3.0;
    let title_run = Token::Caption.text_run(painter, title, pal.fg);
    let names: Vec<_> = rows
        .iter()
        .map(|r| {
            let ink = if r.series.is_some() && r.series == hovered {
                pal.fg
            } else {
                pal.fg_dim
            };
            Token::Caption.text_run(painter, &r.name, ink)
        })
        .collect();
    let numbers: Vec<_> = rows
        .iter()
        .map(|r| Token::Caption.text_run(painter, numerals::short_count(r.value), pal.fg))
        .collect();
    let name_w = names.iter().map(|g| g.size().x).fold(0.0, f32::max);
    let number_w = numbers.iter().map(|g| g.size().x).fold(0.0, f32::max);
    let body_w = SWATCH + 6.0 + name_w + 16.0 + number_w;
    let size = Vec2::new(
        body_w.max(title_run.size().x) + 2.0 * pad.x,
        line * (rows.len() + 1) as f32 + 2.0 * pad.y,
    );
    let right_side = pointer.x + 14.0 + size.x <= rect.right() - 4.0;
    let left = if right_side {
        pointer.x + 14.0
    } else {
        (pointer.x - 14.0 - size.x).max(rect.left() + 4.0)
    };
    let top =
        (pointer.y - size.y / 2.0).clamp(plot.top(), (rect.bottom() - size.y).max(plot.top()));
    let tip = Rect::from_min_size(Pos2::new(left, top), size);
    painter.rect_filled(tip, Radius::Surface.pt(), pal.bg);
    painter.rect_stroke(
        tip,
        Radius::Surface.pt(),
        Stroke::new(1.0, pal.edge),
        egui::StrokeKind::Inside,
    );
    let mut y = tip.top() + pad.y;
    title_run.paint(painter, Pos2::new(tip.left() + pad.x, y), pal.fg);
    y += line;
    for ((row, name), number) in rows.iter().zip(names).zip(numbers) {
        let x = tip.left() + pad.x;
        if let Some(color) = row.color {
            let mid = y + name.size().y / 2.0;
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(x + SWATCH / 2.0, mid), Vec2::splat(SWATCH)),
                2.0,
                color,
            );
        }
        let number_x = tip.right() - pad.x - number.size().x;
        name.paint(painter, Pos2::new(x + SWATCH + 6.0, y), pal.fg_dim);
        number.paint(painter, Pos2::new(number_x, y), pal.fg);
        y += line;
    }
}

/// One opaque triangle-strip mesh for a stacked band: for sample `i`, vertices `bottom[i]`
/// then `top[i]`, triangles `(b_i, t_i, b_{i+1})` and `(t_i, b_{i+1}, t_{i+1})`. Everything
/// the band fills is one mesh, so egui's per-shape antialiasing feathers only the strip's
/// own outer edge, never a seam between what used to be many small quads.
#[must_use]
pub(super) fn band_mesh(top: &[Pos2], bottom: &[Pos2], color: Color32) -> egui::Mesh {
    let mut mesh = egui::Mesh::default();
    for (j, (&t, &b)) in top.iter().zip(bottom.iter()).enumerate() {
        mesh.colored_vertex(b, color);
        mesh.colored_vertex(t, color);
        if j > 0 {
            let k = (2 * j) as u32;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k + 1, k);
        }
    }
    mesh
}
