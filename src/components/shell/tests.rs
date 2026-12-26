//! The shell's contract, without a window: the keys over the hits, the seam
//! asked once per change, and a hit that belongs to another app kept as one.

use super::*;
#[cfg(feature = "egui")]
use crate::components::painting::at;
use crate::components::search::HitKind;
use crate::components::search::{Provider, VerbInvocation};
#[cfg(feature = "egui")]
use crate::design::typography::Token;
#[cfg(feature = "egui")]
use egui::Pos2;
#[cfg(feature = "egui")]
use egui::Rect;
#[cfg(feature = "egui")]
use egui::Vec2;

struct Songs;

impl Provider for Songs {
    fn id(&self) -> &'static str {
        "songs"
    }
    fn kinds(&self) -> &'static [HitKind] {
        &[HitKind::Action]
    }
    fn search(&self, query: &Query, _limit: usize) -> Vec<Hit> {
        ["Giderim", "Zerda", "Ölürüm Hasretinle"]
            .iter()
            .filter(|t| t.to_lowercase().contains(&query.text.to_lowercase()))
            .map(|t| Hit {
                kind: HitKind::Action,
                title: format!("Play {t}"),
                subtitle: Some("Melody".into()),
                score: 1.0,
                action: VerbInvocation::new("melody", "play"),
            })
            .collect()
    }
}

struct Elsewhere;

impl Provider for Elsewhere {
    fn id(&self) -> &'static str {
        "studio"
    }
    fn kinds(&self) -> &'static [HitKind] {
        &[HitKind::App]
    }
    fn search(&self, query: &Query, _limit: usize) -> Vec<Hit> {
        if "morpheus".contains(&query.text.to_lowercase()) && !query.text.is_empty() {
            vec![Hit {
                kind: HitKind::App,
                title: "Open project Morpheus".into(),
                subtitle: None,
                score: 0.9,
                action: VerbInvocation::new("studio", "open"),
            }]
        } else {
            Vec::new()
        }
    }
}

fn fed() -> Federator {
    let mut f = Federator::new(8);
    f.register(Box::new(Songs));
    f.register(Box::new(Elsewhere));
    f
}

#[test]
fn the_seam_is_asked_once_per_change_and_the_cursor_rests_on_the_top_hit() {
    let f = fed();
    let ctx = Context::for_app("melody");
    let mut s = ShellState::new(0);
    s.query = "er".into();
    s.refresh(Some(&f), &ctx);
    assert_eq!(
        s.hits.len(),
        2,
        "{:?}",
        s.hits.iter().map(|h| &h.title).collect::<Vec<_>>()
    );
    assert_eq!(s.cursor, 0);
    let before = s.hits.clone();
    s.refresh(Some(&f), &ctx); // same text: not asked again, nothing moves
    assert_eq!(s.hits, before);
}

#[test]
fn changing_scope_refreshes_hits_without_retyping_the_query() {
    struct Scoped;
    impl Provider for Scoped {
        fn id(&self) -> &'static str {
            "scoped"
        }
        fn kinds(&self) -> &'static [HitKind] {
            &[HitKind::Action]
        }
        fn search(&self, query: &Query, limit: usize) -> Vec<Hit> {
            if query.context.view.as_deref() == Some("excluded") {
                Vec::new()
            } else {
                Songs.search(query, limit)
            }
        }
    }
    let mut fed = Federator::new(8);
    fed.register(Box::new(Scoped));
    let mut state = ShellState::new(0);
    state.query = "er".into();
    let mut context = Context::for_app("test");
    state.refresh(Some(&fed), &context);
    assert_eq!(state.hits.len(), 2);
    state.cursor = 1;
    state.refresh(Some(&fed), &context);
    assert_eq!(
        state.cursor, 1,
        "unchanged scope preserves keyboard selection"
    );
    context.view = Some("excluded".into());
    state.refresh(Some(&fed), &context);
    assert!(
        state.hits.is_empty(),
        "excluded results must not remain actionable"
    );
    assert_eq!(state.query, "er");
    context.view = None;
    state.refresh(Some(&fed), &context);
    assert_eq!(state.hits.len(), 2);
}

#[cfg(feature = "egui")]
#[test]
fn arrows_wrap_enter_takes_the_row_and_clears_the_well() {
    let f = fed();
    let ctx = Context::for_app("melody");
    let mut s = ShellState::new(0);
    s.query = "er".into();
    s.refresh(Some(&f), &ctx);
    assert_eq!(s.key(egui::Key::ArrowDown), ShellEvent::None);
    assert_eq!(s.cursor, 1);
    assert_eq!(s.key(egui::Key::ArrowDown), ShellEvent::None);
    assert_eq!(s.cursor, 0, "wraps");
    assert_eq!(s.key(egui::Key::ArrowUp), ShellEvent::None);
    assert_eq!(s.cursor, 1);
    let picked = s.hits[1].clone();
    assert_eq!(s.key(egui::Key::Enter), ShellEvent::Hit(picked));
    assert!(
        s.query.is_empty() && s.hits.is_empty(),
        "the well is empty again"
    );
}

#[cfg(feature = "egui")]
#[test]
fn escape_clears_a_typed_well_and_is_nothing_on_an_empty_one() {
    let mut s = ShellState::new(0);
    assert_eq!(s.key(egui::Key::Escape), ShellEvent::None);
    s.query = "gid".into();
    assert_eq!(s.key(egui::Key::Escape), ShellEvent::Query);
    assert!(s.query.is_empty());
}

