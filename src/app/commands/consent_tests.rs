use super::super::{answer, Changes, Commands, Does, Edit, Editing, Field, Kind, Row, Thing};
use super::*;
use crate::app::private::{InMemory, Safe};
use crate::app::store::{json, Document, Kept, Store, Unread, Written};
use std::sync::mpsc::channel;
use std::sync::{Arc, OnceLock};

const ID: &str = "org.rasat.test.Diary";

fn safe() -> Arc<InMemory> {
    static SAFE: OnceLock<Arc<InMemory>> = OnceLock::new();
    let new = || Arc::new(InMemory::new(Seal::Locked, "sesame"));
    SAFE.get_or_init(new).clone()
}

#[derive(Default)]
struct Lines(Vec<String>);
impl Written for Lines {
    fn written(&self) -> Vec<u8> {
        json::wrapped(&self.0, 1)
    }
    fn read(bytes: &[u8]) -> Result<Self, Unread> {
        json::unwrapped(bytes, 1).map(Self)
    }
}

fn diary() -> AppSpec {
    const DAYS: Thing = Thing {
        name: "days",
        about: "one line each",
        fields: &[Field::new("title", Kind::Text, "what it was like").needed()],
        rows: || {
            let lines = Store::of(&diary()).document::<Lines>("days.json");
            let row = |(i, line): (usize, &String)| Row::new(i.to_string(), [line.clone().into()]);
            Ok(lines.get().0.iter().enumerate().map(row).collect())
        },
        edits: &[Editing::Add],
    };
    AppSpec {
        name: "Diary",
        app_id: ID,
        private: Some(|_| safe()),
        commands: Commands {
            name: "diary",
            things: &[DAYS],
            actions: &[],
            edit: |store, edit| {
                let mut lines = store.document::<Lines>("days.json");
                Ok(write(&mut lines, edit))
            },
        },
        ..AppSpec::default()
    }
}
fn write(lines: &mut Document<Lines>, edit: &Edit) -> String {
    if let Does::Add(given) = &edit.does {
        let line = given.text("title").unwrap_or_default().to_owned();
        lines.edit(|lines| lines.0.push(line));
    }
    (lines.get().0.len() - 1).to_string()
}

fn ask(line: &str) -> (u8, String) {
    let args: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
    let reply = answer("diary", &diary(), &args);
    (reply.code, reply.out + &reply.err)
}
fn refused(line: &str, why: &str) {
    let (code, said) = ask(line);
    assert!(code == 3 && said.contains(why), "{code} {said}");
}

#[test]
fn the_person_is_asked_once_and_the_safe_must_be_open() {
    if std::env::var_os("XDG_RUNTIME_DIR").is_none() {
        return;
    }
    let _folders = crate::app::folders::alone();
    // No host is open to ask.
    assert_eq!(ask("days --help").0, 0);
    refused("days list", "open Mosaic");
    refused("days add --title fine", "open Mosaic");

    let (woken, wakes) = channel();
    let host = Changes::<Plea>::listen(&data_dir(HOST), move || {
        let _ = woken.send(());
    });
    let hears = |answer: Option<bool>| {
        let command = std::thread::spawn(|| ask("days list"));
        wakes.recv().expect("woken");
        let (plea, asked) = host.take().expect("a plea");
        assert_eq!(plea.app, ID);
        if let Some(may) = answer {
            allow(&plea.app, may).expect("noted");
        }
        asked.made(&Kept::Saved, "");
        command.join().expect("an answer")
    };
    // They put it off: the next command has them asked again.
    let (code, said) = hears(None);
    assert!(code == 3 && said.contains("got no answer"), "{said}");
    let (code, said) = hears(Some(false));
    assert!(code == 3 && said.contains("Settings"), "{said}");
    // From now on the answer stands, and nobody is asked.
    refused("days list", "may not use Diary");
    allow(ID, true).expect("noted");
    refused("days list", "the vault is locked");
    safe().set(Seal::Missing);
    refused("days list", "no vault yet");
    safe().set(Seal::Open);
    assert_eq!(ask("days list").0, 0);

    // What is added is in the safe, and nowhere in the open.
    assert_eq!(ask("days add --title fine").0, 0);
    assert!(ask("days list").1.contains("fine"));
    assert!(safe().read("days.json").expect("open").is_some());
    let folder = data_dir(ID);
    assert!(!folder.join("days.json").exists());

    // An open app has the store, and makes the change itself.
    let store = Store::of(&diary());
    let mut lines = store.document::<Lines>("days.json");
    let (woken, wakes_app) = channel();
    let app = Changes::<Edit>::listen(&folder, move || {
        let _ = woken.send(());
    });
    let command = std::thread::spawn(|| ask("days add --title better"));
    wakes_app.recv().expect("woken");
    let (edit, asked) = app.take().expect("a change");
    let id = write(&mut lines, &edit);
    asked.made(&lines.save_now(), id);
    assert_eq!(command.join().expect("an answer").0, 0);
    assert!(ask("days list").1.contains("better"));

    allow(ID, false).expect("noted");
    refused("days add --title more", "may not use Diary");
}
