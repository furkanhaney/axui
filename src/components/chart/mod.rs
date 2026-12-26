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

use crate::design::palette;
use crate::design::palette::Color32;
use crate::surface::Ink;
use crate::surface::Point;
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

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

/// `color`, muted for a non-hovered band while another one is: hue unchanged, saturation
/// scaled by [`MUTE_SATURATION`], value nudged toward `ground`'s own by
/// [`MUTE_VALUE_TOWARD_GROUND`]. Opaque in, opaque out: a translucent fill is what caused
/// the original overlap seams, and muting through alpha would reopen exactly that door.
///
/// The parts are linear light. A colour's value is its strongest part, and what each part
/// lacks of that is its saturation, so scaling the lack scales the saturation and leaves the hue.
#[must_use]
pub(crate) fn muted(color: Color32, ground: Color32) -> Color32 {
    let parts = |c: Color32| [c.r(), c.g(), c.b()].map(palette::linear);
    let value = |parts: [f32; 3]| parts.into_iter().fold(0.0, f32::max);
    let own = parts(color);
    let from = value(own);
    let to = from + (value(parts(ground)) - from) * MUTE_VALUE_TOWARD_GROUND;
    let [r, g, b] = own.map(|part| {
        let lack = if from > 0.0 { 1.0 - part / from } else { 0.0 };
        palette::encoded(to * (1.0 - lack * MUTE_SATURATION))
    });
    Color32::from_rgb(r, g, b)
}

/// `RASAT_CHART_HOVER=x,y` (logical points) as a pointer position, for a screenshot with no
/// real pointer to read. Malformed or absent: `None`, the ordinary "use the real pointer" path.
#[must_use]
pub(crate) fn forced_pointer() -> Option<Point> {
    forced_pointer_from(&std::env::var("RASAT_CHART_HOVER").ok()?)
}

/// Parses the screenshot seam without reading process state, so malformed-environment cases
/// have a deterministic test and do not race other tests setting environment variables.
#[must_use]
fn forced_pointer_from(spec: &str) -> Option<Point> {
    let (x, y) = spec.split_once(',')?;
    Some(Point {
        x: x.trim().parse().ok()?,
        y: y.trim().parse().ok()?,
    })
}

/// Series `k`'s colour: its own, or slot `k`.
pub(crate) fn color_of(series: &Series<'_>, k: usize) -> Color32 {
    match series.color {
        Some(ink) => palette::of(ink),
        None => categorical(k),
    }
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

#[cfg(all(test, feature = "egui"))]
#[path = "tests.rs"]
mod tests;
