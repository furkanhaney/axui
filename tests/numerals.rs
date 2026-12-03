use axui::text::numerals::*;

static CONVENTION_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The conventions render the shapes they are named for. These are the strings a second
/// application must match to agree with Studio about what a measurement IS.
#[test]
fn conventions_render_their_named_shapes() {
    let _guard = CONVENTION_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    for (convention, grouped, pct) in [
        (Convention::DotDecimal, "1,234.56", "70.07%"),
        (Convention::CommaDecimalLeadingSign, "1.234,56", "%70,07"),
        // Spanish groups only from FIVE digits, so four stay bare where en-US commas.
        (Convention::CommaDecimalDotGrouping, "1234,56", "70,07%"),
        (
            Convention::CommaDecimalThinGrouping,
            "1\u{202f}234,56",
            "70,07\u{a0}%",
        ),
    ] {
        set_convention(convention);
        assert_eq!(number(1234.56, 2), grouped, "{convention:?} grouping");
        assert_eq!(percent(70.07, 2), pct, "{convention:?} percent");
    }
    set_convention(Convention::default());
}

/// Grouping starts at a different width per convention — Spanish groups only from five
/// digits, so a four-digit number stays bare where en-US would already have a comma.
#[test]
fn grouping_threshold_follows_the_convention() {
    let _guard = CONVENTION_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_convention(Convention::DotDecimal);
    assert_eq!(number(1234.0, 0), "1,234");
    set_convention(Convention::CommaDecimalDotGrouping);
    assert_eq!(number(1234.0, 0), "1234");
    assert_eq!(number(12345.0, 0), "12.345");
    set_convention(Convention::default());
}

/// A capacity and a throughput are the same kind of quantity, rendered the same way, so a
/// dial's bound and its reading cannot disagree about what "GB" means.
#[test]
fn bytes_and_rate_share_one_presentation() {
    let _guard = CONVENTION_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_convention(Convention::DotDecimal);
    assert_eq!(bytes(12_300_000_000), "12.30 GB");
    assert_eq!(rate(12_300_000_000.0), "12.30 GB/s");
    assert_eq!(bytes(999), "999 B");
    assert_eq!(rate(0.0), "0 B/s");
    // Not a measurement: a negative rate clamps rather than rendering a minus sign.
    assert_eq!(rate(-5.0), "0 B/s");
}

/// Two fractional digits is the ceiling; three means a stored value has been confused with a
/// display string.
#[test]
#[should_panic(expected = "at most two fractional digits")]
fn three_fractional_digits_is_a_bug() {
    let _guard = CONVENTION_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _ = number(1.0, 3);
}

/// A negative reading still carries its sign through the grouping loop — the sign is pushed
/// once up front, not per digit, so it must not double up or land after the first group.
#[test]
fn number_carries_a_leading_sign_for_negative_values() {
    let _guard = CONVENTION_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_convention(Convention::DotDecimal);
    assert_eq!(number(-5.5, 1), "-5.5");
    assert_eq!(number(-1234.0, 0), "-1,234");
}

/// The compact scale drops the grouping mark entirely — a capacity already reduced to three
/// or four characters gains nothing from it — but still carries the sign and follows the
/// convention's decimal mark.
#[test]
fn number_ungrouped_drops_grouping_but_keeps_sign_and_decimal_mark() {
    let _guard = CONVENTION_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_convention(Convention::DotDecimal);
    assert_eq!(number_ungrouped(1234.5, 1), "1234.5");
    assert_eq!(number_ungrouped(-2.25, 2), "-2.25");
    assert_eq!(number_ungrouped(3.0, 0), "3");

    // A non-dot convention remaps the decimal mark, exactly as `number` does.
    set_convention(Convention::CommaDecimalDotGrouping);
    assert_eq!(number_ungrouped(1234.5, 1), "1234,5");
    set_convention(Convention::default());
}

/// The unit ladder is chosen from the REFERENCE, not the value itself, and each threshold is
/// the first value that belongs to the next tier up.
#[test]
fn scale_picks_the_unit_from_the_reference_at_each_threshold() {
    let _guard = CONVENTION_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(scale(500, 500), (500.0, "B"));
    assert_eq!(scale(1_500, 1_500), (1.5, "KB"));
    assert_eq!(scale(2_500_000, 2_500_000), (2.5, "MB"));
    assert_eq!(scale(3_500_000_000, 3_500_000_000), (3.5, "GB"));
    assert_eq!(scale(11_000_000_000_000, 11_000_000_000_000), (11.0, "TB"));
    // A current value shares the reference's unit even when, read alone, it would land in a
    // smaller tier — a used/total pair must not disagree about what unit they are in.
    let (current, unit) = scale(9_000_000, 3_500_000_000);
    assert_eq!(unit, "GB");
    assert!((current - 0.009).abs() < 1e-9);
}

