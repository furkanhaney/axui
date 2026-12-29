//! What an app answers from the command line, for a person or an agent.
//!
//! An app says what it holds, as [`Thing`]s with [`Field`]s, and what it does,
//! as [`Action`]s: once, in [`AppSpec::commands`]. The rest is here and the same
//! for every app: how a command is written, its options, its help, the table a
//! person reads, the JSON a program reads and the exit codes. An app never sees
//! an argument as text and never prints.
//!
//! ```text
//! <app> <thing> list [--where FIELD=VALUE] [--match TEXT] [--sort FIELD] [--limit N]
//! <app> <thing> list --where FIELD=FROM..TO --count FIELD
//! <app> <thing> show <id>
//! <app> <thing> add --field value …       and set <id>, remove <id>, restore <id>
//! <app> <action> [--field value]
//! ```
//!
//! A host answers for itself too: `apps list` names the apps that have commands, and
//! `commands list` every command there is, with what it takes.
//!
//! `<app>` is a host such as Mosaic and the app's [`Commands::name`], or the
//! app's own program. With `--json` the answer is one line:
//! `{"ok":true,"total":2,"rows":[…]}`, or
//! `{"ok":false,"error":{"kind":"wrong","why":"…"}}`.
//!
//! The process ends with 0 when it is done, 1 when the app refused or what it
//! checked failed, 2 when the command was written wrong, 3 when it is not allowed
//! and 4 when the app is open but cannot be reached. The words are in `words.rs`: a verb is one of [`Verb`], and an app
//! cannot make up another.
//!
//! A command that changes something [`deliver`]s it, to the app if it is open.
//! A thing that says so in [`Thing::edits`] is also changed one row at a time, with
//! `add`, `set`, `remove` and `restore`. Each reaches the app as an [`Edit`]: closed,
//! through [`Commands::edit`]; open, from its [`Changes`]. Both call one function on
//! the app's model.
//!
//! A command opens the app's documents with [`document`], which refuses one that
//! cannot be read.
//!
//! A private app's commands are answered once the person allowed it, which they are
//! asked by the host: see [`consent`].
use super::runtime::AppSpec;
use super::store::Store;
use serde::{Deserialize, Serialize};
use std::fmt;

mod asked;
mod change;
pub mod consent;
mod shown;
#[cfg(test)]
mod tests;
mod words;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use asked::own;
pub use asked::{among, answer};
pub use change::{deliver, document, Asked, Changes};
pub(crate) use shown::section as help_section;
pub use shown::Reply;
pub use words::Verb;

/// All that one app answers.
#[derive(Clone, Copy)]
pub struct Commands {
    /// What a host calls the app: one word or a few joined by `-`, the same for
    /// good.
    pub name: &'static str,
    pub things: &'static [Thing],
    pub actions: &'static [Action],
    /// Makes a change to one of [`Self::things`] in the app's store, and answers
    /// with the id of its row. [`no_edits`] if none can be changed.
    pub edit: fn(&Store, &Edit) -> Result<String, Refusal>,
}

/// For [`Commands::edit`], where nothing can be changed.
///
/// # Errors
///
/// Always.
pub fn no_edits(_: &Store, _: &Edit) -> Result<String, Refusal> {
    Err(Refusal::new("nothing here can be changed"))
}

impl Commands {
    pub const NONE: Self = Self {
        name: "",
        things: &[],
        actions: &[],
        edit: no_edits,
    };
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.things.is_empty() && self.actions.is_empty()
    }
}

/// One kind of thing the app holds, such as entries. Every row also has an id.
#[derive(Clone, Copy)]
pub struct Thing {
    /// In the plural: `entries`, `weigh-ins`.
    pub name: &'static str,
    /// One line for the help.
    pub about: &'static str,
    pub fields: &'static [Field],
    /// All of them, in the order the app would show them.
    pub rows: fn() -> Result<Vec<Row>, Refusal>,
    /// How it can be changed.
    pub edits: &'static [Editing],
}

/// How a row can be changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Editing {
    Add,
    Set,
    /// Only where the row can be brought back, by [`Editing::Restore`] or in the
    /// window; or where the app has always let go of it for good.
    Remove,
    Restore,
}
impl Editing {
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Set => "set",
            Self::Remove => "remove",
            Self::Restore => "restore",
        }
    }
}

/// One change to one row, already checked against the thing's fields.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Edit {
    /// The [`Thing::name`].
    pub thing: String,
    pub does: Does,
}

/// What an [`Edit`] does. The texts are ids of rows that are there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Does {
    Add(Given),
    Set(String, Given),
    Remove(String),
    Restore(String),
}

