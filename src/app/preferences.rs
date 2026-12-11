//! Shared appearance and interface language. App values can override Mosaic's
//! defaults; all stores use the same schema and settings root.
use super::prefs::{self, ChoiceOption, PrefDef, PrefKind, PrefValue, Store};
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
        &app_dir
            .parent()
            .unwrap_or(app_dir)
            .join(crate::design::theme::FLEET_APP),
        crate::design::theme::fleet_schema(),
    )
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
