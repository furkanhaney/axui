//! C1: the fleet's shared settings contract — one small, dependency-free engine for a
//! `<key = value>` preferences file, extracted from four apps that each built this
//! independently in the same discovery wave (system-monitor, viewer, reader, files —
//! `docs/settings.md` in each of those repos is the case law this module absorbs). Files is
//! cited nowhere below because its finding was "zero settings exist here"; it contributed the
//! shape a *future* mechanism should take (kept separate from session state), which this module
//! already does by construction — there is no session-state concept here at all.
//!
//! # Why hand-rolled TOML, not `toml`/`serde`
//!
//! The kit's one dependency is `egui` (`Cargo.toml`'s own comment: portability finding #4 — a
//! second dependency, even an optional one, breaks a standalone build outside this repository).
//! Every migrated app's values file is a flat list of `key = true`/`key = "string"` lines with
//! no nesting, so the subset worth hand-rolling is exactly that: booleans, quoted strings with
//! ordinary backslash escaping, and one bare-integer marker key (`schema_version`). Nothing
//! here parses arrays, tables, floats, dates, or multi-line strings, and nothing needs to.
//!
//! # What this module owns, and what it deliberately does not
//!
//! - **Types**: [`PrefKind::Bool`] and [`PrefKind::Choice`] only. All three apps that actually
//!   shipped a settings surface needed nothing else — system-monitor's `interface_scale` is a
//!   fixed 11-detent ladder (a `Choice`, not a continuous range: see its `docs/settings.md`,
//!   "Type vocabulary this app needed"), viewer's and reader's `theme` are closed enums (also
//!   `Choice`), and every remaining field across all three is a plain switch. A numeric range,
//!   a path/free-string type, and dependent/conditional settings were each named as *plausible
//!   future* shapes by more than one memo but were needed by **zero** of the three real
//!   surfaces — recording that omission here, per those memos' own request, so the next wave
//!   knows it's a deliberate gap, not an oversight.
//! - **Storage layout**: `<config_root>/<app>/settings.toml`, where `config_root` is
//!   `$RASAT_CONFIG_DIR` if set, else `$XDG_CONFIG_HOME/rasat`, else `$HOME/.config/rasat` —
//!   see [`config_dir`]. This settles a real disagreement: system-monitor and reader each rooted
//!   their env override directly at an app-specific directory (`RASAT_CONFIG_DIR` pointing at
//!   `io.gitlab.furkanhaney.rasat/` directly, `RASAT_READER_CONFIG_DIR` at `rasat-reader/`
//!   directly), while this contract gives every app a stable subdirectory under one shared root
//!   so a future Settings app can enumerate `$HOME/.config/rasat/*/settings.toml` without an
//!   app-by-app env-var table.
//! - **Store semantics** — each rule below traces to one memo:
//!   - Defaults are written to disk **only when the file is missing** (reader's
//!     `Store::open`: "only ever writes defaults over a *missing* file, never over one that
//!     exists but doesn't parse").
//!   - A malformed *existing* file is **never clobbered** — kept in memory as defaults, the
//!     file left exactly as it is, so a typo is recoverable by fixing the file rather than
//!     something the store silently erases the evidence of (reader, same section).
//!   - Writes are atomic: temp file in the same directory, then `rename` (all three apps'
//!     `docs/settings.md`, and `persistence.rs`'s own established doctrine, cited by
//!     system-monitor's memo).
//!   - A `set` that doesn't actually change the value is a no-op — no write, no touched mtime
//!     (viewer's `set_theme`/`Values` note; also exercised by its
//!     `set_theme_to_the_current_value_does_not_touch_the_file` test).
//!   - [`Store::poll`] is **caller-throttled**: this module performs no internal rate-limiting
//!     (unlike viewer's internal `POLL_INTERVAL`), because reader's app already had its own
//!     900ms tick shared with an unrelated poll (its document-tree rescan) and forcing a second,
//!     independent timer into the engine would have fought it. Every app decides its own polling
//!     cadence; this module just does the (cheap) read-parse-diff work when asked. C2 added
//!     [`Store::poll_throttled`] as opt-in sugar over this rule (five apps had written the same
//!     ~1s wrapper); `poll` itself stays raw and reader's case stays first-class.
//!   - Changes are detected by **content diff, not mtime** — reader's memo names the exact
//!     failure mode this avoids: two edits inside the same wall-clock second are invisible to an
//!     mtime check on filesystems with second-resolution timestamps, but a full re-parse and
//!     `PartialEq` compare never misses one. For a handful of fields this costs nothing worth
//!     measuring.
//!   - A file that fails to parse **mid-poll** leaves the last-good in-memory values exactly as
//!     they were and reports no change (reader: "the last good in-memory value keeps being
//!     used, and the bad file is not overwritten" — the same never-clobber rule as at open time,
//!     applied again on every subsequent poll).
//!   - A `Choice` value on disk that isn't one of the schema's declared options falls back to
//!     that pref's default — never rejected outright, never left as an unrepresentable value in
//!     memory (system-monitor's `interface_scale` needed nearest-detent-snap specifically
//!     because it is numeric; this module's `Choice` values are opaque strings, so "snap to
//!     nearest" has no meaning here and the fallback is exact-default instead — a narrower rule
//!     than system-monitor's own, deliberately: `interface_scale`'s snap-to-nearest logic is
//!     numeric domain knowledge this module has no way to express generically, so it stays an
//!     app-level concern for anything that migrates onto `Choice` and wants it).
//! - **Discovery**: [`schema_toml`] is the one generation path for both `<dir>/settings.schema.toml`
//!   ([`write_schema`], refreshed on every [`Store::open`] so it can never drift — reader's
//!   "no-drift rule": schema file and `--dump-schema` output both come from the same function)
//!   and an app's own `--dump-schema` CLI flag (call [`schema_toml`] directly; it touches no
//!   filesystem and needs no [`Store`], matching system-monitor's memo: checked "before any
//!   window is built... touches no files... works over SSH or in a script"). TOML, not JSON —
//!   two of the three real memos chose TOML specifically so discovery and values share one
//!   parser, and it is this module's own format regardless.
//!
//! # What C1 explicitly leaves for later
//!
//! - **No UI.** `settings_kit.rs` is the painted side of a settings page; this module never
//!   imports `egui` beyond what its own `Cargo.toml` already requires transitively, and knows
//!   nothing about `section_card`/`seg_pick`/rendering at all.
//! - **No named `Theme` type — RESOLVED by C2.** Viewer's memo flagged the
//!   enum↔kit-palette-index mapping as "a seam that will recur", and it recurred verbatim in
//!   three apps: `theme.rs` now owns the named [`crate::design::theme::Theme`], the canonical
//!   [`crate::design::theme::theme_pref`] definition, and the apply-to-egui pair. This module still
//!   knows nothing about themes; a theme pref is an ordinary `Choice` to it.
//! - **No per-field partial recovery.** A file that fails this module's parse is malformed as a
//!   *whole* — the same coarseness system-monitor's memo names as a wish ("a single malformed
//!   field... discards the entire file's read"). Per-field tolerance needs either a hand-rolled
//!   recursive-descent parser with per-line error isolation baked all the way through the type
//!   layer, or a schema-aware merge step; C1's parser already stops at the first unparseable
//!   line specifically to keep the ~100-line budget honest, so this is left as a named gap, not
//!   a silent one.
//! - **No versioned migration story.** [`VALUES_FORMAT_VERSION`] is written to every values file
//!   as a bare `schema_version = N` marker — the hook system-monitor's memo asks for by name
//!   ("`theme.rs`'s own `STORAGE_SCHEMA`/`PREVIOUS_STORAGE_SCHEMA` pattern... is a better answer
//!   than anything invented here — worth pulling into the eventual contract") — but C1 does not
//!   yet compare it against anything or act on a mismatch. It marks the *format this module
//!   itself writes*, not a per-app schema revision; renaming or retyping one app's own pref key
//!   is that app's migration to write, on top of this marker, in a later wave.
//! - **No filesystem watch.** Every real app polled instead of using `notify`; viewer's memo
//!   names this explicitly as a choice made for dependency weight, and the kit's egui-only
//!   constraint makes that choice for C1 too.
//! - **No app migration** — *as of C1.* Seven apps then migrated onto C1 in the same wave, and
//!   three of them independently hit the same seam: a one-time "seed this store with a migrated
//!   value instead of the schema's plain default" primitive did not exist, so each hand-rolled
//!   its own accommodation. **C2 absorbs this one cluster** — see [`values_file_exists`] and
//!   [`Store::open_with_seed`] below — because it is the only friction more than one app hit
//!   independently; everything else any single memo raised is recorded in the "C2 ledger" section
//!   immediately below instead, deliberately left for a later wave.
//!
//! # C2 ledger — deferred, with evidence counts
//!
//! Named so a wave-3 pass doesn't have to re-derive these from scratch. C2's own rule was to
//! absorb only what multiple apps independently fought; nothing here cleared that bar this wave,
//! so nothing here is implemented — each is exactly as real as the memo(s) below left it.
//!
//! - **A named `Theme` type.** Viewer's and reader's memos ("No named `Theme` type") each own a
//!   private enum↔kit-palette-index *and* enum↔`Choice`-string mapping, calling it "a seam that
//!   will recur." git-workbench's memo names the same shape as the first thing it would want if
//!   its currently-dead `theme_pref` field ever grew a real picker. **2 apps migrated with the
//!   duplication in hand (viewer, reader); 1 more names it as the obvious next case
//!   (git-workbench).**
//! - **A numeric range `PrefKind`** (min/max/step), for values that are a bounded continuum
//!   rather than a closed list. Typing's memo is the first and only concrete need:
//!   `speed_goal` (WPM target, 20–200 by 10) "does not fit `Bool`/`Choice`... this app is the
//!   first of the four to actually need one" — left unmigrated, still on typing's own storage.
//!   System-monitor's `interface_scale` looks adjacent but isn't the same ask: it's a *fixed
//!   11-detent ladder*, which is already a `Choice`, not a continuum. **1 app: typing.**
//! - **`Choice` off-list handling: reset-to-default (today) vs. a caller-selectable
//!   keep-last-good policy**, or at least a way for `Store::poll`/`Store::open` to report *which*
//!   changed keys were a genuine on-disk value versus a fallback substitution. Reader's memo
//!   names this precisely, having lost its old whole-struct "last-known-good" behavior in the
//!   migration. System-monitor's memo describes an adjacent-but-distinct want (numeric
//!   snap-to-nearest for its own ladder, not a generic keep-last-good policy for `Choice`).
//!   **1 app squarely: reader; 1 adjacent: system-monitor.**
//! - **A `path` field on `schema_toml`'s output**, populated only when a live `Store` (not a
//!   bare `PrefSchema`) is available, so `--dump-schema` can tell a person where the values file
//!   actually lives without them reading source. System-monitor's memo names this as dropped
//!   from its own wave-1 JSON payload with no C1 equivalent. **1 app: system-monitor.**
//! - **Reading [`VALUES_FORMAT_VERSION`] back and acting on it**, rather than only ever writing
//!   it. Already named as an explicit gap in this module's own doc comment (above); system-monitor's
//!   memo calls it "the closest open item to a real C2 candidate of everything in this list." No
//!   app has hit an actual mismatch yet — there has only ever been one format version — so there
//!   is no real migration story to extract from, only the marker sitting ready for one.
//!   **0 apps blocked on it yet; 1 memo flags it as the most-likely-next.**
//! - **A shared poll-throttle helper**, so a caller doesn't hand-write its own `Instant`/
//!   `Duration` rate-limiting around every [`Store::poll`] call. Viewer's memo names the ~10
//!   lines its own wave-1 poll needed and asks whether a fourth or fifth app hits the same
//!   duplication; system-monitor's migrated `Settings::poll_reload` keeps exactly such a
//!   hand-rolled 500ms throttle today. **2 apps with their own throttle code (viewer's wave-1
//!   original, system-monitor's current); not yet worth a shared abstraction for one call site
//!   per viewer's own read, but the second data point is now on record.**

