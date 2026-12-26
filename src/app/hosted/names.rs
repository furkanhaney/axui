//! What a guest's saved values are called among its host's. Every kind of window
//! uses the same names, so an app finds its own in any of them.

/// Says that an app's values have its own names from now on.
pub(in crate::app) fn migration_key(app_id: &str) -> String {
    format!("rasat.hosted.migrated:{}:{app_id}", app_id.len())
}

/// A value's name among everyone's.
pub(in crate::app) fn storage_key(app_id: &str, key: &str) -> String {
    // Length-delimiting identity also isolates arbitrary keys containing colons.
    format!("rasat.hosted:{}:{app_id}{key}", app_id.len())
}
