//! A time-series chart: opaque stacked-area bands or plain overlaid lines, on one shared
//! resampled grid, with "nice" axes. The kit had no chart primitive until two apps painted
//! one by hand and converged on the same fixes independently — the dictionary's climb
//! trigger (`docs/dictionary/climb-trigger.md`): two reinventions promote a mechanism.
//!
//! The geometry is `lines`' own (`src/lines/src/chart.rs`, `aggregate.rs`, commit
//! `6612626`), after three rounds of owner screenshot correction: opaque bands only — a
//! translucent fill over independently-sampled polylines showed a fringe or a ghost of the
//! colour underneath at every seam ("the overlaps") — each band as ONE `egui::Mesh`
//! triangle-strip rather than one shape per sample pair (egui feathers every shape's own
//! edges for antialiasing, so hundreds of quads drew a fine vertical hatch where they met),
//! and no vertical mark anywhere on the plot, not a quad seam, not a gridline ("Way too
//! many vertical black lines... remove all"). The one exception came later (owner,
//! 2026-12-15): while the pointer is over the plot, a single hairline crosshair at the
//! hovered sample, with a ringed dot on each series and a tooltip naming every value.
//!
//! Colour is a fixed categorical palette of eight ([`categorical`]), validated for
//! colour-vision deficiency on both themes' chart wells, and from two series up the chart
//! draws its own legend. It replaced a hue hashed from each series' name, which let
//! neighbours collide ("code" and "tests" came out the same pink).
//!
//! What moved into the kit is exactly the geometry and the painting: resampling every
//! series onto one shared grid (step/hold — a value holds between real samples, is zero
//! before the first, and holds after the last), stacking by cumulative sum so band `k`'s
//! bottom edge and band `k-1`'s top edge are the SAME array read twice, and drawing nice
//! axes. What stays with the caller: choosing which series to show, capping/folding a long
//! tail into "+N others", any per-app caption wording, and the x-axis unit (a caller
//! supplies a formatter — `lines` reads it as a commit index or a date; a future consumer
//! might read it as a Unix timestamp or a frame number).
//!
//! The promotion's own measure: `lines`' non-test `egui::` vocabulary fell from 12 distinct
//! names to 9 (`scripts/egui_census.py --names lines`) — the resample/mesh/stroke/shape
//! geometry it used to name directly now lives here, behind `Series`/`ChartSpec`, the same
//! direction the kit's own `egui.md` describes for every door this closes.

use crate::design::geometry::Radius;
use crate::design::typography::Token;
use crate::surface::Ink;
use crate::{design::palette, text::numerals};
use egui::{Color32, Pos2, Rect, Sense, Stroke, Vec2};

/// One series in DATA space: an id (its name in the legend and the tooltip), its
/// samples, `(x, y)`, sorted ascending by `x`. An empty slice is legal — a series with no
/// samples yet reads as zero everywhere on the shared grid.
pub struct Series<'a> {
    pub id: &'a str,
    pub samples: &'a [(f64, f64)],
    /// The series' colour. `None` takes [`categorical`] slot `k` for the `k`th series —
    /// right for a fixed set (code and tests, gold and silver). A caller whose series come
    /// and go with a filter passes each entity's own slot here, so a survivor keeps its
    /// colour when its neighbours disappear: colour follows the entity, never its rank.
    pub color: Option<Ink>,
}

/// How the series are painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Opaque bands, cumulative sum bottom-to-top in the order `series` is given.
    Stacked,
    /// One opaque polyline per series, unstacked, sharing one y scale.
    Lines,
}

/// What one chart paints. Every field is data or a caller policy; the module owns geometry,
/// colour and axis formatting from here.
pub struct ChartSpec<'a> {
    pub series: &'a [Series<'a>],
    /// Renders a grid x position as a tick label — a commit index, a date, whatever the
    /// caller's x axis means. The kit has no opinion on the unit.
    pub x_label: &'a dyn Fn(f64) -> String,
    /// Drawn in the plot's top-left corner when present — `lines` puts "N lines visible"
    /// here, fully composed by the caller (the kit does not know what a sample counts).
    pub caption: Option<&'a str>,
    /// The chart's accessible name — the whole control, not a per-series label.
    pub accessible_name: &'a str,
    /// Thins the axes for a phone-width window: fewer ticks, a narrower label margin.
    pub compact: bool,
    /// Where the x labels go, in data x. `None` spaces a few evenly across the range,
    /// left-aligned on each tick. `Some` labels exactly these, each centred on its tick
    /// (and kept inside the chart): one per day in the middle of its band, say, so no two
    /// ticks name the same day. Ticks outside the data's range are skipped; thinning a
    /// long list is the caller's choice.
    pub x_ticks: Option<&'a [f64]>,
}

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