mod place;

use super::folders;
use place::replace;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Bumped only if this module's own on-disk shape changes (a new marker key, a different
/// escaping rule) — never by an app adding, renaming, or retyping one of its own prefs. Written
/// into every values file as `schema_version = N` (system-monitor's memo names `theme.rs`'s
/// `STORAGE_SCHEMA` marker pattern as the model). C1 does not yet read this value back to decide
/// anything; it exists so a later migration wave has a marker already sitting on disk instead of
/// having to invent one retroactively.
pub const VALUES_FORMAT_VERSION: u32 = 1;

/// The fleet's shared default cadence for [`Store::poll_throttled`] — the ~1s
/// interval five apps each carried as their own private constant before C2.
pub const POLL_INTERVAL: Duration = Duration::from_secs(1);

const VALUES_FILE: &str = "settings.toml";
const SCHEMA_FILE: &str = "settings.schema.toml";
const SCHEMA_VERSION_KEY: &str = "schema_version";

/// The env var that overrides `config_root` entirely, for exactly one reason in every memo that
/// named it: a test must never read or write a real person's `$HOME`. Production code
/// ([`config_dir`]) reads it directly; nothing else in this module (or a caller's tests) should
/// need to, since [`Store::open`]/[`Store::ephemeral`] both take an already-resolved directory —
/// reader's memo calls this out as the architectural fix for `unsafe_code = "deny"` colliding
/// with `std::env::set_var` (stable-since-1.82 `unsafe fn`): thread a directory parameter through
/// production call sites instead of resolving the env var deep inside a function a test also
/// calls.
pub const CONFIG_DIR_ENV: &str = "RASAT_CONFIG_DIR";

