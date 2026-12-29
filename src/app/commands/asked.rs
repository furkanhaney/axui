//! Reads a command and has it answered.
use super::shown::{self, Reply, Said};
use super::words::{self, instead, LIST, REFUSED_VERBS, SHOW, THING_VERBS};
use super::{
    consent, deliver, is_verb, Action, Commands, Does, Edit, Editing, Field, Given, Kind, Reason,
    Refusal, Row, Thing, Value,
};
use crate::app::runtime::AppSpec;
use std::cmp::Ordering;
use std::collections::HashSet;

/// The things a host itself has: the apps that answer commands, and every command.
pub(super) const APPS: &str = "apps";
pub(super) const COMMANDS: &str = "commands";
const APP_FIELDS: &[Field] = &[
    Field::new("name", Kind::Text, "what its window is called"),
    Field::new("things", Kind::Text, "the things it holds"),
    Field::new("actions", Kind::Text, "what else it does"),
    Field::new(
        "access",
        Kind::Choice(&ACCESS),
        "open to any command, or private: the person allowed it, refused it, or is asked first",
    ),
    Field::new("app-id", Kind::Text, "its id, the same for good").detail(),
    Field::new("about", Kind::Text, "what the app is").detail(),
];
const ACCESS: [&str; 4] = ["open", "allowed", "refused", "asks"];
const COMMAND_FIELDS: &[Field] = &[
    Field::new("app", Kind::Text, "the app it is for"),
    Field::new("thing", Kind::Text, "what it is about; none for an action").detail(),
    Field::new("verb", Kind::Text, "what it does").detail(),
    Field::new("changes", Kind::YesNo, "it changes something"),
    Field::new("about", Kind::Text, "what the thing is, or the action does"),
    Field::new(
        "takes",
        Kind::Text,
        "what follows it; [what may be left out]",
    )
    .detail(),
];

fn wrong(why: impl Into<String>) -> Refusal {
    Refusal::because(Reason::Wrong, why)
}

/// Answers a command to a host with these apps, the first of `args` naming one.
/// `program` is how the host is started. `None` when `args` ask for no command,
/// such as when there are none.
#[must_use]
pub fn among(program: &str, specs: &[AppSpec], args: &[String]) -> Option<Reply> {
    let first = args.first().filter(|word| !word.starts_with('-'))?;
    if first == APPS {
        let said = apps(program, specs, &args[1..]);
        return Some(shown::reply(said, args));
    }
    if first == COMMANDS {
        let about = "every command of every app";
        let line = format!("{program} {COMMANDS}");
        let rows = || Ok(every(specs));
        let said = of_thing(
            &line,
            COMMANDS,
            about,
            COMMAND_FIELDS,
            &[],
            &args[1..],
            rows,
        );
        return Some(shown::reply(said, args));
    }
    let named = |spec: &&AppSpec| !spec.commands.is_empty() && spec.commands.name == first;
    Some(match specs.iter().find(named) {
        Some(spec) => answer(&format!("{program} {first}"), spec, &args[1..]),
        None => {
            let why = format!("no app called {first} answers commands; see {program} {APPS} list");
            shown::reply(Err(wrong(why)), args)
        }
    })
}

fn apps(program: &str, specs: &[AppSpec], args: &[String]) -> Result<Said, Refusal> {
    let line = format!("{program} {APPS}");
    let mut rows: Vec<Row> = Vec::new();
    for spec in specs.iter().filter(|spec| !spec.commands.is_empty()) {
        let Commands {
            name,
            things,
            actions,
            ..
        } = spec.commands;
        let things: Vec<&str> = things.iter().map(|thing| thing.name).collect();
        let actions: Vec<&str> = actions.iter().map(|action| action.verb.word()).collect();
        let values: [Value; 6] = [
            spec.name.into(),
            things.join(" ").into(),
            actions.join(" ").into(),
            access(spec).into(),
            spec.app_id.into(),
            spec.about.into(),
        ];
        rows.push(Row::new(name, values));
    }
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    let about = "the apps that answer commands";
    of_thing(&line, APPS, about, APP_FIELDS, &[], args, || Ok(rows))
}

/// Whether commands may use the app, in one of the words of [`ACCESS`]. None when
/// the person's answers cannot be read.
fn access(spec: &AppSpec) -> Option<&'static str> {
    if spec.private.is_none() {
        return Some("open");
    }
    match consent::allowed(spec.app_id).ok()? {
        Some(true) => Some("allowed"),
        Some(false) => Some("refused"),
        None => Some("asks"),
    }
}

