#![allow(
    clippy::disallowed_methods,
    reason = "tests write fixture files under a temp dir; nothing here is persisted state"
)]

use super::*;

fn test_schema() -> PrefSchema {
    PrefSchema {
        app: "widget-lab",
        prefs: vec![
            PrefDef {
                key: "live_io_rates",
                label: "Live I/O rates",
                group: "Monitoring",
                kind: PrefKind::Bool,
                default: PrefValue::Bool(true),
            },
            PrefDef {
                key: "theme",
                label: "Theme",
                group: "Appearance",
                kind: PrefKind::Choice {
                    options: vec![
                        ChoiceOption::new("light", "Light"),
                        ChoiceOption::new("dark", "Dark"),
                        ChoiceOption::new("deep", "Deep"),
                    ],
                },
                default: PrefValue::Str("dark".to_string()),
            },
        ],
    }
}

fn tempdir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "kit-prefs-test-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        Self(tempdir(tag))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// --- TOML subset: parse/print round-trip, including escaping ---------------------------------

#[test]
fn toml_quote_and_unescape_round_trip_every_escaped_character() {
    let raw = "back\\slash \"quote\" new\nline tab\ttab cr\rcr";
    let quoted = toml_quote(raw);
    assert!(quoted.starts_with('"') && quoted.ends_with('"'));
    let inner = &quoted[1..quoted.len() - 1];
    assert_eq!(unescape(inner).as_deref(), Some(raw));
}

#[test]
fn parse_scalar_reads_back_every_shape_render_scalar_writes() {
    assert_eq!(parse_scalar("true"), Some(RawScalar::Bool(true)));
    assert_eq!(parse_scalar("false"), Some(RawScalar::Bool(false)));
    assert_eq!(
        parse_scalar(&toml_quote("plain")),
        Some(RawScalar::Str("plain".to_string()))
    );
    assert_eq!(
        parse_scalar(&toml_quote("has \"quotes\" and \\backslash\\ and\nnewline")),
        Some(RawScalar::Str(
            "has \"quotes\" and \\backslash\\ and\nnewline".to_string()
        ))
    );
    assert_eq!(parse_scalar("42"), Some(RawScalar::Int(42)));
    assert_eq!(parse_scalar("not-a-scalar"), None);
    assert_eq!(parse_scalar("\"unterminated"), None);
    assert_eq!(parse_scalar("unterminated\""), None);
    assert_eq!(parse_scalar("\""), None);
}

#[test]
fn render_values_then_parse_flat_toml_round_trips_every_pref() {
    let schema = test_schema();
    let values = vec![PrefValue::Bool(false), PrefValue::Str("deep".to_string())];
    let text = render_values(&schema, &values, &[None, None]);

    let parsed = parse_flat_toml(&text).expect("rendered values must always parse");
    let resolved = resolve_values(&schema, &parsed);
    assert_eq!(resolved, values);
}

#[test]
fn parse_flat_toml_skips_blank_lines_and_comments() {
    let text = "\n# a comment\nlive_io_rates = true\n\n# another\ntheme = \"light\"\n";
    let parsed = parse_flat_toml(text).expect("blank lines and comments must not break parsing");
    assert_eq!(parsed.len(), 2);
}

#[test]
fn parse_flat_toml_rejects_a_line_with_no_equals_sign() {
    assert_eq!(
        parse_flat_toml("this is not key = value\nlive_io_rates = true\n"),
        None
    );
}

// --- config_dir precedence: pure resolution logic, no set_var ------------------------------

#[test]
fn config_dir_prefers_rasat_config_dir_over_everything_else() {
    let resolved = resolve_config_dir(
        "myapp",
        Some("/env/root".into()),
        Some("/xdg/root".into()),
        Some("/home/user".into()),
    );
    assert_eq!(resolved, PathBuf::from("/env/root/myapp"));
}

