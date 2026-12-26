//! What an app keeps between runs: one small file of names and values in the
//! app's data directory, beside the desktop's own.
use super::core::{Id, State};
use super::older;
use super::scroll::Scrolled;
use crate::app::atomic;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Kept {
    /// None keeps nothing, for a harness run or a system without a home.
    path: Option<PathBuf>,
    pub values: BTreeMap<String, String>,
}

impl Kept {
    pub fn open(path: Option<PathBuf>) -> Self {
        let read = |path: &Path| parsed(&std::fs::read(path).ok()?);
        let values = path
            .as_ref()
            .and_then(|path| {
                read(path)
                    .or_else(|| read(&atomic::backup_path(path)))
                    .or_else(|| older::beside(path))
            })
            .unwrap_or_default();
        let mut kept = Self { path, values };
        if !kept.values.contains_key(WINDOW) {
            let older = kept.path.as_deref().and_then(older::window);
            if let Some(placed) = older {
                kept.values.insert(WINDOW.to_owned(), placed.written());
            }
        }
        kept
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
        let bytes = serde_json::to_vec_pretty(&self.values)?;
        atomic::save_bytes_checked(path, &bytes, |old| parsed(old).is_some()).into_result()
    }
}

fn parsed(bytes: &[u8]) -> Option<BTreeMap<String, String>> {
    serde_json::from_slice(bytes).ok()
}

/// The name the window's own layout is kept under, among the app's values.
pub const LAYOUT: &str = "axui.layout";

/// The name the window's size and zoom are kept under, among the app's values.
pub const WINDOW: &str = "axui.window";

/// How the person left the window.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Placed {
    /// Its size when it does not fill the screen, in the screen's own points,
    /// which the zoom does not change. None until it has had one.
    pub size: Option<[f32; 2]>,
    pub maximized: bool,
    pub zoom: f32,
}
impl Placed {
    pub fn new(maximized: bool) -> Self {
        Self {
            size: None,
            maximized,
            zoom: 1.0,
        }
    }
    /// What was kept, unless it would open a window nobody could use.
    pub fn read(words: &str) -> Option<Self> {
        let placed: Self = serde_json::from_str(words).ok()?;
        let sized = |side: f32| side.is_finite() && side >= 1.0;
        let usable = (0.2..=5.0).contains(&placed.zoom)
            && placed.size.is_none_or(|size| size.into_iter().all(sized));
        usable.then_some(placed)
    }
    pub fn written(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// Where the page is scrolled and how wide its panels were left. The parts'
/// names are numbers that a newer build may give otherwise; what it does not
/// know then starts as it was made.
pub fn layout(s: &State) -> String {
    let scrolls = s.scrolls.iter();
    let scrolls: BTreeMap<Id, [f32; 3]> = scrolls
        .filter_map(|(&id, scrolled)| Some((id, scrolled.kept()?)))
        .collect();
    let panels: BTreeMap<Id, f32> = s.panels.iter().map(|(&id, &size)| (id, size)).collect();
    serde_json::to_string(&(scrolls, panels)).unwrap_or_default()
}
pub fn restore(s: &mut State, layout: &str) {
    type Layout = (HashMap<Id, [f32; 3]>, HashMap<Id, f32>);
    let Ok((scrolls, panels)) = serde_json::from_str::<Layout>(layout) else {
        return;
    };
    let scrolls = scrolls.into_iter();
    s.scrolls = scrolls
        .map(|(id, kept)| (id, Scrolled::from_kept(kept)))
        .collect();
    s.panels = panels;
}

/// The file for an app, where the desktop's toolkit keeps its own.
pub fn path(app_id: &str) -> Option<PathBuf> {
    let set = |name: &str| crate::app::folders::var(name).map(PathBuf::from);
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
    fn a_window_is_kept_as_it_was_left_and_a_useless_one_is_not() {
        let placed = Placed {
            size: Some([900.0, 700.5]),
            maximized: true,
            zoom: 1.5,
        };
        assert_eq!(Placed::read(&placed.written()), Some(placed));
        let new = Placed::new(false);
        assert_eq!(Placed::read(&new.written()), Some(new));
        for zoom in [0.0, -1.0, 90.0, f32::NAN] {
            assert_eq!(Placed::read(&Placed { zoom, ..placed }.written()), None);
        }
        let size = Some([0.0, 700.0]);
        assert_eq!(Placed::read(&Placed { size, ..placed }.written()), None);
        assert_eq!(Placed::read(""), None);
    }

    #[test]
    fn values_outlive_the_window_and_a_bad_file() {
        let dir = std::env::temp_dir().join(format!("axui-own-{}", std::process::id()));
        let path = dir.join("deep/own.json");
        let mut kept = Kept::open(Some(path.clone()));
        assert!(kept.values.is_empty());
        let best = BTreeMap::from([("best".to_owned(), "7".to_owned())]);
        kept.save(best.clone()).unwrap();
        assert_eq!(Kept::open(Some(path.clone())).values, best);
        let better = BTreeMap::from([("best".to_owned(), "9".to_owned())]);
        kept.save(better).unwrap();
        std::fs::write(&path, "not json").unwrap();
        assert_eq!(Kept::open(Some(path.clone())).values, best, "the backup");
        std::fs::write(atomic::backup_path(&path), "nor this").unwrap();
        assert!(Kept::open(Some(path)).values.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
