//! Shared appearance and interface language. App values can override Mosaic's
//! defaults; all stores use the same schema and settings root.
use super::prefs::{self, ChoiceOption, PrefDef, PrefKind, PrefSchema, PrefValue, Store};
use crate::design::theme::{self, Theme};
use crate::text::strings::Lang;
use std::path::Path;

pub const LANGUAGE_KEY: &str = "language";

pub fn language_pref() -> PrefDef {
    let mut pref = fleet_language_pref();
    if let PrefKind::Choice { options } = &mut pref.kind {
        options.insert(0, ChoiceOption::new("fleet", "Follow Mosaic"));
    }
    pref.default = PrefValue::Str("fleet".to_owned());
    pref
}

pub fn fleet_language_pref() -> PrefDef {
    PrefDef {
        key: LANGUAGE_KEY,
        label: "Language",
        group: "Language",
        kind: PrefKind::Choice {
            options: Lang::ALL
                .iter()
                .map(|lang| ChoiceOption::new(lang.tag(), lang.endonym()))
                .collect(),
        },
        default: PrefValue::Str(Lang::from_environment().tag().to_owned()),
    }
}

pub fn language(store: &Store) -> Option<Lang> {
    Lang::parse(store.get_choice(LANGUAGE_KEY))
}

pub fn fleet_for(app_dir: &Path) -> Store {
    Store::open(
        &app_dir.parent().unwrap_or(app_dir).join(theme::FLEET_APP),
        theme::fleet_schema(),
    )
}

/// An app's own preferences beside the ones every app shares, for an app that
/// follows the theme and the language chosen in Settings.
pub struct Preferences {
    /// What the app's schema declares.
    pub own: Store,
    /// Mosaic's, which the app only reads.
    pub shared: Store,
}

impl Preferences {
    /// The ones on this machine, in the folder named by `schema.app`.
    #[must_use]
    pub fn load(schema: PrefSchema) -> Self {
        Self::open(&prefs::config_dir(schema.app), schema)
    }

    /// The ones in `dir`, with the shared ones beside it.
    #[must_use]
    pub fn open(dir: &Path, schema: PrefSchema) -> Self {
        Self {
            own: Store::open(dir, schema),
            shared: fleet_for(dir),
        }
    }

    /// Defaults kept only in memory, for tests and screenshots.
    #[must_use]
    pub fn ephemeral(schema: PrefSchema) -> Self {
        Self {
            own: Store::ephemeral(schema),
            shared: Store::ephemeral(theme::fleet_schema()),
        }
    }

    #[must_use]
    pub fn theme(&self) -> Theme {
        Theme::resolve(&self.own, &self.shared)
    }

    /// The app's own language, or `None` when it follows Mosaic's.
    #[must_use]
    pub fn language(&self) -> Option<Lang> {
        language(&self.own)
    }

    /// Read both again now: another app may have changed them.
    pub fn refresh(&mut self) {
        self.own.poll();
        self.shared.poll();
    }

    /// [`Self::refresh`], for calling every frame: it looks at the files only
    /// now and then.
    pub fn poll(&mut self) {
        self.own.poll_throttled(prefs::POLL_INTERVAL);
        self.shared.poll_throttled(prefs::POLL_INTERVAL);
    }
}

pub fn config_root() -> std::path::PathBuf {
    prefs::config_dir("")
}

/// The key [`vsync_pref`] stores under.
pub const VSYNC_KEY: &str = "vsync";

/// Wait for the display before showing a frame (on by default). An app that
/// declares this pref in its schema gets it applied by [`crate::app::runtime::run`]
/// when its window opens, so a change takes effect at the next start. Inside a
/// host such as Mosaic the host's window decides.
#[must_use]
pub fn vsync_pref() -> PrefDef {
    PrefDef {
        key: VSYNC_KEY,
        label: "VSync (after restart)",
        group: "Display",
        kind: PrefKind::Bool,
        default: PrefValue::Bool(true),
    }
}

/// The vsync choice a launch should use: the app's saved [`vsync_pref`] when its
/// schema declares one, otherwise on. A harness run never reads saved prefs.
#[must_use]
pub fn launch_vsync(
    schema: Option<fn() -> crate::app::prefs::PrefSchema>,
    is_harness: bool,
) -> bool {
    let Some(schema) = schema.map(|make| make()) else {
        return true;
    };
    if is_harness || !schema.prefs.iter().any(|p| p.key == VSYNC_KEY) {
        return true;
    }
    let dir = crate::app::prefs::config_dir(schema.app);
    Store::open(&dir, schema).get_bool(VSYNC_KEY)
}

#[cfg(test)]
mod vsync_tests {
    use super::*;
    use crate::app::prefs::PrefSchema;

    fn with_vsync() -> PrefSchema {
        PrefSchema {
            app: "axui-vsync-test",
            prefs: vec![vsync_pref()],
        }
    }

    fn without() -> PrefSchema {
        PrefSchema {
            app: "axui-vsync-test",
            prefs: vec![],
        }
    }

    #[test]
    fn vsync_is_on_unless_an_app_declares_it_and_saves_it_off() {
        assert!(launch_vsync(None, false));
        assert!(launch_vsync(Some(without), false));
        // A harness run ignores whatever a profile saved.
        assert!(launch_vsync(Some(with_vsync), true));
        let mut store = Store::ephemeral(with_vsync());
        assert!(store.get_bool(VSYNC_KEY), "the default is on");
        store.set_bool(VSYNC_KEY, false);
        assert!(!store.get_bool(VSYNC_KEY));
    }
}
