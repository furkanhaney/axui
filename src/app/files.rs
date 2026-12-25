//! A person's own files: a text they opened, a project they saved, an export.
//!
//! These are not what an application keeps, which is [`store`](super::store)'s.
//! They sit where the person put them and other programs read them, so saving one
//! must neither lose it nor change what it is.

use super::atomic;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

/// Saves `bytes` as the file at `path`, making its folder if there is none.
///
/// The file holds the old bytes or the new ones, never half of either, even when
/// the disk fills up. It keeps its permissions, and a link stays a link to the
/// file it names. An error means the bytes may not be safe: keep the work and
/// offer to save again.
///
/// Two files cannot be swapped whole and are written over instead: one with
/// several names (hard links), and one in a folder this person may not change.
///
/// # Errors
/// What the disk said, when the file could not be written or not made safe.
pub fn save(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let path = &named(path);
    if several_names(path) {
        return write_over(path, bytes);
    }
    match atomic::write_bytes_atomic(path, bytes).into_result() {
        Err(why) if why.kind() == io::ErrorKind::PermissionDenied && path.is_file() => {
            write_over(path, bytes)
        }
        done => done,
    }
}

/// [`save`], after setting what was there aside as a `.bak` beside it. What
/// `readable` does not accept is a damaged file: it goes to the `.trash` beside it
/// instead, and leaves a good backup alone.
///
/// # Errors
/// As [`save`]. A backup that cannot be written stops the save.
pub fn save_with_backup(
    path: &Path,
    bytes: &[u8],
    readable: impl Fn(&[u8]) -> bool,
) -> io::Result<()> {
    let path = &named(path);
    atomic::save_bytes_checked(path, bytes, readable).into_result()
}

/// Writes `bytes` as a file that is not there yet: an export, or an attachment saved
/// from a letter. Whatever has that name already is left alone, a link too.
///
/// # Errors
/// [`io::ErrorKind::AlreadyExists`] for a name that is taken, and what the disk said
/// otherwise. A file it could not finish is not left behind.
pub fn save_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if written.is_err() {
        let _ = fs::remove_file(path);
        return written;
    }
    match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => atomic::sync_dir(folder),
        _ => Ok(()),
    }
}

/// The file a link leads to, or `path` itself.
fn named(path: &Path) -> std::path::PathBuf {
    if path.is_symlink() {
        fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
    } else {
        path.to_path_buf()
    }
}

fn several_names(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        fs::metadata(path).is_ok_and(|about| about.is_file() && about.nlink() > 1)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        false
    }
}

fn write_over(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).truncate(true).open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_file_brings_its_folder_and_leaves_nothing_beside_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes/today.txt");
        save(&path, b"one").unwrap();
        save(&path, b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn a_backup_holds_what_was_there() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("scene.json");
        let backup = || fs::read(dir.path().join("scene.json.bak")).unwrap();
        let readable = |bytes: &[u8]| bytes != b"torn";
        save_with_backup(&path, b"one", readable).unwrap();
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        save_with_backup(&path, b"two", readable).unwrap();
        assert_eq!(backup(), b"one");
        fs::write(&path, "torn").unwrap();
        save_with_backup(&path, b"three", readable).unwrap();
        assert_eq!(backup(), b"one", "a damaged file is no backup");
        assert_eq!(fs::read_dir(dir.path().join(".trash")).unwrap().count(), 1);
    }

    #[test]
    fn a_new_file_never_replaces_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("export.csv");
        save_new(&path, b"one").unwrap();
        let taken = save_new(&path, b"two").unwrap_err();
        assert_eq!(taken.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&path).unwrap(), b"one");
        assert!(save_new(&dir.path().join("gone/export.csv"), b"x").is_err());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_new_file_never_goes_through_a_link() {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("export.csv");
        std::os::unix::fs::symlink("/dev/full", &link).unwrap();
        assert!(save_new(&link, b"x").is_err());
        assert!(link.is_symlink(), "a link is left alone");
    }

    #[cfg(unix)]
    #[test]
    fn a_script_stays_one_that_runs() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("run.sh");
        fs::write(&path, "old").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o750)).unwrap();
        save(&path, b"new").unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o750);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_stays_a_link_and_every_name_sees_the_new_text() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real.txt");
        fs::write(&real, "old").unwrap();
        let link = dir.path().join("link.txt");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        save(&link, b"through the link").unwrap();
        assert!(link.is_symlink());
        assert_eq!(fs::read(&real).unwrap(), b"through the link");

        let twin = dir.path().join("twin.txt");
        fs::hard_link(&real, &twin).unwrap();
        save(&real, b"both").unwrap();
        assert_eq!(fs::read(&twin).unwrap(), b"both");
    }

    #[cfg(unix)]
    #[test]
    fn a_file_in_a_folder_that_may_not_change_is_written_over() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("shared");
        fs::create_dir(&folder).unwrap();
        let path = folder.join("list.txt");
        fs::write(&path, "old").unwrap();
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
        let saved = save(&path, b"new");
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
        saved.unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
    }
}
