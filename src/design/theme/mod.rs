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

pub mod user;

/// The canonical key the theme pref is stored under — what [`theme_pref`]
/// declares and [`Theme::read`]/[`Theme::write`] address.
pub const THEME_KEY: &str = "theme";

/// A theme's character: its hues and mood. Each family has a light and a
/// dark version; [`Mode`] picks between them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Family {
    /// Neutral grays: the standard, expected look.
    #[default]
    Graphite,
    /// Blue-green, the website's look.
    Deep,
    /// Moss and sage: calm and muted.
    Forest,
    /// Raspberry and blush: lively, with some strength in it.
    Rose,
    /// Cosmic latte and its negative: the colour of starlight, and of the space between.
    Cosmic,
    /// A family read from a theme file (see [`user`]), by its index in load order.
    User(u8),
}

impl Family {
    /// The built-in families. [`Family::all`] adds those from theme files.
    pub const ALL: [Self; 5] = [
        Self::Graphite,
        Self::Deep,
        Self::Forest,
        Self::Rose,
        Self::Cosmic,
    ];

    /// Every family a picker offers: the built-ins, then theme files' by name.
    #[must_use]
    pub fn all() -> Vec<Self> {
        Self::ALL
            .into_iter()
            .chain(user::families().into_iter().map(Self::User))
            .collect()
    }

    /// Whether this family is one of the compiled-in ones.
    #[must_use]
    pub const fn is_builtin(self) -> bool {
        !matches!(self, Self::User(_))
    }

    /// The name a card or a menu shows.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::User(index) => user::name(index),
            Self::Graphite => "Graphite",
            Self::Deep => "Deep",
            Self::Forest => "Forest",
            Self::Rose => "Rose",
            Self::Cosmic => "Cosmic",
        }
    }

    /// The lowercase name stored values are built from.
    #[must_use]
    pub fn value(self) -> &'static str {
        match self {
            Self::User(index) => user::slug(index),
            Self::Graphite => "graphite",
            Self::Deep => "deep",
            Self::Forest => "forest",
            Self::Rose => "rose",
            Self::Cosmic => "cosmic",
        }
    }

    #[must_use]
    pub const fn dark(self) -> Theme {
        Theme::new(self, Mode::Dark)
    }

    #[must_use]
    pub const fn light(self) -> Theme {
        Theme::new(self, Mode::Light)
    }
}

/// Light (dark ink on a light ground) or Dark (light ink on a dark ground).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mode {
    #[default]
    Dark,
    Light,
}

impl Mode {
    pub const ALL: [Self; 2] = [Self::Light, Self::Dark];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }

    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
}

/// One concrete look: a [`Family`] in a [`Mode`]. `palette` addresses each by a
/// `u8` id and the prefs store holds a string such as `"forest-light"`; this
/// type owns both mappings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Theme {
    pub family: Family,
    pub mode: Mode,
}

/// Stored values from before themes had modes, and the look each one meant.
const LEGACY_VALUES: [(&str, Theme); 4] = [
    ("dark", Theme::DARK),
    ("light", Theme::LIGHT),
    ("deep", Family::Deep.dark()),
    ("forest", Family::Forest.dark()),
];

impl Theme {
    /// Graphite, dark: the default.
    pub const DARK: Self = Family::Graphite.dark();
    /// Graphite, light.
    pub const LIGHT: Self = Family::Graphite.light();

    /// Every built-in look, family by family, light before dark.
    pub const ALL: [Self; 10] = [
        Family::Graphite.light(),
        Family::Graphite.dark(),
        Family::Deep.light(),
        Family::Deep.dark(),
        Family::Forest.light(),
        Family::Forest.dark(),
        Family::Rose.light(),
        Family::Rose.dark(),
        Family::Cosmic.light(),
        Family::Cosmic.dark(),
    ];

    /// Every look a picker offers: the built-ins, then theme files'.
    #[must_use]
    pub fn all() -> Vec<Self> {
        Family::all()
            .into_iter()
            .flat_map(|family| Mode::ALL.map(|mode| Self::new(family, mode)))
            .collect()
    }

    #[must_use]
    pub const fn new(family: Family, mode: Mode) -> Self {
        Self { family, mode }
    }

    /// The same family in another mode.
    #[must_use]
    pub const fn with_mode(self, mode: Mode) -> Self {
        Self::new(self.family, mode)
    }

    /// Another family, keeping the mode.
    #[must_use]
    pub const fn with_family(self, family: Family) -> Self {
        Self::new(family, self.mode)
    }

    /// The palette id `palette::set_current_theme`/`palette::visuals` speak.
    /// Graphite keeps 0 and 1, Deep dark 2 and Forest dark 3, as before modes.
    #[must_use]
    pub const fn id(self) -> u8 {
        match (self.family, self.mode) {
            (Family::Graphite, Mode::Dark) => 0,
            (Family::Graphite, Mode::Light) => 1,
            (Family::Deep, Mode::Dark) => 2,
            (Family::Forest, Mode::Dark) => 3,
            (Family::Deep, Mode::Light) => 4,
            (Family::Forest, Mode::Light) => 5,
            (Family::Rose, Mode::Dark) => 6,
            (Family::Rose, Mode::Light) => 7,
            (Family::Cosmic, Mode::Dark) => 8,
            (Family::Cosmic, Mode::Light) => 9,
            (Family::User(index), Mode::Dark) => user::USER_FIRST + index * 2,
            (Family::User(index), Mode::Light) => user::USER_FIRST + index * 2 + 1,
        }
    }

