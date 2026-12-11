//! C2: the named theme — the top half of the settings contract every app was
//! hand-writing for itself.
//!
//! C1 (`prefs.rs`) absorbed the settings *engine* and deliberately left "no named
//! `Theme` type" as a recorded gap: viewer's memo flagged the enum↔palette-index
//! mapping as "a seam that will recur", and it did — measured on 2026-08-31, the
//! glue this module absorbs existed **three to five times** across the apps:
//!
//! - the `Theme` enum with its double mapping (palette `u8` id ↔ prefs string),
//!   verbatim in viewer, reader, and text;
//! - the `set_current_theme` + `set_visuals` pair (`apply_theme`), split across
//!   nine app-side files — a contract where forgetting one half is a real bug
//!   (the palette reads one global, egui paints from another);
//! - the ~1s poll throttle around [`Store::poll`], five copies (now
//!   [`Store::poll_throttled`], absorbed in the same change);
//! - the theme `PrefDef` itself, declared per-app with the same key, group,
//!   options, and default.
//!
//! The last one matters most to the **Settings app**: it renders every sibling's
//! schema generically, so the theme pref being *canonical* — same `"theme"` key,
//! same `"Appearance"` group, same option strings, same Dark default, everywhere —
//! is what lets one settings surface treat theme uniformly across the fleet
//! instead of pattern-matching per app. Apps embed [`theme_pref`] in their schema
//! and the uniformity is by construction, not by convention.
//!
//! What this module deliberately does NOT own: reader's `System` variant
//! (follow-the-OS) at the PREF level. One consumer has it; per the absorption
//! rule (repetition proves generality, prediction does not) it stays reader's
//! until a second app wants it. The *detection* half already lives in the kit —
//! `palette::os_theme` (windowing layer, then XDG portal) and
//! `palette::SystemThemes` (a host's light/dark pair) — so when a second app
//! does want it, the shape is a system-or-fixed pref on top of this type
//! resolving through that machinery, not a fourth palette id: `System` is a
//! resolution policy, not a palette.

use crate::app::prefs::{ChoiceOption, PrefDef, PrefKind, PrefValue, Store};
use crate::design::palette;

/// The canonical key the theme pref is stored under — what [`theme_pref`]
/// declares and [`Theme::read`]/[`Theme::write`] address.
pub const THEME_KEY: &str = "theme";

/// The kit's three themes, named. `palette` addresses them by `u8` id
/// (0 = Dark, 1 = Light, 2 = Deep) and the prefs store holds a lowercase string;
/// this type owns both mappings, which every app previously carried itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Dark,
    Light,
    Deep,
}

impl Theme {
    pub const ALL: [Self; 3] = [Self::Dark, Self::Light, Self::Deep];

    /// The palette index `palette::set_current_theme`/`palette::visuals` speak.
    #[must_use]
    pub fn id(self) -> u8 {
        match self {
            Self::Dark => 0,
            Self::Light => 1,
            Self::Deep => 2,
        }
    }

    /// Any id outside 0..=2 falls back to Dark — the same last-resort rule every
    /// app applied, and the same one `palette::palette` itself applies to an
    /// unknown index.
    #[must_use]
    pub fn from_id(id: u8) -> Self {
        match id {
            1 => Self::Light,
            2 => Self::Deep,
            _ => Self::Dark,
        }
    }

    /// The human name a chip or a settings row shows.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::Deep => "Deep",
        }
    }

    /// The string this theme is stored and round-tripped as in the `Choice` pref.
    /// Matches the spelling viewer's wave-1 file already used, so a migrated
    /// install and a fresh one read identically.
    #[must_use]
    pub fn value(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
            Self::Deep => "deep",
        }
    }

    /// The inverse of [`Theme::value`]. `None` for anything not among the three —
    /// callers fall back to [`Theme::default`], the same rule the store's own
    /// load path applies to an out-of-list `Choice` value.
    #[must_use]
    pub fn from_value(value: &str) -> Option<Self> {
        match value {
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            "deep" => Some(Self::Deep),
            _ => None,
        }
    }

    /// The current theme from a store's canonical pref — Dark when the schema
    /// carries no [`theme_pref`] at all (an unknown key reads as `""`).
    #[must_use]
    pub fn read(store: &Store) -> Self {
        Self::from_value(store.get_choice(THEME_KEY)).unwrap_or_default()
    }

    /// Persist this theme to the store's canonical pref. All of the store's
    /// rules apply: atomic write, no-op when unchanged, ignored if the schema
    /// does not declare the key.
    pub fn write(self, store: &mut Store) {
        store.set_choice(THEME_KEY, self.value());
    }

    /// `set_current_theme` + `set_visuals`, in one call — the pair every app kept
    /// splitting across two lines (and could desynchronize: the kit's components
    /// read the palette global, egui's own widgets paint from the context's
    /// visuals; only together do they change theme).
    pub fn apply(self, ctx: &egui::Context) {
        palette::set_current_theme(self.id());
        ctx.set_visuals(palette::visuals(self.id()));
    }
}

