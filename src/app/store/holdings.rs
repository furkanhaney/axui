//! What an app has on this computer, for a page that shows a person where their
//! storage goes, moves it and backs it up.
use super::media::{copy, within};
use super::{Cache, Media, MediaShelf};
use crate::app::prefs;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// All that one app keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holdings {
    pub(crate) folder: PathBuf,
    pub(crate) cache: PathBuf,
    pub(crate) shelves: Vec<MediaShelf>,
    pub(crate) sealed: bool,
}

impl Holdings {
    /// The folder of its work.
    pub fn folder(&self) -> &Path {
        &self.folder
    }
    /// Whether its work is in the person's safe, and so not in the folder.
    pub fn sealed(&self) -> bool {
        self.sealed
    }
    /// The bytes of its work and its settings, without the large files. It reads
    /// folders, so not on the page's thread.
    pub fn size(&self) -> u64 {
        let settings = prefs::config_dir("");
        let size = |name: &String| fs::metadata(self.folder.join(name)).map_or(0, |m| m.len());
        // An app that has nothing yet must not count as all of them.
        if self.folder == settings {
            return 0;
        }
        self.work().iter().map(size).sum()
    }
    /// What it can make again.
    pub fn cache(&self) -> Cache {
        Cache::in_folder(&self.cache)
    }
    pub fn shelves(&self) -> &[MediaShelf] {
        &self.shelves
    }

    /// The names of its files, but for those on a shelf.
    fn work(&self) -> Vec<String> {
        let mut names = within(&self.folder);
        names.retain(|name| {
            let place = |shelf: &MediaShelf| format!("{}/", shelf.name());
            !self.shelves.iter().any(|s| name.starts_with(&place(s)))
        });
        names
    }
}

/// Copies everything the apps keep, and all settings, into the new folder `to`,
/// with the large files if `media`. `also` are further folders, such as the one of
/// the person's safe, which stays sealed. Caches are left out. `going` hears how
/// many files are done, and stops it by answering false.
///
/// In `to` are `settings`, `apps`, `media` and `also`, each with one folder for
/// each app, as they were. To have it all back, put them where they came from.
///
/// # Errors
/// What the disk said. Then what was copied so far is still there, and no backup.
pub fn back_up(
    to: &Path,
    apps: &[Holdings],
    also: &[PathBuf],
    media: bool,
    mut going: impl FnMut(usize) -> bool,
) -> io::Result<usize> {
    fs::create_dir_all(to.parent().unwrap_or(to))?;
    fs::create_dir(to)?;
    let settings = prefs::config_dir("");
    let shelves: Vec<&MediaShelf> = apps.iter().flat_map(Holdings::shelves).collect();
    let mut done = 0;
    let mut all = |from: &Path, into: PathBuf, names: Vec<String>| {
        let (from, into) = (Media::in_folder(from), Media::in_folder(into));
        for name in names {
            // It may be gone since it was listed.
            if from.size(&name).is_none() {
                continue;
            }
            copy(&from, &into, &name, |_| true)?;
            done += 1;
            if !going(done) {
                return Err(io::Error::from(io::ErrorKind::Interrupted));
            }
        }
        Ok(())
    };
    let mut names = within(&settings);
    names.retain(|name| {
        let path = settings.join(name);
        !shelves.iter().any(|shelf| path.starts_with(shelf.home()))
    });
    all(&settings, to.join("settings"), names)?;
    for app in apps {
        if app.folder.starts_with(&settings) {
            continue;
        }
        let name = app.folder.file_name().unwrap_or_default();
        all(&app.folder, to.join("apps").join(name), app.work())?;
    }
    if media {
        for shelf in shelves {
            let dir = shelf.dir();
            all(&dir, to.join("media").join(shelf.key()), within(&dir))?;
        }
    }
    for folder in also {
        let name = folder.file_name().unwrap_or_default();
        all(folder, to.join("also").join(name), within(folder))?;
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::hosted::Folder;
    use crate::app::runtime::AppSpec;

    fn put(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn it_counts_each_kind_apart_and_backs_up_all_but_what_can_be_made_again() {
        let folders = crate::app::folders::alone();
        let words = AppSpec {
            app_id: "test.words",
            keeps: Folder::Settings("words"),
            media: &["audio"],
            ..AppSpec::default()
        };
        let plans = AppSpec {
            app_id: "test.plans",
            ..AppSpec::default()
        };
        put(&folders.config().join("words/words.tsv"), "four");
        put(&folders.config().join("words/audio/a.mp3"), "sound");
        put(&folders.config().join("_fleet/settings.toml"), "dark");
        put(&folders.data().join("test.plans/plan.json"), "plan");
        put(&folders.data().join("keep/vault"), "sealed");
        let apps = [Holdings::of(&words), Holdings::of(&plans)];
        assert_eq!(apps[0].size(), 4);
        assert_eq!(apps[0].shelves()[0].size(), (1, 5));
        assert_eq!(apps[1].size(), 4);
        apps[1].cache().put("thumb", b"small");
        assert_eq!(apps[1].cache().size(), 5);

        let away = tempfile::tempdir().unwrap();
        let to = away.path().join("Rasat");
        let also = [folders.data().join("keep")];
        assert_eq!(back_up(&to, &apps, &also, false, |_| true).unwrap(), 4);
        for (name, text) in [
            ("settings/words/words.tsv", "four"),
            ("settings/_fleet/settings.toml", "dark"),
            ("apps/test.plans/plan.json", "plan"),
            ("also/keep/vault", "sealed"),
        ] {
            assert_eq!(fs::read_to_string(to.join(name)).unwrap(), text, "{name}");
        }
        assert!(!to.join("settings/words/audio").exists());
        assert!(!to.join("media").exists());
        // Never over another one.
        assert!(back_up(&to, &apps, &also, false, |_| true).is_err());

        let all = away.path().join("All");
        assert_eq!(back_up(&all, &apps, &also, true, |_| true).unwrap(), 5);
        let song = all.join("media/words/audio/a.mp3");
        assert_eq!(fs::read_to_string(song).unwrap(), "sound");
    }
}
