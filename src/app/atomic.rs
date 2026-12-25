//! The one writer of files: the old bytes or the new ones, never half of either.
//! It came from Rasat's Keep, with its tests.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// A failed final sync is different from a failure before replacement. Callers must
/// retain dirty state for both errors and permit retrying the bytes already applied.
#[derive(Debug)]
pub(crate) enum WriteOutcome {
    Failed(io::Error),
    Durable,
    AppliedNotDurable(io::Error),
}

impl WriteOutcome {
    pub(crate) fn into_result(self) -> io::Result<()> {
        match self {
            Self::Durable => Ok(()),
            Self::Failed(e) | Self::AppliedNotDurable(e) => Err(e),
        }
    }
}

/// Replaces a small file whole, for what is not a document: settings, lists and
/// layouts. Bytes that are in place but may not outlast a power cut are an error
/// for a document and good enough here.
pub(crate) fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    match write_bytes_atomic(path, bytes) {
        WriteOutcome::Failed(why) => Err(why),
        WriteOutcome::Durable | WriteOutcome::AppliedNotDurable(_) => Ok(()),
    }
}

/// Replace a native-format document without adding an envelope or backup policy.
/// Creates and syncs missing ancestors. Retrying identical bytes syncs the directory
/// again without rewriting the file. Writers to one path must be serialized by callers.
pub(crate) fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> WriteOutcome {
    write(path, bytes, || Ok(()), |_| Ok(()))
}

/// Native-format save with a one-generation `.bak` policy. The prior target is
/// itself atomically backed up before replacement. Identical retries leave that backup
/// intact. Prefer [`save_bytes_checked`] when the format can be recognised: this one
/// backs up whatever is there, so a corrupt target replaces a good backup.
#[cfg(test)]
fn save_bytes(path: &Path, bytes: &[u8]) -> WriteOutcome {
    save_bytes_checked(path, bytes, |_| true)
}

/// [`save_bytes`], but only a prior target that `readable` accepts becomes the `.bak`.
/// One it rejects is a torn or foreign file: it is copied into the trash beside the
/// path instead, and the existing `.bak`, perhaps the only good copy, is left alone.
/// The target itself stays in place until the new bytes are renamed over it, so a
/// crash at any point leaves a load able to fall back to the backup.
pub(crate) fn save_bytes_checked(
    path: &Path,
    bytes: &[u8],
    readable: impl Fn(&[u8]) -> bool,
) -> WriteOutcome {
    write(path, bytes, || set_prior_aside(path, &readable), |_| Ok(()))
}

/// Before a replacement: the target's current bytes go to the `.bak` if `readable`
/// accepts them, to the trash if not, and nowhere if there is no target yet.
fn set_prior_aside(path: &Path, readable: &impl Fn(&[u8]) -> bool) -> io::Result<()> {
    match fs::read(path) {
        Ok(prior) if readable(&prior) => {
            write_bytes_atomic(&backup_path(path), &prior).into_result()
        }
        Ok(prior) => write_bytes_atomic(&trash_slot(path), &prior).into_result(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// The `.bak` beside a document.
pub(crate) fn backup_path(path: &Path) -> PathBuf {
    path.with_extension(match path.extension().and_then(|e| e.to_str()) {
        Some(ext) => format!("{ext}.bak"),
        None => "bak".to_owned(),
    })
}

/// A free name for `path` in the `.trash/` beside it: the file name and the
/// moment, numbered if that is taken. Not created here.
pub(crate) fn trash_slot(path: &Path) -> PathBuf {
    let bin = path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(".trash");
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let first = bin.join(format!("{name}.{stamp}"));
    let numbered = (1..).map(|n| bin.join(format!("{name}.{stamp}.{n}")));
    std::iter::once(first)
        .chain(numbered)
        .find(|slot| !slot.exists())
        .unwrap_or_else(|| bin.join(name))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    AncestorSync,
    Create,
    Write,
    FileSync,
    BeforeRename,
    Rename,
    ParentSync,
}

fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

pub(crate) fn sync_dir(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        match fs::File::open(path)?.sync_all() {
            // Some network and phone disks cannot sync a folder at all.
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::InvalidInput | io::ErrorKind::Unsupported
                ) =>
            {
                Ok(())
            }
            synced => synced,
        }
    }
    // Unix directory fsync is the tested contract. std does not expose the required
    // directory-open flags on Windows; as with Studio, that platform is best effort.
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
    }
}