/// The value an app-level theme pref stores to mean "follow the fleet" — not a
/// fourth theme but a resolution policy, exactly as reader's `System` variant
/// was ruled to be. [`Theme::from_value`] deliberately does not know it;
/// [`Theme::resolve`] is where it means something.
pub const FLEET_VALUE: &str = "fleet";

/// The reserved directory name of the fleet store under the shared config root
/// (C4, owner ruling 2026-08-30): `<config_root>/_fleet/settings.toml` holds
/// the person-level defaults every app resolves through. The underscore keeps
/// it sorting apart from real app ids and is what the Settings app keys its
/// display name off.
pub const FLEET_APP: &str = "_fleet";

/// The canonical theme pref, for an app to embed in its `PrefSchema`: key
/// [`THEME_KEY`], label "Theme", group "Appearance", "Fleet default" plus the
/// three themes as options, Fleet default as the default. One definition, so
/// every app's settings file and schema dump carry an *identical* theme entry —
/// the uniformity the Settings app renders against. An app resolves the stored
/// value with [`Theme::resolve`] against [`open_fleet_store`]'s store; a value
/// predating C4 (a bare "dark"/"light"/"deep") reads as an explicit app-local
/// choice, which is exactly what it was.
#[must_use]
pub fn theme_pref() -> PrefDef {
    PrefDef {
        key: THEME_KEY,
        label: "Theme",
        group: "Appearance",
        kind: PrefKind::Choice {
            options: std::iter::once(ChoiceOption::new(FLEET_VALUE, "Follow Mosaic"))
                .chain(
                    Theme::ALL
                        .iter()
                        .map(|theme| ChoiceOption::new(theme.value(), theme.label())),
                )
                .collect(),
        },
        default: PrefValue::Str(FLEET_VALUE.to_string()),
    }
}

/// The theme pref as the FLEET store itself declares it: the three themes only,
/// Dark default — the end of the resolution chain cannot itself defer.
#[must_use]
pub fn fleet_theme_pref() -> PrefDef {
    PrefDef {
        key: THEME_KEY,
        label: "Theme",
        group: "Appearance",
        kind: PrefKind::Choice {
            options: Theme::ALL
                .iter()
                .map(|theme| ChoiceOption::new(theme.value(), theme.label()))
                .collect(),
        },
        default: PrefValue::Str(Theme::default().value().to_string()),
    }
}

/// The fleet store's whole schema. Language, scale, and telemetry join here as
/// they move up (C4's table), not before an app actually resolves them.
#[must_use]
pub fn fleet_schema() -> crate::app::prefs::PrefSchema {
    crate::app::prefs::PrefSchema {
        app: FLEET_APP,
        prefs: vec![
            fleet_theme_pref(),
            crate::app::preferences::fleet_language_pref(),
            crate::components::chrome::show_app_name_pref(),
        ],
    }
}

/// The fleet store, at `<config_root>/_fleet/settings.toml`. Opening it also
/// publishes the fleet schema, which is how the Settings app discovers the
/// fleet page with no special machinery.
#[must_use]
pub fn open_fleet_store() -> Store {
    Store::open(&crate::app::prefs::config_dir(FLEET_APP), fleet_schema())
}

impl Theme {
    /// C4's whole resolution rule: an explicit app-local value wins, anything
    /// else (the [`FLEET_VALUE`] sentinel, a missing pref, garbage) falls to
    /// the fleet store's value, whose own fallback is Dark. Poll BOTH stores;
    /// an edit to either changes this answer.
    #[must_use]
    pub fn resolve(app: &Store, fleet: &Store) -> Self {
        match Self::from_value(app.get_choice(THEME_KEY)) {
            Some(explicit) => explicit,
            None => Self::read(fleet),
        }
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod theme_tests;
