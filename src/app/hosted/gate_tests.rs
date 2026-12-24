//! A private app from outside: locked, opened, at work, and locked again.
use super::*;
use crate::app::hosted::Host;
use crate::app::store::Kept;
use crate::testing::bench::{Bench, Setup};
use std::sync::MutexGuard;
use std::time::Instant;

/// Keeps one line, and has a draft that is not saved.
struct Diary {
    line: Document<Line>,
    draft: String,
    opened: Option<String>,
    times: u32,
    locker: Option<Locker>,
}
#[derive(Default)]
struct Line(String);
impl Written for Line {
    fn written(&self) -> Vec<u8> {
        self.0.clone().into_bytes()
    }
    fn read(bytes: &[u8]) -> Result<Self, Unread> {
        let text = String::from_utf8(bytes.to_vec());
        text.map(Self)
            .map_err(|why| Unread::Damaged(why.to_string()))
    }
}
impl App for Diary {
    fn frame(&mut self, ctx: &Context<'_>) {
        ctx.body(false, |ui| {
            ui.label(&format!("Dear diary: {}", self.line.get().0));
            ui.label(&format!("Opened {} times", self.times));
            if ui.primary(100.0, "Write") {
                self.line.edit(|line| line.0.push('x'));
            }
            if ui.primary(100.0, "Draft") {
                self.draft.push('x');
            }
            if ui.primary(100.0, "Lock up") {
                self.locker.as_ref().unwrap().lock();
            }
        });
    }
    fn dirty(&self) -> bool {
        !self.draft.is_empty()
    }
    fn save(&self, saved: &mut Saved<'_>) {
        saved.set("times", self.times.to_string());
    }
    fn mark(&self) -> Option<Icon> {
        self.opened.as_ref().map(|_| Icon::Log)
    }
}

fn diary(host: &Host<'_>, _: Harness, args: Vec<OsString>) -> Result<Box<dyn App>, String> {
    let times = host.saved("times").and_then(|times| times.parse().ok());
    Ok(Box::new(Diary {
        line: host.store().document("line.txt"),
        draft: String::new(),
        opened: args.first().map(|arg| arg.to_string_lossy().into_owned()),
        times: times.unwrap_or(0) + 1,
        locker: host.locker(),
    }))
}

fn spec() -> AppSpec {
    AppSpec {
        name: "Diary",
        app_id: "test.diary",
        ..AppSpec::default()
    }
}

/// Scratch folders for one test at a time, as each looks at what is in them.
struct Alone(
    crate::testing::Folders,
    #[allow(dead_code)] MutexGuard<'static, ()>,
);
impl std::ops::Deref for Alone {
    type Target = crate::testing::Folders;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
fn alone() -> Alone {
    static ONE: Mutex<()> = Mutex::new(());
    let turn = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    Alone(crate::testing::Folders::new(), turn)
}

fn gate(safe: &Arc<InMemory>) -> Bench<Gate> {
    let safe: Arc<dyn Safe> = safe.clone();
    let args = vec!["today".into()];
    Setup::new()
        .size(700.0, 500.0)
        .start(move |host| Gate::over(&spec(), diary, host, Harness::default(), args, safe, None))
}

/// Draws until `what` is on the page.
fn until(bench: &mut Bench<Gate>, what: &str) {
    let began = Instant::now();
    while !bench.shows(what) {
        assert!(began.elapsed() < Duration::from_secs(10), "never {what:?}");
        thread::sleep(Duration::from_millis(5));
        bench.step();
    }
}

fn unlock(bench: &mut Bench<Gate>, passphrase: &str) {
    bench.fill(word(Word::Passphrase), passphrase);
    bench.step();
    bench.press("Unlock");
}

#[test]
fn nothing_starts_until_the_safe_is_open_and_nothing_stays_once_it_locks() {
    let scratch = alone();
    let safe = Arc::new(InMemory::new(Seal::Locked, "sesame"));
    let mut bench = gate(&safe);
    until(&mut bench, "Unlock");
    assert!(bench.app().running.is_none());
    assert!(!bench.dirty());

    unlock(&mut bench, "open up");
    until(&mut bench, word(Word::WrongPassphrase));
    assert!(bench.app().running.is_none());

    unlock(&mut bench, "sesame");
    until(&mut bench, "Dear diary: ");
    assert!(bench.app().passphrase.is_empty());
    assert_eq!(bench.app().mark(), Some(Icon::Log), "what it is to open");
    bench.press("Write");
    until(&mut bench, "Dear diary: x");

    // Its own button locks it, and saves first.
    bench.press("Lock up");
    until(&mut bench, "Unlock");
    assert_eq!(safe.seal(), Seal::Locked);
    assert!(bench.app().running.is_none());
    assert!(!bench.shows("Dear diary"));

    unlock(&mut bench, "sesame");
    until(&mut bench, "Dear diary: x");
    until(&mut bench, "Opened 2 times");
    assert_eq!(safe.read("line.txt").unwrap(), Some(b"x".to_vec()));
    drop(bench);

    // Not a word of it lies in the open.
    let mut names = Vec::new();
    let mut folders = vec![scratch.data(), scratch.config(), scratch.cache()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            match entry.path() {
                path if path.is_dir() => folders.push(path),
                path => names.push(path.file_name().unwrap().to_owned()),
            }
        }
    }
    // The lock is empty, and the settings are the theme every app shares.
    let shared = ["store.lock", "settings.toml", "settings.schema.toml"];
    names.retain(|name| !shared.iter().any(|shared| name == shared));
    assert_eq!(names, Vec::<OsString>::new());
}