#[test]
fn config_dir_falls_back_to_xdg_config_home_under_a_shared_rasat_root() {
    let resolved = resolve_config_dir(
        "myapp",
        None,
        Some("/xdg/root".into()),
        Some("/home/user".into()),
    );
    assert_eq!(resolved, PathBuf::from("/xdg/root/rasat/myapp"));
}

#[test]
fn config_dir_falls_back_to_home_dot_config_under_a_shared_rasat_root() {
    let resolved = resolve_config_dir("myapp", None, None, Some("/home/user".into()));
    assert_eq!(resolved, PathBuf::from("/home/user/.config/rasat/myapp"));
}

#[test]
fn config_dir_falls_back_to_a_relative_path_when_nothing_is_set() {
    let resolved = resolve_config_dir("myapp", None, None, None);
    assert_eq!(resolved, PathBuf::from(".config/rasat/myapp"));
}

// --- Store: seeding, never-clobber, atomic write, no-op writes ------------------------------

#[test]
fn open_on_a_missing_directory_seeds_defaults_and_creates_both_files() {
    let dir = Scratch::new("open-fresh");
    let store = Store::open(&dir.0, test_schema());
    assert!(store.get_bool("live_io_rates"));
    assert_eq!(store.get_choice("theme"), "dark");
    assert!(dir.0.join("settings.toml").is_file());
    assert!(dir.0.join("settings.schema.toml").is_file());
}

#[test]
fn open_never_clobbers_an_existing_malformed_file() {
    let dir = Scratch::new("malformed-open");
    std::fs::create_dir_all(&dir.0).unwrap();
    let path = dir.0.join("settings.toml");
    std::fs::write(&path, "this is not valid\n").unwrap();
    let before = std::fs::read_to_string(&path).unwrap();

    let store = Store::open(&dir.0, test_schema());
    // Session runs on defaults in memory...
    assert!(store.get_bool("live_io_rates"));
    assert_eq!(store.get_choice("theme"), "dark");
    // ...but the bad file on disk is untouched, not overwritten with defaults.
    let after = std::fs::read_to_string(&path).unwrap();
    assert_eq!(
        before, after,
        "a malformed existing file must never be clobbered"
    );
}

#[test]
fn open_writes_are_atomic_no_temp_file_survives() {
    let dir = Scratch::new("atomic-write");
    let _store = Store::open(&dir.0, test_schema());
    let leftovers: Vec<_> = std::fs::read_dir(&dir.0)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().contains(".tmp-"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "no temp file should survive a completed write"
    );
    assert!(dir.0.join("settings.toml").is_file());
}

#[test]
fn set_bool_persists_and_a_fresh_open_of_the_same_directory_sees_it() {
    let dir = Scratch::new("set-roundtrip");
    let mut store = Store::open(&dir.0, test_schema());
    store.set_bool("live_io_rates", false);
    store.set_choice("theme", "light");

    let reopened = Store::open(&dir.0, test_schema());
    assert!(!reopened.get_bool("live_io_rates"));
    assert_eq!(reopened.get_choice("theme"), "light");
}

#[test]
fn set_with_an_unchanged_value_does_not_touch_the_file() {
    let dir = Scratch::new("no-op-write");
    let mut store = Store::open(&dir.0, test_schema());
    let path = dir.0.join("settings.toml");
    let before = std::fs::metadata(&path).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));

    store.set_bool("live_io_rates", true); // already the default/current value
    let after = std::fs::metadata(&path).unwrap().modified().unwrap();
    assert_eq!(
        before, after,
        "setting an identical value must not rewrite the file"
    );
}

#[test]
fn set_on_an_unknown_key_is_silently_ignored() {
    let mut store = Store::ephemeral(test_schema());
    store.set_bool("no_such_key", true); // must not panic
    assert!(!store.get_bool("no_such_key"));
}