/// Something the app does.
#[derive(Clone, Copy)]
pub struct Action {
    pub verb: Verb,
    /// One line for the help.
    pub about: &'static str,
    /// What it is told.
    pub takes: &'static [Field],
    /// What the rows of its answer have.
    pub gives: &'static [Field],
    /// It changes something, so it also takes `--dry-run`: see [`Given::dry`].
    pub changes: bool,
    pub run: fn(&Given) -> Result<Answer, Refusal>,
}

/// One named value of a thing, or one that an action takes.
#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub(crate) name: &'static str,
    pub(crate) kind: Kind,
    pub(crate) help: &'static str,
    pub(crate) needed: bool,
    pub(crate) detail: bool,
    pub(crate) fixed: bool,
}

impl Field {
    #[must_use]
    pub const fn new(name: &'static str, kind: Kind, help: &'static str) -> Self {
        Self {
            name,
            kind,
            help,
            needed: false,
            detail: false,
            fixed: false,
        }
    }
    /// An action does not start without it, and no row is without it.
    #[must_use]
    pub const fn needed(self) -> Self {
        Self {
            needed: true,
            ..self
        }
    }
    /// The app works it out, so `add` and `set` do not take it.
    #[must_use]
    pub const fn fixed(self) -> Self {
        Self {
            fixed: true,
            ..self
        }
    }
    /// Left out of a person's list, for what is long. It is in `show`, and in
    /// JSON.
    #[must_use]
    pub const fn detail(self) -> Self {
        Self {
            detail: true,
            ..self
        }
    }
}

/// What the value of a [`Field`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Whole,
    Number,
    /// Written `yes` and `no`.
    YesNo,
    /// One of these words.
    Choice(&'static [&'static str]),
}

/// A value, or none.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Value {
    None,
    Text(String),
    Whole(i64),
    Number(f64),
    YesNo(bool),
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}
impl From<String> for Value {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}
impl From<i64> for Value {
    fn from(whole: i64) -> Self {
        Self::Whole(whole)
    }
}
impl From<usize> for Value {
    fn from(count: usize) -> Self {
        Self::Whole(i64::try_from(count).unwrap_or(i64::MAX))
    }
}
impl From<u64> for Value {
    fn from(count: u64) -> Self {
        Self::Whole(i64::try_from(count).unwrap_or(i64::MAX))
    }
}
impl From<f64> for Value {
    fn from(number: f64) -> Self {
        Self::Number(number)
    }
}
impl From<bool> for Value {
    fn from(yes: bool) -> Self {
        Self::YesNo(yes)
    }
}
impl<T: Into<Self>> From<Option<T>> for Value {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::None, Into::into)
    }
}

/// One thing: its id, and its values in the order of the fields.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub values: Vec<Value>,
}
impl Row {
    pub fn new(id: impl Into<String>, values: impl Into<Vec<Value>>) -> Self {
        Self {
            id: id.into(),
            values: values.into(),
        }
    }
}

/// What a command was told, already checked against the fields.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Given {
    values: Vec<(String, Value)>,
    #[serde(skip)]
    dry: bool,
}
impl Given {
    /// These values, for a test of what an app does with them.
    #[must_use]
    pub fn of(values: &[(&str, Value)]) -> Self {
        let value = |(name, value): &(&str, Value)| ((*name).to_owned(), value.clone());
        Self {
            values: values.iter().map(value).collect(),
            dry: false,
        }
    }
    /// Answer with what would change, and change nothing.
    #[must_use]
    pub const fn dry(&self) -> bool {
        self.dry
    }
    /// Says how far long work is, to who waits for it. It is no part of the
    /// answer.
    pub fn progress(&self, text: &str) {
        eprintln!("{text}");
    }
    /// Puts the text for `name` in `text`, if there is one: nothing, if it was
    /// given as nothing.
    pub fn put(&self, name: &str, text: &mut String) {
        if self.has(name) {
            self.text(name).unwrap_or_default().clone_into(text);
        }
    }
    /// Whether `name` was given. It may have been given as nothing, `--name ""`,
    /// which empties it.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.value(name).is_some()
    }
    fn value(&self, name: &str) -> Option<&Value> {
        let found = self.values.iter().find(|(field, _)| field == name);
        found.map(|(_, value)| value)
    }
    /// A text or a choice.
    #[must_use]
    pub fn text(&self, name: &str) -> Option<&str> {
        match self.value(name)? {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }
    #[must_use]
    pub fn whole(&self, name: &str) -> Option<i64> {
        match self.value(name)? {
            Value::Whole(whole) => Some(*whole),
            _ => None,
        }
    }
    #[must_use]
    pub fn number(&self, name: &str) -> Option<f64> {
        match self.value(name)? {
            Value::Number(number) => Some(*number),
            _ => None,
        }
    }
    #[must_use]
    pub fn yes(&self, name: &str) -> Option<bool> {
        match self.value(name)? {
            Value::YesNo(yes) => Some(*yes),
            _ => None,
        }
    }
}