#[test]
fn work_that_is_not_saved_waits_unseen_for_the_safe_to_open_again() {
    let _scratch = alone();
    let safe = Arc::new(InMemory::new(Seal::Open, "sesame"));
    let mut bench = gate(&safe);
    until(&mut bench, "Dear diary: ");
    bench.press("Draft");
    // Another app locks the safe.
    safe.lock();
    until(&mut bench, word(Word::KeptUnsaved));
    assert!(!bench.shows("Dear diary"));
    assert!(bench.dirty(), "the host asks before it closes this");

    unlock(&mut bench, "sesame");
    until(&mut bench, "Opened 1 times");
    assert!(bench.dirty());
}

#[test]
fn a_change_the_safe_no_longer_takes_is_kept_and_saved_later() {
    let _scratch = alone();
    let safe = Arc::new(InMemory::new(Seal::Open, "sesame"));
    let mut bench = gate(&safe);
    until(&mut bench, "Dear diary: ");
    bench.press("Write");
    safe.lock();
    let shelf = bench.app().running.as_ref().unwrap().shelf.clone();
    assert!(matches!(shelf.store().finish(), Kept::Failed(_)));
    until(&mut bench, word(Word::KeptUnsaved));

    unlock(&mut bench, "sesame");
    until(&mut bench, "Dear diary: x");
    assert_eq!(shelf.store().finish(), Kept::Saved);
    assert_eq!(safe.read("line.txt").unwrap(), Some(b"x".to_vec()));
}

#[test]
fn a_page_says_when_there_is_no_vault_or_no_answer() {
    let _scratch = alone();
    let safe = Arc::new(InMemory::new(Seal::Missing, "sesame"));
    let mut bench = gate(&safe);
    until(&mut bench, word(Word::NoVault));
    safe.set(Seal::Unreachable("it went home".to_owned()));
    until(&mut bench, "it went home");
    safe.set(Seal::Open);
    until(&mut bench, "Dear diary: ");
}

#[test]
fn a_registration_that_is_private_is_made_up_on_a_bench_and_refused_in_the_open() {
    fn never(_: &'static str) -> Arc<dyn Safe> {
        panic!("a test must not reach the person's safe")
    }
    let private = AppSpec {
        private: Some(never),
        ..spec()
    };
    let registration = Registration::new(private, diary);
    let open = |fixture: Option<&str>| {
        let mut harness = Harness::default();
        harness.fixture = fixture.map(str::to_owned);
        let bench = Setup::new().open(registration, harness, Vec::new());
        bench.unwrap()
    };
    assert!(open(None).shows("Dear diary: "));
    assert!(open(Some("locked")).shows("Unlock"));
    let refused = crate::app::hosted::run(private, |_| -> Gate { unreachable!() });
    assert!(refused.unwrap_err().contains("run_private"));
}

/// What the app had before it was private, in the open.
fn plain(scratch: &Alone, name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let path = scratch.data().join("test.diary").join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, bytes).unwrap();
    path
}

