use super::*;
use crate::app::prefs::{PrefSchema, Store};
use crate::design::theme::{fleet_schema, Family, Theme, THEME_KEY};

/// Write a theme file into the tests' shared folder and reload. Every slug here
/// starts "test-" and is used by one test only: the registry is process-wide.
fn install(slug: &str, name: &str) -> ThemeFile {
    let file = ThemeFile {
        slug: slug.to_owned(),
        name: name.to_owned(),
        light: Palette {
            bg: Color32::from_rgb(0xff, 0xf8, 0xe7),
            ..palette::LIGHT
        },
        dark: Palette {
            bg: Color32::from_rgb(0x00, 0x07, 0x18),
            ..palette::DARK
        },
    };
    file.save().expect("the test folder is writable");
    file
}

#[test]
fn a_saved_file_parses_back_to_the_same_theme() {
    let file = ThemeFile {
        slug: "test-round-trip".to_owned(),
        name: "Round Trip".to_owned(),
        light: palette::COSMIC_LIGHT,
        dark: palette::COSMIC,
    };
    assert_eq!(parse(&file.slug, &file.to_toml()), Some(file));
}

#[test]
fn a_token_left_out_takes_graphites_value() {
    let file = parse(
        "test-sparse",
        "name = \"Sparse\"\n[dark]\nbg = \"#102030\"\n",
    )
    .unwrap();
    assert_eq!(file.dark.bg, Color32::from_rgb(0x10, 0x20, 0x30));
    assert_eq!(file.dark.fg, palette::DARK.fg);
    assert_eq!(file.light, palette::LIGHT);
    assert!(file.light.is_light && !file.dark.is_light);
}

#[test]
fn malformed_files_are_refused() {
    let ok = "name = \"A\"\n[light]\nbg = \"#ffffff\"\n";
    assert!(parse("test-ok", ok).is_some());
    for (slug, text) in [
        ("test-ok", "[light]\nbg = \"#ffffff\"\n"), // no name
        ("test-ok", "name = \"A\"\n[light]\nbg = \"#fffff\"\n"), // short hex
        (
            "test-ok",
            "name = \"A\"\n[light]\nbackground = \"#ffffff\"\n",
        ), // unknown token
        ("test-ok", "name = \"A\"\n[sepia]\nbg = \"#ffffff\"\n"), // unknown section
        ("test-ok", "name = \"A\"\nbg = \"#ffffff\"\n"), // token outside a section
        ("Test", ok),                               // bad slug
        ("test-dark", ok),                          // ends in a mode
    ] {
        assert!(parse(slug, text).is_none(), "{slug}: {text}");
    }
}

#[test]
fn slugs_come_from_names() {
    assert_eq!(slug_for("Cosmic Latte"), "cosmic-latte");
    assert_eq!(slug_for("  Über--Blue! "), "ber-blue");
    assert_eq!(slug_for("???"), "theme");
    assert!(valid_slug("cosmic-latte"));
    assert!(!valid_slug("cosmic-light"));
    assert!(!valid_slug("-x"));
}

#[test]
fn a_loaded_file_is_a_family_with_ids_values_and_palettes() {
    install("test-loaded", "Loaded");
    let theme = Theme::from_value("test-loaded-dark").expect("the file is loaded");
    let Family::User(_) = theme.family else {
        panic!("a file's family is a user family");
    };
    assert_eq!(theme.mode, Mode::Dark);
    assert_eq!(theme.label(), "Loaded Dark");
    assert_eq!(theme.value(), "test-loaded-dark");
    assert!(theme.id() >= USER_FIRST);
    assert_eq!(Theme::from_id(theme.id()), theme);
    let dark = palette::palette(theme.id());
    assert_eq!(dark.bg, Color32::from_rgb(0x00, 0x07, 0x18));
    assert!(!dark.is_light);
    let light = palette::palette(theme.with_mode(Mode::Light).id());
    assert_eq!(light.bg, Color32::from_rgb(0xff, 0xf8, 0xe7));
    assert!(light.is_light);
    assert!(Family::all().contains(&theme.family));
    assert!(Theme::all().contains(&theme));
    assert_eq!(file_of(theme.family).unwrap().name, "Loaded");
}

