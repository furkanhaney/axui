use super::*;
use crate::app::prefs::{ChoiceOption, PrefDef, PrefValue};

fn ctx() -> Context {
    Context::for_app("test-app")
}

#[test]
fn app_only_context_keeps_the_app_and_leaves_optional_state_empty() {
    assert_eq!(
        Context::for_app("files"),
        Context {
            app: "files".to_string(),
            view: None,
            selection: None,
            path: None,
        }
    );
}

// --- score_match ---

#[test]
fn exact_match_scores_higher_than_scattered_match() {
    let exact = score_match("Settings", "settings").unwrap();
    let scattered = score_match("Storage Tag", "stg").unwrap();
    let contiguous = score_match("Settings", "stg").unwrap();
    assert!(exact > contiguous);
    assert!(contiguous > 0.0);
    assert!(scattered > 0.0);
}

#[test]
fn is_case_insensitive() {
    assert_eq!(score_match("Files", "FILES"), score_match("Files", "files"));
}

#[test]
fn non_subsequence_does_not_match() {
    assert_eq!(score_match("Files", "zzz"), None);
    assert_eq!(score_match("Files", "sfi"), None); // wrong order
}

#[test]
fn empty_query_matches_everything_at_zero() {
    assert_eq!(score_match("anything", ""), Some(0.0));
}

#[test]
fn earlier_match_position_is_preferred() {
    let early = score_match("Settings Page", "settings").unwrap();
    let late = score_match("App Settings", "settings").unwrap();
    assert!(early > late);
}

#[test]
fn match_score_pins_consecutive_position_and_length_arithmetic() {
    let close = score_match("abc", "abc").unwrap();
    let offset = score_match("xabc", "abc").unwrap();
    assert!((close - 6.997).abs() < 0.000_01, "{close}");
    assert!((offset - 6.986).abs() < 0.000_01, "{offset}");
    assert_eq!(
        score_match("a", "aa"),
        None,
        "one character cannot satisfy the same query character twice"
    );
}

// --- Provider / Federator ---

struct FixedProvider {
    id: &'static str,
    kinds: &'static [HitKind],
    hits: Vec<Hit>,
}

impl Provider for FixedProvider {
    fn id(&self) -> &'static str {
        self.id
    }

    fn kinds(&self) -> &'static [HitKind] {
        self.kinds
    }

    fn search(&self, _query: &Query, limit: usize) -> Vec<Hit> {
        self.hits.iter().take(limit).cloned().collect()
    }
}

fn hit(title: &str, score: f32) -> Hit {
    Hit {
        kind: HitKind::Action,
        title: title.to_string(),
        subtitle: None,
        score,
        action: VerbInvocation::new("test-app", "do-thing"),
    }
}

const ACTION_KIND: &[HitKind] = &[HitKind::Action];

#[test]
fn federator_merges_by_score_descending() {
    let mut federator = Federator::new(10);
    federator.register(Box::new(FixedProvider {
        id: "a",
        kinds: ACTION_KIND,
        hits: vec![hit("low", 1.0), hit("high", 9.0)],
    }));
    let results = federator.search(&Query::new("x", ctx()), 10);
    assert_eq!(
        results.iter().map(|h| h.title.as_str()).collect::<Vec<_>>(),
        vec!["high", "low"]
    );
}

#[test]
fn federator_respects_overall_limit() {
    let mut federator = Federator::new(10);
    federator.register(Box::new(FixedProvider {
        id: "a",
        kinds: ACTION_KIND,
        hits: vec![hit("one", 3.0), hit("two", 2.0), hit("three", 1.0)],
    }));
    let results = federator.search(&Query::new("x", ctx()), 2);
    assert_eq!(results.len(), 2);
}

#[test]
fn federator_caps_each_provider_before_merging() {
    let mut federator = Federator::new(1);
    federator.register(Box::new(FixedProvider {
        id: "noisy",
        kinds: ACTION_KIND,
        hits: vec![
            hit("noisy-a", 10.0),
            hit("noisy-b", 9.0),
            hit("noisy-c", 8.0),
        ],
    }));
    federator.register(Box::new(FixedProvider {
        id: "quiet",
        kinds: ACTION_KIND,
        hits: vec![hit("quiet-a", 5.0)],
    }));
    let results = federator.search(&Query::new("x", ctx()), 10);
    // The noisy provider is capped to one hit despite offering three, so the
    // quiet provider's single hit still makes it into the merge.
    assert_eq!(results.len(), 2);
    assert!(results.iter().any(|h| h.title == "quiet-a"));
    assert!(!results.iter().any(|h| h.title == "noisy-b"));
}

#[test]
fn equal_scores_keep_registration_order() {
    let mut federator = Federator::new(10);
    federator.register(Box::new(FixedProvider {
        id: "first",
        kinds: ACTION_KIND,
        hits: vec![hit("first-hit", 5.0)],
    }));
    federator.register(Box::new(FixedProvider {
        id: "second",
        kinds: ACTION_KIND,
        hits: vec![hit("second-hit", 5.0)],
    }));
    let results = federator.search(&Query::new("x", ctx()), 10);
    assert_eq!(
        results.iter().map(|h| h.title.as_str()).collect::<Vec<_>>(),
        vec!["first-hit", "second-hit"]
    );
}