fn trashed(scratch: &Alone, name: &str) -> Option<Vec<u8>> {
    let root = scratch.data().parent().unwrap().to_owned();
    let trash = root.join("home/XDG_DATA_HOME/Trash/files");
    std::fs::read(trash.join(name)).ok()
}

#[test]
fn a_plain_file_is_sealed_and_only_then_put_in_the_trash() {
    let scratch = alone();
    let line = plain(&scratch, "line.txt", b"old");
    let backup = plain(&scratch, "line.txt.bak", b"older");
    let safe = Arc::new(InMemory::new(Seal::Locked, "sesame"));
    let mut bench = gate(&safe);
    until(&mut bench, "Unlock");
    assert!(line.exists(), "nothing moves while the safe is locked");
    unlock(&mut bench, "sesame");
    until(&mut bench, "Dear diary: old");
    assert_eq!(safe.read("line.txt").unwrap(), Some(b"old".to_vec()));
    assert!(!line.exists() && !backup.exists());
    assert_eq!(trashed(&scratch, "line.txt"), Some(b"old".to_vec()));
    assert_eq!(trashed(&scratch, "line.txt.bak"), Some(b"older".to_vec()));
    let told = format!("{} {}", word(Word::PlainInTrash), line.display());
    until(&mut bench, &told);
    drop(bench);

    // It is said once.
    let mut bench = gate(&safe);
    until(&mut bench, "Dear diary: old");
    bench.steps(3);
    assert!(!bench.shows(&told));
}

#[test]
fn a_plain_file_stays_when_the_safe_has_something_else_or_it_cannot_be_read() {
    let scratch = alone();
    let line = plain(&scratch, "line.txt", b"old");
    let safe = Arc::new(InMemory::new(Seal::Open, "sesame"));
    safe.write("line.txt", b"newer").unwrap();
    let mut bench = gate(&safe);
    until(&mut bench, "Dear diary: newer");
    until(
        &mut bench,
        &format!("{} {}", word(Word::PlainLeft), line.display()),
    );
    assert_eq!(std::fs::read(&line).unwrap(), b"old");
    assert_eq!(safe.read("line.txt").unwrap(), Some(b"newer".to_vec()));
    drop(bench);

    // The start before this one sealed it and then ended.
    safe.write("line.txt", b"old").unwrap();
    let mut bench = gate(&safe);
    until(&mut bench, "Dear diary: old");
    assert!(!line.exists());
    assert_eq!(trashed(&scratch, "line.txt"), Some(b"old".to_vec()));
    drop(bench);

    let damaged = plain(&scratch, "line.txt", b"\xff");
    let safe = Arc::new(InMemory::new(Seal::Open, "sesame"));
    let mut bench = gate(&safe);
    until(&mut bench, "Dear diary: ");
    bench.press("Write");
    let running = bench.app().running.as_ref().unwrap();
    running.shelf.finish();
    assert_eq!(std::fs::read(&damaged).unwrap(), b"\xff");
    assert_eq!(safe.read("line.txt").unwrap(), None);
}

/// Takes nothing, or gives back something else.
struct Broken(bool);
impl Safe for Broken {
    fn wait(&self, _: Option<&Seal>) -> Seal {
        thread::sleep(Duration::from_millis(5));
        Seal::Open
    }
    fn unlock(&self, _: &str) -> Result<(), Refusal> {
        Ok(())
    }
    fn lock(&self) {}
    fn read(&self, _: &str) -> std::io::Result<Option<Vec<u8>>> {
        Ok(None)
    }
    fn write(&self, _: &str, _: &[u8]) -> std::io::Result<()> {
        match self.0 {
            true => Ok(()),
            false => Err(std::io::Error::other("full")),
        }
    }
}

#[test]
fn a_plain_file_stays_when_the_safe_does_not_hold_it() {
    use crate::app::store::Store;
    let scratch = alone();
    let line = plain(&scratch, "line.txt", b"old");
    for takes in [false, true] {
        let store = Store::in_safe(Arc::new(Broken(takes)), line.parent().map(Into::into));
        let document = store.document::<Line>("line.txt");
        assert!(!document.writable());
        assert_eq!(std::fs::read(&line).unwrap(), b"old");
        assert_eq!(store.plain(), []);
    }
}