#[test]
fn an_edited_file_changes_the_palette_under_the_same_id() {
    let mut file = install("test-edited", "Edited");
    let theme = Theme::from_value("test-edited-light").unwrap();
    file.light.accent = Color32::from_rgb(1, 2, 3);
    file.save().unwrap();
    assert_eq!(Theme::from_value("test-edited-light"), Some(theme));
    assert_eq!(
        palette::palette(theme.id()).accent,
        Color32::from_rgb(1, 2, 3)
    );
}

#[test]
fn a_deleted_file_is_no_longer_offered_but_still_paints() {
    install("test-deleted", "Deleted");
    let theme = Theme::from_value("test-deleted-dark").unwrap();
    delete("test-deleted").unwrap();
    assert!(!Family::all().contains(&theme.family));
    assert_eq!(
        palette::palette(theme.id()).bg,
        Color32::from_rgb(0x00, 0x07, 0x18)
    );
}

#[test]
fn a_file_saved_after_the_store_opened_is_still_chosen() {
    // The store's options were fixed before the file existed, so it keeps the value
    // without recognising it; the theme reads it and rescans the folder.
    let mut fleet = Store::ephemeral(fleet_schema());
    let schema: &PrefSchema = fleet.schema();
    assert!(schema.prefs.iter().any(|pref| pref.key == THEME_KEY));
    // Written as another process would: straight into the folder, no reload.
    ThemeFile {
        slug: "test-late".to_owned(),
        name: "Late".to_owned(),
        light: palette::LIGHT,
        dark: palette::COSMIC,
    }
    .save_in(&themes_dir())
    .unwrap();
    fleet.set_choice(THEME_KEY, "test-late-dark");
    let theme = Theme::read(&fleet);
    assert_eq!(theme.value(), "test-late-dark");
    assert_eq!(palette::palette(theme.id()).bg, palette::COSMIC.bg);
}

#[test]
fn a_file_cannot_take_a_built_in_name() {
    let shadow = install("test-shadow", "Shadow");
    ThemeFile {
        slug: "graphite".to_owned(),
        name: "Fake Graphite".to_owned(),
        light: palette::LIGHT,
        dark: palette::DARK,
    }
    .save()
    .unwrap();
    assert_eq!(Theme::from_value("graphite-dark"), Some(Theme::DARK));
    assert!(Family::all()
        .iter()
        .all(|family| family.label() != "Fake Graphite"));
    let _ = std::fs::remove_file(themes_dir().join("graphite.toml"));
    assert!(Family::all()
        .iter()
        .any(|family| family.label() == shadow.name));
}

#[test]
fn every_built_in_palette_passes_the_checks() {
    for theme in Theme::ALL {
        let found = faults(palette::palette(theme.id()));
        assert!(found.is_empty(), "{}: {found:#?}", theme.label());
    }
}

#[test]
fn an_unreadable_palette_has_faults() {
    let grey = Palette {
        fg_faint: palette::DARK.panel,
        ..palette::DARK
    };
    let found = faults(&grey);
    assert!(found
        .iter()
        .any(|fault| fault.ink == "fg_faint" && fault.ground == "panel"));
}

#[test]
fn a_draft_paints_under_its_own_ids() {
    let dark = Palette {
        bg: Color32::from_rgb(9, 8, 7),
        ..palette::DARK
    };
    set_draft(&dark, &palette::COSMIC_LIGHT);
    assert_eq!(palette::palette(DRAFT_DARK).bg, Color32::from_rgb(9, 8, 7));
    assert_eq!(palette::palette(DRAFT_LIGHT).bg, palette::COSMIC_LIGHT.bg);
    assert!(palette::palette(DRAFT_LIGHT).is_light);
}
