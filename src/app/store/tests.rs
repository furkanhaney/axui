use super::*;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

/// `v1:` and any text without a `!`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Note(String);
impl Written for Note {
    fn written(&self) -> Vec<u8> {
        format!("v1:{}", self.0).into_bytes()
    }
    fn read(bytes: &[u8]) -> Result<Self, Unread> {
        let text = String::from_utf8_lossy(bytes);
        match text.strip_prefix("v1:") {
            Some(text) if !text.contains('!') => Ok(Self(text.to_owned())),
            None if text.starts_with("v2:") => Err(Unread::Newer),
            _ => Err(Unread::Damaged("not a note".to_owned())),
        }
    }
}

fn write(note: &mut Document<Note>, text: &str) {
    note.edit(|n| n.0 = text.to_owned());
}

fn reopened(dir: &std::path::Path) -> Document<Note> {
    Store::in_folder(dir).document("note.txt")
}

#[test]
fn what_is_written_is_there_the_next_time() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::in_folder(dir.path().join("deep/er"));
    let mut note = store.document::<Note>("note.txt");
    assert_eq!((note.origin(), note.state()), (&Origin::Fresh, Kept::Saved));
    write(&mut note, "one");
    assert_eq!((note.state(), store.state()), (Kept::Saving, Kept::Saving));
    assert_eq!(store.finish(), Kept::Saved);
    assert_eq!(note.state(), Kept::Saved);
    drop((note, store));

    let file = dir.path().join("deep/er/note.txt");
    assert_eq!(fs::read(&file).unwrap(), b"v1:one");
    let again = reopened(file.parent().unwrap());
    assert_eq!(
        (again.get().0.as_str(), again.origin()),
        ("one", &Origin::Kept)
    );
}

#[test]
fn it_saves_by_itself_and_wakes_the_page() {
    let store = Store::in_memory();
    let woken = Arc::new(AtomicUsize::new(0));
    let count = woken.clone();
    store.wakes(Arc::new(move || {
        count.fetch_add(1, Ordering::SeqCst);
    }));
    let mut note = store.document::<Note>("note");
    for text in ["o", "on", "one"] {
        write(&mut note, text);
    }
    assert_eq!(store.bytes("note"), None, "it waits for a pause");
    let begun = Instant::now();
    while woken.load(Ordering::SeqCst) == 0 && begun.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        woken.load(Ordering::SeqCst),
        1,
        "one save for three changes"
    );
    assert_eq!(store.bytes("note").as_deref(), Some(&b"v1:one"[..]));
    assert_eq!(note.state(), Kept::Saved);
}

#[test]
fn nothing_is_written_for_a_change_that_changes_nothing() {
    let store = Store::in_memory();
    let mut note = store.document::<Note>("note");
    write(&mut note, "");
    assert_eq!(store.finish(), Kept::Saved);
    assert_eq!(store.bytes("note"), None);
}

#[test]
fn a_failed_save_says_so_and_loses_nothing() {
    let store = Store::in_memory();
    let mut note = store.document::<Note>("note");
    store.refuse(Some("disk full"));
    write(&mut note, "one");
    let failed = Kept::Failed("disk full".to_owned());
    assert_eq!(store.finish(), failed);
    assert_eq!(note.state(), failed);
    // Still failed while the next try waits, not "saving".
    write(&mut note, "two");
    assert_eq!(note.state(), failed);
    store.refuse(None);
    assert_eq!(note.save_now(), Kept::Saved);
    assert_eq!(store.bytes("note").as_deref(), Some(&b"v1:two"[..]));
}

#[test]
fn a_folder_that_cannot_be_made_is_not_hidden() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("file"), "x").unwrap();
    let note = reopened(&dir.path().join("file/inside"));
    assert!(matches!(
        note.state(),
        Kept::ReadOnly(Barred::Trouble(_) | Barred::Damaged(_))
    ));
    assert!(!note.writable());
}

#[test]
fn a_damaged_document_comes_from_its_backup_and_both_survive_the_next_save() {
    let dir = tempfile::tempdir().unwrap();
    let (file, backup) = (dir.path().join("note.txt"), dir.path().join("note.txt.bak"));
    fs::write(&file, "v1:torn!").unwrap();
    fs::write(&backup, "v1:good").unwrap();
    let mut note = reopened(dir.path());
    assert_eq!(note.get().0, "good");
    assert!(matches!(note.origin(), Origin::Backup(_)));
    assert_eq!(
        fs::read(&file).unwrap(),
        b"v1:torn!",
        "opening changes nothing"
    );

    write(&mut note, "new");
    assert_eq!(note.store.finish(), Kept::Saved);
    assert_eq!(fs::read(&file).unwrap(), b"v1:new");
    assert_eq!(fs::read(&backup).unwrap(), b"v1:good");
    let kept = fs::read_dir(dir.path().join(".trash")).unwrap().next();
    assert_eq!(
        fs::read(kept.unwrap().unwrap().path()).unwrap(),
        b"v1:torn!"
    );
}

#[test]
fn what_cannot_be_read_is_never_written_over() {
    for (bytes, why) in [
        ("v2:later", Barred::Newer),
        ("v1:torn!", Barred::Damaged("not a note".to_owned())),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("note.txt");
        fs::write(&file, bytes).unwrap();
        // A backup is no way around a newer app.
        if why == Barred::Newer {
            fs::write(dir.path().join("note.txt.bak"), "v1:old").unwrap();
        }
        let mut note = reopened(dir.path());
        assert_eq!(note.origin(), &Origin::Unread);
        write(&mut note, "mine");
        assert_eq!(note.store.finish(), Kept::Saved);
        assert_eq!(note.state(), Kept::ReadOnly(why));
        assert_eq!(fs::read(&file).unwrap(), bytes.as_bytes());
    }
}

#[test]
fn the_second_with_a_store_reads_until_the_first_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let mut first = reopened(dir.path());
    write(&mut first, "first");
    first.store.finish();
    let mut second = reopened(dir.path());
    assert_eq!(second.get().0, "first");
    assert_eq!(second.state(), Kept::ReadOnly(Barred::InUse));
    write(&mut second, "second");
    second.store.finish();
    assert_eq!(fs::read(dir.path().join("note.txt")).unwrap(), b"v1:first");
    drop((first, second));
    assert!(reopened(dir.path()).writable());
}

#[test]
fn two_documents_are_kept_apart() {
    let store = Store::in_memory().with_bytes("a", "v1:left");
    let mut a = store.document::<Note>("a");
    let mut b = store.document::<Note>("b");
    assert_eq!(a.get().0, "left");
    write(&mut b, "right");
    assert_eq!((a.state(), b.state()), (Kept::Saved, Kept::Saving));
    write(&mut a, "both");
    assert_eq!(store.finish(), Kept::Saved);
    assert_eq!(store.bytes("a").as_deref(), Some(&b"v1:both"[..]));
    assert_eq!(store.bytes("b").as_deref(), Some(&b"v1:right"[..]));
}

/// Two threads that save at once must leave the newest bytes.
#[test]
fn finishing_while_it_saves_leaves_the_newest() {
    for round in 0..50 {
        let store = Store::in_memory();
        let mut note = store.document::<Note>("note");
        write(&mut note, "old");
        let other = store.clone();
        let racing = std::thread::spawn(move || other.finish());
        write(&mut note, "new");
        store.finish();
        racing.join().unwrap();
        store.finish();
        let bytes = store.bytes("note");
        assert_eq!(bytes.as_deref(), Some(&b"v1:new"[..]), "round {round}");
    }
}
