//! What an app keeps between runs: one small file of names and values in the
//! app's data directory, beside the desktop's own.
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Default)]
pub struct Kept {
    /// None keeps nothing, for a harness run or a system without a home.
    path: Option<PathBuf>,
    pub values: BTreeMap<String, String>,
}

impl Kept {
    pub fn open(path: Option<PathBuf>) -> Self {
        let read = |path: &PathBuf| std::fs::read(path).ok();
        let values = path
            .as_ref()
            .and_then(read)
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self { path, values }
    }

    /// Writes `values` if they are new, whole or not at all.
    pub fn save(&mut self, values: BTreeMap<String, String>) -> std::io::Result<()> {
        if values == self.values {
            return Ok(());
        }
        self.values = values;
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let new = path.with_extension("new");
        std::fs::write(&new, serde_json::to_vec_pretty(&self.values)?)?;
        std::fs::rename(new, path)
    }
}

/// The file for an app, where the desktop's toolkit keeps its own.
pub fn path(app_id: &str) -> Option<PathBuf> {
    let set = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let root = set("XDG_DATA_HOME")
        .filter(|path| path.is_absolute())
        .or_else(|| set("HOME").map(|home| home.join(".local/share")))?;
    let folder = app_id.to_lowercase().replace(char::is_whitespace, "");
    Some(root.join(folder).join("own.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_outlive_the_window_and_a_bad_file_is_no_values() {
        let dir = std::env::temp_dir().join(format!("axui-own-{}", std::process::id()));
        let path = dir.join("deep/own.json");
        let mut kept = Kept::open(Some(path.clone()));
        assert!(kept.values.is_empty());
        let best = BTreeMap::from([("best".to_owned(), "7".to_owned())]);
        kept.save(best.clone()).unwrap();
        assert_eq!(Kept::open(Some(path.clone())).values, best);
        std::fs::write(&path, "not json").unwrap();
        assert!(Kept::open(Some(path)).values.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
