//! Continuous presentation for irregularly sampled UI metrics.
//!
//! Experts predict a delayed target in timestamp space. A time-based exponential moving average
//! then approaches that target on a shared 10 Hz presentation clock. Hosts keep sampling and
//! alerting on raw observations; this module only regularizes what a person sees.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

const BACKTEST_HORIZON: usize = 2;
const BACKTEST_POINTS: usize = 32;
const KALMAN_PROMOTION: f64 = 0.98;
pub const PRESENTATION_DELAY_SECS: f64 = 2.5;
pub const PRESENTATION_FRAME_SECS: f64 = 0.1;
pub const EMA_HALF_LIFE_SECS: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Expert {
    Linear,
    Kalman,
}

#[derive(Clone, Copy, Debug)]
struct Forecast {
    pub value: f64,
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "the selected expert is replay evidence; painting consumes only its target value"
        )
    )]
    pub expert: Expert,
}

#[derive(Clone, Copy, Debug, Default)]
struct MotionValue {
    value: Option<f64>,
    last_frame_at: Option<f64>,
}

/// Keyed motion and observed presentation extrema for any set of scalar metrics.
///
/// Keys are owned by the host so distinct machines or streams cannot blend. Histories contain
/// raw `(wall_time_seconds, value)` observations; identifiers and static capacities stay out.
#[derive(Clone, Debug, Default)]
pub struct MetricMotion {
    fields: BTreeMap<String, MotionValue>,
    maxima: BTreeMap<String, f64>,
    minima: BTreeMap<String, f64>,
}

impl MetricMotion {
    pub fn merge_maxima(&mut self, persisted: &BTreeMap<String, String>) {
        for (key, value) in persisted {
            if let Ok(value) = value.parse::<f64>() {
                self.observe_max(key, Some(value));
            }
        }
    }

    pub fn merge_minima(&mut self, persisted: &BTreeMap<String, String>) {
        for (key, value) in persisted {
            if let Ok(value) = value.parse::<f64>() {
                self.observe_min(key, Some(value));
            }
        }
    }

    #[must_use]
    pub fn persisted_maxima(&self) -> BTreeMap<String, String> {
        self.maxima
            .iter()
            .filter(|(_, value)| value.is_finite() && **value >= 0.0)
            .map(|(key, value)| (key.clone(), value.to_string()))
            .collect()
    }

    #[must_use]
    pub fn persisted_minima(&self) -> BTreeMap<String, String> {
        self.minima
            .iter()
            .filter(|(_, value)| value.is_finite())
            .map(|(key, value)| (key.clone(), value.to_string()))
            .collect()
    }

    /// Retain the largest finite observation seen during this application session. Maxima are
    /// denominators, not animated values: current readings move at 10 Hz while the scale changes
    /// only when a genuinely larger sample arrives.
    pub fn observe_max(&mut self, key: &str, observed: Option<f64>) -> Option<f64> {
        let observed = observed.filter(|value| value.is_finite() && *value >= 0.0)?;
        let maximum = self.maxima.entry(key.to_string()).or_insert(observed);
        *maximum = maximum.max(observed);
        Some(*maximum)
    }

    /// Retain the smallest finite observation. This is used with the persistent maximum to
    /// describe an honest observed temperature range without making the animated current value
    /// responsible for changing its own scale.
    pub fn observe_min(&mut self, key: &str, observed: Option<f64>) -> Option<f64> {
        let observed = observed.filter(|value| value.is_finite())?;
        let minimum = self.minima.entry(key.to_string()).or_insert(observed);
        *minimum = minimum.min(observed);
        Some(*minimum)
    }

    pub fn present(
        &mut self,
        key: &str,
        rows: &[(f64, f64)],
        observed: Option<f64>,
        wall_now: f64,
        frame_now: f64,
        bounds: RangeInclusive<f64>,
    ) -> Option<f64> {
        let (min, max) = bounds.into_inner();
        // Pipeline: irregular raw publications -> delayed 10 Hz target -> 10 Hz EMA.
        // The epsilon prevents exact decimal tenths such as 10.1 from falling into the prior tick
        // after binary floating-point division.
        let presentation_now =
            ((frame_now / PRESENTATION_FRAME_SECS) + 1.0e-9).floor() * PRESENTATION_FRAME_SECS;
        let presentation_wall_now = wall_now - (frame_now - presentation_now).max(0.0);
        let target = forecast_delayed(rows, 1, presentation_wall_now, min, max)
            .map(|forecast| forecast.value)
            .or(observed)?;
        Some(self.fields.entry(key.to_string()).or_default().advance(
            target,
            presentation_now,
            EMA_HALF_LIFE_SECS,
            min,
            max,
        ))
    }
}