fn durable_parents(path: &Path, gate: &mut impl FnMut(Stage) -> io::Result<()>) -> io::Result<()> {
    fs::create_dir_all(path)?;
    // Sync every ancestor, including existing ones: a retry after an ancestor sync
    // failure must complete that same durability obligation, even though it now exists.
    for dir in path.ancestors() {
        let dir = if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        };
        gate(Stage::AncestorSync)?;
        match sync_dir(dir) {
            // A phone lets an app pass through the folders above its own but not
            // open them, and it made none of them.
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied && dir != path => {}
            synced => synced?,
        }
    }
    Ok(())
}

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

/// A name beside `path` that no other writer has, here or in another program.
pub(crate) fn numbered(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(format!(
        ".tmp.{}.{}",
        std::process::id(),
        NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
    ));
    PathBuf::from(name)
}

struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn write(
    path: &Path,
    bytes: &[u8],
    before_rename: impl FnOnce() -> io::Result<()>,
    mut gate: impl FnMut(Stage) -> io::Result<()>,
) -> WriteOutcome {
    let already_applied = match fs::read(path) {
        Ok(current) => current == bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => false,
        Err(e) => return WriteOutcome::Failed(e),
    };
    let result = durable_parents(parent(path), &mut gate);
    if let Err(e) = result {
        return if already_applied {
            WriteOutcome::AppliedNotDurable(e)
        } else {
            WriteOutcome::Failed(e)
        };
    }
    if !already_applied {
        let result = (|| {
            gate(Stage::Create)?;
            let temp_path = numbered(path);
            // Never truncate another writer's temporary file or follow a planted symlink.
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp_path)?;
            let temp = Temp(temp_path);
            gate(Stage::Write)?;
            file.write_all(bytes)?;
            gate(Stage::FileSync)?;
            if let Ok(there) = fs::metadata(path) {
                file.set_permissions(there.permissions())?;
            }
            file.sync_all()?;
            gate(Stage::BeforeRename)?;
            before_rename()?;
            gate(Stage::Rename)?;
            fs::rename(&temp.0, path)
        })();
        if let Err(e) = result {
            return WriteOutcome::Failed(e);
        }
    }
    match gate(Stage::ParentSync).and_then(|()| sync_dir(parent(path))) {
        Ok(()) => WriteOutcome::Durable,
        Err(e) => WriteOutcome::AppliedNotDurable(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pre_replacement_fault_preserves_target_and_cleans_temporary() {
        for fault in [
            Stage::AncestorSync,
            Stage::Create,
            Stage::Write,
            Stage::FileSync,
            Stage::BeforeRename,
            Stage::Rename,
        ] {
            let dir = tempfile::tempdir().unwrap();
            let target = dir.path().join("document.json");
            fs::write(&target, b"old").unwrap();
            let outcome = write(
                &target,
                b"new",
                || Ok(()),
                |stage| {
                    if stage == fault {
                        Err(io::Error::other("injected"))
                    } else {
                        Ok(())
                    }
                },
            );
            assert!(matches!(outcome, WriteOutcome::Failed(_)), "{fault:?}");
            assert_eq!(fs::read(&target).unwrap(), b"old");
            assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        }
    }

    #[test]
    fn applied_retry_does_not_rewrite_or_rotate_backup() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("document.json");
        fs::write(&target, b"old").unwrap();
        let outcome = write(
            &target,
            b"new",
            || fs::copy(&target, backup_path(&target)).map(|_| ()),
            |stage| {
                if stage == Stage::ParentSync {
                    Err(io::Error::other("injected"))
                } else {
                    Ok(())
                }
            },
        );
        assert!(matches!(outcome, WriteOutcome::AppliedNotDurable(_)));
        let modified = fs::metadata(&target).unwrap().modified().unwrap();
        assert!(matches!(save_bytes(&target, b"new"), WriteOutcome::Durable));
        assert_eq!(fs::metadata(&target).unwrap().modified().unwrap(), modified);
        assert_eq!(fs::read(backup_path(&target)).unwrap(), b"old");
    }

    #[test]
    fn retry_resyncs_ancestors_created_before_failure() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("a/b/c/document");
        assert!(matches!(
            write(
                &target,
                b"new",
                || Ok(()),
                |_| Err(io::Error::other("injected"))
            ),
            WriteOutcome::Failed(_)
        ));
        assert!(target.parent().unwrap().is_dir());
        let mut ancestor_syncs = 0;
        let result = write(
            &target,
            b"new",
            || Ok(()),
            |stage| {
                if stage == Stage::AncestorSync {
                    ancestor_syncs += 1;
                }
                Ok(())
            },
        );
        assert!(matches!(result, WriteOutcome::Durable));
        assert!(ancestor_syncs >= 4);
        assert_eq!(fs::read(target).unwrap(), b"new");
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_above_that_cannot_be_opened_is_no_hindrance() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let own = dir.path().join("closed/own");
        fs::create_dir_all(&own).unwrap();
        let closed = own.parent().unwrap();
        let may = |mode| fs::set_permissions(closed, fs::Permissions::from_mode(mode)).unwrap();
        may(0o311);
        let outcome = write_bytes_atomic(&own.join("document"), b"new");
        may(0o755);
        assert!(matches!(outcome, WriteOutcome::Durable), "{outcome:?}");
    }

    #[test]
    fn failed_backup_leaves_target_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("document");
        fs::write(&target, b"old").unwrap();
        fs::create_dir(backup_path(&target)).unwrap();
        assert!(matches!(
            save_bytes(&target, b"new"),
            WriteOutcome::Failed(_)
        ));
        assert_eq!(fs::read(target).unwrap(), b"old");
    }

    /// The torn target and the good backup that `load` fell back to.
    fn torn_with_good_backup() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("document");
        fs::write(&target, b"torn").unwrap();
        fs::write(backup_path(&target), b"good").unwrap();
        (dir, target)
    }

    fn readable(bytes: &[u8]) -> bool {
        bytes != b"torn"
    }

    fn trashed(dir: &Path) -> Vec<Vec<u8>> {
        fs::read_dir(dir.join(".trash"))
            .map(|entries| {
                entries
                    .map(|e| fs::read(e.unwrap().path()).unwrap())
                    .collect()
            })
            .unwrap_or_default()
    }

    #[test]
    fn an_unreadable_target_goes_to_the_trash_not_over_the_backup() {
        let (dir, target) = torn_with_good_backup();
        let outcome = save_bytes_checked(&target, b"new", readable);
        assert!(matches!(outcome, WriteOutcome::Durable), "{outcome:?}");
        assert_eq!(fs::read(&target).unwrap(), b"new");
        assert_eq!(fs::read(backup_path(&target)).unwrap(), b"good");
        assert_eq!(trashed(dir.path()), vec![b"torn".to_vec()]);
    }

    #[test]
    fn a_failure_after_setting_a_torn_target_aside_keeps_the_good_backup() {
        for fault in [Stage::Rename, Stage::ParentSync] {
            let (dir, target) = torn_with_good_backup();
            let outcome = write(
                &target,
                b"new",
                || set_prior_aside(&target, &readable),
                |stage| {
                    if stage == fault {
                        Err(io::Error::other("injected"))
                    } else {
                        Ok(())
                    }
                },
            );
            assert!(!matches!(outcome, WriteOutcome::Durable), "{fault:?}");
            assert_eq!(
                fs::read(backup_path(&target)).unwrap(),
                b"good",
                "{fault:?}: the only good copy survives"
            );
            assert_eq!(trashed(dir.path()), vec![b"torn".to_vec()], "{fault:?}");
        }
    }

    #[test]
    fn a_readable_target_still_becomes_the_backup() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("document");
        fs::write(&target, b"old").unwrap();
        let outcome = save_bytes_checked(&target, b"new", readable);
        assert!(matches!(outcome, WriteOutcome::Durable), "{outcome:?}");
        assert_eq!(fs::read(backup_path(&target)).unwrap(), b"old");
        assert!(trashed(dir.path()).is_empty());
    }
}
