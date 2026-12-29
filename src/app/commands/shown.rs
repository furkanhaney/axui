//! How an answer looks: to a person, and as JSON.
use super::words::{LIST, OPTIONS, SHOW};
use super::{Action, Editing, Field, Kind, Refusal, Row, Value};
use crate::app::runtime::AppSpec;

/// What a command came to.
pub(super) enum Said {
    Help(String),
    Rows {
        fields: &'static [Field],
        rows: Vec<Row>,
        /// How many there are with those left out by a limit.
        total: usize,
        failed: Option<String>,
    },
    One(&'static [Field], Row),
}

/// What a command prints, and what its process ends with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reply {
    /// For the standard output.
    pub out: String,
    /// For the standard error.
    pub err: String,
    pub code: u8,
}

impl Reply {
    /// Prints it and ends the process.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn finish(&self) -> ! {
        use std::io::Write;
        // Whoever reads may have stopped, as `head` does.
        let _ = std::io::stdout().write_all(self.out.as_bytes());
        let _ = std::io::stdout().flush();
        let _ = std::io::stderr().write_all(self.err.as_bytes());
        std::process::exit(i32::from(self.code));
    }
}

pub(super) fn reply(said: Result<Said, Refusal>, args: &[String]) -> Reply {
    let json = args.iter().any(|word| word == "--json");
    let done = |out: String| Reply {
        out,
        ..Reply::default()
    };
    match said {
        Ok(Said::Help(text)) => done(text),
        Ok(Said::One(fields, row)) if json => {
            let row = json_row(fields, &row);
            done(format!("{{\"ok\":true,\"total\":1,\"rows\":[{row}]}}\n"))
        }
        Ok(Said::One(fields, row)) => done(card(fields, &row)),
        Ok(Said::Rows {
            fields,
            rows,
            total,
            failed,
        }) => {
            let code = u8::from(failed.is_some());
            if json {
                let rows: Vec<String> = rows.iter().map(|row| json_row(fields, row)).collect();
                let rows = rows.join(",");
                let error = failed.map_or_else(String::new, |why| {
                    format!(
                        ",\"error\":{{\"kind\":\"failed\",\"why\":{}}}",
                        quoted(&why)
                    )
                });
                let ok = code == 0;
                let out = format!("{{\"ok\":{ok}{error},\"total\":{total},\"rows\":[{rows}]}}\n");
                return Reply {
                    out,
                    code,
                    err: String::new(),
                };
            }
            let mut err = match rows.len() {
                0 if failed.is_none() && total == 0 => "nothing found\n".to_owned(),
                shown if shown < total => format!("{shown} of {total}\n"),
                _ => String::new(),
            };
            if let Some(why) = failed {
                err.push_str(&format!("{why}\n"));
            }
            Reply {
                out: table(fields, &rows),
                err,
                code,
            }
        }
        Err(refusal) => {
            let code = refusal.reason.code();
            if json {
                let field = refusal
                    .field
                    .as_ref()
                    .map_or_else(String::new, |field| format!(",\"field\":{}", quoted(field)));
                let kind = refusal.reason.word();
                let why = quoted(&refusal.why);
                let out = format!(
                    "{{\"ok\":false,\"error\":{{\"kind\":\"{kind}\"{field},\"why\":{why}}}}}\n"
                );
                return Reply {
                    out,
                    code,
                    err: String::new(),
                };
            }
            Reply {
                out: String::new(),
                err: format!("{refusal}\n"),
                code,
            }
        }
    }
}

/// A value as it is also written on a command line.
pub(super) fn plain(value: &Value) -> String {
    match value {
        Value::None => String::new(),
        Value::Text(text) => text.clone(),
        Value::Whole(whole) => whole.to_string(),
        Value::Number(number) => number.to_string(),
        Value::YesNo(true) => "yes".to_owned(),
        Value::YesNo(false) => "no".to_owned(),
    }
}

/// [`plain`] on one line, with a mark for no value.
fn cell(value: &Value) -> String {
    match value {
        Value::None => "-".to_owned(),
        value => plain(value)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
    }
}

fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

fn json_row(fields: &[Field], row: &Row) -> String {
    let mut out = format!("{{\"id\":{}", quoted(&row.id));
    for (field, value) in fields.iter().zip(&row.values) {
        let value = match value {
            Value::None => "null".to_owned(),
            Value::Text(text) => quoted(text),
            Value::YesNo(yes) => yes.to_string(),
            Value::Whole(_) | Value::Number(_) => plain(value),
        };
        out.push_str(&format!(",{}:{value}", quoted(field.name)));
    }
    out.push('}');
    out
}

fn table(fields: &[Field], rows: &[Row]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let shown: Vec<usize> = (0..fields.len()).filter(|&i| !fields[i].detail).collect();
    let mut head = vec!["id".to_owned()];
    head.extend(shown.iter().map(|&i| fields[i].name.to_owned()));
    let mut lines = vec![head];
    for row in rows {
        // Only a counted value may be nothing.
        let mut line = vec![cell(&match row.id.as_str() {
            "" => Value::None,
            id => id.into(),
        })];
        line.extend(shown.iter().map(|&i| cell(&row.values[i])));
        lines.push(line);
    }
    // Numbers stand under each other by their last digit.
    let mut right = vec![false];
    right.extend(
        shown
            .iter()
            .map(|&i| matches!(fields[i].kind, Kind::Whole | Kind::Number)),
    );
    columns(&lines, &right, "")
}