#[test]
fn a_hit_from_another_app_arrives_with_its_app_named() {
    let f = fed();
    let ctx = Context::for_app("melody");
    let mut s = ShellState::new(0);
    s.query = "morph".into();
    s.refresh(Some(&f), &ctx);
    assert_eq!(s.hits.len(), 1);
    assert_eq!(s.hits[0].action.app, "studio");
    assert_eq!(s.hits[0].kind, HitKind::App);
}

#[cfg(feature = "egui")]
#[test]
fn no_seam_means_no_hits_and_no_panic() {
    let mut s = ShellState::new(2);
    s.query = "anything".into();
    s.refresh(None, &Context::for_app("x"));
    assert!(s.hits.is_empty());
    assert_eq!(s.key(egui::Key::Enter), ShellEvent::None);
    assert_eq!(s.place, 2);
}

#[cfg(feature = "egui")]
#[test]
fn the_band_paints_and_reports_nothing_on_a_quiet_frame() {
    // a real egui frame: the band must lay out inside HEIGHT without panicking
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut s = ShellState::new(0);
    let f = fed();
    let mut got = ShellEvent::Hit(Hit {
        kind: HitKind::App,
        title: String::new(),
        subtitle: None,
        score: 0.0,
        action: VerbInvocation::new("", ""),
    });
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 800.0))),
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        egui::TopBottomPanel::top("shell")
            .exact_height(HEIGHT)
            .show(ctx, |ui| {
                got = band(
                    ui,
                    (Icon::Audio, "Melody"),
                    &[Facet::new(
                        "Language",
                        vec!["All languages".into(), "TR".into()],
                    )],
                    &[
                        Place {
                            icon: Icon::Audio,
                            label: "Shelf",
                        },
                        Place {
                            icon: Icon::Gear,
                            label: "Settings",
                        },
                    ],
                    &mut s,
                    Some(&f),
                    &Context::for_app("melody"),
                );
            });
    });
    assert_eq!(got, ShellEvent::None);
}

#[test]
fn the_pill_reads_the_picks_and_the_first_all_when_nothing_is_narrowed() {
    let facets = [
        Facet::new(
            "Language",
            vec!["All languages".into(), "TR".into(), "EN".into()],
        )
        .counted(vec![140, 60, 30]),
        Facet::new(
            "Voice",
            vec!["Any voice".into(), "Human".into(), "AI".into()],
        ),
    ];
    let mut s = ShellState::new(0);
    assert_eq!(s.facet_label(&facets), "All languages");
    s.set_pick(1, 2);
    assert_eq!(s.facet_label(&facets), "AI");
    s.set_pick(0, 1);
    assert_eq!(s.facet_label(&facets), "TR · AI");
    s.set_pick(0, 0);
    assert_eq!(s.facet_label(&facets), "AI");
    assert_eq!(s.pick(5), 0, "a facet never picked reads as all");
}

#[cfg(feature = "egui")]
#[test]
fn hits_far_below_the_best_are_dropped_and_an_action_row_reads_its_verb() {
    struct Noisy;
    impl Provider for Noisy {
        fn id(&self) -> &'static str {
            "noisy"
        }
        fn kinds(&self) -> &'static [HitKind] {
            &[HitKind::Action]
        }
        fn search(&self, _q: &Query, _limit: usize) -> Vec<Hit> {
            let hit = |t: &str, score: f32| Hit {
                kind: HitKind::Action,
                title: t.into(),
                subtitle: None,
                score,
                action: VerbInvocation::new("melody", "play"),
            };
            vec![
                hit("Bohemian Rhapsody", 13.0),
                hit("Don't Stop Me Now", 12.9),
                hit("Como Quien Pierde Una Estrella", 4.8),
            ]
        }
    }
    let mut f = Federator::new(8);
    f.register(Box::new(Noisy));
    let mut s = ShellState::new(0);
    s.query = "queen".into();
    s.refresh(Some(&f), &Context::for_app("melody"));
    assert_eq!(
        s.hits.len(),
        2,
        "{:?}",
        s.hits.iter().map(|h| &h.title).collect::<Vec<_>>()
    );
    assert_eq!(kind_word(&s.hits[0]), "play");
}

/// One real frame of the band, with the caller's raw events, reporting what
/// the band reported.
#[cfg(feature = "egui")]
fn frame(ctx: &egui::Context, state: &mut ShellState, events: Vec<egui::Event>) -> ShellEvent {
    let f = fed();
    let mut got = ShellEvent::None;
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 800.0))),
        events,
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        egui::TopBottomPanel::top("shell")
            .exact_height(HEIGHT)
            .show(ctx, |ui| {
                got = band(
                    ui,
                    (Icon::Audio, "Melody"),
                    &[],
                    &[],
                    state,
                    Some(&f),
                    &Context::for_app("melody"),
                );
            });
    });
    got
}