/// Every command of these apps, by app. The id is the command as it is written.
fn every(specs: &[AppSpec]) -> Vec<Row> {
    let mut all: Vec<&Commands> = specs.iter().map(|spec| &spec.commands).collect();
    all.retain(|commands| !commands.is_empty());
    all.sort_by_key(|commands| commands.name);
    let mut rows = Vec::new();
    for commands in all {
        let app = commands.name;
        let row = |of: Option<&str>, verb: &str, changes: bool, about: &str, takes: String| {
            let words: Vec<&str> = [Some(app), of, Some(verb)].into_iter().flatten().collect();
            let values: [Value; 6] = [
                app.into(),
                of.into(),
                verb.into(),
                changes.into(),
                about.into(),
                Some(takes).filter(|takes| !takes.is_empty()).into(),
            ];
            Row::new(words.join(" "), values)
        };
        for thing in commands.things {
            let own =
                |verb, changes, takes| row(Some(thing.name), verb, changes, thing.about, takes);
            rows.push(own(LIST, false, String::new()));
            rows.push(own(SHOW, false, "<id>".to_owned()));
            for edit in thing.edits {
                let fields = thing.fields.iter().filter(|field| !field.fixed);
                let takes = match edit {
                    Editing::Add => shown::usage(fields, true),
                    Editing::Set => format!("<id> {}", shown::usage(fields, false)),
                    Editing::Remove | Editing::Restore => "<id>".to_owned(),
                };
                rows.push(own(edit.word(), true, takes));
            }
        }
        for act in commands.actions {
            let takes = shown::usage(act.takes.iter(), true);
            rows.push(row(None, act.verb.word(), act.changes, act.about, takes));
        }
    }
    rows
}

/// Answers a command to this app. `line` is what comes before `args`.
#[must_use]
pub fn answer(line: &str, spec: &AppSpec, args: &[String]) -> Reply {
    shown::reply(said(line, spec, args), args)
}

/// Answers `args` if they are a command to the app itself, rather than a file to
/// open in its window.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn own(program: &str, spec: &AppSpec, args: &[String]) -> Option<Reply> {
    let first = args.first()?;
    let commands = &spec.commands;
    let known = commands.things.iter().any(|thing| thing.name == first)
        || commands.actions.iter().any(|act| act.verb.word() == first);
    // A thing misspelled, or a verb the app does not have, is no file either.
    let meant = is_verb(first) || args.get(1).is_some_and(|word| is_verb(word));
    let asked = !commands.is_empty() && !first.starts_with('-') && (known || meant);
    asked.then(|| answer(program, spec, args))
}

fn said(line: &str, spec: &AppSpec, args: &[String]) -> Result<Said, Refusal> {
    let commands = &spec.commands;
    let Some(first) = args.first().filter(|word| !word.starts_with('-')) else {
        return match args.iter().find(|word| *word != "--help") {
            Some(stray) => Err(wrong(format!(
                "{stray} goes after a command; see {line} --help"
            ))),
            None => Ok(Said::Help(shown::app_help(line, spec))),
        };
    };
    let line = format!("{line} {first}");
    if let Some(thing) = commands.things.iter().find(|thing| thing.name == first) {
        may(spec, args)?;
        let Thing {
            name,
            about,
            fields,
            rows,
            edits,
        } = *thing;
        let editing = args
            .get(1)
            .and_then(|verb| edits.iter().find(|edit| edit.word() == verb));
        return match editing {
            Some(editing) if !asks_help(args) => of_edit(&line, spec, thing, *editing, &args[2..]),
            _ => of_thing(&line, name, about, fields, edits, &args[1..], rows),
        };
    }
    if let Some(action) = commands.actions.iter().find(|act| act.verb.word() == first) {
        may(spec, args)?;
        return of_action(&line, action, &args[1..]);
    }
    let things = commands.things.iter().map(|thing| thing.name);
    let actions = commands.actions.iter().map(|action| action.verb.word());
    let known: Vec<&str> = things.chain(actions).collect();
    Err(wrong(format!(
        "{} has no {first}; it has {}",
        commands.name,
        known.join(", ")
    )))
}

/// A private app's things stay with the person until they let commands use it. Its
/// help is for anyone.
fn may(spec: &AppSpec, args: &[String]) -> Result<(), Refusal> {
    match asks_help(args) {
        true => Ok(()),
        false => consent::check(spec),
    }
}