/// Where `<app>`'s `settings.toml` lives: `$RASAT_CONFIG_DIR/<app>` if that env var is set,
/// else `$XDG_CONFIG_HOME/rasat/<app>`, else `$HOME/.config/rasat/<app>`. One shared `rasat`
/// root with a per-app subdirectory — not each app rooting its own env var at its own directory,
/// which is what system-monitor and reader each did independently — so a future Settings app
/// can enumerate every installed app's preferences under one directory instead of an app-by-app
/// table of env-var names.
///
/// A test's [`Folders`](crate::testing::Folders) answer before the environment does.
///
/// This is the one function in the module that touches the real process environment; it is a
/// thin wrapper around `resolve_config_dir`, which takes every input as a parameter and is
/// what the test suite exercises directly — no test in this crate calls `std::env::set_var`
/// (`unsafe_code = "deny"`; see [`CONFIG_DIR_ENV`]'s doc comment for why that's architectural,
/// not incidental).
#[must_use]
pub fn config_dir(app: &str) -> PathBuf {
    #[cfg(windows)]
    if folders::var(CONFIG_DIR_ENV).is_none() {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join("rasat").join(app);
        }
    }
    resolve_config_dir(
        app,
        folders::var(CONFIG_DIR_ENV),
        folders::var("XDG_CONFIG_HOME"),
        folders::var("HOME"),
    )
}

