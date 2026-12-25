use super::*;
use crate::app::private::{InMemory, Safe};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const READER: &str = "test.sharing.Letters";
const WANTED: Wanted = Wanted {
    owner: "test.sharing.Book",
    set: "people",
    version: 1,
    keeps: Folder::Own,
    private: None,
};

type People = Vec<String>;

fn people() -> People {
    vec!["Ada".to_owned()]
}
/// A folder of a test's own, with both places in it.
struct Scratch(tempfile::TempDir, Places);
impl Scratch {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let places = Places {
            answers: dir.path().join("answers/shares.txt"),
            owner: dir.path().join("book"),
        };
        Self(dir, places)
    }
    fn store(&self) -> Store {
        Store::in_folder(&self.1.owner)
    }
    fn asks_as(&self, reader: &str, wanted: Wanted) -> Shared<People> {
        Shared::at(self.1.clone(), reader, wanted, Waker(Arc::new(|| {})))
    }
    fn asks(&self, wanted: Wanted) -> Shared<People> {
        self.asks_as(READER, wanted)
    }
}
fn becomes(shared: &Shared<People>, wanted: &Access<People>) {
    let start = Instant::now();
    while shared.access() != *wanted {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "{:?}",
            shared.access()
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}
/// Looks once more, and what comes has to be this and stay it.
fn stays(shared: &Shared<People>, wanted: &Access<People>) {
    shared.look();
    std::thread::sleep(Duration::from_millis(60));
    assert_eq!(shared.access(), *wanted);
}
fn given() -> Access<People> {
    Access::Given(Arc::new(people()))
}

#[test]
fn a_set_is_read_once_the_person_says_so_and_no_more_when_they_take_it_back() {
    let scratch = Scratch::new();
    let store = scratch.store();
    let shared = scratch.asks(WANTED);
    stays(&shared, &Access::Nothing);

    let mut offer = store.offer("people", 1);
    offer.set(&people());
    assert_eq!(store.finish(), crate::app::store::Kept::Saved);
    shared.look();
    becomes(&shared, &Access::Asks);
    shared.allow(true).unwrap();
    becomes(&shared, &given());
    // Another program finds the same answer.
    becomes(&scratch.asks(WANTED), &given());

    let share = answers_in(&scratch.1.answers)
        .unwrap()
        .into_keys()
        .next()
        .unwrap();
    assert_eq!(share.reader, READER);
    answer_in(&scratch.1.answers, &share, Some(false)).unwrap();
    shared.look();
    becomes(&shared, &Access::Refused);
    answer_in(&scratch.1.answers, &share, None).unwrap();
    shared.look();
    becomes(&shared, &Access::Asks);
}

#[test]
fn an_answer_holds_for_one_reader_one_owner_and_one_set() {
    let scratch = Scratch::new();
    let store = scratch.store();
    let mut both = ["people", "places"].map(|set| store.offer(set, 1));
    both.iter_mut().for_each(|offer| offer.set(&people()));
    store.finish();
    let shared = scratch.asks(WANTED);
    becomes(&shared, &Access::Asks);
    shared.allow(true).unwrap();
    becomes(&shared, &given());
    let places = Wanted {
        set: "places",
        ..WANTED
    };
    becomes(&scratch.asks(places), &Access::Asks);
    let other = scratch.asks_as("test.sharing.Other", WANTED);
    becomes(&other, &Access::Asks);
}

#[test]
fn what_was_in_a_set_is_gone_with_the_next_also_from_the_backup() {
    let scratch = Scratch::new();
    let folder = scratch.1.owner.clone();
    let store = scratch.store();
    let mut offer = store.offer("people", 1);
    offer.set(&people());
    store.finish();
    offer.set(&vec!["Bo".to_owned()]);
    store.finish();
    let all = std::fs::read_dir(folder.join("offered")).unwrap();
    for file in all {
        let bytes = std::fs::read(file.unwrap().path()).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("Ada"));
    }
}

/// The safe of the test below, as [`Wanted::private`] takes only a function.
static SAFE: OnceLock<Arc<InMemory>> = OnceLock::new();
fn safe(_: &'static str) -> Arc<dyn Safe> {
    SAFE.get_or_init(|| Arc::new(InMemory::new(Seal::Open, "key")))
        .clone()
}

#[test]
fn a_private_apps_set_is_read_only_while_the_safe_is_open() {
    let scratch = Scratch::new();
    let wanted = Wanted {
        private: Some(safe),
        ..WANTED
    };
    let store = Store::in_safe(safe(WANTED.owner), None);
    let mut offer = store.offer("people", 1);
    offer.set(&people());
    store.finish();
    let held = SAFE.get().unwrap();
    held.set(Seal::Locked);
    let shared = scratch.asks(wanted);
    // Whether there is a set cannot be told, so the person is not asked.
    stays(&shared, &Access::Nothing);
    held.set(Seal::Open);
    shared.look();
    becomes(&shared, &Access::Asks);
    shared.allow(true).unwrap();
    becomes(&shared, &given());
    held.set(Seal::Locked);
    shared.look();
    becomes(&shared, &Access::Locked);
    let folder = scratch.1.owner.clone();
    assert!(!folder.join("offered").exists(), "nothing lies in the open");
}

#[test]
fn a_set_this_app_cannot_read_is_nothing_to_ask_about() {
    let scratch = Scratch::new();
    let store = scratch.store();
    let mut offer = store.offer("people", 2);
    offer.set(&people());
    store.finish();
    let shared = scratch.asks(WANTED);
    stays(&shared, &Access::Nothing);
    shared.allow(true).unwrap();
    stays(&shared, &Access::Nothing);
    let newer = Wanted {
        version: 2,
        ..WANTED
    };
    becomes(&scratch.asks(newer), &given());
}

#[test]
fn answers_that_cannot_be_read_allow_nothing_and_are_not_written_over() {
    let scratch = Scratch::new();
    let store = scratch.store();
    let mut offer = store.offer("people", 1);
    offer.set(&people());
    store.finish();
    // Bytes that are no text.
    std::fs::create_dir_all(scratch.1.answers.parent().unwrap()).unwrap();
    std::fs::write(&scratch.1.answers, [0xff, 0xfe]).unwrap();
    let shared = scratch.asks(WANTED);
    stays(&shared, &Access::Nothing);
    assert!(shared.allow(true).is_err());
    assert_eq!(std::fs::read(&scratch.1.answers).unwrap(), [0xff, 0xfe]);
}

#[test]
fn the_file_reads_back_and_a_slip_in_it_allows_nothing() {
    let share = |set: &str| Share {
        reader: "a".into(),
        owner: "b".into(),
        set: set.into(),
    };
    let all = BTreeMap::from([(share("one"), true), (share("two"), false)]);
    assert_eq!(parse(&render(&all)), all);
    let slips = "yes a b\nmaybe a b one\n# yes a b one\nyes a b one two\n\nYes a b one\n";
    assert_eq!(parse(slips), BTreeMap::new());
}

#[test]
fn a_made_up_set_asks_and_gives_without_a_file() {
    let shared = Shared::asking(people());
    assert_eq!(shared.access(), Access::Asks);
    shared.allow(true).unwrap();
    assert_eq!(shared.access(), given());
    shared.allow(false).unwrap();
    assert_eq!(shared.access(), Access::Refused);
    assert_eq!(Shared::<People>::none().access(), Access::Nothing);
}
