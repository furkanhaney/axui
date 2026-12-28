use super::*;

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
    assert!(wrong("book people delete 1").contains("only be read"));
    assert!(wrong("book people add").contains("only be read"));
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
    assert!(ask("apps show book").out.contains("things   people\n"));
    assert_eq!(among("host", &[book()], &[]), None);
    assert_eq!(among("host", &[book()], &words("--help")), None);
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
fn a_private_app_only_explains_itself() {
    let spec = AppSpec {
        private: Some(|_| unreachable!("nothing opens the safe")),
        ..book()
    };
    let ask = |line: &str| answer("book", &spec, &words(line));
    assert_eq!(ask("people list").code, 3);
    assert_eq!(ask("check --fail no").code, 3);
    assert_eq!(ask("people --help").code, 0);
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