#[test]
fn ephemeral_stores_never_touch_disk_and_never_report_a_poll_change() {
    let mut store = Store::ephemeral(test_schema());
    store.set_bool("live_io_rates", false);
    assert!(!store.get_bool("live_io_rates"));
    assert!(
        store.poll().is_empty(),
        "an ephemeral store has nothing to poll"
    );
}

// --- Store::poll: content-diff pickup, changed-key reporting, last-good on garbage ----------

#[test]
fn poll_picks_up_an_external_edit_by_content_diff_and_reports_the_changed_key() {
    let dir = Scratch::new("poll-live");
    let mut store = Store::open(&dir.0, test_schema());
    assert!(store.poll().is_empty(), "nothing has changed yet");

    std::fs::write(
        dir.0.join("settings.toml"),
        "schema_version = 1\nlive_io_rates = false\ntheme = \"dark\"\n",
    )
    .expect("simulate an external edit");
    let changed = store.poll();
    assert_eq!(changed, vec!["live_io_rates"]);
    assert!(!store.get_bool("live_io_rates"));
}

#[test]
fn poll_reports_every_key_that_changed_in_one_edit() {
    let dir = Scratch::new("poll-multi");
    let mut store = Store::open(&dir.0, test_schema());
    std::fs::write(
        dir.0.join("settings.toml"),
        "schema_version = 1\nlive_io_rates = false\ntheme = \"deep\"\n",
    )
    .unwrap();
    let mut changed = store.poll();
    changed.sort_unstable();
    assert_eq!(changed, vec!["live_io_rates", "theme"]);
}

#[test]
fn poll_detects_a_same_second_edit_that_an_mtime_check_would_miss() {
    // Two writes back to back, with no sleep: on filesystems with second-resolution
    // timestamps their mtimes can be identical, but content-diff must still see the change.
    let dir = Scratch::new("poll-same-second");
    let mut store = Store::open(&dir.0, test_schema());
    let path = dir.0.join("settings.toml");
    std::fs::write(
        &path,
        "schema_version = 1\nlive_io_rates = false\ntheme = \"dark\"\n",
    )
    .unwrap();
    std::fs::write(
        &path,
        "schema_version = 1\nlive_io_rates = true\ntheme = \"light\"\n",
    )
    .unwrap();

    let changed = store.poll();
    assert_eq!(
        changed,
        vec!["theme"],
        "live_io_rates round-tripped back to true, unchanged overall"
    );
    assert_eq!(store.get_choice("theme"), "light");
}

#[test]
fn poll_keeps_last_good_values_when_the_file_is_mid_edit_garbage() {
    let dir = Scratch::new("poll-garbage");
    let mut store = Store::open(&dir.0, test_schema());
    store.set_bool("live_io_rates", false);

    std::fs::write(dir.0.join("settings.toml"), "not valid toml at all\n").unwrap();
    let changed = store.poll();
    assert!(changed.is_empty(), "a parse failure must report no change");
    assert!(
        !store.get_bool("live_io_rates"),
        "the last-good value must survive"
    );
}

// --- unknown-key tolerance, choice-fallback --------------------------------------------------

#[test]
fn an_unknown_key_in_the_file_is_ignored_rather_than_rejecting_the_whole_file() {
    let dir = Scratch::new("unknown-key");
    std::fs::create_dir_all(&dir.0).unwrap();
    std::fs::write(
        dir.0.join("settings.toml"),
        "schema_version = 1\nlive_io_rates = false\ntheme = \"light\"\nslideshow_seconds = 5\n",
    )
    .unwrap();

    let store = Store::open(&dir.0, test_schema());
    assert!(!store.get_bool("live_io_rates"));
    assert_eq!(store.get_choice("theme"), "light");
}

#[test]
fn a_missing_key_falls_back_to_its_own_default_not_the_whole_file() {
    let dir = Scratch::new("missing-key");
    std::fs::create_dir_all(&dir.0).unwrap();
    std::fs::write(dir.0.join("settings.toml"), "theme = \"light\"\n").unwrap();

    let store = Store::open(&dir.0, test_schema());
    assert!(
        store.get_bool("live_io_rates"),
        "absent key must fall back to its default"
    );
    assert_eq!(
        store.get_choice("theme"),
        "light",
        "the key that WAS present must still be honoured"
    );
}

