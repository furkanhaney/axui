//! What a host does with an app's store, on either backend.
use super::{Bench, Did, Setup};
use crate::app::hosted::{App, Context, Folder, Host, Key, Registration, Shortcut};
use crate::app::runtime::{AppSpec, Harness};
use crate::app::store::{Document, Kept, Store, Unread, Written};

#[derive(Clone, Debug, Default, PartialEq)]
struct Words(String);
impl Written for Words {
    fn written(&self) -> Vec<u8> {
        self.0.clone().into_bytes()
    }
    fn read(bytes: &[u8]) -> Result<Self, Unread> {
        let text = String::from_utf8(bytes.to_vec());
        text.map(Self).map_err(|e| Unread::Damaged(e.to_string()))
    }
}

struct Pad(Document<Words>);
impl Pad {
    fn new(host: &Host<'_>) -> Self {
        Self(host.store().document("pad.txt"))
    }
}
impl App for Pad {
    fn frame(&mut self, ctx: &Context<'_>) {
        ctx.body(false, |ui| {
            if ui.button(90.0, "Write") {
                self.0.edit(|words| words.0.push('x'));
            }
        });
    }
}

const SPEC: AppSpec = AppSpec {
    name: "Pad",
    about: "",
    version: "",
    app_id: "test.Pad",
    size: [400.0, 300.0],
    min_size: [100.0, 100.0],
    maximized: false,
    icon: None,
    fonts: &[],
    schema: None,
    host_palettes: None,
    flags: &[],
    verbs: &[],
    commands: crate::app::commands::Commands::NONE,
    positional: crate::app::runtime::Positional::None,
    renderer: crate::app::runtime::Renderer::Glow,
    keeps: Folder::Own,
    media: &[],
    private: None,
};

#[test]
fn an_app_finds_what_it_kept_and_the_host_knows_what_is_not_saved() {
    let store = Store::in_memory().with_bytes("pad.txt", "a");
    let mut pad = Setup::new().store(store.clone()).start(Pad::new);
    assert_eq!(pad.app().0.get().0, "a");
    assert!(!pad.dirty());
    pad.press("Write");
    assert!(pad.dirty(), "the app says nothing of it itself");
    pad.save();
    assert!(!pad.dirty());
    assert_eq!(store.bytes("pad.txt").as_deref(), Some(&b"ax"[..]));
}

#[test]
fn a_guest_stays_unsaved_while_saving_fails() {
    let store = Store::in_memory();
    let register = Registration::new(SPEC, |host, _, _| Ok(Box::new(Pad::new(host))));
    let setup = Setup::new().store(store.clone());
    let opened: Result<Bench<super::Guest>, _> =
        setup.open(register, Harness::default(), Vec::new());
    let mut pad = opened.unwrap();
    store.refuse(Some("disk full"));
    pad.press("Write");
    pad.save();
    assert!(pad.dirty());
    assert_eq!(store.state(), Kept::Failed("disk full".to_owned()));
    store.refuse(None);
    pad.exit();
    assert_eq!(store.bytes("pad.txt").as_deref(), Some(&b"x"[..]));
}

/// A window with one pad in a tab.
struct Desk(crate::app::hosted::Guest);
impl App for Desk {
    fn frame(&mut self, ctx: &Context<'_>) {
        self.0.show(ctx);
    }
    fn guests(&mut self) -> Vec<&mut crate::app::hosted::Guest> {
        vec![&mut self.0]
    }
}

#[test]
fn a_tab_is_marked_when_a_save_fails_and_not_for_each_one_under_way() {
    let store = Store::in_memory();
    let guests = store.clone();
    let mut desk = Setup::new().start(move |host| {
        crate::app::hosted::shelf::on_a_bench(Some(guests));
        let register = Registration::new(SPEC, |host, _, _| Ok(Box::new(Pad::new(host))));
        Desk(
            host.admit(register, Harness::default(), Vec::new())
                .unwrap(),
        )
    });
    desk.press("Write");
    assert!(desk.app().0.dirty(), "closing now would lose it");
    assert!(!desk.app().0.shows_dirty(), "it is about to be saved");
    store.refuse(Some("disk full"));
    store.finish();
    assert!(desk.app().0.dirty() && desk.app().0.shows_dirty());
    store.refuse(None);
    store.finish();
    assert!(!desk.app().0.dirty() && !desk.app().0.shows_dirty());
}

#[test]
fn a_bench_without_a_store_has_an_empty_one_of_its_own() {
    let mut first = Setup::new().start(Pad::new);
    first.press("Write");
    first.save();
    let second = Setup::new().start(Pad::new);
    assert_eq!(second.app().0.get().0, "");
}

#[test]
fn a_page_says_when_work_is_not_kept_and_stops_once_it_is() {
    use crate::app::store::{Kept, Records, Store};
    struct Log(Records<String>);
    impl App for Log {
        fn frame(&mut self, ctx: &Context<'_>) {
            ctx.kept(&self.0.state());
            ctx.body(false, |ui| ui.label("the log"));
        }
    }
    let store = Store::in_memory();
    let setup = Setup::new().store(store.clone());
    let mut bench = setup.start(|host| Log(host.store().records("log").0));
    bench.step();
    assert!(!bench.shows("no space"));
    store.refuse(Some("no space"));
    bench.app_mut().0.add(&"one".to_owned());
    assert!(matches!(store.finish(), Kept::Failed(_)));
    bench.step();
    let trouble = Kept::Failed("no space".to_owned()).trouble().unwrap();
    assert!(bench.shows(&trouble) && bench.shows("the log"));
    store.refuse(None);
    store.finish();
    bench.step();
    assert!(!bench.shows(&trouble));
}

#[test]
fn a_window_whose_work_cannot_be_saved_asks_before_it_closes() {
    let store = Store::in_memory();
    let setup = Setup::new().window(AppSpec::default()).store(store.clone());
    let mut bench = setup.start(Pad::new);
    store.refuse(Some("disk full"));
    bench.press("Write");
    bench.ask_to_close();
    assert_eq!(bench.did(), [Did::StayedOpen]);
    bench.step();
    assert!(bench.shows("disk full"));
    bench.press("Try again");
    assert!(!bench.did().contains(&Did::Closed));
    bench.press("Keep open");
    bench.step();
    assert!(!bench.shows("Keep open"));
    bench.key(Shortcut::Command, Key::Q);
    bench.step();
    bench.press("Close without saving");
    assert!(bench.did().contains(&Did::Closed));
}

#[test]
fn a_window_closes_at_once_when_what_waits_can_be_saved() {
    let store = Store::in_memory();
    let setup = Setup::new().window(AppSpec::default()).store(store.clone());
    let mut bench = setup.start(Pad::new);
    bench.press("Write");
    bench.ask_to_close();
    assert_eq!(bench.did(), [Did::Closed]);
    assert_eq!(store.bytes("pad.txt").as_deref(), Some(&b"x"[..]));
}