/// Four characters is the target width: bytes carry no fraction at all, a triple-digit
/// reading needs none either, a double-digit one gets one decimal, and anything smaller
/// gets two.
#[test]
fn compact_digits_keeps_roughly_four_characters() {
    let _guard = CONVENTION_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(
        compact_digits(42.0, "B"),
        0,
        "the B unit never carries a fraction"
    );
    assert_eq!(compact_digits(150.0, "GB"), 0);
    assert_eq!(
        compact_digits(100.0, "GB"),
        0,
        "100 is the boundary, inclusive"
    );
    assert_eq!(
        compact_digits(99.99, "GB"),
        1,
        "just under 100 still carries a fraction"
    );
    assert_eq!(compact_digits(12.3, "GB"), 1);
    assert_eq!(
        compact_digits(10.0, "GB"),
        1,
        "10 is the boundary, inclusive"
    );
    assert_eq!(
        compact_digits(9.99, "GB"),
        2,
        "just under 10 gets the finer fraction"
    );
    assert_eq!(compact_digits(1.42, "GB"), 2);
    assert_eq!(
        compact_digits(-150.0, "GB"),
        0,
        "magnitude, not sign, decides the tier"
    );
}

/// The compact capacity string composes `scale` + `compact_digits` + `number_ungrouped`, and
/// a zero-byte capacity must render as a plain "0 B" rather than panicking on an empty scale.
#[test]
fn capacity_composes_scale_and_compact_digits() {
    let _guard = CONVENTION_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_convention(Convention::DotDecimal);
    assert_eq!(capacity(0), "0 B");
    assert_eq!(capacity(1_500), "1.50 KB");
    assert_eq!(capacity(2_000_000_000), "2.00 GB");
    // Stays on GB through four digits rather than rolling to TB early.
    assert_eq!(capacity(9_000_000_000_000), "9000 GB");
    assert_eq!(capacity(20_000_000_000_000), "20.0 TB");
}

/// A current/maximum pair shares one scale AND, once the maximum is in the TB tier but under
/// 100, a two-digit floor that overrides the usual `compact_digits` ladder — the used and
/// total often differ only in the second decimal at that size, and the ladder would round
/// both to indistinguishable whole numbers.
#[test]
fn capacity_pair_shares_one_scale_and_floors_small_tb_totals_at_two_digits() {
    let _guard = CONVENTION_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_convention(Convention::DotDecimal);
    let (current, maximum, unit) = capacity_pair(500, 2_000);
    assert_eq!(
        (current.as_str(), maximum.as_str(), unit),
        ("0.50", "2.00", "KB")
    );

    // Maximum lands in TB and stays under 100: the two-digit floor applies even though
    // `compact_digits` alone would have given 11.0 only one.
    let (current, maximum, unit) = capacity_pair(9_000_000_000_000, 11_000_000_000_000);
    assert_eq!(
        (current.as_str(), maximum.as_str(), unit),
        ("9.00", "11.00", "TB")
    );

    // Maximum is in TB but at or past 100: the ordinary compact-digits ladder applies again.
    let (current, maximum, unit) = capacity_pair(150_000_000_000_000, 200_000_000_000_000);
    assert_eq!(
        (current.as_str(), maximum.as_str(), unit),
        ("150", "200", "TB")
    );
}

/// `bytes` walks the same B/KB/MB/GB ladder at every tier, not just the ones the other tests
/// happen to exercise.
#[test]
fn bytes_walks_every_tier() {
    let _guard = CONVENTION_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_convention(Convention::DotDecimal);
    assert_eq!(bytes(500), "500 B");
    assert_eq!(bytes(2_500), "2.50 KB");
    assert_eq!(bytes(5_500_000), "5.50 MB");
    assert_eq!(bytes(12_300_000_000), "12.30 GB");
}

/// Counts share one magnitude rule across badges and chart ticks, through trillions.
#[test]
fn short_count_walks_its_own_ladder() {
    let _guard = CONVENTION_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_convention(Convention::DotDecimal);
    for (input, expected) in [
        (0.0, "0"),
        (999.0, "999"),
        (1_000.0, "1.00K"),
        (1_130.0, "1.13K"),
        (3_339.0, "3.33K"),
        (54_499.0, "54.4K"),
        (869_922.0, "869K"),
        (999_999.0, "999K"),
        (1_000_000.0, "1.00M"),
        (1_500_000.0, "1.50M"),
        (2_500_000_000.0, "2.50B"),
        (3_339_999_999_999.0, "3.33T"),
        (54_499_999_999_999.0, "54.4T"),
        (869_922_000_000_000.0, "869T"),
        (-54_499.0, "-54.4K"),
        (-999.0, "-999"),
        (-0.5, "0"),
    ] {
        assert_eq!(short_count(input), expected, "{input}");
    }
}

#[test]
fn short_count_localizes_decimal_marks_without_grouping_or_changing_units() {
    let _guard = CONVENTION_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    for convention in [
        Convention::CommaDecimalLeadingSign,
        Convention::CommaDecimalDotGrouping,
        Convention::CommaDecimalThinGrouping,
    ] {
        set_convention(convention);
        assert_eq!(short_count(3_339.0), "3,33K");
        assert_eq!(short_count(54_499.0), "54,4K");
        assert_eq!(short_count(869_922.0), "869K");
    }
}