impl MotionValue {
    /// Track a moving forecast with a time-based EMA. Half-life is expressed in seconds, so
    /// irregular sampler cadence cannot change the amount of smoothing.
    pub fn advance(
        &mut self,
        target: f64,
        now: f64,
        half_life_secs: f64,
        min: f64,
        max: f64,
    ) -> f64 {
        let target = target.clamp(min, max);
        let Some(mut value) = self.value else {
            self.value = Some(target);
            self.last_frame_at = Some(now);
            return target;
        };
        let dt = self
            .last_frame_at
            .map_or(0.0, |before| (now - before).max(0.0));
        self.last_frame_at = Some(now);
        if dt > 0.0 {
            let decay = (-std::f64::consts::LN_2 * dt / half_life_secs.max(1.0e-6)).exp();
            value = target + (value - target) * decay;
        }
        if value <= min || value >= max {
            value = value.clamp(min, max);
        }
        self.value = Some(value);
        value
    }
}

#[cfg(test)]
fn forecast_recent_mean(
    rows: &[(f64, f64)],
    mean_samples: usize,
    now: f64,
    min: f64,
    max: f64,
) -> Option<Forecast> {
    let points = rolling_means(rows, mean_samples);
    let latest = points.last()?.1;
    if points.len() < 4 {
        return Some(Forecast {
            value: latest.clamp(min, max),
            expert: Expert::Linear,
        });
    }
    let expert = select_expert(&points);
    let interval = median_interval(&points).unwrap_or(2.0);
    // A stale snapshot is useful immediately, but no scalar model earns an unbounded forecast.
    let target_at = now.min(points.last()?.0 + interval * 2.0);
    Some(Forecast {
        value: predict(expert, &points, target_at).clamp(min, max),
        expert,
    })
}

/// Evaluate the field 2.5 seconds behind wall time. With enough buffered evidence this
/// interpolates between known samples; bootstrap keeps the latest complete observation visible
/// until the delayed window exists. The delay is time-based so a slower sampler does not silently
/// turn two nominal steps into four or six seconds of visible lag.
fn forecast_delayed(
    rows: &[(f64, f64)],
    mean_samples: usize,
    now: f64,
    min: f64,
    max: f64,
) -> Option<Forecast> {
    let points = rolling_means(rows, mean_samples);
    let latest = points.last()?.1;
    if points.len() < 3 {
        return Some(Forecast {
            value: latest.clamp(min, max),
            expert: Expert::Linear,
        });
    }
    let expert = select_expert(&points);
    let target_at = now - PRESENTATION_DELAY_SECS;
    let value = interpolate_known(&points, target_at)
        .unwrap_or_else(|| predict(expert, &points, target_at));
    Some(Forecast {
        value: value.clamp(min, max),
        expert,
    })
}

fn interpolate_known(points: &[(f64, f64)], target_at: f64) -> Option<f64> {
    let first = points.first()?;
    if target_at <= first.0 {
        return Some(first.1);
    }
    for pair in points.windows(2) {
        if target_at <= pair[1].0 {
            let span = pair[1].0 - pair[0].0;
            if span <= f64::EPSILON {
                return Some(pair[1].1);
            }
            let fraction = ((target_at - pair[0].0) / span).clamp(0.0, 1.0);
            return Some(pair[0].1 + (pair[1].1 - pair[0].1) * fraction);
        }
    }
    None
}

fn rolling_means(rows: &[(f64, f64)], samples: usize) -> Vec<(f64, f64)> {
    let take = BACKTEST_POINTS + BACKTEST_HORIZON + samples.max(1);
    let rows = &rows[rows.len().saturating_sub(take)..];
    rows.iter()
        .enumerate()
        .filter_map(|(index, (at, _))| {
            let start = (index + 1).saturating_sub(samples.max(1));
            let values = rows[start..=index]
                .iter()
                .map(|(_, value)| *value)
                .filter(|value| value.is_finite());
            let (sum, count) =
                values.fold((0.0, 0_u32), |(sum, count), value| (sum + value, count + 1));
            (count > 0 && at.is_finite()).then(|| (*at, sum / f64::from(count)))
        })
        .collect()
}

