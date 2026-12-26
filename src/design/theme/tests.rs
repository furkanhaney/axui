use super::*;
use crate::app::prefs::PrefSchema;
use crate::design::palette;

fn store_with_theme() -> Store {
    Store::ephemeral(PrefSchema {
        app: "theme-tests",
        prefs: vec![theme_pref()],
    })
}

#[test]
fn ids_and_values_round_trip() {
    for theme in Theme::ALL {
        assert_eq!(Theme::from_id(theme.id()), theme);
        assert_eq!(Theme::from_value(theme.value()), Some(theme));
    }
}

#[test]
fn values_stored_before_modes_still_mean_the_same_look() {
    assert_eq!(Theme::from_value("dark"), Some(Theme::DARK));
    assert_eq!(Theme::from_value("light"), Some(Theme::LIGHT));
    assert_eq!(Theme::from_value("deep"), Some(Family::Deep.dark()));
    assert_eq!(Theme::from_value("forest"), Some(Family::Forest.dark()));
    assert_eq!(Theme::DARK.id(), 0, "Graphite keeps the old Dark id");
    assert_eq!(Theme::LIGHT.id(), 1, "and the old Light id");
}

#[test]
fn every_family_has_both_modes_with_matching_palettes() {
    for family in Family::ALL {
        for mode in Mode::ALL {
            let theme = Theme::new(family, mode);
            assert!(Theme::ALL.contains(&theme));
            assert_eq!(
                palette::palette(theme.id()).is_light,
                mode == Mode::Light,
                "{} must be painted by a {} palette",
                theme.label(),
                mode.label()
            );
        }
    }
    let mut ids: Vec<u8> = Theme::ALL.iter().map(|theme| theme.id()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), Theme::ALL.len(), "ids are distinct");
    assert!(ids.iter().all(|&id| id <= palette::BUILT_IN_LAST));
}

#[test]
fn unknown_ids_and_values_fall_back_to_dark() {
    assert_eq!(Theme::from_id(10), Theme::DARK);
    assert_eq!(Theme::from_id(255), Theme::DARK);
    assert_eq!(Theme::from_value("mauve"), None);
    assert_eq!(Theme::default(), Theme::DARK);
}

#[test]
fn read_and_write_speak_the_canonical_pref() {
    let mut store = store_with_theme();
    assert_eq!(Theme::read(&store), Theme::DARK, "schema default");
    Family::Deep.dark().write(&mut store);
    assert_eq!(Theme::read(&store), Family::Deep.dark());
}

#[test]
fn read_on_a_schema_without_the_pref_is_dark_not_a_panic() {
    let store = Store::ephemeral(PrefSchema {
        app: "theme-tests",
        prefs: vec![],
    });
    assert_eq!(Theme::read(&store), Theme::DARK);
}

#[test]
fn the_canonical_pref_is_uniform() {
    // What the Settings app renders against: same key, group, spellings, and
    // default in every app that embeds this — asserted here so a drift is a
    // kit test failure, not a fleet inconsistency discovered in the UI.
    let pref = theme_pref();
    assert_eq!(pref.key, THEME_KEY);
    assert_eq!(pref.group, "Appearance");
    assert_eq!(pref.label, "Theme");
    assert_eq!(pref.default, PrefValue::Str("fleet".to_owned()));
    let PrefKind::Choice { options } = &pref.kind else {
        panic!("theme is a Choice");
    };
    // Theme files the user tests write run in this process too; their slugs start "test-".
    let values: Vec<&str> = options
        .iter()
        .map(|o| o.value.as_str())
        .filter(|value| !value.starts_with("test-"))
        .collect();
    assert_eq!(
        values,
        [
            "fleet",
            "graphite-light",
            "graphite-dark",
            "deep-light",
            "deep-dark",
            "forest-light",
            "forest-dark",
            "rose-light",
            "rose-dark",
            "cosmic-light",
            "cosmic-dark",
            "dark",
            "light",
            "deep",
            "forest"
        ]
    );
    // The fleet store's own pref cannot defer to itself: the themes, Dark.
    let end = fleet_theme_pref();
    assert_eq!(end.key, THEME_KEY);
    assert_eq!(end.default, PrefValue::Str("graphite-dark".to_owned()));
    let PrefKind::Choice { options } = &end.kind else {
        panic!("fleet theme is a Choice");
    };
    // Theme files the user tests write run in this process too; their slugs start "test-".
    let values: Vec<&str> = options
        .iter()
        .map(|o| o.value.as_str())
        .filter(|value| !value.starts_with("test-"))
        .collect();
    assert_eq!(
        values.len(),
        Theme::ALL.len() + 4,
        "every look, then the legacy values"
    );
    assert_eq!(values[0], "graphite-light");
}

