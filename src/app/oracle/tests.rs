use super::*;

fn row(state: Option<&str>, pick: &str, shown: &[&str]) -> Row {
    Row {
        state: state.map(str::to_string),
        pick: pick.to_string(),
        shown: shown.iter().map(std::string::ToString::to_string).collect(),
    }
}

#[test]
fn empty_chain_keeps_the_given_order_and_has_no_opinion() {
    let chain = Chain::default();
    assert_eq!(chain.rank(Some("a"), &["x", "y", "z"]), vec!["x", "y", "z"]);
    assert_eq!(chain.predict(Some("a"), &["x", "y"]), None);
    assert!(chain.is_empty());
}

#[test]
fn transitions_beat_frequency_beat_shown_order() {
    let mut chain = Chain::default();
    for _ in 0..5 {
        chain.observe(Some("Firefox"), "VSCode");
    }
    for _ in 0..9 {
        chain.observe(Some("VSCode"), "Melody");
    }
    // From Firefox the chain answers; Melody is more frequent but not from here.
    assert_eq!(
        chain.rank(Some("Firefox"), &["Atlas", "Melody", "VSCode"]),
        vec!["VSCode", "Melody", "Atlas"]
    );
    // Unknown state: frequency, then the given order for the never-seen.
    assert_eq!(
        chain.rank(None, &["Atlas", "Files", "VSCode", "Melody"]),
        vec!["Melody", "VSCode", "Atlas", "Files"]
    );
    let p = chain
        .predict(Some("Firefox"), &["Atlas", "Melody", "VSCode"])
        .unwrap();
    assert_eq!(p.pick, "VSCode");
    assert!(p.from_transition);
    assert!((p.share - 1.0).abs() < 1e-9, "the only way out of Firefox");
    assert!(
        p.evidence > 3.5 && p.evidence < 5.0,
        "five sightings, decayed by the nine since: {}",
        p.evidence
    );
}

#[test]
fn prediction_falls_back_to_frequency_when_the_state_is_new() {
    let mut chain = Chain::default();
    chain.observe(Some("a"), "x");
    chain.observe(Some("a"), "x");
    chain.observe(Some("b"), "y");
    let p = chain.predict(Some("never-seen"), &["y", "x"]).unwrap();
    assert_eq!(p.pick, "x");
    assert!(!p.from_transition);
    assert!(p.share > 0.5 && p.share < 1.0, "{}", p.share);
}

#[test]
fn a_self_transition_teaches_frequency_only() {
    let mut chain = Chain::default();
    chain.observe(Some("x"), "x");
    assert_eq!(chain.transition("x", "x"), 0.0);
    assert!((chain.frequency("x") - 1.0).abs() < 1e-9);
    assert_eq!(chain.mass_out("x"), 0.0);
}

#[test]
fn mass_halves_after_one_half_life_of_observations() {
    let mut chain = Chain::new(10.0, 2.0);
    chain.observe(Some("a"), "x");
    for _ in 0..10 {
        chain.observe(Some("b"), "y");
    }
    assert!(
        (chain.transition("a", "x") - 0.5).abs() < 1e-9,
        "{}",
        chain.transition("a", "x")
    );
    // Frequency forgets faster: eleven observations at half-life 2 leaves ~1/32 of x.
    assert!(
        chain.frequency("x") < 0.04 && chain.frequency("x") > 0.02,
        "{}",
        chain.frequency("x")
    );
    assert_eq!(chain.len(), 11);
}

#[test]
fn forgetting_lets_a_new_habit_overtake_an_old_one() {
    let mut chain = Chain::new(4.0, 4.0);
    for _ in 0..6 {
        chain.observe(Some("a"), "old");
    }
    for _ in 0..3 {
        chain.observe(Some("a"), "new");
    }
    assert_eq!(chain.rank(Some("a"), &["old", "new"]), vec!["new", "old"]);
    let mut undecayed = Chain::new(1e9, 1e9);
    for _ in 0..6 {
        undecayed.observe(Some("a"), "old");
    }
    for _ in 0..3 {
        undecayed.observe(Some("a"), "new");
    }
    assert_eq!(
        undecayed.rank(Some("a"), &["old", "new"]),
        vec!["old", "new"]
    );
}

#[test]
fn ties_keep_the_shown_order() {
    let mut chain = Chain::default();
    chain.observe(Some("a"), "x");
    chain.observe(Some("a"), "y");
    // x and y carry near-equal mass (y is one observation fresher); z none.
    let order = chain.rank(Some("a"), &["z", "x", "y"]);
    assert_eq!(order[2], "z");
    let never = Chain::default().rank(Some("a"), &["q", "p"]);
    assert_eq!(never, vec!["q", "p"]);
}

