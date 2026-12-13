//! What the Explorer does to the disk: create, rename, copy, move and move
//! to the Trash. Nothing here deletes for good: the Trash is the only way
//! out, and a move across drives copies before it removes the original.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// A change the Explorer made, so the app can follow it (an open document
/// that was renamed keeps its tab) and so the last one can be undone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Created(PathBuf),
    Renamed {
        from: PathBuf,
        to: PathBuf,
    },
    Moved {
        from: PathBuf,
        to: PathBuf,
    },
    Copied {
        from: PathBuf,
        to: PathBuf,
    },
    /// `kept` is where the Trash keeps it.
    Trashed {
        from: PathBuf,
        kept: PathBuf,
    },
}

impl Change {
    /// The change that reverses this one, when there is one. Creating and
    /// copying are not undone: undo would have to delete.
    pub(crate) fn undo(&self, ops: &Ops) -> io::Result<Change> {
        match self {
            Change::Renamed { from, to } => {
                refuse_existing(from)?;
                std::fs::rename(to, from)?;
                Ok(Change::Renamed {
                    from: to.clone(),
                    to: from.clone(),
                })
            }
            Change::Moved { from, to } => {
                refuse_existing(from)?;
                move_path(to, from)?;
                Ok(Change::Moved {
                    from: to.clone(),
                    to: from.clone(),
                })
            }
            Change::Trashed { from, kept } => {
                ops.restore(kept, from)?;
                Ok(Change::Moved {
                    from: kept.clone(),
                    to: from.clone(),
                })
            }
            Change::Created(_) | Change::Copied { .. } => Err(io::Error::other("Nothing to undo")),
        }
    }

    pub(crate) fn undoable(&self) -> bool {
        matches!(
            self,
            Change::Renamed { .. } | Change::Moved { .. } | Change::Trashed { .. }
        )
    }
}

fn refuse_existing(path: &Path) -> io::Result<()> {
    if path.symlink_metadata().is_ok() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("{} exists again", display_name(path)),
        ));
    }
    Ok(())
}

pub(crate) fn display_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// The first free name for `name` in `dir`: the name itself, then
/// "notes 2.md", "notes 3.md" and so on. A leading dot is not an extension.
pub fn free_name(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if first.symlink_metadata().is_err() {
        return first;
    }
    let (stem, extension) = match name.rfind('.') {
        Some(dot) if dot > 0 => name.split_at(dot),
        _ => (name, ""),
    };
    (2..)
        .map(|n| dir.join(format!("{stem} {n}{extension}")))
        .find(|candidate| candidate.symlink_metadata().is_err())
        .expect("some number is free")
}

/// Why `name` cannot be used for an entry in `dir`, or `None` when it can.
/// `current` is the entry being renamed: keeping its own name is fine.
pub fn name_problem(dir: &Path, name: &str, current: Option<&Path>) -> Option<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Some("A name is required".to_owned());
    }
    if name.contains('/') || name.contains('\0') {
        return Some("A name can't contain /".to_owned());
    }
    if name == "." || name == ".." {
        return Some("That name is reserved".to_owned());
    }
    if trimmed != name {
        return Some("A name can't start or end with a space".to_owned());
    }
    let target = dir.join(name);
    if Some(target.as_path()) != current && target.symlink_metadata().is_ok() {
        return Some(format!("\u{201c}{name}\u{201d} already exists here"));
    }
    None
}

/// Copy a file, folder or link to `to`, which must not exist. Links are
/// copied as links, never followed.
pub fn copy_path(from: &Path, to: &Path) -> io::Result<()> {
    let meta = from.symlink_metadata()?;
    if meta.file_type().is_symlink() {
        let target = std::fs::read_link(from)?;
        #[cfg(unix)]
        return std::os::unix::fs::symlink(target, to);
        #[cfg(not(unix))]
        return Err(io::Error::other(format!(
            "Can't copy the link {}",
            target.display()
        )));
    }
    if meta.is_dir() {
        std::fs::create_dir(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_path(&entry.path(), &to.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

/// Move `from` to `to`. Within a drive this is a rename; across drives the
/// whole thing is copied first and the original removed only afterwards.
pub fn move_path(from: &Path, to: &Path) -> io::Result<()> {
    match std::fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
            copy_path(from, to)?;
            if from.symlink_metadata()?.is_dir() {
                std::fs::remove_dir_all(from)
            } else {
                std::fs::remove_file(from)
            }
        }
        Err(error) => Err(error),
    }
}

/// Where the Explorer's Trash lives, and the operations that need it.
#[derive(Clone, Debug, Default)]
pub struct Ops {
    /// The Trash folder (holding `files/` and `info/`); `None` is the
    /// user's own, `$XDG_DATA_HOME/Trash`.
    pub trash: Option<PathBuf>,
}

impl Ops {
    pub fn trash_dir(&self) -> PathBuf {
        if let Some(dir) = &self.trash {
            return dir.clone();
        }
        let data = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|dir| dir.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
            })
            .unwrap_or_else(|| PathBuf::from(".local/share"));
        data.join("Trash")
    }

    /// Move `path` into the Trash, with the note the desktop's Trash reads
    /// to put it back. Refuses across drives rather than deleting.
    pub fn trash(&self, path: &Path) -> io::Result<PathBuf> {
        let trash = self.trash_dir();
        let files = trash.join("files");
        let info = trash.join("info");
        std::fs::create_dir_all(&files)?;
        std::fs::create_dir_all(&info)?;
        let name = display_name(path);
        let kept = (1..)
            .map(|n| {
                if n == 1 {
                    name.clone()
                } else {
                    format!("{name}.{n}")
                }
            })
            .map(|candidate| files.join(candidate))
            .find(|candidate| {
                candidate.symlink_metadata().is_err() && !info.join(info_name(candidate)).exists()
            })
            .expect("some number is free");
        let absolute = if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir()?.join(path)
        };
        let note = format!(
            "[Trash Info]\nPath={}\nDeletionDate={}\n",
            percent_encode(&absolute.to_string_lossy()),
            deletion_date(SystemTime::now()),
        );
        let note_path = info.join(info_name(&kept));
        std::fs::write(&note_path, note)?;
        if let Err(error) = std::fs::rename(path, &kept) {
            let _ = std::fs::remove_file(&note_path);
            return Err(if error.kind() == io::ErrorKind::CrossesDevices {
                io::Error::other(format!(
                    "{name} is on another drive; its Trash isn't supported yet"
                ))
            } else {
                error
            });
        }
        Ok(kept)
    }

    /// Put a trashed entry back where it was.
    pub fn restore(&self, kept: &Path, to: &Path) -> io::Result<()> {
        refuse_existing(to)?;
        std::fs::rename(kept, to)?;
        let _ = std::fs::remove_file(self.trash_dir().join("info").join(info_name(kept)));
        Ok(())
    }
}

fn info_name(kept: &Path) -> String {
    format!("{}.trashinfo", display_name(kept))
}

fn percent_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-_.~".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// `YYYY-MM-DDThh:mm:ss`, in UTC.
fn deletion_date(time: SystemTime) -> String {
    let seconds = time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let days = (seconds / 86_400) as i64;
    let rest = seconds % 86_400;
    // Howard Hinnant's days-to-civil.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

#[cfg(test)]
pub(crate) fn date_for_tests(seconds: u64) -> String {
    deletion_date(UNIX_EPOCH + std::time::Duration::from_secs(seconds))
}