#[test]
fn a_choice_value_outside_its_options_falls_back_to_default() {
    let dir = Scratch::new("choice-fallback");
    std::fs::create_dir_all(&dir.0).unwrap();
    std::fs::write(dir.0.join("settings.toml"), "theme = \"purple\"\n").unwrap();

    let store = Store::open(&dir.0, test_schema());
    assert_eq!(
        store.get_choice("theme"),
        "dark",
        "an out-of-list choice must fall back to default"
    );
    assert_eq!(store.stored_choice("theme"), "purple", "but it is kept");
}

#[test]
fn an_unknown_choice_survives_a_write_to_another_pref() {
    let dir = Scratch::new("choice-kept");
    std::fs::create_dir_all(&dir.0).unwrap();
    let path = dir.0.join("settings.toml");
    std::fs::write(&path, "theme = \"purple\"\nlive_io_rates = true\n").unwrap();

    let mut store = Store::open(&dir.0, test_schema());
    store.set_bool("live_io_rates", false);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("theme = \"purple\""), "{text}");

    // Choosing a known value replaces it.
    store.set_choice("theme", "dark");
    assert_eq!(store.stored_choice("theme"), "dark");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("theme = \"dark\""), "{text}");
}

#[test]
fn poll_reports_a_change_between_two_unknown_choices() {
    let dir = Scratch::new("choice-kept-poll");
    std::fs::create_dir_all(&dir.0).unwrap();
    let path = dir.0.join("settings.toml");
    std::fs::write(&path, "theme = \"purple\"\n").unwrap();

    let mut store = Store::open(&dir.0, test_schema());
    std::fs::write(&path, "theme = \"mauve\"\n").unwrap();
    assert_eq!(store.poll(), vec!["theme"]);
    assert_eq!(store.stored_choice("theme"), "mauve");
    assert_eq!(store.get_choice("theme"), "dark");
}

#[test]
fn a_type_mismatch_falls_back_to_default() {
    let dir = Scratch::new("type-mismatch");
    std::fs::create_dir_all(&dir.0).unwrap();
    // theme is a Choice (string); give it a bool instead.
    std::fs::write(dir.0.join("settings.toml"), "theme = true\n").unwrap();

    let store = Store::open(&dir.0, test_schema());
    assert_eq!(store.get_choice("theme"), "dark");
}

// --- schema_toml / write_schema --------------------------------------------------------------

#[test]
fn schema_toml_lists_every_pref_with_its_type_label_group_options_and_default() {
    let text = schema_toml(&test_schema());
    assert!(text.contains("app = \"widget-lab\""));
    assert!(text.contains("key = \"live_io_rates\""));
    assert!(text.contains("type = \"bool\""));
    assert!(text.contains("group = \"Monitoring\""));
    assert!(text.contains("default = true"));

    assert!(text.contains("key = \"theme\""));
    assert!(text.contains("type = \"choice\""));
    assert!(text.contains("group = \"Appearance\""));
    assert!(text.contains("{ value = \"light\", label = \"Light\" }"));
    assert!(text.contains("{ value = \"dark\", label = \"Dark\" }"));
    assert!(text.contains("{ value = \"deep\", label = \"Deep\" }"));
    assert!(text.contains("default = \"dark\""));
}

#[test]
fn schema_toml_needs_neither_a_store_nor_a_filesystem() {
    // Callable directly from a schema value alone — the whole point of the
    // `--dump-schema` contract (system-monitor's memo: "touches no files").
    let text = schema_toml(&test_schema());
    assert!(!text.is_empty());
}