/// The folder of an app's data: `$RASAT_DATA_DIR/<app>`, or `rasat/<app>` in the
/// system's place for data. What an app keeps goes through its
/// [`Store`](crate::app::store::Store), which finds this by itself; this is for
/// what else is there, such as something a script fetched.
#[must_use]
pub fn data_dir(app: &str) -> PathBuf {
    let set = |key| folders::var(key).filter(|dir| !dir.is_empty());
    if let Some(dir) = set("RASAT_DATA_DIR") {
        return PathBuf::from(dir).join(app);
    }
    if let Some(dir) = set("XDG_DATA_HOME") {
        return PathBuf::from(dir).join("rasat").join(app);
    }
    let home = set("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from);
    home.join(".local/share/rasat").join(app)
}

/// `<name>` in the system's place for state: `$XDG_STATE_HOME`, or `.local/state` at
/// home.
pub(crate) fn state_dir(name: &str) -> PathBuf {
    let set = |key| folders::var(key).filter(|dir| !dir.is_empty());
    let home = || set("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from);
    set("XDG_STATE_HOME")
        .map_or_else(|| home().join(".local/state"), PathBuf::from)
        .join(name)
}

/// The pure resolution logic behind [`config_dir`], with every environment input passed as a
/// parameter instead of read from the process. `home` matters only when `xdg_config_home` is
/// absent; a caller with neither falls back to a relative `.config/rasat/<app>` rather than
/// panicking — the same "always resolve to *something*" stance every migrated app's own
/// `config_dir` took.
fn resolve_config_dir(
    app: &str,
    rasat_config_dir: Option<std::ffi::OsString>,
    xdg_config_home: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
) -> PathBuf {
    if let Some(dir) = rasat_config_dir {
        return PathBuf::from(dir).join(app);
    }
    if let Some(dir) = xdg_config_home {
        return PathBuf::from(dir).join("rasat").join(app);
    }
    if let Some(home) = home {
        return PathBuf::from(home).join(".config").join("rasat").join(app);
    }
    PathBuf::from(".config").join("rasat").join(app)
}

/// The two shapes C1 needed — see the module doc comment's "What this module owns" section for
/// why nothing else is here.
#[derive(Clone, Debug, PartialEq)]
pub enum PrefKind {
    /// A plain on/off switch. The majority shape across all three real settings surfaces.
    Bool,
    /// A closed, ordered set of named options — system-monitor's fixed zoom ladder, viewer's
    /// and reader's theme enums. A value on disk outside `options` falls back to the pref's
    /// default rather than being rejected; see the module doc comment for why this is a
    /// narrower rule than system-monitor's own numeric nearest-detent snap.
    Choice { options: Vec<ChoiceOption> },
}

/// One option in a [`PrefKind::Choice`]: the string stored on disk (`value`), and the string
/// shown to a person (`label`). Kept as two separate strings — rather than, say, deriving a
/// label from the value — because reader's and viewer's own theme enums each needed exactly
/// this split (`theme = "dark"` on disk, "Dark" in the picker).
#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceOption {
    pub value: String,
    pub label: String,
}

impl ChoiceOption {
    #[must_use]
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}

/// A pref's stored value: exactly the two shapes [`PrefKind`] admits. Also what
/// [`PrefDef::default`] carries — a `Choice` pref's default is a `Str` naming one of its own
/// `options`, which this module does not enforce structurally (a mismatch just means that
/// default itself is never reachable by the fallback rule; nothing panics).
#[derive(Clone, Debug, PartialEq)]
pub enum PrefValue {
    Bool(bool),
    Str(String),
}

/// One preference: its on-disk key, its human label and group for a settings page to render,
/// its type, and its default. `group` is a plain string — every memo used its groups as literal
/// section-card titles ("Appearance", "Monitoring", "Layout"), never a taxonomy this module
/// needs to understand.
#[derive(Clone, Debug, PartialEq)]
pub struct PrefDef {
    pub key: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub kind: PrefKind,
    pub default: PrefValue,
}

/// An app's whole settings surface: its name (used in [`schema_toml`]'s header, and as the
/// path segment [`config_dir`] appends) and its ordered list of [`PrefDef`]s. Order is
/// preserved into both the values file and the schema file, so a hand-edited `settings.toml`
/// reads in the same order a settings page would group its cards.
#[derive(Clone, Debug, PartialEq)]
pub struct PrefSchema {
    pub app: &'static str,
    pub prefs: Vec<PrefDef>,
}

/// Whether `<dir>/settings.toml` already exists — the first-run probe an app doing its own
/// one-time migration needs before it can decide "should I seed a migrated value, or is there
/// already a real store here." Viewer's memo is the exact friction this closes: its
/// `Settings::open` had to call `dir.join("settings.toml").is_file()` with the filename spelled
/// out as a literal string, "duplicating knowledge that belongs to the kit," because
/// `VALUES_FILE` is private and [`Store`] had no way to answer the question itself.
///
/// [`Store::open`] and [`Store::open_with_seed`] both compute exactly this internally before
/// deciding whether to write; this is the same check, exposed so a caller can make the same
/// decision *before* calling either — e.g. to choose which of several legacy sources to read a
/// seed from — without hardcoding or re-deriving the values filename.
#[must_use]
pub fn values_file_exists(dir: &Path) -> bool {
    dir.join(VALUES_FILE).is_file()
}

thread_local! {
    // Same-thread writes bypass the poll timer for other handles on that file.
    // Other processes are still picked up by the normal bounded poll interval.
    static WRITES: std::cell::RefCell<std::collections::BTreeMap<PathBuf, u64>> = Default::default();
}

/// A live handle onto one app's `settings.toml`: the schema that defines it, and the current
/// values (always exactly one entry per [`PrefDef`] in the schema — seeded from defaults,
/// never partial).
pub struct Store {
    schema: PrefSchema,
    /// `None` for an ephemeral store (tests, or a config directory that could not be created):
    /// [`Store::set_bool`]/[`Store::set_choice`] still update memory, [`Store::poll`] always
    /// reports no change.
    values_path: Option<PathBuf>,
    values: Vec<PrefValue>,
    /// Per pref, a `Choice` value found on disk that is not among the options this build
    /// knows. It reads as the default ([`Store::get_choice`]) but is kept: written back
    /// unchanged by any later write, and readable through [`Store::stored_choice`]. So a
    /// value written by something that knows more (a theme made after this app started, a
    /// newer build) is never erased by something that knows less.
    kept: Vec<Option<String>>,
    /// When [`Store::poll_throttled`] last actually polled — `None` until its first call, so
    /// the first call always polls. Untouched by [`Store::poll`], which stays raw on purpose.
    last_throttled_poll: Option<Instant>,
    last_write: u64,
}

impl Store {
    /// Open (or create) `<dir>/settings.toml` for `schema`. A missing file is seeded with
    /// defaults and written immediately, so the file — and `<dir>/settings.schema.toml` beside
    /// it — are discoverable from the very first run (reader's memo: "the file exists... from
    /// the very first run, not only after the first change"). A file that exists but fails to
    /// parse is left exactly as it is; this session runs on defaults in memory, and
    /// `<dir>/settings.schema.toml` is still (re)written unconditionally so it can never go
    /// stale relative to `schema` (reader's no-drift rule).
    ///
    /// If `dir` cannot be created (a read-only parent, say), this falls back to an ephemeral,
    /// disk-free store on defaults rather than panicking the whole app over a settings
    /// directory — the same fallback reader's `Store::open` takes.
    ///
    /// Exactly [`Self::open_with_seed`] with an empty seed — see that function for the one-time
    /// migration primitive this module now offers instead of a caller overwriting the file it
    /// just wrote.
    #[must_use]
    pub fn open(dir: &Path, schema: PrefSchema) -> Self {
        Self::open_with_seed(dir, schema, &[])
    }

    /// Like [`Self::open`], but when — and only when — `<dir>/settings.toml` does not yet exist,
    /// `seed` is folded into the schema's defaults *before* the store's single initial write,
    /// instead of `open` writing plain defaults for a caller to immediately overwrite. This is
    /// the migration-seam cluster three apps hit independently in the same wave: system-monitor's
    /// memo ("`Store::open` has no way to seed non-default initial values, forcing a double
    /// atomic write during one-time migration"), reader's memo ("no migration hook at all...
    /// costs two atomic writes on a migrating first run... every migrating app will independently
    /// reinvent and independently over-pay for"), and viewer's memo (which worked around the gap
    /// by overloading [`PrefDef::default`] itself as a one-time seed — "safe only because it has
    /// one pref," not a pattern that survives a second one).
    ///
    /// Each `(key, value)` in `seed` is resolved exactly the way a value freshly read from disk
    /// would be by `resolve_values`: a key not in `schema` is ignored, a value of the wrong
    /// [`PrefKind`] for its pref is ignored (that pref's default stands), and a `Choice` value
    /// outside its own `options` is ignored too (falls back to default rather than being written
    /// as an unrepresentable value on a fresh file) — a caller can hand this a raw, unvalidated
    /// seed straight from a legacy file without checking it against the schema itself first.
    ///
    /// If the file already exists — even one that fails to parse — `seed` is entirely ignored and
    /// this behaves exactly like a plain `open`: never-clobber holds for the seed exactly as it
    /// holds for defaults. Never-clobber wins over seeding on purpose: a migration is supposed to
    /// run at most once, and a store that re-applied `seed` on top of a person's real, edited
    /// values every subsequent launch would not be a one-time migration at all.
    #[must_use]
    pub fn open_with_seed(dir: &Path, schema: PrefSchema, seed: &[(&str, PrefValue)]) -> Self {
        if let Err(err) = place::folder(dir) {
            eprintln!(
                "prefs({}): could not create {}: {err}",
                schema.app,
                dir.display()
            );
            let values = default_values(&schema);
            let kept = vec![None; values.len()];
            return Self {
                schema,
                values_path: None,
                values,
                kept,
                last_throttled_poll: None,
                last_write: 0,
            };
        }

        let path = dir.join(VALUES_FILE);
        let existed = place::there(&path);
        let mut kept = vec![None; schema.prefs.len()];
        let values = match place::read(&path)
            .ok()
            .and_then(|text| parse_flat_toml(&text))
        {
            Some(parsed) => {
                kept = kept_choices(&schema, &parsed);
                resolve_values(&schema, &parsed)
            }
            None => {
                // A file that exists but failed to parse is left untouched — never clobbered —
                // and the seed is not applied to it either: never-clobber wins over seeding.
                let values = if existed {
                    default_values(&schema)
                } else {
                    apply_seed(&schema, default_values(&schema), seed)
                };
                if !existed {
                    let text = render_values(&schema, &values, &kept);
                    if let Err(err) = replace(&path, &text) {
                        eprintln!(
                            "prefs({}): could not write {}: {err}",
                            schema.app,
                            path.display()
                        );
                    }
                }
                values
            }
        };

        if let Err(err) = write_schema(dir, &schema) {
            eprintln!("prefs({}): could not write schema: {err}", schema.app);
        }

        Self {
            schema,
            values_path: Some(path),
            values,
            kept,
            last_throttled_poll: None,
            last_write: 0,
        }
    }

    /// A store with nothing behind it: every `set_*` still updates memory, [`Self::poll`]
    /// always returns no changes. What a UI test builds directly instead of touching a real
    /// (or even temp) directory.
    #[must_use]
    pub fn ephemeral(schema: PrefSchema) -> Self {
        let values = default_values(&schema);
        let kept = vec![None; values.len()];
        Self {
            schema,
            values_path: None,
            values,
            kept,
            last_throttled_poll: None,
            last_write: 0,
        }
    }

    #[must_use]
    pub const fn schema(&self) -> &PrefSchema {
        &self.schema
    }

    /// Read a `Bool` pref. A key absent from the schema, or present with the wrong kind
    /// (programmer error — never reachable through [`Self::set_bool`]/[`Self::set_choice`],
    /// which only ever write the kind their name promises), reads as `false` rather than
    /// panicking.
    #[must_use]
    pub fn get_bool(&self, key: &str) -> bool {
        match self.value_of(key) {
            Some(PrefValue::Bool(value)) => *value,
            _ => false,
        }
    }

    /// Read a `Choice` pref's current value string. A key absent from the schema, or present
    /// with the wrong kind, reads as `""`.
    #[must_use]
    pub fn get_choice(&self, key: &str) -> &str {
        match self.value_of(key) {
            Some(PrefValue::Str(value)) => value.as_str(),
            _ => "",
        }
    }

    /// A `Choice` pref's value as it stands on disk, even one outside the options this
    /// build declares (which [`Self::get_choice`] reads as the default). For a reader that
    /// can learn new options at run time, such as the theme, which reloads the theme
    /// files when it meets a name it does not know.
    #[must_use]
    pub fn stored_choice(&self, key: &str) -> &str {
        let Some(index) = self.schema.prefs.iter().position(|pref| pref.key == key) else {
            return "";
        };
        match &self.kept[index] {
            Some(value) => value.as_str(),
            None => self.get_choice(key),
        }
    }

    /// Set a `Bool` pref. A no-op — no write, mtime untouched — if `value` already matches
    /// what's held (viewer's `set_theme`/`Values` rule). Silently ignored if `key` is not in
    /// this store's schema.
    pub fn set_bool(&mut self, key: &str, value: bool) {
        self.set(key, PrefValue::Bool(value));
    }

    /// Set a `Choice` pref. Same no-op-when-unchanged and unknown-key rules as
    /// [`Self::set_bool`]. Does not validate `value` against the pref's declared `options` —
    /// writing an out-of-list value is legal in memory (a caller assembling a fixed-ladder-like
    /// choice from user input might reasonably validate itself); it is only the *load* path
    /// (open/poll) that falls back to default for a value the schema does not recognize.
    pub fn set_choice(&mut self, key: &str, value: impl Into<String>) {
        self.set(key, PrefValue::Str(value.into()));
    }

    /// Re-read the values file and adopt any change, by content diff — not by `stat`ing an
    /// mtime, so two edits inside one wall-clock second are never missed (reader's memo names
    /// this exact failure mode). Returns the keys whose value actually changed, in schema
    /// order; an empty result means nothing changed, including when the file could not be read
    /// or failed to parse — the last-good in-memory values are kept exactly as they were
    /// (reader's never-clobber rule, applied again here, not just at [`Self::open`]).
    ///
    /// This module does no internal rate-limiting: call it as often as the caller's own cadence
    /// dictates (a shared tick, an explicit timer, whatever already exists in that app's event
    /// loop) — see the module doc comment for why C1 settles this as caller-throttled rather
    /// than owning a timer itself.
    pub fn poll(&mut self) -> Vec<&'static str> {
        let Some(path) = &self.values_path else {
            return Vec::new();
        };
        let Some(parsed) = place::read(path)
            .ok()
            .and_then(|text| parse_flat_toml(&text))
        else {
            return Vec::new();
        };
        let fresh = resolve_values(&self.schema, &parsed);
        let fresh_kept = kept_choices(&self.schema, &parsed);
        let mut changed = Vec::new();
        for (index, pref) in self.schema.prefs.iter().enumerate() {
            if self.values[index] != fresh[index] || self.kept[index] != fresh_kept[index] {
                changed.push(pref.key);
            }
        }
        if !changed.is_empty() {
            self.values = fresh;
            self.kept = fresh_kept;
        }
        changed
    }

    /// [`Store::poll`], rate-limited: the read-parse-diff runs at most once per
    /// `interval`, and calls in between return an empty change list. The first
    /// call always polls.
    ///
    /// C2 sugar over the caller-throttled contract, not a replacement for it:
    /// measured on 2026-08-31, five apps (viewer, text, typing, system-monitor,
    /// the Settings app) each wrapped [`Store::poll`] in the same ~1s
    /// `last_checked: Instant` throttle — pass [`POLL_INTERVAL`] to be one of
    /// them in one line. An app with its own tick (reader's 900ms rescan timer,
    /// the case that made C1 leave `poll` raw) keeps calling `poll` directly;
    /// nothing here runs unless asked. A test that wants every call to really
    /// poll passes `Duration::ZERO` — the per-app `force_next_poll` seams
    /// existed only to reach past the private throttle this method now owns.
    pub fn poll_throttled(&mut self, interval: Duration) -> Vec<&'static str> {
        // A browser has no clock std can read (`Instant::now` traps on
        // wasm32-unknown-unknown) and no other process editing the file, so
        // there is nothing to poll and no throttle to keep.
        if cfg!(target_arch = "wasm32") {
            return Vec::new();
        }
        let now = Instant::now();
        let revision = self.values_path.as_ref().map_or(0, |path| {
            WRITES.with(|writes| writes.borrow().get(path).copied().unwrap_or(0))
        });
        if revision == self.last_write && inside_throttle(self.last_throttled_poll, now, interval) {
            return Vec::new();
        }
        self.last_write = revision;
        self.last_throttled_poll = Some(now);
        self.poll()
    }

    fn value_of(&self, key: &str) -> Option<&PrefValue> {
        let index = self.schema.prefs.iter().position(|pref| pref.key == key)?;
        Some(&self.values[index])
    }

    fn set(&mut self, key: &str, value: PrefValue) {
        let Some(index) = self.schema.prefs.iter().position(|pref| pref.key == key) else {
            return;
        };
        if self.values[index] == value && self.kept[index].is_none() {
            return;
        }
        self.values[index] = value;
        self.kept[index] = None;
        if let Some(path) = &self.values_path {
            let text = render_values(&self.schema, &self.values, &self.kept);
            if let Err(err) = replace(path, &text) {
                eprintln!(
                    "prefs({}): could not write {}: {err}",
                    self.schema.app,
                    path.display()
                );
            } else {
                WRITES.with(|writes| {
                    let mut writes = writes.borrow_mut();
                    *writes.entry(path.clone()).or_default() += 1;
                });
            }
        }
    }
}

