use super::*;

fn both(check: impl Fn(Media)) {
    let dir = tempfile::tempdir().unwrap();
    check(Media::in_folder(dir.path().join("made/later")));
    check(Media::in_memory());
}

#[test]
fn a_file_appears_once_it_is_finished_and_is_read_from_any_place() {
    both(|media| {
        let mut song = media.create("rivers/blue.wav").unwrap();
        song.write_all(b"one ").unwrap();
        assert_eq!(media.size("rivers/blue.wav"), None);
        assert!(media.names("").is_empty());
        song.write_all(b"two").unwrap();
        song.finish().unwrap();
        assert_eq!(media.size("rivers/blue.wav"), Some(7));
        let mut song = media.open("rivers/blue.wav").unwrap();
        song.seek(SeekFrom::Start(4)).unwrap();
        let mut end = String::new();
        song.read_to_string(&mut end).unwrap();
        assert_eq!(end, "two");

        media.put("rivers/red.wav", b"red").unwrap();
        media.put("cover.jpg", b"jpg").unwrap();
        assert_eq!(
            media.names("rivers/"),
            ["rivers/blue.wav", "rivers/red.wav"]
        );
        media.remove("cover.jpg").unwrap();
        assert_eq!(media.read("cover.jpg"), None);
        assert_eq!(media.names("").len(), 2);
    });
}

#[test]
fn one_that_is_given_up_leaves_nothing_and_the_old_one_stays() {
    let dir = tempfile::tempdir().unwrap();
    let media = Media::in_folder(dir.path());
    media.put("a.wav", b"old").unwrap();
    let mut new = media.create("a.wav").unwrap();
    new.write_all(b"new").unwrap();
    drop(new);
    assert_eq!(media.read("a.wav").unwrap(), b"old");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn a_name_does_not_lead_off_the_shelf() {
    both(|media| {
        for name in [
            "../a",
            "/a",
            "",
            "a//b",
            "a/",
            ".hidden",
            "a/../../b",
            "c:a",
        ] {
            assert!(media.put(name, b"x").is_err(), "{name:?}");
            assert!(media.open(name).is_err(), "{name:?}");
        }
    });
}

/// The scratch folders are the whole process's, so everything that needs them is
/// one test.
#[test]
fn a_shelf_is_moved_to_another_disk_found_there_and_missed_calmly() {
    let folders = crate::app::folders::alone();
    let home = folders.data().join("melody/songs");
    let disk = tempfile::tempdir().unwrap();
    let mounted = disk.path().join("disk");
    fs::create_dir(&mounted).unwrap();
    let media = Media::kept(home.clone(), "melody", "songs");
    let shelf = MediaShelf::new(home.clone(), "melody", "songs");
    media.put("rivers/blue.wav", b"blue").unwrap();
    media.put("red.wav", b"red").unwrap();
    assert_eq!(shelf.size(), (2, 7));

    // Stopped half way, it is as it was.
    let stopped = shelf.move_to(Some(&mounted), |done, _| done < 7);
    assert_eq!(stopped.unwrap_err().kind(), io::ErrorKind::Interrupted);
    assert_eq!(shelf.chosen(), None);
    assert!(within(&mounted).is_empty());
    assert_eq!(media.names("").len(), 2);

    // Another file of the same name is not replaced.
    let taken = mounted.join("melody/songs/red.wav");
    fs::write(&taken, "RED").unwrap();
    assert!(shelf.move_to(Some(&mounted), |_, _| true).is_err());
    assert_eq!(fs::read(&taken).unwrap(), b"RED");
    assert_eq!(media.read("red.wav").unwrap(), b"red");
    fs::remove_file(&taken).unwrap();

    shelf.move_to(Some(&mounted), |_, _| true).unwrap();
    assert!(!home.exists());
    assert_eq!(shelf.chosen(), Some(mounted.clone()));
    assert_eq!(media.read("rivers/blue.wav").unwrap(), b"blue");
    assert!(media.file("red.wav").unwrap().starts_with(&mounted));

    // The disk is taken out.
    let away = disk.path().join("away");
    fs::rename(&mounted, &away).unwrap();
    assert_eq!(media.missing(), Some(mounted.clone()));
    assert_eq!(media.read("red.wav"), None);
    assert!(media.put("new.wav", b"new").is_err());
    assert!(
        !mounted.exists() && !home.exists(),
        "nothing is made instead"
    );
    fs::rename(&away, &mounted).unwrap();
    assert_eq!(media.missing(), None);

    shelf.move_to(None, |_, _| true).unwrap();
    assert_eq!(shelf.chosen(), None);
    assert_eq!(fs::read(home.join("red.wav")).unwrap(), b"red");
    assert_eq!(shelf.size(), (2, 7));
}