fn select_expert(points: &[(f64, f64)]) -> Expert {
    let first = points.len().saturating_sub(BACKTEST_POINTS);
    let mut linear_error = 0.0;
    let mut kalman_error = 0.0;
    let mut count = 0_u32;
    for target in (first + 3).max(3)..points.len() {
        let train_end = target.saturating_sub(BACKTEST_HORIZON);
        if train_end < 2 {
            continue;
        }
        let train = &points[..=train_end];
        let truth = points[target].1;
        linear_error += (truth - predict(Expert::Linear, train, points[target].0)).abs();
        kalman_error += (truth - predict(Expert::Kalman, train, points[target].0)).abs();
        count += 1;
    }
    if count >= 8 && kalman_error < linear_error * KALMAN_PROMOTION {
        Expert::Kalman
    } else {
        Expert::Linear
    }
}

fn predict(expert: Expert, points: &[(f64, f64)], target_at: f64) -> f64 {
    match expert {
        Expert::Linear => linear_predict(points, target_at),
        Expert::Kalman => kalman_predict(points, target_at),
    }
}

fn linear_predict(points: &[(f64, f64)], target_at: f64) -> f64 {
    let points = &points[points.len().saturating_sub(3)..];
    let n = points.len() as f64;
    let mean_t = points.iter().map(|(at, _)| at).sum::<f64>() / n;
    let mean_v = points.iter().map(|(_, value)| value).sum::<f64>() / n;
    let denominator = points
        .iter()
        .map(|(at, _)| (at - mean_t).powi(2))
        .sum::<f64>();
    let slope = if denominator > f64::EPSILON {
        points
            .iter()
            .map(|(at, value)| (at - mean_t) * (value - mean_v))
            .sum::<f64>()
            / denominator
    } else {
        0.0
    };
    points
        .last()
        .map_or(0.0, |(at, value)| value + slope * (target_at - at).max(0.0))
}

/// Two-state local-trend Kalman expert with noise learned from the field's own recent steps.
fn kalman_predict(points: &[(f64, f64)], target_at: f64) -> f64 {
    let Some(&(first_t, first_v)) = points.first() else {
        return 0.0;
    };
    let scale = points
        .windows(2)
        .map(|pair| (pair[1].1 - pair[0].1).abs())
        .sum::<f64>()
        / points.len().saturating_sub(1).max(1) as f64;
    let measurement_noise = scale.mul_add(scale, 1.0e-9).max(1.0e-9);
    let process_noise = measurement_noise * 0.05;
    let mut level = first_v;
    let mut velocity = 0.0;
    let mut p00 = measurement_noise;
    let mut p01 = 0.0;
    let mut p11 = measurement_noise;
    let mut previous_t = first_t;
    for &(at, observed) in &points[1..] {
        let dt = (at - previous_t).max(1.0e-6);
        level += velocity * dt;
        let q00 = process_noise * dt.powi(3) / 3.0;
        let q01 = process_noise * dt.powi(2) / 2.0;
        let q11 = process_noise * dt;
        let next_p00 = p00 + dt * (2.0 * p01 + dt * p11) + q00;
        let next_p01 = p01 + dt * p11 + q01;
        let next_p11 = p11 + q11;
        let innovation_variance = next_p00 + measurement_noise;
        let k0 = next_p00 / innovation_variance;
        let k1 = next_p01 / innovation_variance;
        let residual = observed - level;
        level += k0 * residual;
        velocity += k1 * residual;
        p00 = (1.0 - k0) * next_p00;
        p01 = (1.0 - k0) * next_p01;
        p11 = next_p11 - k1 * next_p01;
        previous_t = at;
    }
    level + velocity * (target_at - previous_t).max(0.0)
}