#[cfg(feature = "egui")]
fn key(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

#[cfg(feature = "egui")]
#[test]
fn enter_in_the_focused_well_takes_the_hit_through_a_real_text_edit() {
    // the bug (owner, 2026-09-13): a singleline `TextEdit` surrenders focus on
    // Enter, so a key block gated on the response's focus never ran and the
    // search found the song but would not play it.
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut s = ShellState::new(0);
    s.focus();
    assert_eq!(frame(&ctx, &mut s, vec![]), ShellEvent::None);
    assert_eq!(
        frame(&ctx, &mut s, vec![egui::Event::Text("zer".into())]),
        ShellEvent::Query
    );
    assert_eq!(s.query, "zer");
    assert_eq!(s.hits.len(), 1);

    match frame(&ctx, &mut s, vec![key(egui::Key::Enter)]) {
        ShellEvent::Hit(h) => assert_eq!(h.title, "Play Zerda"),
        other => panic!("Enter reported {other:?}, not the hit under the cursor"),
    }
    assert!(s.query.is_empty(), "taking a hit clears the well");
}

#[cfg(feature = "egui")]
#[test]
fn escape_in_the_focused_well_clears_it_through_a_real_text_edit() {
    // egui drops focus on Escape before the band runs, so the band answers for
    // the well it held the caret in last frame.
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut s = ShellState::new(0);
    s.focus();
    let _ = frame(&ctx, &mut s, vec![]);
    let _ = frame(&ctx, &mut s, vec![egui::Event::Text("zer".into())]);
    assert_eq!(
        frame(&ctx, &mut s, vec![key(egui::Key::Escape)]),
        ShellEvent::Query
    );
    assert!(s.query.is_empty());
    assert!(s.hits.is_empty());
}

#[cfg(feature = "egui")]
#[test]
fn the_arrows_walk_the_hits_instead_of_the_caret() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut s = ShellState::new(0);
    s.focus();
    let _ = frame(&ctx, &mut s, vec![]);
    let _ = frame(&ctx, &mut s, vec![egui::Event::Text("e".into())]);
    assert!(
        s.hits.len() > 1,
        "the fixture answers 'e' with several songs"
    );
    let n = s.hits.len();
    let _ = frame(&ctx, &mut s, vec![key(egui::Key::ArrowDown)]);
    assert_eq!(s.cursor, 1);
    let _ = frame(&ctx, &mut s, vec![key(egui::Key::ArrowUp)]);
    assert_eq!(s.cursor, 0);
    let _ = frame(&ctx, &mut s, vec![key(egui::Key::ArrowUp)]);
    assert_eq!(s.cursor, n - 1, "the cursor wraps");
}

// --- The tests below were added to kill `cargo mutants` survivors in
// `band()` and the pure `ShellState` methods. Several of them read a
// widget's actual on-screen `Rect` back out of egui via `Context::read_response`
// (widgets are registered under the exact id strings `band()` uses, e.g.
// `ui.id().with("shell-mark")`) and compare it against a value computed BY
// HAND from the same constants the source uses — independently of whatever
// `band()` itself computed, so a mutated constant or operator moves the real
// rect away from the hand value and the assertion catches it.

/// Runs one frame of `band()` inside a top panel sized [`HEIGHT`], returning
/// what it reported, the `Ui` id `band()`'s own widget ids are salted from,
/// and the band's own `rect` (`ui.max_rect()`) so a test can rebuild the same
/// geometry `band()` builds, by hand, from published constants.
#[allow(
    clippy::too_many_arguments,
    reason = "these ARE `band()`'s own arguments plus the frame inputs; bundling them into a \
              struct would put a second description of band's signature in the test file, \
              free to drift from the real one"
)]
#[cfg(feature = "egui")]
fn run(
    ctx: &egui::Context,
    app: (Icon, &str),
    facets: &[Facet],
    places: &[Place],
    state: &mut ShellState,
    fed: Option<&Federator>,
    sctx: &Context,
    screen: Vec2,
    events: Vec<egui::Event>,
) -> (ShellEvent, egui::Id, Rect) {
    let mut got = ShellEvent::None;
    let mut id = None;
    let mut rect = Rect::NAN;
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)),
        events,
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        egui::TopBottomPanel::top("shell")
            .exact_height(HEIGHT)
            .show(ctx, |ui| {
                id = Some(ui.id());
                rect = ui.max_rect();
                got = band(ui, app, facets, places, state, fed, sctx);
            });
    });
    (got, id.unwrap(), rect)
}

/// Compares two rects to within float slop, naming which one failed.
#[cfg(feature = "egui")]
fn assert_rect_close(actual: Rect, expected: Rect, what: &str) {
    let eps = 0.5;
    assert!(
        (actual.left() - expected.left()).abs() < eps
            && (actual.top() - expected.top()).abs() < eps
            && (actual.right() - expected.right()).abs() < eps
            && (actual.bottom() - expected.bottom()).abs() < eps,
        "{what}: got {actual:?}, hand-computed {expected:?}"
    );
}

#[cfg(feature = "egui")]
#[test]
fn arrow_keys_do_nothing_and_never_divide_by_the_empty_hit_list() {
    // The ArrowDown/ArrowUp arms are gated on `!self.hits.is_empty()`; if
    // that guard were ever `true` unconditionally, `self.cursor + 1 %
    // self.hits.len()` would divide by zero on an empty list and panic.
    let mut s = ShellState::new(0);
    assert!(s.hits.is_empty());
    assert_eq!(s.key(egui::Key::ArrowDown), ShellEvent::None);
    assert_eq!(s.cursor, 0, "no hits: the cursor never moves");
    assert_eq!(s.key(egui::Key::ArrowUp), ShellEvent::None);
    assert_eq!(s.cursor, 0);
}

#[cfg(feature = "egui")]
#[test]
fn wants_key_is_false_on_a_fresh_state_for_every_key_it_ever_answers() {
    let s = ShellState::new(0);
    assert!(s.hits.is_empty());
    assert!(s.query.is_empty());
    assert!(!s.wants_key(egui::Key::ArrowDown));
    assert!(!s.wants_key(egui::Key::ArrowUp));
    assert!(!s.wants_key(egui::Key::Enter));
    assert!(!s.wants_key(egui::Key::Escape));
    assert!(!s.wants_key(egui::Key::A), "a key the well never claims");
}

struct ZeroAndNegative;