fn inside_throttle(last: Option<Instant>, now: Instant, interval: Duration) -> bool {
    last.is_some_and(|last| now.duration_since(last) < interval)
}

/// `schema.prefs`' declared defaults, one per pref, in schema order.
fn default_values(schema: &PrefSchema) -> Vec<PrefValue> {
    schema
        .prefs
        .iter()
        .map(|pref| pref.default.clone())
        .collect()
}

/// Fold `seed` into `values` (already `schema`'s defaults, one per pref, in order), for
/// [`Store::open_with_seed`]. Deliberately mirrors `resolve_values`'s own fallback rules
/// instead of writing an out-of-schema value verbatim: a `seed` key not declared by `schema` is
/// ignored, a value of the wrong [`PrefKind`] for its pref is ignored (the default already in
/// `values` stands), and a `Choice` value outside its own `options` is ignored the same way — so
/// a store's very first write is never an unrepresentable value that the very next `open` would
/// just reject anyway.
fn apply_seed(
    schema: &PrefSchema,
    mut values: Vec<PrefValue>,
    seed: &[(&str, PrefValue)],
) -> Vec<PrefValue> {
    for (key, value) in seed {
        let Some(index) = schema.prefs.iter().position(|pref| &pref.key == key) else {
            continue;
        };
        match (&schema.prefs[index].kind, value) {
            (PrefKind::Bool, PrefValue::Bool(_)) => values[index] = value.clone(),
            (PrefKind::Choice { options }, PrefValue::Str(s))
                if options.iter().any(|option| &option.value == s) =>
            {
                values[index] = value.clone();
            }
            _ => {}
        }
    }
    values
}