#[test]
fn write_schema_is_refreshed_on_every_open_and_matches_schema_toml() {
    let dir = Scratch::new("schema-refresh");
    let _store = Store::open(&dir.0, test_schema());
    let on_disk = std::fs::read_to_string(dir.0.join("settings.schema.toml")).unwrap();
    assert_eq!(on_disk, schema_toml(&test_schema()));
}

// --- values_file_exists ----------------------------------------------------------------------

#[test]
fn values_file_exists_is_false_before_open_and_true_after() {
    let dir = Scratch::new("values-file-exists");
    assert!(!values_file_exists(&dir.0));
    let _store = Store::open(&dir.0, test_schema());
    assert!(values_file_exists(&dir.0));
}

// --- Store::open_with_seed: one-time seeding, never-clobber wins over seeding ----------------

#[test]
fn open_with_seed_on_a_missing_file_applies_the_seed_in_a_single_write() {
    let dir = Scratch::new("seed-fresh");
    let path = dir.0.join("settings.toml");
    assert!(!values_file_exists(&dir.0));

    let store = Store::open_with_seed(
        &dir.0,
        test_schema(),
        &[
            ("live_io_rates", PrefValue::Bool(false)),
            ("theme", PrefValue::Str("light".to_string())),
        ],
    );

    assert!(!store.get_bool("live_io_rates"));
    assert_eq!(store.get_choice("theme"), "light");

    // One write, not two: no temp file left behind, and the values on disk already carry the
    // seed (not plain defaults later overwritten).
    let leftovers: Vec<_> = std::fs::read_dir(&dir.0)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().contains(".tmp-"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "seeding must be a single atomic write"
    );
    let on_disk = std::fs::read_to_string(&path).unwrap();
    assert!(on_disk.contains("live_io_rates = false"));
    assert!(on_disk.contains("theme = \"light\""));
}

#[test]
fn open_with_seed_falls_back_to_default_for_a_schema_invalid_seed_entry() {
    let dir = Scratch::new("seed-invalid");
    let store = Store::open_with_seed(
        &dir.0,
        test_schema(),
        &[
            // Out-of-list Choice value: falls back to the pref's own default.
            ("theme", PrefValue::Str("purple".to_string())),
            // Wrong kind for a Bool pref: also falls back to default.
            ("live_io_rates", PrefValue::Str("nope".to_string())),
        ],
    );
    assert_eq!(store.get_choice("theme"), "dark");
    assert!(store.get_bool("live_io_rates"));
}

#[test]
fn open_with_seed_ignores_an_unknown_seed_key() {
    let dir = Scratch::new("seed-unknown-key");
    let store = Store::open_with_seed(
        &dir.0,
        test_schema(),
        &[("no_such_key", PrefValue::Bool(true))],
    );
    // Must not panic, and every real pref still holds its ordinary default.
    assert!(store.get_bool("live_io_rates"));
    assert_eq!(store.get_choice("theme"), "dark");
}

#[test]
fn open_with_seed_is_ignored_when_a_valid_file_already_exists() {
    let dir = Scratch::new("seed-existing-valid");
    // A real store already sitting here, with its own values.
    let mut first = Store::open(&dir.0, test_schema());
    first.set_bool("live_io_rates", false);
    first.set_choice("theme", "light");

    let seeded = Store::open_with_seed(
        &dir.0,
        test_schema(),
        &[
            ("live_io_rates", PrefValue::Bool(true)),
            ("theme", PrefValue::Str("deep".to_string())),
        ],
    );
    assert!(
        !seeded.get_bool("live_io_rates"),
        "seed must be ignored once a real values file exists"
    );
    assert_eq!(seeded.get_choice("theme"), "light");
}

