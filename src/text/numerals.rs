//! How a number LOOKS: digits, decimal mark, grouping, and where a percent sign sits.
//!
//! This is UI, not locale data. A locale database knows that French groups with a narrow
//! no-break space and puts the percent sign after one; deciding that a dial's reading carries
//! two fractional digits, and that its bound carries the same, is a design decision made
//! beside the type ramp and the palette. It belongs here for the same reason `Radius` does:
//! a second application painting a dial must render "70.07%" identically or the two products
//! disagree about what a measurement IS, which no screenshot comparison will catch.
//!
//! `source/system-monitor` proved the gap the expensive way — it rounded locally, and the
//! divergence went straight into its portability table.
//!
//! The kit owns the RULE; the caller owns which convention is in force, set once (Studio from
//! `atlas_l10n`, anyone else by taking the default). Same shape as the theme: a process-wide
//! atomic, thread-local under `cfg(test)` so parallel tests cannot recolour one another.

#[cfg(not(test))]
use std::sync::atomic::{AtomicU8, Ordering};

/// A numeral convention: decimal mark, grouping mark, the group size at which grouping
/// starts, and percent placement. Named for the convention rather than the language, because
/// several languages share one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Convention {
    /// `1,234.56` and `70.07%` — en-US, zh-Hans.
    #[default]
    DotDecimal,
    /// `1.234,56` and `%70,07` — Turkish, with the sign LEADING.
    CommaDecimalLeadingSign,
    /// `1.234,56` and `70,07%` — Spanish, grouping from five digits.
    CommaDecimalDotGrouping,
    /// `1 234,56` and `70,07 %` — French, narrow no-break space both places.
    CommaDecimalThinGrouping,
}

impl Convention {
    const fn marks(self) -> (char, char, usize) {
        match self {
            Self::DotDecimal => ('.', ',', 4),
            Self::CommaDecimalDotGrouping => (',', '.', 5),
            Self::CommaDecimalLeadingSign => (',', '.', 4),
            Self::CommaDecimalThinGrouping => (',', '\u{202f}', 4),
        }
    }

    const fn id(self) -> u8 {
        match self {
            Self::DotDecimal => 0,
            Self::CommaDecimalLeadingSign => 1,
            Self::CommaDecimalDotGrouping => 2,
            Self::CommaDecimalThinGrouping => 3,
        }
    }

    const fn from_id(id: u8) -> Self {
        match id {
            1 => Self::CommaDecimalLeadingSign,
            2 => Self::CommaDecimalDotGrouping,
            3 => Self::CommaDecimalThinGrouping,
            _ => Self::DotDecimal,
        }
    }
}

#[cfg(not(test))]
static CURRENT: AtomicU8 = AtomicU8::new(0);
/// A display number without grouping, for the compact scale — a capacity that has already
/// been reduced to three or four characters gains nothing from a thousands mark, and the
/// mark competes with the decimal one at that size.
///
/// # Panics
/// Above two fractional digits, for the same reason as [`number`].
#[must_use]
/// [`number`] without the grouping mark — the decimal mark still follows the convention.
///
/// Capacity readings use this: `1024 MB` is one quantity a reader scans as a unit, and a
/// group separator inside it competes with the separator between it and the unit.
///
/// # Panics
/// If `fraction_digits` exceeds 2. See [`number`].
pub fn number_ungrouped(value: f64, fraction_digits: usize) -> String {
    assert!(
        fraction_digits <= 2,
        "Atlas display numbers support at most two fractional digits"
    );
    let (decimal, _, _) = convention().marks();
    let raw = format!("{:.fraction_digits$}", value.abs());
    let mut rendered = String::with_capacity(raw.len() + usize::from(value.is_sign_negative()));
    if value.is_sign_negative() {
        rendered.push('-');
    }
    if decimal == '.' {
        rendered.push_str(&raw);
    } else {
        rendered.extend(raw.chars().map(|ch| if ch == '.' { decimal } else { ch }));
    }
    rendered
}