/// Resolve every pref in `schema` against a freshly parsed file: a key missing from `parsed`
/// defaults; a key present with the wrong scalar kind for its pref (a `Bool` pref holding a
/// quoted string on disk, say) also defaults; a `Choice` value not among its own `options`
/// defaults. Unknown keys in `parsed` — including a hand-added `schema_version` collision, or
/// any key this schema simply doesn't declare — are silently ignored, never surfaced as an
/// error: forward/backward tolerance is the whole point of "unknown keys ignored, missing keys
/// default."
fn resolve_values(schema: &PrefSchema, parsed: &[(String, RawScalar)]) -> Vec<PrefValue> {
    schema
        .prefs
        .iter()
        .map(|pref| {
            let found = parsed
                .iter()
                .find(|(key, _)| key == pref.key)
                .map(|(_, v)| v);
            match (&pref.kind, found) {
                (PrefKind::Bool, Some(RawScalar::Bool(value))) => PrefValue::Bool(*value),
                (PrefKind::Choice { options }, Some(RawScalar::Str(value))) => {
                    if options.iter().any(|option| &option.value == value) {
                        PrefValue::Str(value.clone())
                    } else {
                        pref.default.clone()
                    }
                }
                _ => pref.default.clone(),
            }
        })
        .collect()
}

