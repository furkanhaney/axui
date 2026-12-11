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