/// The unit a quantity is read at, chosen from a REFERENCE rather than from itself so a
/// current value and its ceiling share one scale — "9,106 / 16,303 MB" rather than
/// "9.11 GB / 16,303 MB", which reads as two different measurements.
///
/// TB begins at 10 TB, not 1: GB stays the unit through four digits, so a 2 TB drive reads
/// "1,863 GB" and only a pool rolls over.
#[must_use]
/// Choose the byte unit from a REFERENCE rather than from the value being scaled, and
/// return the value expressed in it.
///
/// The reference is what makes a pair render as a pair. Scaling 4 GB and 512 GB
/// independently gives "4 GB" and "512 GB"; scaling both against the maximum gives
/// "4" and "512" in one shared unit, which is the only form a reader can compare at a
/// glance. Pass `value` as its own reference for a lone quantity.
///
/// Units are decimal (1 GB = 10^9 bytes), matching how storage is sold and how every
/// platform's own disk UI reports it.
pub fn scale(value: u64, reference: u64) -> (f64, &'static str) {
    #[allow(
        clippy::cast_precision_loss,
        reason = "a display string never needs more precision than f64 carries here"
    )]
    let value = value as f64;
    if reference >= 10_000_000_000_000 {
        (value / 1e12, "TB")
    } else if reference >= 1_000_000_000 {
        (value / 1e9, "GB")
    } else if reference >= 1_000_000 {
        (value / 1e6, "MB")
    } else if reference >= 1_000 {
        (value / 1e3, "KB")
    } else {
        (value, "B")
    }
}

/// Digits that keep roughly four useful characters: `1549 GB`, `211 GB`, `12.3 GB`,
/// `1.42 GB`, `149 MB`. A capacity read at a glance is four characters wide whatever it is.
#[must_use]
/// How many fractional digits a scaled reading should carry: none at or above 100, one at
/// or above 10, two below — and never any for raw bytes, where a fraction is meaningless.
///
/// This keeps a value's rendered WIDTH roughly constant as it changes, so a dial's reading
/// does not jitter its neighbours sideways every time it crosses 10 or 100.
pub fn compact_digits(value: f64, unit: &str) -> usize {
    if unit == "B" || value.abs() >= 100.0 {
        0
    } else if value.abs() >= 10.0 {
        1
    } else {
        2
    }
}

/// A capacity on the compact scale — what a dial's bound and a storage header show.
///
/// Distinct from [`bytes`], which holds the B/KB/MB/GB presentation used in prose and caps
/// at GB. This is the glanceable one, and it rolls to TB. `source/system-monitor` showed a
/// pool as "20,664.07 GB" where Studio showed "11.45 TB" until this moved into the kit —
/// portability finding #8, and the same defect as #7 one tier up.
#[must_use]
/// A single byte quantity with its unit — `"931 GB"` — scaled against itself and carrying
/// the digit count [`compact_digits`] chooses.
pub fn capacity(bytes: u64) -> String {
    let (amount, unit) = scale(bytes, bytes);
    format!(
        "{} {unit}",
        number_ungrouped(amount, compact_digits(amount, unit))
    )
}

/// A current/maximum pair on ONE shared compact scale, plus the unit they share.
///
/// TB pairs under 100 keep two digits rather than following the ladder: a pool's used and
/// total differ in the second decimal, and rounding both to "11 TB / 12 TB" erases the
/// reading the dial exists to show.
#[must_use]
/// A used/total pair rendered in ONE shared unit: `("4.12", "512", "GB")`.
///
/// Both are scaled against `maximum`, so the pair stays comparable as `current` moves —
/// including down to a small fraction, where scaling independently would silently switch
/// the smaller number to MB and destroy the comparison.
///
/// Terabyte pairs below 100 keep two digits rather than the usual one: at TB scale a single
/// fractional digit moves in ~100 GB steps, which reads as a frozen number on a drive that
/// is in fact filling.
pub fn capacity_pair(current: u64, maximum: u64) -> (String, String, &'static str) {
    let (current, unit) = scale(current, maximum);
    let (maximum, _) = scale(maximum, maximum);
    let digits = if unit == "TB" && maximum.abs() < 100.0 {
        2
    } else {
        compact_digits(maximum, unit)
    };
    (
        number_ungrouped(current, digits),
        number_ungrouped(maximum, digits),
        unit,
    )
}

