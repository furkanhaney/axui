use super::*;
use crate::app::store::Store;

const PEOPLE: Thing = Thing {
    name: "people",
    about: "those in the book",
    fields: &[
        Field::new("name", Kind::Text, "their name"),
        Field::new("age", Kind::Whole, "in years"),
        Field::new("group", Kind::Choice(&["home", "work"]), "where from"),
        Field::new("friend", Kind::YesNo, "a friend"),
        Field::new("about", Kind::Text, "more").detail(),
    ],
    rows: || {
        let row = |id: &str, name: &str, age: Option<i64>, group: &str, friend: bool| {
            let values: [Value; 5] = [
                name.into(),
                age.into(),
                group.into(),
                friend.into(),
                "said \"hi\"\nand left".into(),
            ];
            Row::new(id, values)
        };
        Ok(vec![
            row("1", "Ada", Some(36), "work", true),
            row("2", "Bo", None, "home", false),
            row("3", "Cy", Some(7), "home", true),
        ])
    },
    edits: &[],
};
const CHECK: Action = Action {
    verb: Verb::Check,
    about: "fails when told to",
    takes: &[
        Field::new("fail", Kind::YesNo, "whether to").needed(),
        Field::new("most", Kind::Whole, "a number"),
        Field::new("share", Kind::Number, "another"),
        Field::new("name", Kind::Text, "a text"),
    ],
    gives: &[Field::new("most", Kind::Whole, "what was given")],
    changes: false,
    run: |given| {
        if given.text("name") == Some("nobody") {
            return Err(Refusal::new("nobody is there"));
        }
        assert!(given.number("share").is_none_or(|share| share > 0.0));
        Ok(Answer {
            rows: vec![Row::new("x", [given.whole("most").into()])],
            failed: (given.yes("fail") == Some(true)).then(|| "it failed".to_owned()),
        })
    },
};