/// The values file's rendered text: the format marker, then every schema pref in order. Always
/// writes every declared pref — never a partial file — so the file on disk is a complete,
/// self-describing snapshot a person can diff against the schema file beside it.
fn render_values(schema: &PrefSchema, values: &[PrefValue], kept: &[Option<String>]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{SCHEMA_VERSION_KEY} = {VALUES_FORMAT_VERSION}");
    for ((pref, value), kept) in schema.prefs.iter().zip(values).zip(kept) {
        let scalar = match kept {
            Some(kept) => toml_quote(kept),
            None => render_scalar(value),
        };
        let _ = writeln!(out, "{} = {}", pref.key, scalar);
    }
    out
}

/// Per pref, the on-disk `Choice` value that `resolve_values` replaced with the default
/// because it is not among the options: see `Store::kept`.
fn kept_choices(schema: &PrefSchema, parsed: &[(String, RawScalar)]) -> Vec<Option<String>> {
    schema
        .prefs
        .iter()
        .map(|pref| {
            let PrefKind::Choice { options } = &pref.kind else {
                return None;
            };
            parsed
                .iter()
                .find(|(key, _)| key == pref.key)
                .and_then(|(_, value)| match value {
                    RawScalar::Str(value)
                        if !options.iter().any(|option| &option.value == value) =>
                    {
                        Some(value.clone())
                    }
                    _ => None,
                })
        })
        .collect()
}