fn asks_help(args: &[String]) -> bool {
    args.iter().any(|word| word == "--help")
}

fn of_thing(
    line: &str,
    name: &str,
    about: &str,
    fields: &'static [Field],
    edits: &'static [Editing],
    args: &[String],
    rows: impl FnOnce() -> Result<Vec<Row>, Refusal>,
) -> Result<Said, Refusal> {
    let verb = args.first().map(String::as_str);
    if verb.is_none() || asks_help(args) {
        return Ok(Said::Help(shown::thing_help(line, about, fields, edits)));
    }
    let verb = verb.unwrap_or_default();
    match verb {
        LIST => {
            let asked = Listing::read(fields, &args[1..])?;
            let mut rows = checked(name, fields, rows()?)?;
            rows.retain(|row| asked.keeps(row));
            let (fields, mut rows) = match asked.count {
                Some(place) => (COUNT_FIELDS, counted(fields, place, &rows)),
                None => (fields, rows),
            };
            if let Some((place, down)) = asked.sort {
                let kind = kind(fields, place);
                rows.sort_by(|a, b| order(kind, &cell(a, place), &cell(b, place), down));
            }
            let total = rows.len();
            rows.truncate(asked.limit.unwrap_or(total));
            Ok(Said::Rows {
                fields,
                rows,
                total,
                failed: None,
            })
        }
        SHOW => {
            let rest: Vec<&String> = args[1..].iter().filter(|word| *word != "--json").collect();
            let [id] = rest[..] else {
                return Err(wrong(format!("write {line} {SHOW} <id>")));
            };
            if id.starts_with("--") {
                return Err(wrong(format!(
                    "{SHOW} has no {id}; write {line} {SHOW} <id>"
                )));
            }
            let rows = checked(name, fields, rows()?)?;
            let row = rows.into_iter().find(|row| row.id == *id);
            let why = || Refusal::new(format!("no {id} in {name}; see {line} {LIST}"));
            Ok(Said::One(fields, row.ok_or_else(why)?))
        }
        _ => {
            let mut has = vec![LIST, SHOW];
            has.extend(edits.iter().map(|edit| edit.word()));
            let all = has.join(", ");
            Err(wrong(match instead(&REFUSED_VERBS, verb) {
                Some(yes) if has.contains(&yes) => format!("{verb} is called {yes}: {line} {yes}"),
                None if !THING_VERBS.contains(&verb) => {
                    format!("{name} has no verb {verb}; it has {all}")
                }
                _ => format!("{name} cannot be changed so; it has {all}"),
            }))
        }
    }
}

/// Changes one row, and answers with it: as it now is, or as it was if it is gone.
fn of_edit(
    line: &str,
    spec: &AppSpec,
    thing: &Thing,
    editing: Editing,
    args: &[String],
) -> Result<Said, Refusal> {
    let Thing {
        name, fields, rows, ..
    } = *thing;
    let word = editing.word();
    let (id, rest) = match (editing, args.first()) {
        (Editing::Add, _) => (None, args),
        (_, Some(id)) if !id.starts_with("--") => (Some(id), &args[1..]),
        _ => return Err(wrong(format!("write {line} {word} <id>"))),
    };
    let takes: Vec<&Field> = match editing {
        Editing::Add | Editing::Set => fields.iter().filter(|field| !field.fixed).collect(),
        Editing::Remove | Editing::Restore => Vec::new(),
    };
    let given = told(line, &takes, true, rest)?;
    for field in takes.iter().filter(|field| field.needed) {
        let empty = given
            .value(field.name)
            .is_some_and(|value| *value == Value::None);
        if empty || (id.is_none() && !given.has(field.name)) {
            return Err(Refusal::of(field.name, "this is needed"));
        }
    }
    if editing == Editing::Set && given.values.is_empty() {
        return Err(wrong(format!("write {line} {word} <id> --field value")));
    }
    let before = match id {
        None => None,
        Some(id) => {
            let row = checked(name, fields, rows()?)?
                .into_iter()
                .find(|row| row.id == *id);
            let why = || Refusal::new(format!("no {id} in {name}; see {line} {LIST}"));
            Some(row.ok_or_else(why)?)
        }
    };
    if given.dry {
        let blank = || Row::new("new", vec![Value::None; fields.len()]);
        let mut row = before.unwrap_or_else(blank);
        for (field, value) in fields.iter().zip(&mut row.values) {
            if let Some(given) = given.value(field.name) {
                value.clone_from(given);
            }
        }
        return Ok(Said::One(fields, row));
    }
    let id = id.cloned().unwrap_or_default();
    let edit = Edit {
        thing: name.to_owned(),
        does: match editing {
            Editing::Add => Does::Add(given),
            Editing::Set => Does::Set(id, given),
            Editing::Remove => Does::Remove(id),
            Editing::Restore => Does::Restore(id),
        },
    };
    let id = deliver(spec, &edit, spec.commands.edit)?;
    let after = checked(name, fields, rows()?)?
        .into_iter()
        .find(|row| row.id == id);
    let lost = || {
        Refusal::new(format!(
            "a fault in the app: {id} is not in {name} afterwards"
        ))
    };
    after
        .or(before)
        .ok_or_else(lost)
        .map(|row| Said::One(fields, row))
}