#[test]
fn resolve_follows_the_fleet_and_ignores_an_app_level_value() {
    let mut app = Store::ephemeral(PrefSchema {
        app: "app",
        prefs: vec![theme_pref()],
    });
    let mut fleet = Store::ephemeral(fleet_schema());
    assert_eq!(Theme::resolve(&app, &fleet), Theme::DARK);
    Theme::LIGHT.write(&mut fleet);
    assert_eq!(Theme::resolve(&app, &fleet), Theme::LIGHT);
    // An app-level value left over from when apps had their own pickers.
    Family::Deep.dark().write(&mut app);
    assert_eq!(Theme::resolve(&app, &fleet), Theme::LIGHT);
}

// --- open_fleet_store: touches the real process environment, exactly like `config_dir`, so
// it is tested the same way `config_dir`'s wiring is (see prefs_tests.rs's
// `config_dir_reads_each_variable_into_its_own_slot`): re-execute the test binary as a child
// with a controlled, scratch `RASAT_CONFIG_DIR`, let the child's `open_fleet_store()` do its
// real filesystem writes, then inspect what actually landed on disk from the parent. No
// `std::env::set_var` anywhere (the crate denies `unsafe`), and no assertion depends on the
// real machine's HOME or XDG_CONFIG_HOME.
const FLEET_STORE_PROBE: &str = "KIT_THEME_OPEN_FLEET_STORE_PROBE";

#[test]
fn open_fleet_store_opens_the_reserved_fleet_directory_with_the_fleet_schema() {
    if std::env::var_os(FLEET_STORE_PROBE).is_some() {
        // Child half: just call it. Its side effects (settings.toml,
        // settings.schema.toml under the scratch RASAT_CONFIG_DIR the parent set) are what
        // the parent inspects; nothing needs to come back over stdout.
        let _ = open_fleet_store();
        std::process::exit(0);
    }

    let exe = std::env::current_exe().expect("a test binary knows its own path");
    let config_root = std::env::temp_dir().join(format!(
        "kit-theme-fleet-store-test-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&config_root);

    let module = module_path!()
        .split_once("::")
        .map_or(module_path!(), |(_crate, rest)| rest);
    let status = std::process::Command::new(&exe)
        .arg(format!(
            "{module}::open_fleet_store_opens_the_reserved_fleet_directory_with_the_fleet_schema"
        ))
        .arg("--exact")
        .arg("--nocapture")
        .env(FLEET_STORE_PROBE, "1")
        .env(crate::app::prefs::CONFIG_DIR_ENV, &config_root)
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("HOME")
        .status()
        .expect("the probe child must run");
    assert!(status.success(), "the child process must run cleanly");

    // Must land at <config_root>/_fleet/, not <config_root> itself and not some per-app
    // directory that would leave an app silently believing it joined the fleet.
    let fleet_dir = config_root.join(FLEET_APP);
    let values_path = fleet_dir.join("settings.toml");
    let schema_path = fleet_dir.join("settings.schema.toml");
    assert!(
        values_path.is_file(),
        "open_fleet_store must create <config_dir>/_fleet/settings.toml, found: {:?}",
        std::fs::read_dir(&config_root).map(|entries| entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .collect::<Vec<_>>())
    );
    assert!(schema_path.is_file());

    let values_text = std::fs::read_to_string(&values_path).unwrap();
    assert!(
        values_text.contains("theme = \"graphite-dark\""),
        "the fleet store's OWN default must be Dark (fleet_theme_pref), not the app-level \
         sentinel default; got: {values_text:?}"
    );

    let schema_text = std::fs::read_to_string(&schema_path).unwrap();
    assert!(
        !schema_text.contains("\"fleet\""),
        "the fleet store must be opened with fleet_theme_pref (three themes only) — offering \
         itself the 'fleet' deferral sentinel would mean it can defer to itself; got: \
         {schema_text:?}"
    );
    for value in ["\"dark\"", "\"light\"", "\"deep\""] {
        assert!(
            schema_text.contains(value),
            "fleet schema must list every theme; missing {value} in {schema_text:?}"
        );
    }

    let _ = std::fs::remove_dir_all(&config_root);
}

#[cfg(feature = "egui")]
#[test]
fn apply_moves_both_halves_of_the_contract() {
    // The palette global AND egui's visuals — desynchronizing them was the bug
    // class the per-app `apply_theme` pair existed to prevent.
    let ctx = egui::Context::default();
    Theme::LIGHT.apply(&ctx);
    assert_eq!(palette::current_theme(), 1);
    assert!(!ctx.style().visuals.dark_mode);
    Family::Deep.dark().apply(&ctx);
    assert_eq!(palette::current_theme(), 2);
    assert!(ctx.style().visuals.dark_mode);
}