impl Provider for ZeroAndNegative {
    fn id(&self) -> &'static str {
        "zeroneg"
    }
    fn kinds(&self) -> &'static [HitKind] {
        &[HitKind::Action]
    }
    fn search(&self, _q: &Query, _limit: usize) -> Vec<Hit> {
        let hit = |t: &str, score: f32| Hit {
            kind: HitKind::Action,
            title: t.into(),
            subtitle: None,
            score,
            action: VerbInvocation::new("melody", "play"),
        };
        vec![hit("At the top", 0.0), hit("Below the floor", -1.0)]
    }
}

#[test]
fn a_top_score_of_exactly_zero_skips_the_floor_filter_entirely() {
    // `refresh` only retains hits scoring at least `top * HIT_FLOOR` when
    // `top > 0.0`. With top == 0.0 that guard must stay closed, so the
    // -1.0 hit (which the floor, if it ran, would drop: -1.0 < 0.0) survives.
    let mut f = Federator::new(8);
    f.register(Box::new(ZeroAndNegative));
    let mut s = ShellState::new(0);
    s.query = "x".into();
    s.refresh(Some(&f), &Context::for_app("melody"));
    assert_eq!(
        s.hits.len(),
        2,
        "top==0.0 must not trigger the floor filter: {:?}",
        s.hits.iter().map(|h| &h.title).collect::<Vec<_>>()
    );
}

#[cfg(feature = "egui")]
#[test]
fn the_mark_hit_rect_sits_at_its_hand_computed_position() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut s = ShellState::new(0);
    let (_, id, band_rect) = run(
        &ctx,
        (Icon::Audio, "Melody"),
        &[],
        &[],
        &mut s,
        None,
        &Context::for_app("melody"),
        Vec2::new(1400.0, 200.0),
        vec![],
    );
    let mark = Rect::from_min_size(
        Pos2::new(band_rect.left() + 16.0, band_rect.center().y - 10.0),
        Vec2::splat(20.0),
    );
    let expected_hit = mark.expand2(Vec2::new(8.0, 10.0));
    let actual = ctx
        .read_response(id.with("shell-mark"))
        .expect("the mark is interactive whenever the app carries a name")
        .rect;
    assert_rect_close(actual, expected_hit, "mark hit rect");
}

#[cfg(feature = "egui")]
#[test]
fn two_place_tabs_sit_at_their_hand_computed_positions() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut s = ShellState::new(0);
    let places = [
        Place {
            icon: Icon::Audio,
            label: "Shelf",
        },
        Place {
            icon: Icon::Gear,
            label: "Settings",
        },
    ];
    let (_, id, band_rect) = run(
        &ctx,
        (Icon::Audio, ""),
        &[],
        &places,
        &mut s,
        None,
        &Context::for_app("melody"),
        Vec2::new(1400.0, 200.0),
        vec![],
    );
    let tabs_w = 2.0 * (TAB + 4.0);
    let tabs_left = band_rect.right() - 12.0 - tabs_w;
    for i in 0..2usize {
        let expected = Rect::from_min_size(
            Pos2::new(
                tabs_left + i as f32 * (TAB + 4.0),
                band_rect.center().y - TAB / 2.0,
            ),
            Vec2::splat(TAB),
        );
        let actual = ctx
            .read_response(id.with(("shell-place", i)))
            .unwrap_or_else(|| panic!("place tab {i} must be interactive"))
            .rect;
        assert_rect_close(actual, expected, &format!("place tab {i}"));
    }
}

#[cfg(feature = "egui")]
#[test]
fn the_scope_pill_follows_the_mark_and_name_at_its_hand_computed_geometry() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut s = ShellState::new(0);
    let facets = [Facet::new(
        "Language",
        vec!["All languages".into(), "TR".into()],
    )];
    let pal = crate::design::palette::current();
    // Measured with the very same call `band()` makes, so this tracks the
    // font metrics exactly; only the surrounding constants are mutated.
    let ctx_measure = egui::Context::default();
    crate::design::typography::install_fonts(&ctx_measure);
    let mut name_w = 0.0f32;
    let mut label_w = 0.0f32;
    let _ = ctx_measure.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            name_w = Token::Control
                .layout_no_wrap(ui.painter(), "Melody", pal.fg)
                .size()
                .x;
            label_w = Token::Control
                .layout_no_wrap(ui.painter(), "All languages", pal.fg)
                .size()
                .x;
        });
    });

    let (_, id, band_rect) = run(
        &ctx,
        (Icon::Audio, "Melody"),
        &facets,
        &[],
        &mut s,
        None,
        &Context::for_app("melody"),
        Vec2::new(1400.0, 200.0),
        vec![],
    );
    let control_top = band_rect.center().y - CONTROL_H / 2.0;
    // mark (+16, +30 advance) then the name (+ its width, +18 advance).
    let x = band_rect.left() + 16.0 + 30.0 + name_w + 18.0;
    let w = label_w + 14.0 + 16.0 + 10.0 + 12.0;
    let expected = Rect::from_min_size(Pos2::new(x, control_top), Vec2::new(w, CONTROL_H));
    let actual = ctx.read_response(id.with("shell-scope")).unwrap().rect;
    assert_rect_close(actual, expected, "scope pill");
}