#[test]
fn open_with_seed_is_ignored_and_does_not_clobber_an_existing_malformed_file() {
    let dir = Scratch::new("seed-existing-malformed");
    std::fs::create_dir_all(&dir.0).unwrap();
    let path = dir.0.join("settings.toml");
    std::fs::write(&path, "this is not valid\n").unwrap();
    let before = std::fs::read_to_string(&path).unwrap();

    let store = Store::open_with_seed(
        &dir.0,
        test_schema(),
        &[("live_io_rates", PrefValue::Bool(false))],
    );
    // Session runs on plain defaults, not the seed...
    assert!(store.get_bool("live_io_rates"));
    assert_eq!(store.get_choice("theme"), "dark");
    // ...and the malformed file on disk is untouched.
    let after = std::fs::read_to_string(&path).unwrap();
    assert_eq!(
        before, after,
        "a malformed existing file must never be clobbered, seed or no seed"
    );
}

#[test]
fn open_with_an_empty_seed_behaves_exactly_like_open() {
    let dir_a = Scratch::new("seed-empty-a");
    let dir_b = Scratch::new("seed-empty-b");

    let via_open = Store::open(&dir_a.0, test_schema());
    let via_seed = Store::open_with_seed(&dir_b.0, test_schema(), &[]);

    assert_eq!(
        via_open.get_bool("live_io_rates"),
        via_seed.get_bool("live_io_rates")
    );
    assert_eq!(via_open.get_choice("theme"), via_seed.get_choice("theme"));
    assert_eq!(
        std::fs::read_to_string(dir_a.0.join("settings.toml")).unwrap(),
        std::fs::read_to_string(dir_b.0.join("settings.toml")).unwrap(),
    );
    assert_eq!(
        std::fs::read_to_string(dir_a.0.join("settings.schema.toml")).unwrap(),
        std::fs::read_to_string(dir_b.0.join("settings.schema.toml")).unwrap(),
    );
}

// --- config_dir's WIRING, which the precedence tests above structurally cannot see ---------

/// The six tests above prove `resolve_config_dir` gets the precedence right. They do not
/// prove `config_dir` hands it the right arguments, and `config_dir` is nothing BUT that
/// wiring: four lines reading three environment variables into three slots.
///
/// Measured 2026-09-14: make the wrapper read `RASAT_CONFIG_DIR` into the XDG slot as well,
/// so `XDG_CONFIG_HOME` is never consulted at all, and the whole suite stays green — 487
/// passed, 0 failed. Every app that roots its preferences by XDG silently moves house.
/// It is the same shape as `modal_scrim` over `scrim_of`: the test witnesses the helper,
/// the program calls the wrapper.
///
/// The module's own doc comment says this is architectural — the crate is
/// `unsafe_code = "deny"` and `std::env::set_var` has been unsafe since 1.82, so no test
/// here can set a variable. That is true of THIS process. It is not true of a child: the
/// environment of a spawned process is set safely, so the test re-executes its own binary
/// with a controlled environment and reads the wrapper's real answer back out of stdout.
const PROBE: &str = "KIT_PREFS_CONFIG_DIR_PROBE";