/// A compact plain count for badges, tallies and chart ticks. Below 1,000 it is an
/// integer; larger magnitudes use uppercase K/M/B/T and three significant digits.
/// Extra digits truncate toward zero: 869,922 -> 869K, 54,499 -> 54.4K, 3,339 -> 3.33K.
/// Decimal marks follow the current convention; exact values belong in hover/details.
/// This is display-only: never use it for persistence, editable values or measurements
/// with their own units/precision (percentages, currency, durations and byte quantities).
#[must_use]
pub fn short_count(value: f64) -> String {
    compact_count(value, convention().marks().0)
}

#[cfg(test)]
thread_local! {
    static CURRENT: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

/// Record the convention in force. A host with a locale mirrors it here; everyone else takes
/// the default and still renders the same SHAPE of number.
pub fn set_convention(convention: Convention) {
    #[cfg(not(test))]
    CURRENT.store(convention.id(), Ordering::Relaxed);
    #[cfg(test)]
    CURRENT.with(|current| current.set(convention.id()));
}

/// The convention last recorded.
#[must_use]
/// The convention currently in force. See [`set_convention`].
pub fn convention() -> Convention {
    #[cfg(not(test))]
    {
        Convention::from_id(CURRENT.load(Ordering::Relaxed))
    }
    #[cfg(test)]
    {
        Convention::from_id(CURRENT.with(std::cell::Cell::get))
    }
}

/// A display number, grouped.
///
/// # Panics
/// Above two fractional digits: Atlas display numbers do not carry more, and a caller asking
/// for three has confused a display string with a stored value.
#[must_use]
/// A display number under the active [`Convention`]: correct decimal mark, and grouping
/// applied only once the whole part is long enough that the convention asks for it.
///
/// Grouping starts at a different width per convention — Spanish does not group four
/// digits, so `1234` stays `1234` there and becomes `1,234` under [`Convention::DotDecimal`].
///
/// # Panics
/// If `fraction_digits` exceeds 2. Display numbers carry at most two, because a third is
/// never legible at control sizes and its presence means a caller is using this to format
/// data rather than a reading.
pub fn number(value: f64, fraction_digits: usize) -> String {
    assert!(
        fraction_digits <= 2,
        "Atlas display numbers support at most two fractional digits"
    );
    let raw = format!("{:.fraction_digits$}", value.abs());
    let (whole, fraction) = raw.split_once('.').unwrap_or((&raw, ""));
    let (decimal, grouping, minimum_grouped_digits) = convention().marks();

    let mut rendered = String::with_capacity(raw.len() + raw.len() / 3);
    if value.is_sign_negative() {
        rendered.push('-');
    }
    for (index, digit) in whole.chars().enumerate() {
        if whole.len() >= minimum_grouped_digits
            && index > 0
            && (whole.len() - index).is_multiple_of(3)
        {
            rendered.push(grouping);
        }
        rendered.push(digit);
    }
    if fraction_digits > 0 {
        rendered.push(decimal);
        rendered.push_str(fraction);
    }
    rendered
}

/// A percentage, sign placed by convention. `value` is already scaled — 70.07, not 0.7007.
#[must_use]
/// A percentage with the sign where the convention puts it: trailing for en-US and
/// Spanish, LEADING for Turkish (`%70,07`), and separated by a no-break space in French.
///
/// # Panics
/// If `fraction_digits` exceeds 2. See [`number`].
pub fn percent(value: f64, fraction_digits: usize) -> String {
    let rendered = number(value, fraction_digits);
    match convention() {
        Convention::CommaDecimalLeadingSign => format!("%{rendered}"),
        Convention::CommaDecimalThinGrouping => format!("{rendered}\u{a0}%"),
        Convention::DotDecimal | Convention::CommaDecimalDotGrouping => format!("{rendered}%"),
    }
}

/// A decimal byte quantity in Atlas's shared B/KB/MB/GB presentation.
#[must_use]
/// A byte count for prose and labels — `"1.50 GB"` — always two fractional digits above
/// the kilobyte, none below.
///
/// Distinct from [`capacity`], which varies its digits with magnitude for instrument
/// readings. Use this where the number sits in a sentence and stability matters less than
/// precision; use [`capacity`] where it sits in a dial.
pub fn bytes(bytes: u64) -> String {
    #[allow(
        clippy::cast_precision_loss,
        reason = "a display string never needs more precision than f64 carries at these magnitudes"
    )]
    let value = bytes as f64;
    let (amount, digits, unit) = if bytes >= 1_000_000_000 {
        (value / 1e9, 2, "GB")
    } else if bytes >= 1_000_000 {
        (value / 1e6, 2, "MB")
    } else if bytes >= 1_000 {
        (value / 1e3, 2, "KB")
    } else {
        (value, 0, "B")
    };
    format!("{} {unit}", number(amount, digits))
}