#[cfg(feature = "egui")]
#[test]
fn the_band_stops_being_tight_at_exactly_its_threshold_width() {
    let facets = [Facet::new(
        "Language",
        vec!["All languages".into(), "TR".into()],
    )];
    // band_rect.width() == screen_w - 16.0 (the panel's symmetric margin).
    let cases = [
        (TIGHT_W + 16.0, false), // content width == TIGHT_W exactly: NOT tight
        (TIGHT_W + 15.0, true),  // one point narrower: tight
    ];
    for (screen_w, expect_tight) in cases {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut s = ShellState::new(0);
        let (_, id, _) = run(
            &ctx,
            (Icon::Audio, ""),
            &facets,
            &[],
            &mut s,
            None,
            &Context::for_app("melody"),
            Vec2::new(screen_w, 200.0),
            vec![],
        );
        let w = ctx
            .read_response(id.with("shell-scope"))
            .unwrap()
            .rect
            .width();
        if expect_tight {
            assert!(
                (w - (CONTROL_H + 8.0)).abs() < 0.5,
                "a tight pill is a fixed {} wide, got {w} at screen width {screen_w}",
                CONTROL_H + 8.0
            );
        } else {
            assert!(
                w > CONTROL_H + 8.0 + 20.0,
                "a non-tight pill reads its label and must be well over the tight \
                 fixed width, got {w} at screen width {screen_w}"
            );
        }
    }
}

#[cfg(feature = "egui")]
#[test]
fn the_well_lane_hugs_the_pill_on_the_left_and_the_tab_row_on_the_right() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut s = ShellState::new(0);
    s.request_focus();
    let facets = [Facet::new(
        "Language",
        vec!["All languages".into(), "TR".into()],
    )];
    // Chosen so well_w lands inside [WELL_MIN_W, WELL_MAX_W] unclamped —
    // otherwise the clamp would swallow small arithmetic mutations.
    let (_, id, band_rect) = run(
        &ctx,
        (Icon::Audio, ""),
        &facets,
        &[],
        &mut s,
        None,
        &Context::for_app("melody"),
        Vec2::new(650.0, 200.0),
        vec![],
    );
    let pill = ctx.read_response(id.with("shell-scope")).unwrap().rect;
    let x_after_facets = pill.right() + 14.0;
    let tabs_left = band_rect.right() - 12.0; // no places: tabs_w == 0
    let well_w = (tabs_left - 20.0 - x_after_facets).clamp(WELL_MIN_W, WELL_MAX_W);
    assert!(
        well_w > WELL_MIN_W + 1.0 && well_w < WELL_MAX_W - 1.0,
        "test fixture must land well_w away from its clamps, got {well_w}"
    );
    let well_left = x_after_facets;
    let well_right = x_after_facets + well_w;
    let expected_lane_left = well_left + 14.0;
    let expected_lane_right = well_right - 14.0;

    let edit_id = ctx
        .memory(egui::Memory::focused)
        .expect("the well owns focus");
    let edit = ctx.read_response(edit_id).unwrap().rect;
    assert!(
        (edit.left() - expected_lane_left).abs() < 0.5,
        "well lane left edge: got {}, hand-computed {}",
        edit.left(),
        expected_lane_left
    );
    assert!(
        (edit.right() - expected_lane_right).abs() < 0.5,
        "well lane right edge: got {}, hand-computed {}",
        edit.right(),
        expected_lane_right
    );
}

#[cfg(feature = "egui")]
#[test]
fn the_facet_sheet_stays_open_through_a_quiet_frame_or_an_inside_click_and_closes_on_a_true_outside_click(
) {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut s = ShellState::new(0);
    let facets = [Facet::new(
        "Language",
        vec!["All languages".into(), "TR".into()],
    )];
    let screen = Vec2::new(1400.0, 200.0);
    let sctx = Context::for_app("melody");

    let click_at = |ctx: &egui::Context, s: &mut ShellState, pos: Pos2| {
        let _ = run(
            ctx,
            (Icon::Audio, ""),
            &facets,
            &[],
            s,
            None,
            &sctx,
            screen,
            vec![egui::Event::PointerMoved(pos)],
        );
        let _ = run(
            ctx,
            (Icon::Audio, ""),
            &facets,
            &[],
            s,
            None,
            &sctx,
            screen,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        let _ = run(
            ctx,
            (Icon::Audio, ""),
            &facets,
            &[],
            s,
            None,
            &sctx,
            screen,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    };

    let (_, id, _) = run(
        &ctx,
        (Icon::Audio, ""),
        &facets,
        &[],
        &mut s,
        None,
        &sctx,
        screen,
        vec![],
    );
    let pill_center = ctx
        .read_response(id.with("shell-scope"))
        .unwrap()
        .rect
        .center();

    click_at(&ctx, &mut s, pill_center);
    assert!(s.scope_open, "clicking the pill opens the facet sheet");

    let _ = run(
        &ctx,
        (Icon::Audio, ""),
        &facets,
        &[],
        &mut s,
        None,
        &sctx,
        screen,
        vec![],
    );
    assert!(
        s.scope_open,
        "a quiet frame with no pointer activity must not close the sheet"
    );

    let (_, id2, _) = run(
        &ctx,
        (Icon::Audio, ""),
        &facets,
        &[],
        &mut s,
        None,
        &sctx,
        screen,
        vec![],
    );
    let sheet = ctx
        .read_response(id2.with("shell-scopes"))
        .expect("the sheet area is drawn while the scope is open")
        .rect;
    let inside = Pos2::new(sheet.left() + 3.0, sheet.top() + 3.0);
    click_at(&ctx, &mut s, inside);
    assert!(
        s.scope_open,
        "a click landing inside the open sheet must not close it"
    );

    click_at(&ctx, &mut s, Pos2::new(1.0, 1.0));
    assert!(
        !s.scope_open,
        "a click outside both the pill and the sheet must close it"
    );
}

#[cfg(feature = "egui")]
#[test]
fn the_hits_overlay_shows_only_when_there_are_hits_and_nothing_else_holds_focus() {
    let f = fed();
    let sctx = Context::for_app("melody");
    let screen = Vec2::new(1400.0, 800.0);

    // X: hits exist, nothing else is focused -> shown.
    let ctx_x = egui::Context::default();
    crate::design::typography::install_fonts(&ctx_x);
    let mut s_x = ShellState::new(0);
    s_x.query = "er".into();
    s_x.refresh(Some(&f), &sctx);
    assert!(!s_x.hits.is_empty());
    let (_, id_x, _) = run(
        &ctx_x,
        (Icon::Audio, "Melody"),
        &[],
        &[],
        &mut s_x,
        Some(&f),
        &sctx,
        screen,
        vec![],
    );
    assert!(
        ctx_x.read_response(id_x.with("shell-hits")).is_some(),
        "hits exist and nothing else is focused: the overlay must be drawn"
    );

    // Y: hits exist, but a real OTHER widget holds focus -> hidden.
    let ctx_y = egui::Context::default();
    crate::design::typography::install_fonts(&ctx_y);
    let mut s_y = ShellState::new(0);
    s_y.query = "er".into();
    s_y.refresh(Some(&f), &sctx);
    assert!(!s_y.hits.is_empty());
    let mut id_y = None;
    let mut dummy = String::new();
    let input_y = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)),
        ..Default::default()
    };
    let _ = ctx_y.run(input_y, |ctx| {
        egui::TopBottomPanel::top("shell")
            .exact_height(HEIGHT)
            .show(ctx, |ui| {
                id_y = Some(ui.id());
                let dummy_resp = ui.add(
                    egui::TextEdit::singleline(&mut dummy)
                        .id(egui::Id::new("shell-tests-someone-elses-widget")),
                );
                dummy_resp.request_focus();
                let _ = band(
                    ui,
                    (Icon::Audio, "Melody"),
                    &[],
                    &[],
                    &mut s_y,
                    Some(&f),
                    &sctx,
                );
            });
    });
    assert!(
        ctx_y
            .read_response(id_y.unwrap().with("shell-hits"))
            .is_none(),
        "another widget holds focus and the well does not: the overlay must be hidden"
    );

    // Z: no hits at all, nothing else focused -> hidden regardless.
    let ctx_z = egui::Context::default();
    crate::design::typography::install_fonts(&ctx_z);
    let mut s_z = ShellState::new(0);
    assert!(s_z.hits.is_empty());
    let (_, id_z, _) = run(
        &ctx_z,
        (Icon::Audio, "Melody"),
        &[],
        &[],
        &mut s_z,
        Some(&f),
        &sctx,
        screen,
        vec![],
    );
    assert!(
        ctx_z.read_response(id_z.with("shell-hits")).is_none(),
        "no hits: the overlay must never be drawn, even with nothing else focused"
    );
}