fn book() -> AppSpec {
    AppSpec {
        name: "Book",
        about: "people",
        commands: Commands {
            name: "book",
            things: &[PEOPLE],
            actions: &[CHECK],
            edit: no_edits,
        },
        ..AppSpec::default()
    }
}
fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}
fn ask(line: &str) -> Reply {
    among("host", &[AppSpec::default(), book()], &words(line)).expect("a command")
}
/// The ids a person sees listed.
fn ids(line: &str) -> String {
    let reply = ask(line);
    assert_eq!(reply.code, 0, "{reply:?}");
    let ids = reply.out.lines().skip(1);
    ids.map(|line| line.split(' ').next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join(" ")
}
fn wrong(line: &str) -> String {
    let reply = ask(line);
    assert_eq!((reply.code, reply.out.as_str()), (2, ""), "{reply:?}");
    reply.err
}

#[test]
fn a_list_is_a_table_with_numbers_by_their_last_digit() {
    let reply = ask("book people list");
    let expected = "id  name  age  group  friend\n\
                    1   Ada    36  work   yes\n\
                    2   Bo      -  home   no\n\
                    3   Cy      7  home   yes\n";
    assert_eq!((reply.out.as_str(), reply.code), (expected, 0));
}

#[test]
fn a_list_can_be_narrowed_sorted_and_cut() {
    assert_eq!(ids("book people list --where group=home"), "2 3");
    assert_eq!(
        ids("book people list --where group=home --where friend=yes"),
        "3"
    );
    assert_eq!(ids("book people list --where id!=2"), "1 3");
    assert_eq!(ids("book people list --where age="), "2");
    assert_eq!(ids("book people list --match ADA"), "1");
    // What has no value is last both ways.
    assert_eq!(ids("book people list --sort age"), "3 1 2");
    assert_eq!(ids("book people list --sort -age"), "1 3 2");
    let cut = ask("book people list --limit 1");
    assert_eq!((cut.out.lines().count(), cut.err.as_str()), (2, "1 of 3\n"));
    let none = ask("book people list --match zz");
    assert_eq!(
        (none.out.as_str(), none.err.as_str(), none.code),
        ("", "nothing found\n", 0)
    );
}

#[test]
fn a_range_has_both_its_ends_and_may_lack_one() {
    assert_eq!(ids("book people list --where age=7..36"), "1 3");
    assert_eq!(ids("book people list --where age=8.."), "1");
    assert_eq!(ids("book people list --where age=..35"), "3");
    // No age is in no range.
    assert_eq!(ids("book people list --where age!=8.."), "2 3");
    assert!(wrong("book people list --where age=9..7").contains("smaller end last"));
    assert!(wrong("book people list --where age=..").contains("a whole number"));
    assert!(wrong("book people list --where age=7..x").contains("age: \"x\" is not"));
    assert!(wrong("book people list --where age>=7").contains("age=12.. for 12 or more"));
    assert!(wrong("book people list --where group=home..work").contains("home, work"));
}

#[test]
fn a_range_of_dates_has_the_whole_of_its_last_day() {
    let fields = [Field::new("date", Kind::Text, "when")];
    let kept = |text: &str, value: &str| {
        let (_, test, is) = asked::only(&fields, text).expect("good");
        test.holds(&value.into()) == is
    };
    assert!(kept("date=2026-12-01..2026-12-28", "2026-12-28T14:30"));
    assert!(kept("date=2026-11..2026-12", "2026-12-28"));
    assert!(!kept("date=2026-12-01..2026-12-28", "2026-12-29"));
    assert!(!kept("date=2026-12-28..", "2026-12-27"));
    // Dots in any other text are its own.
    assert!(kept("date=../up", "../up"));
}

#[test]
fn values_can_be_counted_in_place_of_their_rows() {
    let count = |line: &str| ask(&format!("book people list --count {line}")).out;
    assert_eq!(count("group"), "id    count\nhome      2\nwork      1\n");
    assert_eq!(
        count("group --where age=1.."),
        "id    count\nhome      1\nwork      1\n"
    );
    // What has no value is counted too, last, and `--where age=` finds it.
    assert_eq!(count("age"), "id  count\n7       1\n36      1\n-       1\n");
    assert!(count("age --json").contains("{\"id\":\"\",\"count\":1}"));
    assert!(count("group --sort -count --limit 1").contains("home"));
    assert_eq!(
        ids("book people list --sort count --count group"),
        "work home"
    );
    assert!(wrong("book people list --count group --sort age").contains("there are id, count"));
    assert!(wrong("book people list --count years").contains("no field years"));
}

#[test]
fn json_has_every_field_and_how_many_there_are() {
    let reply = ask("book people list --where id=2 --json");
    let expected = "{\"ok\":true,\"total\":1,\"rows\":[{\"id\":\"2\",\"name\":\"Bo\",\"age\":null,\
                    \"group\":\"home\",\"friend\":false,\"about\":\"said \\\"hi\\\"\\nand left\"}]}\n";
    assert_eq!(reply.out, expected);
    assert_eq!(ask("book people show 2 --json").out, expected);
    assert!(ask("book people list --limit 1 --json")
        .out
        .contains("\"total\":3"));
    for line in [
        "book people show 9 --json",
        "book people list --limit x --json",
        "nowhere --json",
    ] {
        let reply = ask(line);
        let read: serde_json::Value = serde_json::from_str(&reply.out).expect("JSON");
        assert_eq!(read["ok"], false);
        assert!(read["error"]["why"].is_string());
        assert_eq!(reply.err, "");
    }
}

#[test]
fn show_has_the_details_a_list_leaves_out() {
    let reply = ask("book people show 1");
    assert!(
        reply.out.contains("about   said \"hi\" and left\n"),
        "{}",
        reply.out
    );
    let none = ask("book people show 9");
    assert_eq!(
        (none.code, none.err.as_str()),
        (1, "no 9 in people; see host book people list\n")
    );
    assert!(wrong("book people show").contains("show <id>"));
}

#[test]
fn a_command_written_wrong_says_what_is_right() {
    assert!(wrong("book people ls").contains("ls is called list"));
    assert!(wrong("book people delete 1").contains("it has list, show"));
    assert!(wrong("book people add").contains("it has list, show"));
    assert!(wrong("book people dance").contains("no verb dance"));
    assert!(wrong("book persons list").contains("it has people, check"));
    assert!(wrong("nowhere people list").contains("host apps list"));
    assert!(wrong("book people list --where years=3").contains("name, age, group"));
    assert!(wrong("book people list --where description=3").contains("called about"));
    assert!(wrong("book people list --where group=club").contains("home, work"));
    assert!(wrong("book people list --where age").contains("FIELD=VALUE"));
    assert!(wrong("book people list --limit").contains("missing"));
    assert!(wrong("book people list --max 3").contains("--limit"));
    let stray = ask("book --json");
    assert!(stray.code == 2 && stray.out.contains("--help"));
}

#[test]
fn an_action_gets_checked_values_and_can_fail() {
    let done = ask("book check --fail no --most 3");
    assert_eq!((done.out.as_str(), done.code), ("id  most\nx      3\n", 0));
    let failed = ask("book check --fail yes");
    assert_eq!((failed.err.as_str(), failed.code), ("it failed\n", 1));
    let json = ask("book check --fail yes --json").out;
    assert!(json.starts_with("{\"ok\":false,\"error\":{\"kind\":\"failed\",\"why\":\"it failed\"}"));
    assert_eq!(ask("book check --fail no --name nobody").code, 1);
    assert!(wrong("book check").contains("--fail: this is needed"));
    assert!(wrong("book check --fail maybe").contains("yes or no"));
    assert!(wrong("book check --fail no --fail no").contains("twice"));
    assert!(wrong("book check --fail no --share NaN").contains("a number"));
    assert!(wrong("book check --speed 3").contains("--speed"));
}

#[test]
fn help_is_there_at_every_level() {
    for line in ["book", "book --help"] {
        let help = ask(line).out;
        assert!(help.contains("people  those in the book"), "{help}");
        assert!(help.contains("check  fails when told to"), "{help}");
    }
    for line in [
        "book people",
        "book people --help",
        "book people list --help",
    ] {
        let help = ask(line).out;
        assert!(help.contains("host book people show <id>"), "{help}");
        assert!(help.contains("home or work"), "{help}");
    }
    let help = ask("book check --help").out;
    assert!(
        help.contains("--fail   whether to (yes or no, needed)"),
        "{help}"
    );
}

#[test]
fn a_host_lists_only_the_apps_that_answer() {
    assert_eq!(ids("apps list"), "book");
    let shown = ask("apps show book").out;
    assert!(shown.contains("things   people\n"), "{shown}");
    assert!(shown.contains("access   open\n"), "{shown}");
    assert_eq!(among("host", &[book()], &[]), None);
    assert_eq!(among("host", &[book()], &words("--help")), None);
}

#[test]
fn a_host_lists_every_command_as_it_is_written() {
    let all = ask("commands list --json").out;
    for id in ["book people list", "book people show", "book check"] {
        assert!(all.contains(&format!("{{\"id\":\"{id}\"")), "{all}");
    }
    assert!(all.contains("\"total\":3"), "{all}");
    let takes = "--fail yes|no [--most number] [--share number] [--name text]";
    assert!(all.contains(takes), "{all}");
    let changing = ask("commands list --where changes=yes");
    assert_eq!((changing.out.as_str(), changing.code), ("", 0));
    let named = Commands {
        name: "commands",
        ..book().commands
    };
    let taken = AppSpec {
        commands: named,
        ..book()
    };
    assert_eq!(faults(&[taken]).len(), 1, "a host has that name");
}

#[test]
fn an_apps_own_program_tells_a_command_from_a_file() {
    let own = |line: &str| own("book", &book(), &words(line));
    assert_eq!(own("people list"), Some(ask("book people list")));
    assert_eq!(own("persons list").map(|reply| reply.code), Some(2));
    assert_eq!(own("list").map(|reply| reply.code), Some(2));
    assert_eq!(own("notes.txt"), None);
    assert_eq!(own("--version"), None);
    let none = AppSpec::default();
    assert_eq!(super::own("app", &none, &words("people list")), None);
}

#[test]
fn rows_that_are_not_what_was_said_are_a_fault() {
    const ODD: Thing = Thing {
        rows: || Ok(vec![Row::new("1", [Value::Whole(3)])]),
        ..PEOPLE
    };
    let mut spec = book();
    spec.commands.things = &[ODD];
    let reply = answer("book", &spec, &words("people list"));
    assert!(reply.code == 1 && reply.err.contains("not made of its fields"));
    const TWICE: Thing = Thing {
        fields: &[],
        rows: || Ok(vec![Row::new("1", []), Row::new("1", [])]),
        ..PEOPLE
    };
    spec.commands.things = &[TWICE];
    let reply = answer("book", &spec, &words("people list"));
    assert!(reply.code == 1 && reply.err.contains("there twice"));
}

#[test]
fn names_that_stray_are_found() {
    assert_eq!(faults(&[AppSpec::default(), book()]), Vec::<String>::new());
    assert_eq!(
        faults(&[book(), book()]),
        ["book: another app has this name"]
    );
    const ODD: Thing = Thing {
        name: "delete",
        about: "",
        fields: &[
            Field::new("day", Kind::Text, "a day"),
            Field::new("json", Kind::Text, ""),
            Field::new("Big", Kind::Text, "big"),
            Field::new("Big", Kind::Text, "big"),
        ],
        ..PEOPLE
    };
    let mut spec = book();
    spec.commands.name = "My Book";
    spec.commands.things = &[ODD];
    let found = faults(&[spec]).join("\n");
    for fault in [
        "is no command word",
        "delete: no name for a thing",
        "delete: no help",
        "--day: it is called --date everywhere",
        "--json: an option has this name",
        "--json: no help",
        "--Big: no name for a field",
        "--Big: twice",
    ] {
        assert!(found.contains(fault), "{fault} not in\n{found}");
    }
}

#[test]
fn no_refused_word_is_used_here() {
    for (no, yes) in words::REFUSED_VERBS {
        assert!(!words::THING_VERBS.contains(&no));
        assert!(Verb::ALL.iter().all(|verb| verb.word() != no));
        assert!(is_verb(yes) && words::instead(&words::REFUSED_VERBS, yes).is_none());
    }
    for (_, yes) in words::REFUSED_FIELDS {
        assert_eq!(words::instead(&words::REFUSED_FIELDS, yes), None);
    }
}

#[test]
fn only_an_action_that_changes_something_can_run_dry() {
    const SEND: Action = Action {
        verb: Verb::Send,
        changes: true,
        takes: &[],
        run: |given| {
            let failed = given.dry().then(|| "dry".to_owned());
            Ok(Answer {
                failed,
                ..Answer::default()
            })
        },
        ..CHECK
    };
    assert!(wrong("book check --fail no --dry-run").contains("--dry-run"));
    let mut spec = book();
    spec.commands.actions = &[SEND];
    let ask = |line: &str| answer("book", &spec, &words(line));
    assert_eq!(ask("send").code, 0);
    assert_eq!(ask("send --dry-run").err, "dry\n");
    assert!(ask("send --help").out.contains("--dry-run"));
}

/// What the tests below change: a number, kept as text.
#[derive(Default)]
struct Sum(i64);
impl crate::app::store::Written for Sum {
    fn written(&self) -> Vec<u8> {
        self.0.to_string().into_bytes()
    }
    fn read(bytes: &[u8]) -> Result<Self, crate::app::store::Unread> {
        let text = String::from_utf8_lossy(bytes);
        let damaged = |_| crate::app::store::Unread::Damaged(String::new());
        text.parse().map(Self).map_err(damaged)
    }
}
fn add(store: &crate::app::store::Store, more: &i64) -> Result<String, Refusal> {
    store.document::<Sum>("sum").edit(|sum| sum.0 += more);
    Ok(sum_id())
}
fn sum_id() -> String {
    "sum".to_owned()
}
fn sum(folder: &std::path::Path) -> String {
    std::fs::read_to_string(folder.join("sum")).unwrap_or_default()
}

#[test]
fn a_change_is_saved_while_the_app_is_closed() {
    let dir = tempfile::tempdir().expect("a folder");
    for _ in 0..2 {
        assert_eq!(change::deliver_in("Sum", dir.path(), &3, add), Ok(sum_id()));
    }
    assert_eq!(sum(dir.path()), "6");
    let no = |_: &_, _: &i64| Err(Refusal::new("too much"));
    let refused = change::deliver_in("Sum", dir.path(), &3, no);
    assert_eq!(
        refused.map_err(|why| why.to_string()),
        Err("too much".to_owned())
    );
}

#[test]
fn a_document_that_cannot_be_read_is_not_taken_for_an_empty_one() {
    let store = Store::in_memory().with_bytes("shelf", "{broken");
    assert!(document::<Shelf>(&store, "shelf").is_err());
    assert!(document::<Shelf>(&store, "other").is_ok());
    let dir = tempfile::tempdir().expect("a folder");
    let _open = Store::in_folder(dir.path());
    // The open app has the store: this one can only be read, and is.
    assert!(document::<Shelf>(&Store::in_folder(dir.path()), "shelf").is_ok());
}

#[cfg(unix)]
#[test]
fn an_open_app_makes_the_change_itself() {
    if std::env::var_os("XDG_RUNTIME_DIR").is_none() {
        return;
    }
    let dir = tempfile::tempdir().expect("a folder");
    let folder = dir.path().to_owned();
    let store = Store::in_folder(&folder);
    let mut document = store.document::<Sum>("sum");
    let (woken, wakes) = std::sync::mpsc::channel();
    let changes = Changes::<i64>::listen(&folder, move || drop(woken.send(())));
    let untouched = |_: &Store, _: &i64| panic!("the app has the store");
    let from = |change: serde_json::Value| {
        let folder = folder.clone();
        std::thread::spawn(move || {
            let untouched = |_: &Store, _: &serde_json::Value| panic!("the app has the store");
            change::deliver_in("Sum", &folder, &change, untouched)
        })
    };

    let done = from(4.into());
    wakes.recv().expect("woken");
    let (more, asked) = changes.take().expect("a change");
    document.edit(|sum| sum.0 += more);
    asked.made(&document.save_now(), "row 1");
    assert_eq!(done.join().expect("an answer"), Ok("row 1".to_owned()));
    assert_eq!(sum(&folder), "4");

    // One the app does not make, one it cannot read and one it lets go.
    let refused = from(5.into());
    wakes.recv().expect("woken");
    let (_, asked) = changes.take().expect("a change");
    // It arrives whole, so the command ends as it would with the app closed.
    let why = Refusal::of("most", "not five");
    asked.refuse(&why);
    assert_eq!(refused.join().expect("an answer"), Err(why));
    let odd = from("words".into());
    wakes.recv().expect("woken");
    assert!(changes.take().is_none());
    assert!(odd.join().expect("an answer").is_err());
    let dropped = from(6.into());
    wakes.recv().expect("woken");
    drop(changes.take());
    assert!(dropped.join().expect("an answer").is_err());

    // It has the store, and no longer listens.
    drop(changes);
    let deaf = change::deliver_in("Sum", &folder, &7, untouched);
    assert_eq!(deaf.expect_err("unreachable").reason, Reason::Unreachable);
    drop((document, store));
    assert_eq!(change::deliver_in("Sum", &folder, &7, add), Ok(sum_id()));
    assert_eq!(sum(&folder), "11");
}

/// A shelf of books in a folder of its own: one line each, `!` before one that is
/// archived.
#[derive(Default, Clone)]
struct Shelf(Vec<(String, bool)>);
impl crate::app::store::Written for Shelf {
    fn written(&self) -> Vec<u8> {
        serde_json::to_vec(&self.0).unwrap_or_default()
    }
    fn read(bytes: &[u8]) -> Result<Self, crate::app::store::Unread> {
        let damaged = |why: serde_json::Error| crate::app::store::Unread::Damaged(why.to_string());
        serde_json::from_slice(bytes).map(Self).map_err(damaged)
    }
}
fn shelve(store: &Store, edit: &Edit) -> Result<String, Refusal> {
    let mut shelf = store.document::<Shelf>("shelf");
    let mut books = shelf.get().clone();
    let place = |id: &String| id.parse::<usize>().unwrap_or_default();
    let id = match &edit.does {
        Does::Add(given) => {
            books
                .0
                .push((given.text("title").unwrap_or_default().to_owned(), false));
            (books.0.len() - 1).to_string()
        }
        Does::Set(id, given) => {
            given.put("title", &mut books.0[place(id)].0);
            id.clone()
        }
        Does::Remove(id) | Does::Restore(id) => {
            books.0[place(id)].1 = matches!(edit.does, Does::Remove(_));
            id.clone()
        }
    };
    shelf.set(books);
    Ok(id)
}

#[test]
fn a_thing_is_changed_one_row_at_a_time() {
    fn spec() -> AppSpec {
        const BOOKS: Thing = Thing {
            name: "books",
            about: "on the shelf",
            fields: &[
                Field::new("title", Kind::Text, "its title").needed(),
                Field::new("archived", Kind::YesNo, "put away").fixed(),
            ],
            rows: || {
                let shelf = Store::of(&spec()).document::<Shelf>("shelf").get().clone();
                let row = |(i, (title, archived)): (usize, (String, bool))| {
                    Row::new(i.to_string(), [title.into(), archived.into()])
                };
                Ok(shelf.0.into_iter().enumerate().map(row).collect())
            },
            edits: &[
                Editing::Add,
                Editing::Set,
                Editing::Remove,
                Editing::Restore,
            ],
        };
        AppSpec {
            name: "Shelf",
            app_id: "org.rasat.test.Shelf",
            commands: Commands {
                name: "shelf",
                things: &[BOOKS],
                actions: &[],
                edit: shelve,
            },
            ..AppSpec::default()
        }
    }
    let _folders = crate::app::folders::alone();
    assert_eq!(faults(&[spec()]), Vec::<String>::new());
    let ask = |line: &str| answer("shelf", &spec(), &words(line));
    let row = |line: &str| {
        let reply = ask(&format!("{line} --json"));
        assert_eq!(reply.code, 0, "{reply:?}");
        let read: serde_json::Value = serde_json::from_str(&reply.out).expect("JSON");
        let row = &read["rows"][0];
        format!("{} {} {}", row["id"], row["title"], row["archived"])
    };
    assert_eq!(
        row("books add --title Emma --dry-run"),
        "\"new\" \"Emma\" null"
    );
    assert_eq!(ask("books list").err, "nothing found\n");
    assert_eq!(row("books add --title Emma"), "\"0\" \"Emma\" false");
    assert_eq!(
        row("books set 0 --title Dune --dry-run"),
        "\"0\" \"Dune\" false"
    );
    assert_eq!(row("books show 0"), "\"0\" \"Emma\" false");
    assert_eq!(row("books set 0 --title Dune"), "\"0\" \"Dune\" false");
    assert_eq!(row("books remove 0"), "\"0\" \"Dune\" true");
    assert_eq!(row("books restore 0"), "\"0\" \"Dune\" false");

    let err = |line: &str| ask(line).err;
    assert!(err("books add").contains("--title: this is needed"));
    let empty = ["books", "set", "0", "--title", ""].map(str::to_owned);
    assert!(answer("shelf", &spec(), &empty)
        .err
        .contains("--title: this is needed"));
    assert!(err("books add --title A --archived yes").contains("nothing here is called"));
    assert!(err("books set 0").contains("--field value"));
    assert!(err("books set").contains("set <id>"));
    assert!(err("books remove 7").contains("no 7 in books"));
    assert!(err("books remove 0 --title A").contains("nothing here is called"));
    assert!(err("books delete 0").contains("delete is called remove"));
    let help = ask("books --help").out;
    assert!(help.contains("books set <id> --field value") && help.contains("itself: archived"));
}