/// A per-second rate in the same presentation as [`bytes`], so a capacity and a throughput
/// read as the same kind of quantity.
#[must_use]
/// A throughput reading — `"1.50 GB/s"`.
///
/// Negative and absurd rates are clamped rather than rendered: a negative throughput is not
/// a measurement, and a sampling glitch that produces one should not paint a minus sign
/// into a dial. The clamp IS the display contract.
pub fn rate(bytes_per_second: f64) -> String {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a negative or enormous rate is not a measurement; the clamp is the display contract"
    )]
    let magnitude = bytes_per_second.max(0.0).min(f64::from(u32::MAX) * 1e3) as u64;
    format!("{}/s", bytes(magnitude))
}

/// Format a plain count for display. Never use this representation for stored values.
#[must_use]
fn compact_count(value: f64, decimal: char) -> String {
    let magnitude = value.abs();
    if !value.is_finite() || magnitude < 1_000.0 {
        // Avoid displaying a negative zero after truncating a signed fractional tick.
        let integer = value.trunc();
        return render(if integer == 0.0 { 0.0 } else { integer }, 0, decimal);
    }
    let (unit, suffix) = if magnitude >= 1e12 {
        (1e12, "T")
    } else if magnitude >= 1e9 {
        (1e9, "B")
    } else if magnitude >= 1e6 {
        (1e6, "M")
    } else {
        (1e3, "K")
    };
    let (digits, places) = if magnitude >= unit * 100.0 {
        (0, 1.0)
    } else if magnitude >= unit * 10.0 {
        (1, 10.0)
    } else {
        (2, 100.0)
    };
    // Divide by the integral decimal step before truncating. Multiplying an already
    // scaled float can turn an exact 1.13K into 1.12K through binary roundoff.
    let amount = (value / (unit / places)).trunc() / places;
    format!("{}{suffix}", render(amount, digits, decimal))
}

fn render(value: f64, digits: usize, decimal: char) -> String {
    let rendered = format!("{value:.digits$}");
    if decimal == '.' {
        rendered
    } else {
        rendered.replace('.', &decimal.to_string())
    }
}

#[cfg(test)]
mod compact_count_tests {
    use super::compact_count;

    #[test]
    fn owner_examples_and_boundaries_through_trillions() {
        for (value, expected) in [
            (0.0, "0"),
            (999.0, "999"),
            (1_000.0, "1.00K"),
            (1_130.0, "1.13K"),
            (3_339.0, "3.33K"),
            (54_499.0, "54.4K"),
            (869_922.0, "869K"),
            (999_999.0, "999K"),
            (1_000_000.0, "1.00M"),
            (2_500_000_000.0, "2.50B"),
            (3_339_999_999_999.0, "3.33T"),
            (54_499_999_999_999.0, "54.4T"),
            (869_922_000_000_000.0, "869T"),
            (-54_499.0, "-54.4K"),
            (-0.5, "0"),
        ] {
            assert_eq!(compact_count(value, '.'), expected, "{value}");
        }
        assert_eq!(compact_count(3_339.0, ','), "3,33K");
    }
}