fn of_action(line: &str, action: &Action, args: &[String]) -> Result<Said, Refusal> {
    if asks_help(args) {
        return Ok(Said::Help(shown::action_help(line, action)));
    }
    let takes: Vec<&Field> = action.takes.iter().collect();
    let given = told(line, &takes, action.changes, args)?;
    let missing = |field: &&Field| {
        field.needed
            && given
                .value(field.name)
                .is_none_or(|value| *value == Value::None)
    };
    if let Some(field) = action.takes.iter().find(missing) {
        return Err(Refusal::of(field.name, "this is needed"));
    }
    let answer = (action.run)(&given)?;
    let rows = checked(action.verb.word(), action.gives, answer.rows)?;
    Ok(Said::Rows {
        fields: action.gives,
        total: rows.len(),
        rows,
        failed: answer.failed,
    })
}

/// The fields that `args` give values to.
fn told(line: &str, takes: &[&Field], changes: bool, args: &[String]) -> Result<Given, Refusal> {
    let mut given = Given::default();
    let mut words = args.iter();
    while let Some(word) = words.next() {
        if word == "--json" {
            continue;
        }
        if word == "--dry-run" && changes {
            given.dry = true;
            continue;
        }
        let name = word.strip_prefix("--").unwrap_or_default();
        let Some(field) = takes.iter().find(|field| field.name == name) else {
            let known = instead(&words::REFUSED_FIELDS, name)
                .filter(|yes| takes.iter().any(|field| field.name == *yes));
            return Err(wrong(match known {
                Some(yes) => format!("{word} is called --{yes}"),
                None => format!("nothing here is called {word}; see {line} --help"),
            }));
        };
        if given.has(field.name) {
            return Err(Refusal::of(field.name, "given twice"));
        }
        let missing = || Refusal::of(field.name, "its value is missing");
        let value = read(field, words.next().ok_or_else(missing)?)?;
        given.values.push((field.name.to_owned(), value));
    }
    Ok(given)
}

/// A value as it is written on a command line. An empty one is none.
fn read(field: &Field, text: &str) -> Result<Value, Refusal> {
    let no = |what: &str| Refusal::of(field.name, format!("{text:?} is not {what}"));
    if text.is_empty() {
        return Ok(Value::None);
    }
    match field.kind {
        Kind::Text => Ok(text.into()),
        Kind::Whole => text
            .parse()
            .map(Value::Whole)
            .map_err(|_| no("a whole number")),
        Kind::Number => match text.parse::<f64>() {
            Ok(number) if number.is_finite() => Ok(Value::Number(number)),
            _ => Err(no("a number")),
        },
        Kind::YesNo => match text {
            "yes" => Ok(Value::YesNo(true)),
            "no" => Ok(Value::YesNo(false)),
            _ => Err(no("yes or no")),
        },
        Kind::Choice(words) => match words.contains(&text) {
            true => Ok(text.into()),
            false => Err(no(&format!("one of {}", words.join(", ")))),
        },
    }
}

/// The rows, if they are what the app said they would be.
fn checked(of: &str, fields: &[Field], rows: Vec<Row>) -> Result<Vec<Row>, Refusal> {
    let fits = |(field, value): (&Field, &Value)| match (field.kind, value) {
        (_, Value::None)
        | (Kind::Text, Value::Text(_))
        | (Kind::Whole, Value::Whole(_))
        | (Kind::YesNo, Value::YesNo(_)) => true,
        (Kind::Number, Value::Number(number)) => number.is_finite(),
        (Kind::Choice(words), Value::Text(text)) => words.contains(&text.as_str()),
        _ => false,
    };
    let good =
        |row: &Row| row.values.len() == fields.len() && fields.iter().zip(&row.values).all(fits);
    let fault = |row: &Row, what| {
        let why = format!("a fault in the app: {} in {of} {what}", row.id);
        Err(Refusal::new(why))
    };
    if let Some(row) = rows.iter().find(|row| !good(row)) {
        return fault(row, "is not made of its fields");
    }
    let mut ids = HashSet::new();
    match rows.iter().find(|row| !ids.insert(row.id.as_str())) {
        Some(row) => fault(row, "is there twice"),
        None => Ok(rows),
    }
}