#[test]
fn replay_scores_each_row_from_the_history_before_it() {
    let shown = ["a", "b", "c"];
    let rows = vec![
        row(Some("s"), "b", &shown), // nothing known: shown order says a; miss, rank 2
        row(Some("s"), "b", &shown), // s→b seen once: hit
        row(Some("s"), "c", &shown), // s→b leads; c is rank 2 (b, then freq tie a/c → shown order c after a? no: a has 0 freq, c has 0: a before c) → rank 3
        row(Some("t"), "c", &shown), // t unknown: frequency b(2) c(1) a(0): c rank 2
        row(None, "x", &[]),         // learned, not scored
    ];
    let report = replay(&rows, Chain::default());
    assert_eq!(report.observed, 5);
    assert_eq!(report.scored, 4);
    assert_eq!(report.top1, 1);
    assert_eq!(report.top3, 4);
    assert_eq!(report.shown_top1, 0);
    let expected_rr = 0.5 + 1.0 + 1.0 / 3.0 + 0.5;
    assert!(
        (report.reciprocal_rank_sum - expected_rr).abs() < 1e-9,
        "{}",
        report.reciprocal_rank_sum
    );
    assert!((report.candidates - 3.0).abs() < 1e-9);
    assert_eq!(report.top1_rate(), 0.25);
    let text = report.render("test");
    assert!(text.contains("4 scored of 5 observed"), "{text}");
    assert!(
        text.contains("oracle        0.250  1.000  1.000  1.000"),
        "{text}"
    );
    assert!(text.contains("shown-order   0.000"), "{text}");
}

#[test]
fn replay_ignores_a_pick_missing_from_its_shown_list() {
    let rows = vec![
        row(Some("s"), "zzz", &["a", "b"]),
        row(Some("s"), "a", &["a"]),
    ];
    let report = replay(&rows, Chain::default());
    assert_eq!(report.observed, 2);
    assert_eq!(report.scored, 0);
    assert!(report.render("x").contains("nothing scored yet"));
}

#[test]
fn wilson_interval_is_sane() {
    let (lo, hi) = wilson(50, 100);
    assert!(lo > 0.40 && lo < 0.41, "{lo}");
    assert!(hi > 0.59 && hi < 0.60, "{hi}");
    assert_eq!(wilson(0, 0), (0.0, 0.0));
    let (lo, hi) = wilson(0, 10);
    assert_eq!(lo, 0.0);
    assert!(hi < 0.35);
}

#[test]
fn flat_removes_line_and_field_breaks() {
    assert_eq!(flat("a\tb\nc\rd"), "a b c d");
}

/// A trained chain that travels to another host must ANSWER the same there.
/// Round-tripping the fields is not the claim; round-tripping the ranking is.
#[test]
fn a_chain_survives_the_journey_as_text() {
    let mut chain = Chain::default();
    for (state, pick) in [
        (None, "melody"),
        (Some("melody"), "files"),
        (Some("files"), "reader"),
        (Some("melody"), "files"),
        (Some("melody"), "reader"),
        (Some("files"), "melody"),
    ] {
        chain.observe(state, pick);
    }
    let there = Chain::parse(&chain.to_text()).expect("parses");
    assert_eq!(there.len(), chain.len());
    for state in [None, Some("melody"), Some("files"), Some("nowhere")] {
        let candidates = ["melody", "files", "reader", "console"];
        assert_eq!(
            there.rank(state, &candidates),
            chain.rank(state, &candidates),
            "ranking differs at {state:?}"
        );
        assert_eq!(
            there.predict(state, &candidates),
            chain.predict(state, &candidates)
        );
    }
}

#[test]
fn an_empty_chain_round_trips_too() {
    let there = Chain::parse(&Chain::default().to_text()).expect("parses");
    assert!(there.is_empty());
}

/// A name with a tab in it must not become two fields and silently shift
/// every column after it.
#[test]
fn a_tab_in_a_name_cannot_break_the_row() {
    let mut chain = Chain::default();
    chain.observe(Some("a\tb"), "c\td");
    let text = chain.to_text();
    for line in text.lines().skip(1) {
        let kind = line.split('\t').next().unwrap_or("");
        let fields = line.split('\t').count();
        match kind {
            "f" => assert_eq!(fields, 4, "{line:?}"),
            "t" => assert_eq!(fields, 5, "{line:?}"),
            _ => {}
        }
    }
    assert!(Chain::parse(&text).is_ok());
}

#[test]
fn a_model_from_somewhere_else_is_refused_not_guessed_at() {
    assert!(Chain::parse("").is_err());
    assert!(Chain::parse("rasat-oracle\t2\nclock\t1\n").is_err());
    assert!(Chain::parse("something-else\t1\n").is_err());
    assert!(Chain::parse("rasat-oracle\t1\nwat\t1\n").is_err());
    assert!(Chain::parse("rasat-oracle\t1\nclock\tmany\n").is_err());
}

// --- ranked_order: a list that is reluctant to change its mind ---