/// What an action found.
#[derive(Clone, Debug, Default)]
pub struct Answer {
    pub rows: Vec<Row>,
    /// Why what it checked is not as it should be. The rows are still shown.
    pub failed: Option<String>,
}

/// Why a command was not done.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refusal {
    reason: Reason,
    field: Option<String>,
    why: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Reason {
    /// The app will not, or cannot.
    Refused,
    /// The command is written wrong.
    Wrong,
    /// The person has not allowed it.
    Locked,
    /// The app is open and does not answer.
    Unreachable,
}
impl Reason {
    const fn word(self) -> &'static str {
        match self {
            Self::Refused => "refused",
            Self::Wrong => "wrong",
            Self::Locked => "locked",
            Self::Unreachable => "unreachable",
        }
    }
    const fn code(self) -> u8 {
        match self {
            Self::Refused => 1,
            Self::Wrong => 2,
            Self::Locked => 3,
            Self::Unreachable => 4,
        }
    }
}

impl Refusal {
    /// The app will not do it, and this is why.
    pub fn new(why: impl Into<String>) -> Self {
        Self::because(Reason::Refused, why)
    }
    /// The value given for `field` is no good, and this is why.
    pub fn of(field: &str, why: impl Into<String>) -> Self {
        Self {
            field: Some(field.to_owned()),
            ..Self::because(Reason::Wrong, why)
        }
    }
    fn because(reason: Reason, why: impl Into<String>) -> Self {
        Self {
            reason,
            field: None,
            why: why.into(),
        }
    }
}
impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.field {
            Some(field) => write!(f, "--{field}: {}", self.why),
            None => f.write_str(&self.why),
        }
    }
}

/// How the commands of these apps stray from what every app is held to: for a
/// test in whoever lists the apps.
#[must_use]
pub fn faults(specs: &[AppSpec]) -> Vec<String> {
    let mut faults = Vec::new();
    let mut names: Vec<&str> = vec![asked::APPS, asked::COMMANDS];
    for spec in specs {
        let commands = &spec.commands;
        if commands.is_empty() {
            continue;
        }
        let name = match commands.name {
            "" => spec.name,
            name => name,
        };
        if !is_word(commands.name) {
            faults.push(format!(
                "{name}: the name {:?} is no command word",
                commands.name
            ));
        }
        if names.contains(&commands.name) {
            faults.push(format!("{name}: another app has this name"));
        }
        names.push(commands.name);
        faults.extend(
            own_faults(commands)
                .into_iter()
                .map(|fault| format!("{name} {fault}")),
        );
    }
    faults
}

fn own_faults(commands: &Commands) -> Vec<String> {
    let mut faults = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for thing in commands.things {
        let name = thing.name;
        if !is_word(name) || is_verb(name) {
            faults.push(format!("{name}: no name for a thing"));
        }
        if seen.contains(&name) {
            faults.push(format!("{name}: twice"));
        }
        if thing.about.is_empty() {
            faults.push(format!("{name}: no help"));
        }
        seen.push(name);
        field_faults(name, thing.fields, &mut faults);
    }
    for action in commands.actions {
        let name = action.verb.word();
        if seen.contains(&name) {
            faults.push(format!("{name}: twice"));
        }
        if action.about.is_empty() {
            faults.push(format!("{name}: no help"));
        }
        seen.push(name);
        field_faults(name, action.takes, &mut faults);
        field_faults(name, action.gives, &mut faults);
    }
    faults
}

fn field_faults(of: &str, fields: &[Field], faults: &mut Vec<String>) {
    for (i, field) in fields.iter().enumerate() {
        let name = field.name;
        let mut fault = |what: &str| faults.push(format!("{of} --{name}: {what}"));
        if !is_word(name) {
            fault("no name for a field");
        }
        if name == "id" {
            fault("every row has an id already");
        }
        if words::OPTIONS.iter().any(|(option, _)| *option == name) {
            fault("an option has this name");
        }
        if let Some(yes) = words::instead(&words::REFUSED_FIELDS, name) {
            fault(&format!("it is called --{yes} everywhere"));
        }
        if field.help.is_empty() {
            fault("no help");
        }
        if fields[..i].iter().any(|before| before.name == name) {
            fault("twice");
        }
    }
}

/// Small letters and digits, joined by single `-`.
fn is_word(text: &str) -> bool {
    let part = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    };
    text.starts_with(|c: char| c.is_ascii_lowercase()) && text.split('-').all(part)
}

/// A word that says what to do, used here or refused.
fn is_verb(word: &str) -> bool {
    words::THING_VERBS.contains(&word)
        || words::instead(&words::REFUSED_VERBS, word).is_some()
        || Verb::ALL.iter().any(|verb| verb.word() == word)
}