/// Where a value is in a row: the id, or a field.
pub(super) type Place = Option<usize>;

fn cell(row: &Row, place: Place) -> Value {
    place.map_or_else(|| row.id.as_str().into(), |i| row.values[i].clone())
}

/// What is in a place, the id being text.
fn kind(fields: &[Field], place: Place) -> Kind {
    place.map_or(Kind::Text, |i| fields[i].kind)
}

const COUNT_FIELDS: &[Field] = &[Field::new("count", Kind::Whole, "how many rows have it")];

/// How many rows have each value of a place, in the order of the values. The id is
/// the value as `--where` takes it: nothing, where there is none.
fn counted(fields: &[Field], place: Place, rows: &[Row]) -> Vec<Row> {
    let kind = kind(fields, place);
    let mut values: Vec<Value> = rows.iter().map(|row| cell(row, place)).collect();
    values.sort_by(|a, b| order(kind, a, b, false));
    let same = values.chunk_by(|a, b| a == b);
    same.map(|same| Row::new(shown::plain(&same[0]), [same.len().into()]))
        .collect()
}

/// What `--where` asks of a value.
pub(super) enum Test {
    Is(Value),
    /// From the first to the second, both among them. None is no end.
    Within(Value, Value),
}
impl Test {
    pub(super) fn holds(&self, value: &Value) -> bool {
        let (from, to) = match self {
            Self::Is(wanted) => return value == wanted,
            Self::Within(from, to) => (from, to),
        };
        let up = |a: &Value, b: &Value| order(Kind::Text, a, b, false).is_le();
        // A day has all its hours in it, and a month its days.
        let part = |of: &Value| match (value, of) {
            (Value::Text(value), Value::Text(of)) => value.starts_with(of.as_str()),
            _ => false,
        };
        *value != Value::None
            && (*from == Value::None || up(from, value))
            && (*to == Value::None || up(value, to) || part(to))
    }
}

/// The options of `list`.
#[derive(Default)]
struct Listing {
    /// A place, what is asked of the value there, and whether it is to be so.
    only: Vec<(Place, Test, bool)>,
    /// In small letters.
    text: Option<String>,
    /// A place, and whether the largest comes first.
    sort: Option<(Place, bool)>,
    limit: Option<usize>,
    /// The place whose values are counted, in place of the rows.
    count: Option<Place>,
}

impl Listing {
    fn read(fields: &[Field], args: &[String]) -> Result<Self, Refusal> {
        let mut asked = Self::default();
        let mut sort: Option<&String> = None;
        let mut words = args.iter();
        while let Some(word) = words.next() {
            if word == "--json" {
                continue;
            }
            let option = word.strip_prefix("--").unwrap_or_default();
            if !["where", "match", "sort", "limit", "count"].contains(&option) {
                let why = format!(
                    "{LIST} has no {word}; it has --where, --match, --count, --sort, --limit and --json"
                );
                return Err(wrong(why));
            }
            let missing = || Refusal::of(option, "its value is missing");
            let text = words.next().ok_or_else(missing)?;
            match option {
                "where" => asked.only.push(only(fields, text)?),
                "match" => asked.text = Some(text.to_lowercase()),
                "sort" => sort = Some(text),
                "count" if asked.count.is_some() => {
                    return Err(Refusal::of(option, "given twice"));
                }
                "count" => asked.count = Some(place(fields, option, text)?),
                _ => {
                    let limit = text.parse();
                    let why = |_| Refusal::of(option, format!("{text:?} is not a whole number"));
                    asked.limit = Some(limit.map_err(why)?);
                }
            }
        }
        if let Some(text) = sort {
            let (name, down) = match text.strip_prefix('-') {
                Some(name) => (name, true),
                None => (text.as_str(), false),
            };
            // Counted values are all that is left to sort.
            let there = asked.count.map_or(fields, |_| COUNT_FIELDS);
            asked.sort = Some((place(there, "sort", name)?, down));
        }
        Ok(asked)
    }
    fn keeps(&self, row: &Row) -> bool {
        let is = |(place, test, is): &(Place, Test, bool)| test.holds(&cell(row, *place)) == *is;
        let found = |text: &String| {
            let has = |value: &Value| shown::plain(value).to_lowercase().contains(text);
            row.id.to_lowercase().contains(text) || row.values.iter().any(has)
        };
        self.only.iter().all(is) && self.text.as_ref().is_none_or(found)
    }
}