#[cfg(test)]
fn median_interval(points: &[(f64, f64)]) -> Option<f64> {
    let mut intervals: Vec<f64> = points
        .windows(2)
        .map(|pair| pair[1].0 - pair[0].0)
        .filter(|interval| interval.is_finite() && *interval > 0.0)
        .collect();
    if intervals.is_empty() {
        return None;
    }
    intervals.sort_by(f64::total_cmp);
    Some(intervals[intervals.len() / 2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_expert_uses_real_irregular_timestamps() {
        let rows = [(0.0, 0.0), (1.7, 3.4), (4.2, 8.4), (6.3, 12.6)];
        let forecast = forecast_recent_mean(&rows, 1, 7.3, 0.0, 100.0).unwrap();
        assert_eq!(forecast.expert, Expert::Linear);
        assert!((forecast.value - 14.6).abs() < 1.0e-9, "{forecast:?}");
    }

    #[test]
    fn delayed_forecast_targets_two_and_a_half_seconds_back() {
        let rows = [(0.0, 0.0), (2.0, 20.0), (4.0, 40.0), (6.0, 60.0)];
        let forecast = forecast_delayed(&rows, 1, 7.0, 0.0, 100.0).unwrap();
        assert_eq!(PRESENTATION_DELAY_SECS, 2.5);
        assert!((forecast.value - 45.0).abs() < 1.0e-9, "{forecast:?}");
    }

    #[test]
    fn field_presentation_updates_on_ten_hertz_ticks() {
        let rows = [(0.0, 0.0), (2.0, 20.0), (4.0, 40.0), (6.0, 60.0)];
        let mut state = MetricMotion::default();
        let first = state
            .present("field", &rows, None, 7.0, 1.01, 0.0..=100.0)
            .unwrap();
        let same_tick = state
            .present("field", &rows, None, 7.08, 1.09, 0.0..=100.0)
            .unwrap();
        let next_tick = state
            .present("field", &rows, None, 7.20, 1.11, 0.0..=100.0)
            .unwrap();
        assert_eq!(first, same_tick, "a field changed faster than 10 Hz");
        assert_ne!(same_tick, next_tick, "a new 10 Hz tick did not advance");
    }

    #[test]
    fn every_field_shares_ticks_but_machine_namespaces_do_not_share_values() {
        let rows = [(0.0, 0.0), (2.0, 20.0), (4.0, 40.0), (6.0, 60.0)];
        let mut state = MetricMotion::default();
        let local_a = state
            .present("local:cpu", &rows, None, 7.0, 1.01, 0.0..=100.0)
            .unwrap();
        let local_b = state
            .present("local:drive", &rows, None, 7.0, 1.01, 0.0..=100.0)
            .unwrap();
        let remote = state
            .present("remote:mac:cpu", &[], Some(90.0), 7.0, 1.01, 0.0..=100.0)
            .unwrap();
        assert_eq!(
            local_a, local_b,
            "peer fields did not enter the same 10 Hz tick"
        );
        assert_eq!(
            remote, 90.0,
            "a remote field inherited this machine's motion state"
        );

        let local_same_tick = state
            .present("local:cpu", &rows, None, 7.08, 1.09, 0.0..=100.0)
            .unwrap();
        assert_eq!(
            local_a, local_same_tick,
            "a field moved between 10 Hz ticks"
        );
    }

    #[test]
    fn observed_maximum_never_falls_with_current_traffic() {
        let mut state = MetricMotion::default();
        assert_eq!(
            state.observe_max("storage.traffic", Some(120.0)),
            Some(120.0)
        );
        assert_eq!(
            state.observe_max("storage.traffic", Some(40.0)),
            Some(120.0)
        );
        assert_eq!(
            state.observe_max("storage.traffic", Some(180.0)),
            Some(180.0)
        );
    }

    #[test]
    fn observed_maximum_roundtrips_through_persisted_settings_values() {
        let mut first = MetricMotion::default();
        first.observe_max("local:storage.traffic", Some(1_437_000_000.0));
        let persisted = first.persisted_maxima();

        let mut restored = MetricMotion::default();
        restored.merge_maxima(&persisted);
        assert_eq!(
            restored.observe_max("local:storage.traffic", Some(276_900_000.0)),
            Some(1_437_000_000.0)
        );
    }

    #[test]
    fn observed_temperature_range_roundtrips_through_persisted_settings_values() {
        let mut first = MetricMotion::default();
        first.observe_min("local:cpu.temperature", Some(31.25));
        first.observe_max("local:cpu.temperature", Some(82.65));

        let minima = first.persisted_minima();
        let maxima = first.persisted_maxima();
        let mut restored = MetricMotion::default();
        restored.merge_minima(&minima);
        restored.merge_maxima(&maxima);

        assert_eq!(
            restored.observe_min("local:cpu.temperature", Some(45.0)),
            Some(31.25)
        );
        assert_eq!(
            restored.observe_max("local:cpu.temperature", Some(45.0)),
            Some(82.65)
        );
    }

    #[test]
    fn ema_uses_a_five_second_half_life_without_same_tick_motion() {
        let mut motion = MotionValue::default();
        assert_eq!(motion.advance(0.0, 0.0, 5.0, 0.0, 100.0), 0.0);
        let same_tick = motion.advance(100.0, 0.0, 5.0, 0.0, 100.0);
        assert_eq!(
            same_tick, 0.0,
            "a new target moved within one presentation tick"
        );
        let after_half_life = motion.advance(100.0, 5.0, 5.0, 0.0, 100.0);
        assert!(
            (after_half_life - 50.0).abs() < 1.0e-9,
            "five-second EMA half-life produced {after_half_life}"
        );
    }

    #[test]
    fn forecasts_and_motion_respect_physical_bounds() {
        let rows = [(0.0, 80.0), (1.0, 90.0), (2.0, 100.0), (3.0, 110.0)];
        let forecast = forecast_recent_mean(&rows, 1, 5.0, 0.0, 100.0).unwrap();
        assert_eq!(forecast.value, 100.0);
        let mut motion = MotionValue::default();
        assert_eq!(motion.advance(120.0, 0.0, 1.0, 0.0, 100.0), 100.0);
    }

    #[test]
    fn ema_advances_on_every_regular_ten_hertz_tick() {
        let rows = [(0.0, 10.0), (2.1, 20.0), (4.3, 30.0), (6.4, 40.0)];
        let mut state = MetricMotion::default();
        let mut displayed = Vec::new();
        for tick in 0..=20 {
            let frame_now = 10.0 + f64::from(tick) * PRESENTATION_FRAME_SECS;
            let wall_now = 6.4 + f64::from(tick) * PRESENTATION_FRAME_SECS;
            displayed.push(
                state
                    .present("field", &rows, None, wall_now, frame_now, 0.0..=100.0)
                    .unwrap(),
            );
        }
        let changes = displayed
            .windows(2)
            .filter(|pair| pair[0] != pair[1])
            .count();
        assert!(
            changes >= 19,
            "the regularized EMA held on too many 10 Hz ticks: {changes}/20 changed"
        );
    }

    #[test]
    fn a_late_frame_consumes_real_elapsed_time_instead_of_lagging() {
        let mut motion = MotionValue::default();
        assert_eq!(motion.advance(0.0, 0.0, 1.0, 0.0, 100.0), 0.0);
        let after_two_seconds = motion.advance(100.0, 2.0, 1.0, 0.0, 100.0);
        assert!(
            (after_two_seconds - 75.0).abs() < 1.0e-9,
            "closed-form EMA ignored elapsed time: {after_two_seconds}"
        );
    }

    /// With fewer than four rolling-mean points there is not enough evidence to backtest an
    /// expert, so `forecast_recent_mean` bootstraps on the latest mean rather than modelling.
    #[test]
    fn recent_mean_bootstraps_below_four_points() {
        let rows = [(0.0, 10.0), (1.0, 20.0), (2.0, 30.0)];
        let forecast = forecast_recent_mean(&rows, 1, 5.0, 0.0, 100.0).unwrap();
        assert_eq!(forecast.expert, Expert::Linear);
        assert_eq!(forecast.value, 30.0);
    }

    /// Same bootstrap contract for the delayed forecast: below three points there is no
    /// window to interpolate or backtest against, so the latest mean is reported as-is.
    #[test]
    fn delayed_forecast_bootstraps_below_three_points() {
        let rows = [(0.0, 10.0), (1.0, 20.0)];
        let forecast = forecast_delayed(&rows, 1, 5.0, 0.0, 100.0).unwrap();
        assert_eq!(forecast.expert, Expert::Linear);
        assert_eq!(forecast.value, 20.0);
        // bounds still clamp the bootstrap value
        let clamped = forecast_delayed(&rows, 1, 5.0, 0.0, 15.0).unwrap();
        assert_eq!(clamped.value, 15.0);
    }

    /// `interpolate_known` answers the earliest known value for any target at or before the
    /// first sample — there is nothing earlier to interpolate from.
    #[test]
    fn interpolate_known_clamps_to_the_first_sample_when_target_precedes_it() {
        let points = [(1.0, 10.0), (2.0, 20.0), (3.0, 30.0)];
        assert_eq!(interpolate_known(&points, 0.0), Some(10.0));
        assert_eq!(interpolate_known(&points, 1.0), Some(10.0));
    }

    /// Two samples sharing a timestamp must not produce a NaN. They cannot in fact reach
    /// the zero-span guard below — the window ENDING at that instant always matches first,
    /// and it has a real span — so this pins the behaviour callers actually get: the value
    /// interpolated up to the shared instant, never a division by zero.
    #[test]
    fn interpolate_known_survives_two_samples_at_the_same_instant() {
        let points = [(1.0, 10.0), (1.0, 99.0), (2.0, 20.0)];
        assert_eq!(
            interpolate_known(&points, 1.0),
            Some(10.0),
            "at the shared instant the first window still clamps to its own start"
        );
        // Sitting strictly inside the zero-span window is the arm that would divide by zero.
        let collided = [(1.0, 10.0), (1.0, 99.0)];
        assert_eq!(interpolate_known(&collided, 1.0), Some(10.0));
        let after_first = [(0.0, 5.0), (1.0, 10.0), (1.0, 99.0)];
        assert_eq!(
            interpolate_known(&after_first, 1.0),
            Some(10.0),
            "the first window that ENDS at the target wins before the zero-span pair"
        );
    }

    /// A target past the last known sample falls through every window unmatched — the delayed
    /// forecast then falls back to a model prediction instead.
    #[test]
    fn interpolate_known_returns_none_past_the_last_sample() {
        let points = [(1.0, 10.0), (2.0, 20.0), (3.0, 30.0)];
        assert_eq!(interpolate_known(&points, 10.0), None);
    }

    /// `select_expert` promotes to the Kalman expert once its two-and-a-half-second backtest
    /// window shows it out-predicting the local linear fit by the promotion margin — the
    /// branch that stays on Linear whenever the two are close (`KALMAN_PROMOTION` guards
    /// against ties) is exercised by every other test in this module, which all stay Linear.
    #[test]
    fn select_expert_promotes_kalman_when_it_backtests_better() {
        // A rising trend with off-horizon periodic noise (period 5, backtest horizon 2): the
        // raw 3-point linear fit chases every wiggle, while Kalman's filtered level/velocity
        // state rides through it — so Kalman's backtest error comes in lower.
        let noises = [5.0, -2.0, 1.0, -4.0, 3.0];
        let points: Vec<(f64, f64)> = (0i32..40)
            .map(|i| {
                (
                    f64::from(i),
                    2.0 * f64::from(i) + noises[i as usize % noises.len()],
                )
            })
            .collect();
        assert_eq!(select_expert(&points), Expert::Kalman);
    }

    /// The Kalman expert is reachable end to end through `forecast_delayed` once there is
    /// enough backtest history and the target lands past every known sample (forcing the
    /// predictive branch rather than interpolation).
    #[test]
    fn kalman_expert_drives_a_delayed_forecast_past_the_known_window() {
        let noises = [5.0, -2.0, 1.0, -4.0, 3.0];
        let rows: Vec<(f64, f64)> = (0i32..40)
            .map(|i| {
                (
                    f64::from(i),
                    2.0 * f64::from(i) + noises[i as usize % noises.len()],
                )
            })
            .collect();
        let forecast = forecast_delayed(&rows, 1, 1000.0, 0.0, 1.0e9).unwrap();
        assert_eq!(forecast.expert, Expert::Kalman);
        assert!(forecast.value.is_finite());
    }

    /// `kalman_predict` on a single point has no step to learn a rate from, so it just holds
    /// the level flat at the target time — the `points.len().saturating_sub(1).max(1)`
    /// guard against a divide-by-zero scale.
    #[test]
    fn kalman_predict_holds_flat_with_a_single_point() {
        let points = [(3.0, 42.0)];
        assert_eq!(predict(Expert::Kalman, &points, 100.0), 42.0);
    }

    /// An empty history has no first observation to anchor on, so `kalman_predict` answers a
    /// flat zero rather than indexing into nothing. Every real caller already guards this with
    /// its own `points.last()?`/length check before selecting an expert, so this exercises the
    /// defensive branch directly.
    #[test]
    fn kalman_predict_is_zero_with_no_history() {
        let points: [(f64, f64); 0] = [];
        assert_eq!(predict(Expert::Kalman, &points, 5.0), 0.0);
    }

    /// A perfectly linear, noise-free series lets both experts be checked against ground
    /// truth directly: Kalman's local-trend filter should converge on the same slope a plain
    /// linear fit would find and extrapolate it correctly past the known points.
    #[test]
    fn kalman_predict_tracks_a_clean_linear_trend() {
        let points: Vec<(f64, f64)> = (0..10)
            .map(|i| (f64::from(i), 3.0 + 2.0 * f64::from(i)))
            .collect();
        let predicted = predict(Expert::Kalman, &points, 12.0);
        assert!(
            (predicted - 27.0).abs() < 1.0,
            "kalman drifted off a clean trend: {predicted}"
        );
    }

    /// `linear_predict`'s slope falls back to zero (a flat hold) when its three-point window
    /// spans no time at all — the `denominator > f64::EPSILON` guard against a divide by zero.
    #[test]
    fn linear_predict_holds_flat_when_the_window_has_no_time_spread() {
        let points = [(5.0, 10.0), (5.0, 10.0), (5.0, 10.0)];
        assert_eq!(predict(Expert::Linear, &points, 9.0), 10.0);
    }

    /// `median_interval` has nothing to report over a single point (no interval to measure).
    #[test]
    fn median_interval_is_none_for_a_single_point() {
        assert_eq!(median_interval(&[(1.0, 1.0)]), None);
    }

    /// The specimen this test convicts: `rolling_means`'s window bound
    /// (`BACKTEST_POINTS + BACKTEST_HORIZON + samples`) deleted entirely, so `present()` would
    /// forecast off a host session's *entire* multi-hour history instead of a bounded recent
    /// window. That counterfeit still compiles, and stays green under every other test in this
    /// file: none of their `rows` are long enough to reach the boundary. This builds a history
    /// that comfortably exceeds the window — a long adversarial prefix at a wildly different
    /// level, then a clean recent block whose retained slice is hand-computable — and checks
    /// that the far-past prefix is entirely invisible in the output, not just "probably ignored".
    #[test]
    fn rolling_means_truncates_ancient_history_outside_the_backtest_window() {
        const ADVERSARIAL_LEN: i32 = 500;
        const RECENT_LEN: i32 = 40;
        const ADVERSARIAL_LEVEL: f64 = -1.0e6;
        let adversarial = (0..ADVERSARIAL_LEN).map(|i| (f64::from(i), ADVERSARIAL_LEVEL));
        let recent = (0..RECENT_LEN).map(|i| (f64::from(ADVERSARIAL_LEN + i), 10.0 + f64::from(i)));
        let rows: Vec<(f64, f64)> = adversarial.chain(recent).collect();

        // samples = 1, so `samples.max(1)` contributes exactly 1.
        let take = BACKTEST_POINTS + BACKTEST_HORIZON + 1;
        let points = rolling_means(&rows, 1);

        assert_eq!(
            points.len(),
            take,
            "rolling_means did not bound itself to BACKTEST_POINTS + BACKTEST_HORIZON + samples"
        );
        let kept_start = rows.len() - take;
        assert_eq!(
            points.first().copied(),
            Some(rows[kept_start]),
            "the oldest surviving row was not the window boundary row"
        );
        assert_eq!(
            points.last().copied(),
            Some(rows[rows.len() - 1]),
            "the newest row must still be present"
        );
        assert!(
            points.iter().all(|(_, value)| *value != ADVERSARIAL_LEVEL),
            "an ancient adversarial-level row leaked past the truncation window: {points:?}"
        );
    }

    /// The window boundary is exact, not "roughly recent": growing the history by one more
    /// ancient row must push the previously-oldest surviving row out and admit exactly the row
    /// beside it instead. Without the truncation line both calls below return the SAME
    /// (unbounded) length and the marker row never disappears — this is the "row just inside vs
    /// just outside `BACKTEST_POINTS + BACKTEST_HORIZON + samples`" case named in the audit.
    #[test]
    fn rolling_means_boundary_shifts_by_exactly_one_row_as_history_grows() {
        // samples = 1, so `samples.max(1)` contributes exactly 1.
        let take = BACKTEST_POINTS + BACKTEST_HORIZON + 1;
        let mut rows: Vec<(f64, f64)> = (0..take as i32)
            .map(|i| (f64::from(i), f64::from(i)))
            .collect();

        let at_exactly_the_window = rolling_means(&rows, 1);
        assert_eq!(at_exactly_the_window.len(), take);
        assert_eq!(
            at_exactly_the_window.first().copied(),
            Some(rows[0]),
            "a history exactly the window's size must keep its oldest row"
        );

        // One more, OLDER row pushed onto the front: the row that used to be first is now the
        // (take+1)-th oldest, one step outside the window, and must be dropped.
        const MARKER: f64 = -999.0;
        rows.insert(0, (-1.0, MARKER));
        let one_past_the_window = rolling_means(&rows, 1);
        assert_eq!(
            one_past_the_window.len(),
            take,
            "the window must not grow when history grows past it"
        );
        assert_eq!(
            one_past_the_window.first().copied(),
            Some((0.0, 0.0)),
            "the row that used to be oldest-but-in-window should now be the boundary row"
        );
        assert!(
            one_past_the_window
                .iter()
                .all(|(_, value)| *value != MARKER),
            "a row just outside the window leaked into the retained rows: {one_past_the_window:?}"
        );
    }

    /// `samples.max(1)` inside the window formula is otherwise dead code in this file — every
    /// other test pins `mean_samples` to 1. This exercises a real multi-sample rolling mean (3)
    /// sitting behind an ancient, wildly-different-level prefix, and hand-checks one interior
    /// point against the closed-form mean of the three retained rows that feed it — not merely
    /// that the result is finite.
    #[test]
    fn rolling_means_multi_sample_average_still_truncates_ancient_history() {
        const SAMPLES: usize = 3;
        const ADVERSARIAL_LEN: i32 = 100;
        const RECENT_LEN: i32 = 40;
        const ADVERSARIAL_LEVEL: f64 = 5000.0;
        let adversarial = (0..ADVERSARIAL_LEN).map(|i| (f64::from(i), ADVERSARIAL_LEVEL));
        let recent = (0..RECENT_LEN).map(|i| (f64::from(ADVERSARIAL_LEN + i), f64::from(i)));
        let rows: Vec<(f64, f64)> = adversarial.chain(recent).collect();

        let take = BACKTEST_POINTS + BACKTEST_HORIZON + SAMPLES;
        let points = rolling_means(&rows, SAMPLES);
        assert_eq!(points.len(), take);
        assert!(
            points.iter().all(|(_, value)| *value != ADVERSARIAL_LEVEL),
            "the adversarial prefix leaked into a multi-sample rolling mean: {points:?}"
        );

        // An interior point, far enough from the truncated window's own edge that its 3-sample
        // mean is not itself clipped by the truncation boundary: check it against the
        // closed-form mean of the three retained rows that feed it.
        let kept_start = rows.len() - take;
        let interior = 10usize;
        let expected_mean = (rows[kept_start + interior - 2].1
            + rows[kept_start + interior - 1].1
            + rows[kept_start + interior].1)
            / 3.0;
        assert!(
            (points[interior].1 - expected_mean).abs() < 1.0e-9,
            "expected the closed-form 3-sample mean {expected_mean}, got {}",
            points[interior].1
        );
        assert_eq!(points[interior].0, rows[kept_start + interior].0);
    }

    /// The specimen under test deletes `rolling_means`'s truncation entirely, so
    /// `forecast_delayed` would feed the Kalman expert an UNBOUNDED history:
    /// `kalman_predict` anchors its level on `points.first()` and its noise scale on the mean
    /// step size over the WHOLE slice, so a stale far-past prefix silently corrupts every
    /// future forecast instead of aging out of the window. This calls `forecast_delayed` twice
    /// with the SAME recent evidence — once over the full adversarial+recent history, once over
    /// the history pre-truncated by hand to the published window — and requires them to agree.
    /// Under the real (bounded) window they must, because `rolling_means` truncating an
    /// already-windowed slice again is a no-op; deleting the truncation line only breaks the
    /// first call, so the two diverge. `is_finite()` alone (the loose assertion the audit found)
    /// would not notice this: an unbounded Kalman forecast is still a finite number.
    #[test]
    fn forecast_delayed_kalman_forecast_ignores_history_older_than_the_backtest_window() {
        const ADVERSARIAL_LEN: i32 = 500;
        const RECENT_LEN: i32 = 40;
        // A steep run at a wildly different scale, trending the OPPOSITE direction from the
        // gently rising recent block that follows it.
        let adversarial =
            (0..ADVERSARIAL_LEN).map(|i| (f64::from(i), 1.0e6 - 3000.0 * f64::from(i)));
        let noises = [5.0, -2.0, 1.0, -4.0, 3.0];
        let recent = (0..RECENT_LEN).map(|i| {
            (
                f64::from(ADVERSARIAL_LEN + i),
                2.0 * f64::from(i) + noises[i as usize % noises.len()],
            )
        });
        let rows: Vec<(f64, f64)> = adversarial.chain(recent).collect();

        // samples = 1, so `samples.max(1)` contributes exactly 1.
        let take = BACKTEST_POINTS + BACKTEST_HORIZON + 1;
        let kept_start = rows.len() - take;
        let windowed = &rows[kept_start..];

        // One tick past the last retained sample: far enough to force the predictive branch
        // (past `interpolate_known`'s reach), close enough that the two calls are comparable at
        // ordinary forecast magnitudes rather than an extreme extrapolation.
        let last_at = windowed.last().unwrap().0;
        let now = last_at + 1.0 + PRESENTATION_DELAY_SECS;

        let expected = forecast_delayed(windowed, 1, now, 0.0, 1.0e9).unwrap();
        let actual = forecast_delayed(&rows, 1, now, 0.0, 1.0e9).unwrap();

        assert_eq!(
            expected.expert,
            Expert::Kalman,
            "the hand-windowed history should already select the Kalman expert, as in \
             kalman_expert_drives_a_delayed_forecast_past_the_known_window"
        );
        assert_eq!(
            actual.expert, expected.expert,
            "the full, untruncated history picked a different expert than the windowed history"
        );
        assert!(
            (actual.value - expected.value).abs() < 1.0e-6,
            "an ancient adversarial prefix changed the forecast: full history gave {}, the \
             published {take}-row window gave {}",
            actual.value,
            expected.value
        );
    }
}