/// Grid resolution every chart resamples onto, regardless of how many real samples a
/// series carries. 600 is `lines`' own figure, chosen there as enough that a hundred-commit
/// repo's steps still read as steps rather than a staircase at typical chart widths.
pub const SAMPLES: usize = 600;

/// How far a non-hovered band's SATURATION drops when another band is hovered — 1 keeps it,
/// 0 is grey. Hue stays exactly: blending every muted band toward one shared ground colour
/// (the first cut here, 0.6 toward `pal.well`) collapsed a nine-band stack into "one hovered
/// band plus mud" — every non-hovered band converged on nearly the same murky tone, which
/// reads as LESS information than no highlight at all (owner, `desk-hover.png`,
/// 2026-09-22). Desaturating in place keeps each band's hue — the series' whole
/// identity signal — as the thing a reader still tells bands apart by.
const MUTE_SATURATION: f32 = 0.4;

/// How far a muted band's own VALUE (brightness) moves toward the plot background's —
/// small, so a muted band still reads as legibly "there" against the ground rather than
/// only its hue standing between full colour and grey.
const MUTE_VALUE_TOWARD_GROUND: f32 = 0.2;

/// How far the hovered band's own boundary hairline blends from the plot background toward
/// full foreground ink — a small brighten, not a new vertical edge: the hairline stays the
/// same horizontal boundary every band already carries.
pub(crate) const HOVERED_HAIRLINE_BRIGHTEN: f32 = 0.4;

/// Paint a stacked-area chart: opaque bands, cumulative sum, in `spec.series` order.
pub fn stacked_area(ui: &mut egui::Ui, height: f32, spec: &ChartSpec<'_>) -> ChartResponse {
    paint(ui, height, spec, Mode::Stacked)
}

/// Paint an unstacked line chart: one opaque polyline per series, one shared y scale.
pub fn lines(ui: &mut egui::Ui, height: f32, spec: &ChartSpec<'_>) -> ChartResponse {
    paint(ui, height, spec, Mode::Lines)
}

fn paint(ui: &mut egui::Ui, height: f32, spec: &ChartSpec<'_>, mode: Mode) -> ChartResponse {
    let pal = palette::current();
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, Radius::Surface.pt(), pal.well);

    // `Button` role, exactly like `dial`'s own hover-only cell: the chart itself is not
    // operable, but the accessible name still needs a role the a11y sweep's INTERACTIVE
    // set recognises, or it is invisible to `unnamed_controls`/`control_names` — the
    // silent-pass shape that sweep exists to remove.
    crate::components::a11y_label(&response, spec.accessible_name);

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
    let pointer = forced_pointer().or_else(|| response.hover_pos());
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

/// Space between the caption and a legend sharing its line.
pub(crate) const LEGEND_GAP: f32 = 24.0;
/// A legend line's height, when it needs one of its own.
pub(crate) const LEGEND_LINE: f32 = 18.0;
/// The swatch beside each legend and tooltip name.
pub(crate) const SWATCH: f32 = 9.0;
/// The most series a tooltip lists by name; the rest are summed into one "+N more" row.
const TOOLTIP_ROWS: usize = 10;

/// The legend's names and colours, in the order a reader meets the series: top band first
/// for a stack, given order for lines. Empty below two series — one needs no key.
pub(crate) fn legend_entries<'s>(spec: &'s ChartSpec<'_>, mode: Mode) -> Vec<(&'s str, Color32)> {
    if spec.series.len() < 2 {
        return Vec::new();
    }
    let mut entries: Vec<(&str, Color32)> = spec
        .series
        .iter()
        .enumerate()
        .map(|(k, s)| (s.id, color_of(s, k)))
        .collect();
    if mode == Mode::Stacked {
        entries.reverse();
    }
    entries
}

fn legend_item_width(painter: &egui::Painter, name: &str) -> f32 {
    SWATCH
        + 6.0
        + Token::Caption
            .text_run(painter, name, Color32::WHITE)
            .size()
            .x
}

fn legend_width(painter: &egui::Painter, entries: &[(&str, Color32)]) -> f32 {
    let items: f32 = entries
        .iter()
        .map(|(name, _)| legend_item_width(painter, name))
        .sum();
    items + 14.0 * entries.len().saturating_sub(1) as f32
}