fn columns(lines: &[Vec<String>], right: &[bool], indent: &str) -> String {
    let wide = |column: usize| {
        let each = lines.iter().map(|line| line[column].chars().count());
        each.max().unwrap_or(0)
    };
    let widths: Vec<usize> = (0..right.len()).map(wide).collect();
    let mut out = String::new();
    for line in lines {
        let mut text = indent.to_owned();
        for ((cell, &width), &right) in line.iter().zip(&widths).zip(right) {
            match right {
                true => text.push_str(&format!("{cell:>width$}  ")),
                false => text.push_str(&format!("{cell:<width$}  ")),
            }
        }
        out.push_str(text.trim_end());
        out.push('\n');
    }
    out
}

fn card(fields: &[Field], row: &Row) -> String {
    let mut lines = vec![vec!["id".to_owned(), row.id.clone()]];
    for (field, value) in fields.iter().zip(&row.values) {
        lines.push(vec![field.name.to_owned(), cell(value)]);
    }
    columns(&lines, &[false, false], "")
}

/// A titled part of a help text.
pub(crate) fn section(title: &str, rows: &[(String, String)]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let lines: Vec<Vec<String>> = rows
        .iter()
        .map(|(a, b)| vec![a.clone(), b.clone()])
        .collect();
    format!("\n{title}:\n{}", columns(&lines, &[false, false], "  "))
}

fn options(names: &[&str]) -> String {
    let known = OPTIONS.iter().filter(|(name, _)| names.contains(name));
    let rows: Vec<(String, String)> = known
        .map(|(name, help)| (format!("--{name}"), (*help).to_owned()))
        .collect();
    section("Options", &rows)
}

/// What a command takes, on one line: `--job tests|clippy [--app text]`. With
/// `needs`, a field that is needed stands without brackets.
pub(super) fn usage(fields: impl Iterator<Item = &'static Field>, needs: bool) -> String {
    let one = |field: &Field| {
        let kind = match field.kind {
            Kind::Text => "text".to_owned(),
            Kind::Whole | Kind::Number => "number".to_owned(),
            Kind::YesNo => "yes|no".to_owned(),
            Kind::Choice(words) => words.join("|"),
        };
        match field.needed && needs {
            true => format!("--{} {kind}", field.name),
            false => format!("[--{} {kind}]", field.name),
        }
    };
    fields.map(one).collect::<Vec<_>>().join(" ")
}

fn field_rows(fields: &[Field], dashes: &str) -> Vec<(String, String)> {
    let row = |field: &Field| {
        let kind = match field.kind {
            Kind::Text => "text".to_owned(),
            Kind::Whole => "a whole number".to_owned(),
            Kind::Number => "a number".to_owned(),
            Kind::YesNo => "yes or no".to_owned(),
            Kind::Choice(words) => words.join(" or "),
        };
        let needed = if field.needed { ", needed" } else { "" };
        let name = format!("{dashes}{}", field.name);
        (name, format!("{} ({kind}{needed})", field.help))
    };
    fields.iter().map(row).collect()
}

pub(super) fn app_help(line: &str, spec: &AppSpec) -> String {
    let mut out = format!("{}: {}\n", spec.name, spec.about);
    if !spec.commands.things.is_empty() {
        out.push_str(&format!("\nUsage: {line} <thing> <verb> [--help]\n"));
    }
    if !spec.commands.actions.is_empty() {
        out.push_str(&format!("\nUsage: {line} <action> [--help]\n"));
    }
    let things = spec.commands.things.iter();
    let things: Vec<_> = things
        .map(|thing| (thing.name.to_owned(), thing.about.to_owned()))
        .collect();
    let actions = spec.commands.actions.iter();
    let actions: Vec<_> = actions
        .map(|action| (action.verb.word().to_owned(), action.about.to_owned()))
        .collect();
    out.push_str(&section("Things", &things));
    out.push_str(&section("Actions", &actions));
    out
}

pub(super) fn thing_help(line: &str, about: &str, fields: &[Field], edits: &[Editing]) -> String {
    let mut usage = vec![
        format!("{line} {LIST} [options]"),
        format!("{line} {SHOW} <id>"),
    ];
    usage.extend(edits.iter().map(|edit| match edit {
        Editing::Add => format!("{line} add --field value ..."),
        Editing::Set => format!("{line} set <id> --field value ..."),
        Editing::Remove | Editing::Restore => format!("{line} {} <id>", edit.word()),
    }));
    let mut out = format!("{line}: {about}\n\nUsage: {}\n", usage.join("\n       "));
    out.push_str(&section("Fields", &field_rows(fields, "")));
    if !edits.is_empty() && fields.iter().any(|field| field.fixed) {
        let fixed = fields.iter().filter(|field| field.fixed);
        let fixed: Vec<&str> = fixed.map(|field| field.name).collect();
        out.push_str(&format!(
            "\nThe app sets these itself: {}\n",
            fixed.join(", ")
        ));
    }
    out.push_str(&options(match edits.is_empty() {
        true => &["where", "match", "count", "sort", "limit", "json"],
        false => &[
            "where", "match", "count", "sort", "limit", "dry-run", "json",
        ],
    }));
    out
}

pub(super) fn action_help(line: &str, action: &Action) -> String {
    let mut out = format!("{line}: {}\n\nUsage: {line} [options]\n", action.about);
    out.push_str(&section("Takes", &field_rows(action.takes, "--")));
    out.push_str(&section("Answers with", &field_rows(action.gives, "")));
    out.push_str(&options(match action.changes {
        true => &["dry-run", "json"],
        false => &["json"],
    }));
    out
}