/// Fitness and frontier each carved an allowance into their own a11y sweep for exactly one
/// unnamed control, and it was the same control: the band's well. An allowance written
/// twice in two repositories is a kit bug with two witnesses, so the sweep runs HERE, on a
/// bare band, where the fix belongs.
///
/// Two frames, for `a11y::tree_of`'s reason: egui builds the tree from the LAST frame's
/// widgets, so one frame reports an empty tree and the sweep passes having checked nothing.
#[cfg(feature = "accesskit")]
#[cfg(feature = "egui")]
#[test]
fn a_bare_band_has_no_unnamed_controls() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::design::typography::install_fonts(&ctx);
    let mut state = ShellState::default();
    let f = fed();
    let mut tree = None;
    for _ in 0..2 {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 800.0))),
            ..Default::default()
        };
        let output = ctx.run(input, |ctx| {
            egui::TopBottomPanel::top("shell")
                .exact_height(HEIGHT)
                .show(ctx, |ui| {
                    let _ = band(
                        ui,
                        (Icon::Audio, "Melody"),
                        &[Facet::new(
                            "Language",
                            vec!["All".to_owned(), "TR".to_owned()],
                        )],
                        &[Place {
                            icon: Icon::House,
                            label: "Shelf",
                        }],
                        &mut state,
                        Some(&f),
                        &Context::for_app("melody"),
                    );
                });
        });
        tree = output.platform_output.accesskit_update;
    }
    let tree = tree.expect("egui produced no accessibility tree");
    crate::testing::accessibility::assert_every_control_named(&tree, "shell ▸ band");
    let named: Vec<String> = tree
        .nodes
        .iter()
        .filter(|(_, node)| crate::testing::accessibility::is_interactive(node))
        .filter_map(|(_, node)| node.label().map(str::to_owned))
        .collect();
    assert!(
        named
            .iter()
            .any(|label| label == crate::text::strings::word(crate::text::strings::Word::Search)),
        "the well must announce what it is, in the language the kit is painting: {named:?}"
    );
}

#[cfg(feature = "egui")]
fn standalone_well_frame(
    ctx: &egui::Context,
    state: &mut ShellState,
    fed: Option<&Federator>,
    events: Vec<egui::Event>,
) -> (WellResponse, egui::FullOutput) {
    let mut well_response = None;
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 300.0))),
            events,
            ..Default::default()
        },
        |ctx| {
            egui::TopBottomPanel::top("standalone-well")
                .exact_height(HEIGHT)
                .show(ctx, |ui| {
                    well_response = Some(well(
                        ui,
                        Rect::from_min_size(Pos2::new(260.0, 8.0), Vec2::new(300.0, CONTROL_H)),
                        state,
                        fed,
                        &Context::for_app("melody"),
                    ));
                });
        },
    );
    (well_response.unwrap(), output)
}