fn paint_legend(painter: &egui::Painter, entries: &[(&str, Color32)], at: Pos2) {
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

/// One tooltip row: the series' index (`None` for a summary row), its name and its value.
pub(crate) struct TooltipRow {
    pub series: Option<usize>,
    /// The swatch; `None` for a summary row.
    pub color: Option<Color32>,
    pub name: String,
    pub value: f64,
}

/// The tooltip's rows at `sample`, in legend order: every series with a value there (a
/// stack skips the empty ones), the tail past [`TOOLTIP_ROWS`] summed, and a stack's total.
pub(crate) fn tooltip_rows(
    spec: &ChartSpec<'_>,
    mode: Mode,
    values: &[Vec<f64>],
    sample: usize,
) -> Vec<TooltipRow> {
    let mut order: Vec<usize> = (0..spec.series.len()).collect();
    if mode == Mode::Stacked {
        order.reverse();
    }
    let present: Vec<usize> = order
        .into_iter()
        .filter(|&k| mode == Mode::Lines || values[k][sample] > 0.0)
        .collect();
    let mut rows: Vec<TooltipRow> = present
        .iter()
        .take(TOOLTIP_ROWS)
        .map(|&k| TooltipRow {
            series: Some(k),
            color: Some(color_of(&spec.series[k], k)),
            name: spec.series[k].id.to_owned(),
            value: values[k][sample],
        })
        .collect();
    if present.len() > TOOLTIP_ROWS {
        let rest = &present[TOOLTIP_ROWS..];
        rows.push(TooltipRow {
            series: None,
            color: None,
            name: format!("+{} more", rest.len()),
            value: rest.iter().map(|&k| values[k][sample]).sum(),
        });
    }
    if mode == Mode::Stacked && present.len() >= 2 {
        rows.push(TooltipRow {
            series: None,
            color: None,
            name: "Total".to_owned(),
            value: present.iter().map(|&k| values[k][sample]).sum(),
        });
    }
    rows
}

/// The tooltip: the hovered x as its title, then one row per series — swatch, name, value
/// in text inks (the swatch carries identity, never the text). Beside the crosshair, on
/// whichever side has room, kept inside the chart.
fn paint_tooltip(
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

/// The categorical palette, dark surfaces: eight hues in a fixed order, validated with the
/// dataviz six-checks validator against the dark chart well (`#101010`): every adjacent
/// pair at least ΔE 10.1 under colour-vision deficiency and 21.1 under normal vision, every
/// hue at least 3:1 against the well.
pub const CATEGORICAL_DARK: [Color32; 8] = [
    Color32::from_rgb(0x33, 0x8c, 0xed), // blue
    Color32::from_rgb(0xe7, 0x66, 0x24), // orange
    Color32::from_rgb(0x00, 0xa8, 0x88), // aqua
    Color32::from_rgb(0xd2, 0x8e, 0x05), // yellow
    Color32::from_rgb(0xe2, 0x4d, 0x8b), // magenta
    Color32::from_rgb(0x0a, 0xac, 0x23), // green
    Color32::from_rgb(0x98, 0x87, 0xef), // violet
    Color32::from_rgb(0xeb, 0x62, 0x63), // red
];

/// The same eight hues stepped for light surfaces. Against the light well (`#dcdcdc`)
/// every adjacent pair clears ΔE 11.8 under colour-vision deficiency and 20.5 under normal
/// vision, but five hues sit under 3:1 contrast with the well: the chart never lets colour
/// carry identity alone there, which is what its legend and tooltip are for.
pub const CATEGORICAL_LIGHT: [Color32; 8] = [
    Color32::from_rgb(0x25, 0x7d, 0xe0),
    Color32::from_rgb(0xf4, 0x72, 0x30),
    Color32::from_rgb(0x00, 0xb8, 0x94),
    Color32::from_rgb(0xf2, 0xa6, 0x00),
    Color32::from_rgb(0xee, 0x7f, 0xac),
    Color32::from_rgb(0x00, 0x8a, 0x17),
    Color32::from_rgb(0x6a, 0x4c, 0xe2),
    Color32::from_rgb(0xec, 0x46, 0x47),
];

/// How many distinct series colours there are. A chart with more series than this should
/// fold its tail into one "Other" series; every slot past the last is that neutral grey.
pub const CATEGORICAL_SLOTS: usize = 8;

/// Categorical slot `slot` for the current theme, in the palette's fixed order. Slots past
/// [`CATEGORICAL_SLOTS`] are never a generated hue: they are the neutral "Other" grey.
#[must_use]
pub fn categorical(slot: usize) -> Color32 {
    let pal = palette::current();
    let table = if pal.is_light {
        &CATEGORICAL_LIGHT
    } else {
        &CATEGORICAL_DARK
    };
    table.get(slot).copied().unwrap_or(pal.fg_faint)
}

/// Series `k`'s colour: its own, or slot `k`.
pub(crate) fn color_of(series: &Series<'_>, k: usize) -> Color32 {
    match series.color {
        Some(ink) => crate::components::painting::color(ink),
        None => categorical(k),
    }
}

/// The colour-space half of [`muted`]. Keeping it separate makes the exact invariant
/// testable before the unavoidable eight-bit RGB packing in [`Color32`]: hue is copied,
/// only saturation and value move.
#[must_use]
fn muted_hsva(color: Color32, ground: Color32) -> egui::ecolor::Hsva {
    let mut hsva = egui::ecolor::Hsva::from(color);
    hsva.s *= MUTE_SATURATION;
    let ground_v = egui::ecolor::Hsva::from(ground).v;
    hsva.v += (ground_v - hsva.v) * MUTE_VALUE_TOWARD_GROUND;
    hsva
}

/// `color`, muted for a non-hovered band while another one is: hue unchanged, saturation
/// scaled by [`MUTE_SATURATION`], value nudged toward `ground`'s own by
/// [`MUTE_VALUE_TOWARD_GROUND`]. Opaque in, opaque out — no alpha, the same rule
/// [`band_mesh`] exists for: a translucent fill is what caused the original overlap seams,
/// and muting through alpha would reopen exactly that door.
#[must_use]
pub(crate) fn muted(color: Color32, ground: Color32) -> Color32 {
    Color32::from(muted_hsva(color, ground))
}

/// One opaque triangle-strip mesh for a stacked band: for sample `i`, vertices `bottom[i]`
/// then `top[i]`, triangles `(b_i, t_i, b_{i+1})` and `(t_i, b_{i+1}, t_{i+1})`. Everything
/// the band fills is one mesh, so egui's per-shape antialiasing feathers only the strip's
/// own outer edge, never a seam between what used to be many small quads.
#[must_use]
fn band_mesh(top: &[Pos2], bottom: &[Pos2], color: Color32) -> egui::Mesh {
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

/// Resample every series in `spec.series` order onto `n` evenly spaced x positions spanning
/// the union of every series' own x range, using step/hold interpolation: a series' value
/// holds its last known sample between real samples, reads zero before its first sample,
/// and holds its last sample past the end — never a diagonal ramp between two real points.
///
/// Returns `(grid, per_series_values)`, both empty when no series carries any sample at
/// all — the caller (`paint`) treats that as "nothing to plot" and stops after the
/// background and caption.
#[must_use]
pub(crate) fn resample(series: &[Series<'_>], n: usize) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = n.max(1);
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for s in series {
        for &(x, _) in s.samples {
            lo = lo.min(x);
            hi = hi.max(x);
        }
    }
    if !lo.is_finite() {
        return (Vec::new(), series.iter().map(|_| Vec::new()).collect());
    }
    // One x value (a first day's history) still spans the plot: a unit-wide grid on
    // which every sample holds, rather than a zero-width range that draws nothing.
    if hi <= lo {
        hi = lo + 1.0;
    }
    let grid: Vec<f64> = (0..n)
        .map(|i| {
            if n == 1 {
                lo
            } else {
                #[allow(
                    clippy::cast_precision_loss,
                    reason = "a grid index is always small enough for exact f64 representation"
                )]
                let (i, n1) = (i as f64, (n - 1) as f64);
                lo + (hi - lo) * i / n1
            }
        })
        .collect();
    let values = series
        .iter()
        .map(|s| {
            let mut out = Vec::with_capacity(n);
            // `j` counts how many of this series' samples have x <= the current grid
            // point; it only ever advances, because both `grid` and `s.samples` are
            // sorted ascending, so one linear sweep finds every grid point's preceding
            // real sample rather than a search per point.
            let mut j = 0usize;
            for &gx in &grid {
                while j < s.samples.len() && s.samples[j].0 <= gx {
                    j += 1;
                }
                out.push(if j == 0 { 0.0 } else { s.samples[j - 1].1 });
            }
            out
        })
        .collect();
    (grid, values)
}

/// Running cumulative sum across series, elementwise: row `k` is the sum of rows `0..=k` of
/// `values`. Band `k`'s bottom edge (row `k - 1`, or zero for the first band) and band
/// `k + 1`'s bottom edge (row `k`) are read off this SAME array, never two independently
/// computed sums that could drift apart.
#[must_use]
pub(crate) fn cumulative(values: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let n = values.first().map_or(0, Vec::len);
    let mut running = vec![0.0; n];
    values
        .iter()
        .map(|v| {
            for (r, y) in running.iter_mut().zip(v.iter()) {
                *r += y;
            }
            running.clone()
        })
        .collect()
}

/// `RASAT_CHART_HOVER=x,y` (logical points, the same space `egui::Event::PointerMoved`
/// uses) as a screen-space pointer position, for a screenshot with no real pointer to read.
/// Malformed or absent: `None`, the ordinary "use the real pointer" path.
#[must_use]
pub(crate) fn forced_pointer() -> Option<Pos2> {
    forced_pointer_from(&std::env::var("RASAT_CHART_HOVER").ok()?)
}

/// Parses the screenshot seam without reading process state, so malformed-environment cases
/// have a deterministic test and do not race other tests setting environment variables.
#[must_use]
fn forced_pointer_from(spec: &str) -> Option<Pos2> {
    let (x, y) = spec.split_once(',')?;
    Some(Pos2::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
}

/// Which band, if any, contains data-space `y` at grid index `sample` — the cumulative
/// interval `[cum[k-1][sample], cum[k][sample])`, zero-indexed bottom-up (`cum[-1]` is
/// implicitly zero). `None` for a negative `y`, and `None` above the top of the stack AT
/// THIS SAMPLE — which can be below the chart's own `y_max` headroom, reserved for a
/// taller sample elsewhere, so a pointer in that headroom correctly finds no band here even
/// though it is still inside the plot rect.
///
/// The search only ever checks `y < top`, never an explicit lower bound: `cum` is
/// non-decreasing in `k` by construction ([`cumulative`]), so the first `k` whose own top
/// exceeds `y` is necessarily the one whose bottom (the PREVIOUS `k`'s top, or zero) does
/// not.
#[must_use]
pub(crate) fn band_at(cum: &[Vec<f64>], sample: usize, y: f64) -> Option<usize> {
    if y < 0.0 {
        return None;
    }
    cum.iter()
        .position(|band_cum| y < band_cum.get(sample).copied().unwrap_or(0.0))
}

/// The grid index whose x is closest to `x`, breaking a tie toward the earlier sample.
/// `xs` must be sorted ascending (every grid [`resample`] returns is).
#[must_use]
pub(crate) fn nearest_index(xs: &[f64], x: f64) -> usize {
    let idx = xs.partition_point(|&v| v < x);
    if idx == 0 {
        0
    } else if idx >= xs.len() {
        xs.len() - 1
    } else {
        let before = xs[idx - 1];
        let after = xs[idx];
        if (x - before).abs() <= (after - x).abs() {
            idx - 1
        } else {
            idx
        }
    }
}

/// "Nice" tick VALUES from 0 up to (at least) `max`, on a 1/2/5 x 10^k step — the classic
/// axis rule, so a y-axis reads "0, 20k, 40k, 60k, 80k" rather than three raw fractions of
/// the max. `target` is a hint, not a promise: the actual count lands within one of it.
#[must_use]
fn nice_ticks(max: f64, target: usize) -> Vec<f64> {
    if max <= 0.0 {
        return vec![0.0];
    }
    let target = target.max(2) as f64;
    let raw_step = max / (target - 1.0);
    let magnitude = 10f64.powf(raw_step.log10().floor());
    let normalized = raw_step / magnitude;
    let nice = if normalized <= 1.0 {
        1.0
    } else if normalized <= 2.0 {
        2.0
    } else if normalized <= 5.0 {
        5.0
    } else {
        10.0
    };
    let step = nice * magnitude;
    let mut ticks = Vec::new();
    let mut v = 0.0;
    loop {
        ticks.push(v);
        if v >= max {
            break;
        }
        v += step;
    }
    ticks
}

/// The y axis's top and its ticks: the top is the last nice tick, so every tick sits
/// inside the plot at its own height.
pub(crate) fn y_scale(peak: f64, target: usize) -> (f64, Vec<f64>) {
    let ticks = nice_ticks(peak, target);
    let top = ticks.last().copied().unwrap_or(peak).max(peak);
    (top, ticks)
}

/// `n` evenly spaced values from `x0` to `x1` inclusive.
#[must_use]
pub(crate) fn linspace_ticks(x0: f64, x1: f64, n: usize) -> Vec<f64> {
    if n <= 1 || x1 <= x0 {
        return vec![x0];
    }
    (0..n)
        .map(|i| x0 + (x1 - x0) * (i as f64) / (n - 1) as f64)
        .collect()
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
