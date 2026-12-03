//! Fleet-owned title-bar preferences shared by every Kit app.

use crate::app::prefs::{PrefDef, PrefKind, PrefValue, Store};

/// Whether the app's name is painted beside its mark. The native window title
/// remains the app name regardless; this controls only Kit's in-window chrome.
pub const SHOW_APP_NAME_KEY: &str = "show_app_name";

#[must_use]
pub fn show_app_name_pref() -> PrefDef {
    PrefDef {
        key: SHOW_APP_NAME_KEY,
        label: "Show app names in title bars",
        group: "Title bars",
        kind: PrefKind::Bool,
        default: PrefValue::Bool(false),
    }
}

#[must_use]
pub fn show_app_name(store: &Store) -> bool {
    store.get_bool(SHOW_APP_NAME_KEY)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::prefs::PrefSchema;

    #[test]
    fn app_names_are_hidden_by_default_and_can_be_enabled() {
        let mut store = Store::ephemeral(PrefSchema {
            app: "_fleet",
            prefs: vec![show_app_name_pref()],
        });
        assert!(!show_app_name(&store));
        store.set_bool(SHOW_APP_NAME_KEY, true);
        assert!(show_app_name(&store));
    }
}