fn place(fields: &[Field], option: &str, name: &str) -> Result<Place, Refusal> {
    if name == "id" {
        return Ok(None);
    }
    let found = fields.iter().position(|field| field.name == name);
    let names: Vec<&str> = fields.iter().map(|field| field.name).collect();
    let why = || {
        let yes = instead(&words::REFUSED_FIELDS, name);
        match yes.filter(|yes| names.contains(yes)) {
            Some(yes) => format!("{name} is called {yes}"),
            None => format!("no field {name}; there are id, {}", names.join(", ")),
        }
    };
    found.map(Some).ok_or_else(|| Refusal::of(option, why()))
}

/// `FIELD=VALUE`, `FIELD!=VALUE` or `FIELD=FROM..TO`. No value is a field that has
/// none.
pub(super) fn only(fields: &[Field], text: &str) -> Result<(Place, Test, bool), Refusal> {
    let why = || Refusal::of("where", format!("{text:?} is not FIELD=VALUE"));
    let (name, value) = text.split_once(['=', '<', '>']).ok_or_else(why)?;
    if !text[name.len()..].starts_with('=') {
        let how = format!("write {name}=12.. for 12 or more, {name}=..12 for 12 or less");
        return Err(Refusal::of("where", how));
    }
    let (name, is) = match name.strip_suffix('!') {
        Some(name) => (name, false),
        None => (name, true),
    };
    let place = place(fields, "where", name)?;
    let Some(i) = place else {
        return Ok((place, Test::Is(value.into()), is));
    };
    let field = &fields[i];
    let read = |value: &str| {
        read(field, value).map_err(|no| Refusal::of("where", format!("{name}: {}", no.why)))
    };
    let test = match ends(field.kind, value) {
        Some((from, to)) => {
            let (from, to) = (read(from)?, read(to)?);
            let both = from != Value::None && to != Value::None;
            if both && order(field.kind, &from, &to, false).is_gt() {
                let why = format!("{name}: {value} has its smaller end last");
                return Err(Refusal::of("where", why));
            }
            Test::Within(from, to)
        }
        None => Test::Is(read(value)?),
    };
    Ok((place, test, is))
}

/// The two ends of `FROM..TO`, of which one may be left out. Numbers have them, and
/// texts that are dates or times: any other may have the dots in it.
fn ends(kind: Kind, value: &str) -> Option<(&str, &str)> {
    let (from, to) = value.split_once("..")?;
    let moment = |text: &str| {
        text.is_empty()
            || text.starts_with(|c: char| c.is_ascii_digit())
                && text
                    .chars()
                    .all(|c| c.is_ascii_digit() || "-:T".contains(c))
    };
    let fits = match kind {
        Kind::Whole | Kind::Number => true,
        Kind::Text => moment(from) && moment(to),
        Kind::YesNo | Kind::Choice(_) => false,
    };
    (fits && !(from.is_empty() && to.is_empty())).then_some((from, to))
}

/// What has no value comes last, whichever way the others go. The words of a choice
/// go as the app has them, such as from bronze to gold.
fn order(kind: Kind, a: &Value, b: &Value, down: bool) -> Ordering {
    let up = match (a, b) {
        (Value::None, Value::None) => return Ordering::Equal,
        (Value::None, _) => return Ordering::Greater,
        (_, Value::None) => return Ordering::Less,
        (Value::Whole(a), Value::Whole(b)) => a.cmp(b),
        (Value::Number(a), Value::Number(b)) => a.total_cmp(b),
        (Value::YesNo(a), Value::YesNo(b)) => a.cmp(b),
        (Value::Text(a), Value::Text(b)) => match kind {
            Kind::Choice(words) => {
                let at = |text: &String| words.iter().position(|word| word == text);
                at(a).cmp(&at(b))
            }
            _ => a.cmp(b),
        },
        _ => shown::plain(a).cmp(&shown::plain(b)),
    };
    match down {
        true => up.reverse(),
        false => up,
    }
}