fn trained(pairs: &[(&str, &str)]) -> Chain {
    let mut chain = Chain::default();
    for (state, pick) in pairs {
        chain.observe(Some(state), pick);
    }
    chain
}

const MANY: [&str; 20] = [
    "a01", "a02", "a03", "a04", "a05", "a06", "a07", "a08", "a09", "a10", "a11", "a12", "a13",
    "a14", "a15", "a16", "a17", "a18", "a19", "a20",
];

/// Nothing is ever dropped and nothing is shown twice, however the dice fall.
#[test]
fn the_order_is_always_a_permutation() {
    let chain = trained(&[("s", "a05"), ("s", "a09"), ("s", "a05"), ("s", "a17")]);
    for roll in [0.0, 0.05, 0.5, 0.99] {
        for pick in [0.0, 0.25, 0.75, 1.0] {
            let shown = ranked_order(&chain, Some("s"), &MANY, &[], 0.2, roll, pick);
            let mut seen = shown.clone();
            seen.sort_unstable();
            let mut want = MANY.to_vec();
            want.sort_unstable();
            assert_eq!(seen, want, "roll {roll} pick {pick}");
        }
    }
}

/// The anti-nervousness term. One interaction must not move an app from 3
/// to 14, and a model that changes its mind by less than HYSTERESIS places
/// does not move it at all.
#[test]
fn a_small_change_of_mind_moves_nothing() {
    let mut chain = trained(&[("s", "a02"), ("s", "a03"), ("s", "a04"), ("s", "a05")]);
    let first = ranked_order(&chain, Some("s"), &MANY, &[], 0.0, 0.9, 0.0);
    // one more observation: enough to reorder a raw ranking, not enough to
    // be worth disturbing a list
    chain.observe(Some("s"), "a05");
    let again = ranked_order(&chain, Some("s"), &MANY, &first, 0.0, 0.9, 0.0);
    assert_eq!(again, first, "the list twitched");
}

/// But a model that has changed its mind decisively is obeyed.
#[test]
fn a_large_change_of_mind_is_obeyed() {
    let chain = trained(&[("s", "a02")]);
    let first = ranked_order(&chain, Some("s"), &MANY, &[], 0.0, 0.9, 0.0);
    let mut convinced = chain.clone();
    for _ in 0..40 {
        convinced.observe(Some("s"), "a19");
    }
    let again = ranked_order(&convinced, Some("s"), &MANY, &first, 0.0, 0.9, 0.0);
    assert_ne!(again, first, "the list would not move at all");
    assert_eq!(again[0], "a19", "the app it is now sure about is first");
}

/// Exploration never touches the places habit lives in.
#[test]
fn the_stable_band_is_never_a_question() {
    let chain = trained(&[("s", "a03"), ("s", "a07"), ("s", "a03"), ("s", "a11")]);
    let calm = ranked_order(&chain, Some("s"), &MANY, &[], 0.0, 0.9, 0.0);
    for pick in [0.0, 0.4, 0.9, 1.0] {
        let curious = ranked_order(&chain, Some("s"), &MANY, &[], 1.0, 0.0, pick);
        assert_eq!(
            curious[..STABLE],
            calm[..STABLE],
            "a die reached the stable band (pick {pick})"
        );
    }
}

/// A curious roll changes something, and only from the exploring band down.
#[test]
fn exploration_lands_below_the_memorised_places() {
    let chain = trained(&[("s", "a02"), ("s", "a04"), ("s", "a02")]);
    let calm = ranked_order(&chain, Some("s"), &MANY, &[], 0.0, 0.9, 0.9);
    let curious = ranked_order(&chain, Some("s"), &MANY, &[], 1.0, 0.0, 0.9);
    assert_ne!(curious, calm, "nothing was ever explored");
    assert_eq!(curious[..EXPLORE_FROM], calm[..EXPLORE_FROM]);
}

/// A list too short to reach the exploring band is never explored: with five
/// rows there is nowhere to be curious that is not also somewhere the person
/// is looking.
#[test]
fn a_short_list_is_never_explored() {
    let chain = trained(&[("s", "b"), ("s", "c")]);
    let few = ["a", "b", "c", "d", "e"];
    let calm = ranked_order(&chain, Some("s"), &few, &[], 0.0, 0.9, 0.0);
    for pick in [0.0, 0.5, 1.0] {
        assert_eq!(
            ranked_order(&chain, Some("s"), &few, &[], 1.0, 0.0, pick),
            calm,
            "a five-row list was shuffled"
        );
    }
}

/// A first run has no previous order and simply takes the ranking.
#[test]
fn with_nothing_shown_before_it_is_the_ranking() {
    let chain = trained(&[("s", "a09"), ("s", "a09"), ("s", "a02")]);
    let shown = ranked_order(&chain, Some("s"), &MANY, &[], 0.0, 0.9, 0.0);
    assert_eq!(shown[0], "a09");
}