fn render_scalar(value: &PrefValue) -> String {
    match value {
        PrefValue::Bool(true) => "true".to_string(),
        PrefValue::Bool(false) => "false".to_string(),
        PrefValue::Str(s) => toml_quote(s),
    }
}

/// Quote and escape `s` as a TOML basic string: backslash, double quote, newline, carriage
/// return and tab are the only escapes this module ever needs to write (or read back) —
/// [`unescape`] is this function's exact inverse.
fn toml_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

fn unescape(inner: &str) -> Option<String> {
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next()? {
            '\\' => out.push('\\'),
            '"' => out.push('"'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            _ => return None,
        }
    }
    Some(out)
}

/// One line's parsed right-hand side: the three literal shapes this module's flat subset
/// admits. `Int` exists only for `schema_version`'s bare-integer marker line — no [`PrefKind`]
/// is ever numeric, so a real pref never resolves to this variant; `resolve_values` simply
/// never matches it against anything and the key silently defaults, same as any other
/// kind-mismatch.
#[derive(Debug, PartialEq)]
enum RawScalar {
    Bool(bool),
    Str(String),
    Int(i64),
}

fn parse_scalar(text: &str) -> Option<RawScalar> {
    match text {
        "true" => return Some(RawScalar::Bool(true)),
        "false" => return Some(RawScalar::Bool(false)),
        _ => {}
    }
    if text.len() >= 2 && text.starts_with('"') && text.ends_with('"') {
        return unescape(&text[1..text.len() - 1]).map(RawScalar::Str);
    }
    if let Ok(n) = text.parse::<i64>() {
        return Some(RawScalar::Int(n));
    }
    None
}

/// Parse a whole `settings.toml`: one `key = value` per non-blank, non-comment line, in file
/// order, values only from [`parse_scalar`]'s three shapes. Any line that isn't blank, isn't a
/// `#` comment, and doesn't parse as `key = value` fails the *whole* file — this module makes
/// no attempt at per-field recovery (see the module doc comment's "No per-field partial
/// recovery" section for why). A blank key (`= true`) also fails the file, since it can never
/// correspond to any schema pref.
fn parse_flat_toml(text: &str) -> Option<Vec<(String, RawScalar)>> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let eq = line.find('=')?;
        let key = line[..eq].trim();
        let value = line[eq + 1..].trim();
        if key.is_empty() {
            return None;
        }
        out.push((key.to_string(), parse_scalar(value)?));
    }
    Some(out)
}

/// (Re)write `<dir>/settings.schema.toml` from `schema`. [`Store::open`] calls this
/// unconditionally on every open (reader's no-drift rule); an app can also call it directly if
/// it ever needs to refresh the file without a full `Store::open`.
#[allow(
    clippy::disallowed_methods,
    reason = "the schema is derived and rewritten on every open; a torn copy costs nothing"
)]
pub fn write_schema(dir: &Path, schema: &PrefSchema) -> std::io::Result<()> {
    // Other programs read it, and a page has none.
    if cfg!(target_arch = "wasm32") {
        return Ok(());
    }
    std::fs::write(dir.join(SCHEMA_FILE), schema_toml(schema))
}

fn pref_kind_name(kind: &PrefKind) -> &'static str {
    match kind {
        PrefKind::Bool => "bool",
        PrefKind::Choice { .. } => "choice",
    }
}

/// The discovery surface: every pref's key, type, label, group, options (for `Choice`) and
/// default, as TOML `[[setting]]` tables — the same shape [`write_schema`] persists to
/// `<dir>/settings.schema.toml` and an app's own `--dump-schema` flag should print directly, so
/// the two can never drift apart (reader's memo: "generated from the same... function so they
/// cannot drift apart"). Deliberately callable with no [`Store`] and no filesystem access at
/// all — system-monitor's memo: `--dump-schema` "needs no display, touches no files... works
/// over SSH or in a script."
#[must_use]
pub fn schema_toml(schema: &PrefSchema) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "app = {}", toml_quote(schema.app));
    let _ = writeln!(out, "{SCHEMA_VERSION_KEY} = {VALUES_FORMAT_VERSION}");
    for pref in &schema.prefs {
        out.push('\n');
        let _ = writeln!(out, "[[setting]]");
        let _ = writeln!(out, "key = {}", toml_quote(pref.key));
        let _ = writeln!(out, "type = {}", toml_quote(pref_kind_name(&pref.kind)));
        let _ = writeln!(out, "label = {}", toml_quote(pref.label));
        let _ = writeln!(out, "group = {}", toml_quote(pref.group));
        if let PrefKind::Choice { options } = &pref.kind {
            let rendered: Vec<String> = options
                .iter()
                .map(|option| {
                    format!(
                        "{{ value = {}, label = {} }}",
                        toml_quote(&option.value),
                        toml_quote(&option.label)
                    )
                })
                .collect();
            let _ = writeln!(out, "options = [{}]", rendered.join(", "));
        }
        let _ = writeln!(out, "default = {}", render_scalar(&pref.default));
    }
    out
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
