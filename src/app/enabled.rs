//! Which installed apps the person has switched off. A disabled app stays
//! installed, with its data, but no host offers it: Mosaic leaves it out of its
//! launcher, and [`catalogue`](super::catalogue) won't open it.
//!
//! The list is one shared file beside the fleet settings,
//! `config_dir("_fleet")/disabled.txt`: one app id per line, `#` comments
//! allowed, so a person can read and edit it too. Every process sees the same
//! list; a change made elsewhere is picked up within a second.
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How stale the cached list may get before the file is read again.
const REFRESH: Duration = Duration::from_secs(1);

struct Cache {
    read_at: Instant,
    ids: BTreeSet<String>,
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

/// The shared list's file.
#[must_use]
pub fn path() -> PathBuf {
    crate::app::prefs::config_dir(crate::design::theme::FLEET_APP).join("disabled.txt")
}

/// Ids from the file's text: one per line, blanks and `#` comments skipped.
#[must_use]
pub fn parse(text: &str) -> BTreeSet<String> {
    text.lines()
        .map(|line| line.split('#').next().unwrap_or("").trim())
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The file's text for `ids`.
#[must_use]
pub fn render(ids: &BTreeSet<String>) -> String {
    let mut text =
        String::from("# Apps switched off: installed, but not offered. One app id per line.\n");
    for id in ids {
        text.push_str(id);
        text.push('\n');
    }
    text
}

fn read() -> BTreeSet<String> {
    std::fs::read_to_string(path())
        .map(|text| parse(&text))
        .unwrap_or_default()
}

/// The ids switched off, at most a second stale.
#[must_use]
pub fn disabled() -> BTreeSet<String> {
    let mut cache = CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let fresh = cache
        .as_ref()
        .is_some_and(|c| c.read_at.elapsed() < REFRESH);
    if !fresh {
        *cache = Some(Cache {
            read_at: Instant::now(),
            ids: read(),
        });
    }
    cache.as_ref().map(|c| c.ids.clone()).unwrap_or_default()
}

/// Whether app `id` is offered.
#[must_use]
pub fn is_enabled(id: &str) -> bool {
    !disabled().contains(id)
}

/// Switch app `id` on or off, for every process sharing the list.
///
/// # Errors
/// When the list can't be written.
pub fn set_enabled(id: &str, enabled: bool) -> std::io::Result<()> {
    let mut ids = read();
    let changed = if enabled {
        ids.remove(id)
    } else {
        ids.insert(id.to_owned())
    };
    if changed {
        let path = path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let staged = path.with_extension("txt.tmp");
        std::fs::write(&staged, render(&ids))?;
        std::fs::rename(&staged, &path)?;
    }
    *CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Cache {
        read_at: Instant::now(),
        ids,
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_reads_back_what_it_writes() {
        let ids: BTreeSet<String> = ["org.rasat.Snake", "org.rasat.Lines"]
            .map(str::to_owned)
            .into();
        assert_eq!(parse(&render(&ids)), ids);
    }

    #[test]
    fn comments_and_blank_lines_are_not_ids() {
        let text = "# header\n\n  org.rasat.Snake  # too fast\n#org.rasat.Off\n";
        assert_eq!(parse(text), BTreeSet::from(["org.rasat.Snake".to_owned()]));
    }
}