    /// The inverse of [`Theme::id`]; any other id falls back to Graphite dark,
    /// the same rule `palette::palette` applies to an unknown index.
    #[must_use]
    pub fn from_id(id: u8) -> Self {
        if let Some(offset) = id.checked_sub(user::USER_FIRST) {
            if !user::exists(offset / 2) {
                return Self::default();
            }
            let mode = if offset % 2 == 0 {
                Mode::Dark
            } else {
                Mode::Light
            };
            return Self::new(Family::User(offset / 2), mode);
        }
        Self::ALL
            .into_iter()
            .find(|theme| theme.id() == id)
            .unwrap_or_default()
    }

    /// The human name a menu shows, such as "Forest Light".
    #[must_use]
    pub fn label(self) -> &'static str {
        match (self.family, self.mode) {
            (Family::User(index), mode) => user::label(index, mode),
            (Family::Graphite, Mode::Dark) => "Graphite Dark",
            (Family::Graphite, Mode::Light) => "Graphite Light",
            (Family::Deep, Mode::Dark) => "Deep Dark",
            (Family::Deep, Mode::Light) => "Deep Light",
            (Family::Forest, Mode::Dark) => "Forest Dark",
            (Family::Forest, Mode::Light) => "Forest Light",
            (Family::Rose, Mode::Dark) => "Rose Dark",
            (Family::Rose, Mode::Light) => "Rose Light",
            (Family::Cosmic, Mode::Dark) => "Cosmic Dark",
            (Family::Cosmic, Mode::Light) => "Cosmic Light",
        }
    }

    /// The string this look is stored as: family and mode, such as "rose-dark".
    #[must_use]
    pub fn value(self) -> &'static str {
        match (self.family, self.mode) {
            (Family::User(index), mode) => user::value(index, mode),
            (Family::Graphite, Mode::Dark) => "graphite-dark",
            (Family::Graphite, Mode::Light) => "graphite-light",
            (Family::Deep, Mode::Dark) => "deep-dark",
            (Family::Deep, Mode::Light) => "deep-light",
            (Family::Forest, Mode::Dark) => "forest-dark",
            (Family::Forest, Mode::Light) => "forest-light",
            (Family::Rose, Mode::Dark) => "rose-dark",
            (Family::Rose, Mode::Light) => "rose-light",
            (Family::Cosmic, Mode::Dark) => "cosmic-dark",
            (Family::Cosmic, Mode::Light) => "cosmic-light",
        }
    }

    /// The inverse of [`Theme::value`], also accepting the values stored before
    /// themes had modes ("dark", "light", "deep", "forest"). `None` for anything
    /// else; callers fall back to [`Theme::default`].
    ///
    /// A value naming no built-in is looked up among the theme files, and on a miss the
    /// folder is rescanned once, so a theme saved since this process started is found.
    #[must_use]
    pub fn from_value(value: &str) -> Option<Self> {
        Self::builtin_from_value(value).or_else(|| {
            user::find_or_reload(value).map(|(index, mode)| Self::new(Family::User(index), mode))
        })
    }

    /// [`Self::from_value`] among the built-ins and legacy values only.
    #[must_use]
    pub fn builtin_from_value(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|theme| theme.value() == value)
            .or_else(|| {
                LEGACY_VALUES
                    .iter()
                    .find(|(legacy, _)| *legacy == value)
                    .map(|(_, theme)| *theme)
            })
    }

    /// The current theme from a store's canonical pref — Graphite dark when the
    /// schema carries no [`theme_pref`] at all (an unknown key reads as `""`).
    #[must_use]
    pub fn read(store: &Store) -> Self {
        // `stored_choice`, not `get_choice`: a theme file made after this store opened is
        // not among its options, and the store keeps such a value rather than erasing it.
        Self::from_value(store.stored_choice(THEME_KEY))
            .or_else(|| Self::from_value(store.get_choice(THEME_KEY)))
            .unwrap_or_default()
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

/// The options a theme pref offers: every look, then the legacy values so a
/// settings file written before modes still loads (the store resets a value
/// that is not among the options).
fn theme_options() -> impl Iterator<Item = ChoiceOption> {
    Theme::all()
        .into_iter()
        .map(|theme| ChoiceOption::new(theme.value(), theme.label()))
        .chain(
            LEGACY_VALUES
                .iter()
                .map(|(value, theme)| ChoiceOption::new(*value, theme.label())),
        )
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
/// themes as options, Fleet default as the default. One definition, so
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
                .chain(theme_options())
                .collect(),
        },
        default: PrefValue::Str(FLEET_VALUE.to_string()),
    }
}

/// The theme pref as the FLEET store itself declares it: the themes only,
/// Dark default — the end of the resolution chain cannot itself defer.
#[must_use]
pub fn fleet_theme_pref() -> PrefDef {
    PrefDef {
        key: THEME_KEY,
        label: "Theme",
        group: "Appearance",
        kind: PrefKind::Choice {
            options: theme_options().collect(),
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
    /// The theme an app shows: the fleet's, always. Per-app themes were removed
    /// on 2026-12-12 (owner: "just debt at this point"), so an app-level value
    /// still sitting in an app's settings file is ignored. `app` stays in the
    /// signature so every caller keeps working; per-app themes may come back
    /// later, deliberately, and this is where they would be decided.
    #[must_use]
    pub fn resolve(_app: &Store, fleet: &Store) -> Self {
        Self::read(fleet)
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod theme_tests;
