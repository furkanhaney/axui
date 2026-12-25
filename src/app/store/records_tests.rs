use super::*;
use std::fs;
use std::path::Path;

/// A whole number; anything else is no entry.
#[derive(Clone, Debug, PartialEq)]
struct Pick(u32);
impl Line for Pick {
    fn line(&self) -> String {
        self.0.to_string()
    }
    fn read(line: &str) -> Option<Self> {
        line.parse().ok().map(Self)
    }
}

fn picks(numbers: impl IntoIterator<Item = u32>) -> Vec<Pick> {
    numbers.into_iter().map(Pick).collect()
}

fn open(dir: &Path) -> (Records<Pick>, Vec<Pick>) {
    Store::in_folder(dir).records("picks")
}

#[test]
fn entries_are_added_and_there_the_next_time_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let (mut records, before) = open(dir.path());
    assert_eq!((before, records.state()), (Vec::new(), Kept::Saved));
    for n in 0..500 {
        records.add(&Pick(n));
    }
    assert_eq!(records.save_now(), Kept::Saved);
    drop(records);
    let (records, before) = open(dir.path());
    assert_eq!(before, picks(0..500));
    assert_eq!(records.unread(), 0);
}

#[test]
fn an_entry_is_written_at_once_and_by_itself() {
    let store = Store::in_memory();
    let (mut records, _) = store.records("picks");
    records.add(&Pick(7));
    let began = std::time::Instant::now();
    while records.state() != Kept::Saved {
        assert!(began.elapsed().as_secs() < 5);
        std::thread::yield_now();
    }
    assert_eq!(store.bytes("picks").unwrap(), b"7\n");
}

/// Whatever a crash left of the last entry, the ones before it are all there,
/// and so is the next.
#[test]
fn a_crash_at_any_byte_loses_only_the_entry_being_written() {
    let whole = b"100\n200\n300\n";
    for kept in 0..=whole.len() {
        let store = Store::in_memory().with_bytes("picks", &whole[..kept]);
        let (mut records, before) = store.records::<Pick>("picks");
        let ended = whole[..kept].iter().filter(|byte| **byte == b'\n').count();
        let expected = &picks([100, 200, 300])[..ended];
        assert_eq!(&before[..ended], expected, "{kept}");
        records.add(&Pick(400));
        records.save_now();
        let bytes = store.bytes("picks").unwrap();
        assert!(bytes.starts_with(&whole[..kept]), "nothing is rewritten");
        let (_, after) = store.records::<Pick>("picks");
        assert_eq!(&after[..ended], expected, "{kept}");
        assert_eq!(after.last(), Some(&Pick(400)), "{kept}");
    }
}

#[test]
fn lines_that_are_no_entry_are_counted_and_stay() {
    let before = b"1\r\n\nfrom a newer app\n\xff\xfe\n2\n";
    let store = Store::in_memory().with_bytes("picks", &before[..]);
    let (mut records, entries) = store.records::<Pick>("picks");
    assert_eq!((entries, records.unread()), (picks([1, 2]), 2));
    records.add(&Pick(3));
    records.save_now();
    let after = [&before[..], b"3\n"].concat();
    assert_eq!(store.bytes("picks").unwrap(), after);
}

#[test]
fn entries_that_cannot_be_written_wait_in_order() {
    let store = Store::in_memory();
    let (mut records, _) = store.records("picks");
    records.add(&Pick(1));
    records.save_now();
    store.refuse(Some("no space"));
    records.add(&Pick(2));
    assert_eq!(records.save_now(), Kept::Failed("no space".to_owned()));
    records.add(&Pick(3));
    records.save_now();
    records.add(&Pick(4));
    store.refuse(None);
    assert_eq!(records.save_now(), Kept::Saved);
    assert_eq!(store.bytes("picks").unwrap(), b"1\n2\n3\n4\n");
}

#[test]
fn a_file_that_cannot_be_added_to_stays_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let place = dir.path().join("picks");
    fs::create_dir(&place).unwrap();
    let (records, before) = open(dir.path());
    assert!(before.is_empty() && !records.writable());
    drop(records);
    fs::remove_dir(&place).unwrap();

    let (mut records, _) = open(dir.path());
    fs::create_dir(&place).unwrap();
    records.add(&Pick(1));
    assert!(matches!(records.save_now(), Kept::Failed(_)));
    fs::remove_dir(&place).unwrap();
    assert_eq!(records.save_now(), Kept::Saved);
    assert_eq!(fs::read(&place).unwrap(), b"1\n");
}

#[test]
fn the_second_window_reads_and_adds_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut first, _) = open(dir.path());
    first.add(&Pick(1));
    first.save_now();
    let (mut second, before) = open(dir.path());
    assert_eq!(before, picks([1]));
    second.add(&Pick(2));
    assert_eq!(second.save_now(), Kept::ReadOnly(Barred::InUse));
    assert_eq!(fs::read(dir.path().join("picks")).unwrap(), b"1\n");
}

#[test]
fn a_safe_keeps_them_too() {
    use crate::app::private::{InMemory, Safe, Seal};
    use std::sync::Arc;
    let safe = Arc::new(InMemory::new(Seal::Open, "demo"));
    let store = Store::in_safe(safe.clone(), None);
    let (mut records, _) = store.records("picks");
    records.add(&Pick(1));
    records.save_now();
    records.add(&Pick(2));
    assert_eq!(records.save_now(), Kept::Saved);
    assert_eq!(safe.read("picks").unwrap(), Some(b"1\n2\n".to_vec()));
}

#[test]
#[ignore = "needs a small disk to fill"]
fn a_full_disk_leaves_no_half_entry_and_takes_all_of_them_later() {
    let disk = std::env::var_os("AXUI_SMALL_DISK").expect("AXUI_SMALL_DISK");
    let dir = Path::new(&disk).join("records");
    let (mut records, _) = open(&dir);
    records.add(&Pick(1));
    assert_eq!(records.save_now(), Kept::Saved);
    let filler = Path::new(&disk).join("filler");
    let mut file = fs::File::create(&filler).unwrap();
    while std::io::Write::write_all(&mut file, &[0; 4096]).is_ok() {}
    drop(file);
    for n in 0..5000 {
        records.add(&Pick(n));
    }
    assert!(matches!(records.save_now(), Kept::Failed(_)));
    // Some may have fitted, and those are whole.
    let kept = fs::read_to_string(dir.join("picks")).unwrap();
    let all: Vec<_> = [1].into_iter().chain(0..5000).collect();
    let whole = all.iter().map(|n: &u32| format!("{n}\n"));
    assert!(kept.len() >= 2 && whole.collect::<String>().starts_with(&kept));
    assert!(kept.ends_with('\n'));
    fs::remove_file(filler).unwrap();
    assert_eq!(records.save_now(), Kept::Saved);
    drop(records);
    assert!(open(&dir).1 == picks(all));
}

#[test]
fn a_name_may_have_a_folder_in_it() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::in_folder(dir.path());
    let (mut records, _) = store.records::<String>("answers/30.jsonl");
    records.add(&"one".to_owned());
    assert_eq!(records.save_now(), Kept::Saved);
    let file = dir.path().join("answers/30.jsonl");
    assert_eq!(std::fs::read(file).unwrap(), b"one\n");
}