#[cfg(feature = "egui")]
#[test]
fn standalone_well_is_empty_and_keeps_the_semantic_keyboard_flow() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut state = ShellState::default();
    let fed = fed();
    let (_, empty) = standalone_well_frame(&ctx, &mut state, Some(&fed), vec![]);
    assert!(
        empty.shapes.iter().all(|shape| match &shape.shape {
            egui::Shape::Text(text) => text.galley.text().is_empty(),
            egui::Shape::Circle(_) => false,
            _ => true,
        }),
        "the empty well paints neither a label nor a magnifier"
    );
    let mut shortcut = key(egui::Key::K);
    if let egui::Event::Key { modifiers, .. } = &mut shortcut {
        *modifiers = egui::Modifiers::COMMAND;
    }
    standalone_well_frame(&ctx, &mut state, Some(&fed), vec![shortcut]);
    let (typed, _) = standalone_well_frame(
        &ctx,
        &mut state,
        Some(&fed),
        vec![egui::Event::Text("zer".into())],
    );
    assert_eq!(typed.event, ShellEvent::Query);
    assert_eq!(state.query, "zer");
    let (submitted, _) =
        standalone_well_frame(&ctx, &mut state, Some(&fed), vec![key(egui::Key::Enter)]);
    assert!(matches!(submitted.event, ShellEvent::Hit(ref hit) if hit.title == "Play Zerda"));
    assert!(state.query.is_empty());
    standalone_well_frame(
        &ctx,
        &mut state,
        Some(&fed),
        vec![egui::Event::Text("zer".into())],
    );
    let (escaped, _) =
        standalone_well_frame(&ctx, &mut state, Some(&fed), vec![key(egui::Key::Escape)]);
    assert_eq!(escaped.event, ShellEvent::Query);
    assert!(state.query.is_empty() && state.hits.is_empty());
}

#[cfg(feature = "egui")]
#[test]
fn standalone_plain_query_exposes_enter_to_its_host() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut state = ShellState {
        query: "find next".into(),
        ..Default::default()
    };
    state.request_focus();
    standalone_well_frame(&ctx, &mut state, None, vec![]);
    let (submitted, _) = standalone_well_frame(&ctx, &mut state, None, vec![key(egui::Key::Enter)]);
    assert_eq!(submitted.event, ShellEvent::None);
    assert!(submitted.response.lost_focus());
    assert_eq!(state.query, "find next");
}

#[cfg(feature = "egui")]
#[test]
fn resting_caret_blinks_without_keyboard_focus() {
    fn caret_count(time: f64) -> usize {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut state = ShellState::default();
        let output = ctx.run(
            egui::RawInput {
                time: Some(time),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 300.0))),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    well(
                        ui,
                        Rect::from_min_size(Pos2::new(260.0, 8.0), Vec2::new(300.0, 32.0)),
                        &mut state,
                        None,
                        &Context::default(),
                    );
                });
            },
        );
        output.shapes.iter().filter(|shape| matches!(&shape.shape, egui::Shape::LineSegment { points, .. } if points[0].x == 275.0 && points[1].x == 275.0)).count()
    }
    assert_eq!(caret_count(0.1), 1);
    assert_eq!(caret_count(0.6), 1);
    assert_eq!(caret_count(2.49), 1);
    assert_eq!(caret_count(2.5), 0);
    assert_eq!(caret_count(4.99), 0);
    assert_eq!(caret_count(5.0), 1);
}

#[cfg(feature = "accesskit")]
#[cfg(feature = "egui")]
#[test]
fn scoped_well_keeps_language_click_out_of_text_and_reports_persistent_picks() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    ctx.enable_accesskit();
    let facets = vec![Facet::new("Language", vec!["All".into(), "Turkish".into()])];
    let fed = fed();
    let mut state = ShellState {
        query: "er".into(),
        ..Default::default()
    };
    let mut picks = vec![0];
    let draw = |state: &mut ShellState, picks: &[usize], events| {
        let mut result = ShellEvent::None;
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0))),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    result = well_scoped(
                        ui,
                        Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(400.0, CONTROL_H)),
                        state,
                        Some(&fed),
                        &Context::for_app("melody"),
                        Some(Scope {
                            label: "Language and filters",
                            icon: Icon::Language,
                            facets: &facets,
                            picks,
                            places: &[],
                            place: 0,
                        }),
                    )
                    .event;
                });
            },
        );
        (
            result,
            crate::testing::drive::named_controls(
                &output.platform_output.accesskit_update.unwrap(),
            ),
        )
    };
    let click = |pos, pressed| {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    };
    let mut controls = vec![];
    for _ in 0..3 {
        controls = draw(&mut state, &picks, vec![]).1;
    }
    let language = controls
        .iter()
        .find(|(label, _)| label == "Language and filters")
        .unwrap()
        .1;
    let search = controls
        .iter()
        .find(|(label, _)| label == "Search")
        .unwrap()
        .1;
    assert!(language.right() <= search.x);
    for pressed in [true, false] {
        draw(&mut state, &picks, click(at(language.center()), pressed));
    }
    assert!(state.scope_open);
    assert!(
        !state.focused,
        "language button never claims the text caret"
    );
    for _ in 0..3 {
        controls = draw(&mut state, &picks, vec![]).1;
    }
    assert!(
        !controls.iter().any(|(label, _)| label.starts_with("Play ")),
        "results stay hidden behind the filter sheet"
    );
    let turkish = controls
        .iter()
        .find(|(label, _)| label == "Turkish")
        .unwrap()
        .1;
    draw(&mut state, &picks, click(at(turkish.center()), true));
    let event = draw(&mut state, &picks, click(at(turkish.center()), false)).0;
    assert_eq!(event, ShellEvent::Facet(0, 1));
    picks[0] = 1;
    draw(&mut state, &picks, vec![]);
    assert_eq!(state.pick(0), 1);
    assert!(state.scope_open, "picking a facet keeps the sheet open");
}

