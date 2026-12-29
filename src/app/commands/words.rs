//! The words every app's commands are made of. An app picks from them and adds
//! none of its own, so the same thing is said the same way everywhere. A new
//! action verb is a new [`Verb`] here, with one meaning for every app.

/// What an app does that is not about one kind of thing it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    /// Say whether all is as it should be. It fails if not.
    Check,
    /// Start a piece of work and wait for it.
    Run,
    /// Make something new out of nothing but its arguments.
    Generate,
    /// Find the answer to a puzzle or a question that has one.
    Solve,
    /// Read a place outside the app, such as a folder or a device.
    Scan,
    /// Give something to someone else.
    Send,
    /// Show something in the app's window.
    Open,
    /// Bring this copy and another one level.
    Sync,
}

impl Verb {
    pub const ALL: [Self; 8] = [
        Self::Check,
        Self::Run,
        Self::Generate,
        Self::Solve,
        Self::Scan,
        Self::Send,
        Self::Open,
        Self::Sync,
    ];
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Check => "check",
            Self::Run => "run",
            Self::Generate => "generate",
            Self::Solve => "solve",
            Self::Scan => "scan",
            Self::Send => "send",
            Self::Open => "open",
            Self::Sync => "sync",
        }
    }
}

pub(super) const LIST: &str = "list";
pub(super) const SHOW: &str = "show";
/// What can be done with a thing. Those after the first two change it, or move
/// it in and out; the last two are not there yet.
pub(super) const THING_VERBS: [&str; 8] = [
    LIST, SHOW, "add", "set", "remove", "restore", "import", "export",
];

/// Verbs nobody may use, each with the one that says it here.
pub(super) const REFUSED_VERBS: [(&str, &str); 17] = [
    ("ls", LIST),
    ("search", LIST),
    ("find", LIST),
    ("get", SHOW),
    ("view", SHOW),
    ("info", SHOW),
    ("new", "add"),
    ("create", "add"),
    ("insert", "add"),
    ("edit", "set"),
    ("update", "set"),
    ("change", "set"),
    ("delete", "remove"),
    ("rm", "remove"),
    ("undelete", "restore"),
    ("verify", "check"),
    ("start", "run"),
];

/// Names of fields nobody may use, each with the one that says it here.
pub(super) const REFUSED_FIELDS: [(&str, &str); 19] = [
    ("day", "date"),
    ("on", "date"),
    ("when", "date"),
    ("notes", "note"),
    ("comment", "note"),
    ("memo", "note"),
    ("mail", "email"),
    ("e-mail", "email"),
    ("telephone", "phone"),
    ("tel", "phone"),
    ("desc", "about"),
    ("description", "about"),
    ("bytes", "size"),
    ("timestamp", "time"),
    ("duration", "seconds"),
    ("type", "kind"),
    ("directory", "folder"),
    ("dir", "folder"),
    ("why", "reason"),
];

/// The options Axui answers itself. No field may be called one of these.
pub(super) const OPTIONS: [(&str, &str); 8] = [
    (
        "where",
        "only rows where FIELD=VALUE, FIELD!=VALUE, or FIELD=FROM..TO for numbers and dates, where \
         either end may be left out; may be repeated",
    ),
    ("match", "only rows with this text in them"),
    ("count", "how many rows have each value of FIELD, in place of the rows"),
    ("sort", "in order of FIELD; -FIELD for the largest first"),
    ("limit", "at most this many rows"),
    ("json", "answer as one line of JSON"),
    ("dry-run", "say what would change, and change nothing"),
    ("help", "say how a command is written"),
];

/// The word to use instead of `word`, if it is refused.
pub(super) fn instead(refused: &[(&str, &'static str)], word: &str) -> Option<&'static str> {
    let found = refused.iter().find(|(no, _)| *no == word);
    found.map(|(_, yes)| *yes)
}