#[test]
fn config_dir_reads_each_variable_into_its_own_slot() {
    // Child half: print what the wrapper actually computed, and stop before libtest
    // reports anything, so the parent reads exactly one line.
    if std::env::var_os(PROBE).is_some() {
        println!("{PROBE}={}", config_dir("probe").display());
        std::io::Write::flush(&mut std::io::stdout()).ok();
        std::process::exit(0);
    }

    let exe = std::env::current_exe().expect("a test binary knows its own path");
    let ask = |vars: &[(&str, &str)]| -> PathBuf {
        let mut cmd = std::process::Command::new(&exe);
        // The filter must be the test's FULL path, built from module_path! so a rename
        // of the module cannot silently turn this into a zero-test child that "passes".
        // libtest names a test by its module path WITHOUT the crate segment, so strip it.
        // Built from module_path! rather than typed out, so renaming the module cannot
        // silently turn this into a child that runs zero tests and "passes".
        let module = module_path!()
            .split_once("::")
            .map_or(module_path!(), |(_crate, rest)| rest);
        cmd.arg(format!(
            "{module}::config_dir_reads_each_variable_into_its_own_slot"
        ))
        .arg("--exact")
        .arg("--nocapture")
        .env(PROBE, "1")
        // Clear all three, then set only what this case is about, so the machine
        // running the suite cannot change the answer.
        .env_remove(CONFIG_DIR_ENV)
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("HOME");
        for (key, value) in vars {
            cmd.env(key, value);
        }
        let out = cmd.output().expect("the probe child must run");
        let text = String::from_utf8_lossy(&out.stdout);
        // libtest writes its own lines around ours, so find the marked one.
        let line = text
            .lines()
            .find_map(|line| line.trim().strip_prefix(&format!("{PROBE}=")))
            .unwrap_or_else(|| panic!("the child printed no probe line; stdout was {text:?}"));
        PathBuf::from(line)
    };

    // Each variable must land in ITS OWN slot, and the expectation for each comes from
    // `resolve_config_dir` — the function whose precedence is already proven — so this
    // test pins the wiring and never re-litigates the policy.
    for (case, vars, expected) in [
        (
            "RASAT_CONFIG_DIR wins",
            vec![
                (CONFIG_DIR_ENV, "/env/root"),
                ("XDG_CONFIG_HOME", "/xdg/root"),
                ("HOME", "/home/user"),
            ],
            resolve_config_dir(
                "probe",
                Some("/env/root".into()),
                Some("/xdg/root".into()),
                Some("/home/user".into()),
            ),
        ),
        (
            "XDG_CONFIG_HOME is reached when the RASAT one is absent",
            vec![("XDG_CONFIG_HOME", "/xdg/root"), ("HOME", "/home/user")],
            resolve_config_dir(
                "probe",
                None,
                Some("/xdg/root".into()),
                Some("/home/user".into()),
            ),
        ),
        (
            "HOME is reached when both others are absent",
            vec![("HOME", "/home/user")],
            resolve_config_dir("probe", None, None, Some("/home/user".into())),
        ),
    ] {
        assert_eq!(ask(&vars), expected, "{case}");
    }
}

// --- Store::schema: the schema handed back must be the one the store was opened with -------

#[test]
fn store_schema_returns_exactly_the_schema_it_was_opened_with() {
    let schema = test_schema();
    let store = Store::ephemeral(schema.clone());
    assert_eq!(
        store.schema(),
        &schema,
        "schema() must hand back the store's own schema, not a stand-in"
    );
    assert_eq!(store.schema().app, "widget-lab");
    assert_eq!(store.schema().prefs.len(), 2);
}

// --- temp_sibling: same directory (atomic rename never crosses a filesystem boundary), and
// never repeats within a process (two writers must not collide on one temp name) -------------

#[test]
fn temp_sibling_lands_in_the_same_directory_as_its_target() {
    let target = Path::new("/some/scratch/dir/settings.toml");
    let tmp = temp_sibling(target);
    assert_eq!(
        tmp.parent(),
        target.parent(),
        "the rename in write_atomic can only be crash-atomic if the temp file is a SIBLING \
         of the target, never in a different directory"
    );
    // Hidden, and visibly a temp file — matches what open_writes_are_atomic_no_temp_file_survives
    // already greps for.
    let name = tmp.file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.starts_with('.'));
    assert!(name.contains(".tmp-"));
}

#[test]
fn temp_sibling_never_repeats_for_the_same_path_within_one_process() {
    let target = Path::new("/some/scratch/dir/settings.toml");
    let names: std::collections::HashSet<PathBuf> =
        (0..200).map(|_| temp_sibling(target)).collect();
    assert_eq!(
        names.len(),
        200,
        "two writers computing a temp name for the same target must never collide"
    );
}

// --- Store::poll_throttled: the throttle is a relationship over TIME. `interval` is the only
// clock this method lets a test control (Instant::now() itself is not injectable), so every
// case below pins the interval at an extreme (huge, so "just happened" can never satisfy it;
// or ZERO, the documented always-poll escape hatch) rather than sleeping — a sleep-based
// version of this test would be flaky and this campaign has already lost an hour to exactly
// that mistake.
// --------------------------------------------------------------------------------------------