#[cfg(feature = "egui")]
#[test]
fn semantic_well_uses_grapheme_editing_and_keeps_plain_enter_submission() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut state = ShellState {
        query: "e\u{301}👩🏽‍💻".into(),
        ..Default::default()
    };
    state.request_focus();
    standalone_well_frame(&ctx, &mut state, None, vec![]);
    let end = egui::Event::Key {
        key: egui::Key::End,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    };
    standalone_well_frame(&ctx, &mut state, None, vec![end, key(egui::Key::Backspace)]);
    assert_eq!(state.query, "e\u{301}");
    standalone_well_frame(&ctx, &mut state, None, vec![key(egui::Key::Backspace)]);
    assert!(state.query.is_empty());
    let (submitted, _) = standalone_well_frame(&ctx, &mut state, None, vec![key(egui::Key::Enter)]);
    assert!(submitted.response.lost_focus());
    assert!(ctx.input(|i| i.key_pressed(egui::Key::Enter)));
}

/// WCAG 2.2 SC 2.4.7 Focus Visible: the shared title bar's search/find well
/// (`well`/`well_scoped`) painted its border and background but no kit focus ring — the
/// Text app's a11y sweep (`d811ff1..afce85d`, `src/a11y_sweep_tests.rs`) found this both idle
/// and mid-query. `well_scoped` now paints `focus_ring_at` once it knows whether the real
/// text edit inside it holds focus.
#[cfg(feature = "accesskit")]
#[cfg(feature = "egui")]
#[test]
fn well_paints_the_shared_focus_ring_when_tab_reached_idle_and_with_a_query() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::design::typography::install_fonts(&ctx);
    let mut state = ShellState::default();
    let fed = fed();

    // Register the well, then request its focus the same way a real Tab press would leave
    // it, and read the SETTLED next frame — the same two-frame technique the kit's own focus
    // specimen (`a11y_tests.rs::focused_component_render`) uses.
    let (first, _) = standalone_well_frame(&ctx, &mut state, Some(&fed), vec![]);
    first.response.request_focus();
    let (idle, idle_output) = standalone_well_frame(&ctx, &mut state, Some(&fed), vec![]);
    assert!(
        idle.response.has_focus(),
        "the well must actually hold focus for this witness to mean anything"
    );
    let idle_tree = idle_output
        .platform_output
        .accesskit_update
        .expect("a focused well frame produces an AccessKit tree");
    crate::testing::accessibility::assert_wcag_2_4_7(
        &idle_tree,
        crate::testing::accessibility::ExpectedFocus::new(
            crate::text::strings::word(crate::text::strings::Word::Search),
            egui::accesskit::Role::TextInput,
        ),
        &idle_output.shapes,
        "shell well · idle · Tab-focused",
    );

    // The same focused well, now carrying a real typed query — the second state the sweep
    // named explicitly, since the resting-caret paint changes what is drawn over the lane.
    let (typed, typed_output) = standalone_well_frame(
        &ctx,
        &mut state,
        Some(&fed),
        vec![egui::Event::Text("zer".into())],
    );
    assert!(typed.response.has_focus());
    assert_eq!(state.query, "zer");
    let typed_tree = typed_output
        .platform_output
        .accesskit_update
        .expect("a focused, typed-into well frame produces an AccessKit tree");
    crate::testing::accessibility::assert_wcag_2_4_7(
        &typed_tree,
        crate::testing::accessibility::ExpectedFocus::new(
            crate::text::strings::word(crate::text::strings::Word::Search),
            egui::accesskit::Role::TextInput,
        ),
        &typed_output.shapes,
        "shell well · active query · Tab-focused",
    );
}

/// Red witness: the SAME real Tab-focused well frame above, with its painted shapes
/// withheld rather than a fabricated tree — the removed-ring case the sweep actually found.
#[cfg(feature = "accesskit")]
#[cfg(feature = "egui")]
#[test]
#[should_panic(expected = "WCAG 2.2 SC 2.4.7")]
fn well_without_its_painted_shapes_fails_the_focus_visible_contract() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::design::typography::install_fonts(&ctx);
    let mut state = ShellState::default();
    let fed = fed();
    let (first, _) = standalone_well_frame(&ctx, &mut state, Some(&fed), vec![]);
    first.response.request_focus();
    let (idle, idle_output) = standalone_well_frame(&ctx, &mut state, Some(&fed), vec![]);
    assert!(idle.response.has_focus());
    let idle_tree = idle_output
        .platform_output
        .accesskit_update
        .expect("a focused well frame produces an AccessKit tree");
    crate::testing::accessibility::assert_wcag_2_4_7(
        &idle_tree,
        crate::testing::accessibility::ExpectedFocus::new(
            crate::text::strings::word(crate::text::strings::Word::Search),
            egui::accesskit::Role::TextInput,
        ),
        &[],
        "shell well · shapes withheld (red witness)",
    );
}

#[cfg(feature = "egui")]
#[test]
fn facet_chips_paint_the_shared_compact_count_scale() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let facets = [Facet::new(
        "Items",
        vec!["Small".into(), "Medium".into(), "Large".into()],
    )
    .counted(vec![3_339, 54_499, 869_922])];
    let mut state = ShellState::new(0);
    state.scope_open = true;
    let mut painted = Vec::new();
    for _ in 0..2 {
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                scope_sheet(
                    ui,
                    Rect::from_min_size(Pos2::ZERO, Vec2::new(100.0, 30.0)),
                    false,
                    &facets,
                    &[],
                    &mut state,
                );
            });
        });
        painted = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect();
    }
    for expected in ["3.33K", "54.4K", "869K"] {
        assert!(
            painted.iter().any(|text| text == expected),
            "missing {expected}: {painted:?}"
        );
    }
}