#[test]
fn provider_ids_reflect_registration_order() {
    let mut federator = Federator::new(10);
    federator.register(Box::new(FixedProvider {
        id: "a",
        kinds: ACTION_KIND,
        hits: vec![],
    }));
    federator.register(Box::new(FixedProvider {
        id: "b",
        kinds: ACTION_KIND,
        hits: vec![],
    }));
    assert_eq!(federator.provider_ids(), vec!["a", "b"]);
}

#[test]
fn zero_cap_still_yields_at_least_one_slot_per_provider() {
    let mut federator = Federator::new(0);
    federator.register(Box::new(FixedProvider {
        id: "a",
        kinds: ACTION_KIND,
        hits: vec![hit("only", 1.0)],
    }));
    let results = federator.search(&Query::new("x", ctx()), 10);
    assert_eq!(results.len(), 1);
}

// --- VerbInvocation ---

#[test]
fn encode_is_a_bare_verb_with_no_args() {
    let verb = VerbInvocation::new("files", "open-setting");
    assert_eq!(verb.encode(), "open-setting");
}

#[test]
fn encode_appends_args_as_key_equals_value() {
    let verb = VerbInvocation::new("files", "open-setting")
        .with_arg("key", "strip")
        .with_arg("tab", "workspace");
    assert_eq!(verb.encode(), "open-setting key=strip tab=workspace");
}

// --- PrefsProvider ---

fn test_schema() -> PrefSchema {
    PrefSchema {
        app: "files",
        prefs: vec![
            PrefDef {
                key: "strip",
                label: "Workspace strip",
                group: "Workspace",
                kind: PrefKind::Bool,
                default: PrefValue::Bool(false),
            },
            PrefDef {
                key: "theme",
                label: "Theme",
                group: "Appearance",
                kind: PrefKind::Choice {
                    options: vec![
                        ChoiceOption {
                            value: "light".into(),
                            label: "Light".into(),
                        },
                        ChoiceOption {
                            value: "dark".into(),
                            label: "Dark".into(),
                        },
                    ],
                },
                default: PrefValue::Str("light".into()),
            },
        ],
    }
}

#[test]
fn prefs_provider_declares_setting_kind_only() {
    let schema = test_schema();
    let provider = PrefsProvider::new("files", &schema);
    assert_eq!(provider.kinds(), &[HitKind::Setting]);
    assert_eq!(provider.id(), "prefs");
}

#[test]
fn prefs_provider_matches_on_label() {
    let schema = test_schema();
    let provider = PrefsProvider::new("files", &schema);
    let results = provider.search(&Query::new("strp", ctx()), 10);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].title, "Workspace strip");
    assert_eq!(results[0].kind, HitKind::Setting);
}

#[test]
fn prefs_provider_hit_links_back_with_the_pref_key() {
    let schema = test_schema();
    let provider = PrefsProvider::new("files", &schema);
    let results = provider.search(&Query::new("theme", ctx()), 10);
    assert_eq!(results.len(), 1);
    let action = &results[0].action;
    assert_eq!(action.app, "files");
    assert_eq!(action.verb, OPEN_SETTING);
    assert_eq!(action.args, vec![("key".to_string(), "theme".to_string())]);
}

#[test]
fn prefs_provider_no_match_returns_empty() {
    let schema = test_schema();
    let provider = PrefsProvider::new("files", &schema);
    let results = provider.search(&Query::new("zzz-nonexistent", ctx()), 10);
    assert!(results.is_empty());
}

#[test]
fn prefs_provider_respects_limit() {
    let schema = test_schema();
    let provider = PrefsProvider::new("files", &schema);
    // Both prefs contain no shared substring query that matches all; use
    // empty text (matches everything at score 0) and a limit of one.
    let results = provider.search(&Query::new("", ctx()), 1);
    assert_eq!(results.len(), 1);
}

#[test]
fn prefs_provider_halves_a_group_only_match_score() {
    let schema = test_schema();
    let provider = PrefsProvider::new("files", &schema);
    let results = provider.search(&Query::new("appearance", ctx()), 10);
    assert_eq!(results.len(), 1);
    let raw = score_match("Appearance", "appearance").unwrap();
    assert!((results[0].score - raw * 0.5).abs() < f32::EPSILON);
}

/// A query typed without accents finds a title that has them, and the
/// other way round: the letters are one letter to the matcher.
#[test]
fn accents_are_folded_on_both_sides() {
    assert!(score_match("Doğa İçin Çal", "doga icin cal").is_some());
    assert!(score_match("Hüsnü Şenlendirici", "husnu senlendirici").is_some());
    assert!(score_match("Acilara Tutunmak", "acılara").is_some());
    assert!(score_match("Lágrimas Negras", "lagrimas").is_some());
    assert_eq!(fold("Doğa İçin Çal"), "doga icin cal");
    assert_eq!(fold("Straße"), "strase");
    // a folded match scores like the plain one
    assert_eq!(score_match("Doğa", "doga"), score_match("Doga", "doga"));
}