#[test]
fn poll_throttled_polls_on_the_first_call_then_throttles_an_immediate_second_call() {
    let dir = Scratch::new("poll-throttled-first-then-throttled");
    let mut store = Store::open(&dir.0, test_schema());
    let path = dir.0.join("settings.toml");

    std::fs::write(
        &path,
        "schema_version = 1\nlive_io_rates = false\ntheme = \"dark\"\n",
    )
    .unwrap();
    // First call ever: last_throttled_poll is None, so this must poll regardless of interval,
    // even with an interval so large a real elapsed-time check could never clear it.
    let first = store.poll_throttled(Duration::from_secs(3600));
    assert_eq!(
        first,
        vec!["live_io_rates"],
        "the very first call must poll, unconditionally"
    );

    // A second, real on-disk change lands immediately after...
    std::fs::write(
        &path,
        "schema_version = 1\nlive_io_rates = false\ntheme = \"light\"\n",
    )
    .unwrap();
    // ...but calling again right away, inside the same huge interval, must be throttled: no
    // read-parse-diff happens at all, so the change is not merely "deferred" but genuinely
    // unseen by this call.
    let second = store.poll_throttled(Duration::from_secs(3600));
    assert!(
        second.is_empty(),
        "a call inside the throttle interval must not poll at all"
    );
    assert_eq!(
        store.get_choice("theme"),
        "dark",
        "a throttled call must not have picked up the second on-disk edit either"
    );
}

#[test]
fn poll_throttled_zero_interval_is_the_documented_always_poll_escape_hatch() {
    let dir = Scratch::new("poll-throttled-zero-escape");
    let mut store = Store::open(&dir.0, test_schema());
    let path = dir.0.join("settings.toml");

    std::fs::write(
        &path,
        "schema_version = 1\nlive_io_rates = false\ntheme = \"dark\"\n",
    )
    .unwrap();
    let first = store.poll_throttled(Duration::from_secs(3600));
    assert_eq!(first, vec!["live_io_rates"]);

    std::fs::write(
        &path,
        "schema_version = 1\nlive_io_rates = false\ntheme = \"light\"\n",
    )
    .unwrap();
    // Same instant, but interval == ZERO: `duration_since(last) < ZERO` can never hold (a
    // duration is never negative), so this must poll again even though the huge-interval case
    // above just proved a call this close in time is normally throttled. A counterfeit that
    // ignores its `interval` parameter (e.g. hardcodes the fleet's own POLL_INTERVAL) fails
    // this, not the case above.
    let second = store.poll_throttled(Duration::ZERO);
    assert_eq!(
        second,
        vec!["theme"],
        "Duration::ZERO must poll every single call, the documented escape hatch"
    );
}

#[test]
fn throttle_boundary_belongs_to_the_next_poll() {
    let now = Instant::now();
    assert!(inside_throttle(Some(now), now, Duration::from_nanos(1)));
    assert!(
        !inside_throttle(Some(now), now, Duration::ZERO),
        "elapsed == interval is outside the throttle; zero remains the always-poll seam"
    );
    assert!(!inside_throttle(None, now, Duration::MAX));
}

#[test]
fn writes_from_another_handle_on_this_thread_bypass_the_poll_timer() {
    let dir = Scratch::new("same-thread-notification");
    let mut reader = Store::open(&dir.0, test_schema());
    let mut writer = Store::open(&dir.0, test_schema());
    reader.poll_throttled(Duration::from_secs(3600));
    writer.set_bool("live_io_rates", false);
    let changes = reader.poll_throttled(Duration::from_secs(3600));
    assert!(changes.contains(&"live_io_rates"));
    assert!(!reader.get_bool("live_io_rates"));
}
