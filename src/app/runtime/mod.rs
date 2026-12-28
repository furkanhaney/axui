//! The app runner: one `main` for every kit app. `docs/app.md` is the why;
//! this is the what.
//!
//! Thirteen apps carried thirteen copies of the same `main.rs` — a
//! `ViewportBuilder`, a `--dump-schema` seam, a private `*_POS`/`*_SIZE`/
//! `*_SHOT` harness dialect — and four of them carried the same
//! settle-twelve-frames-and-screenshot routine in `app.rs`. [`run`] is those
//! mains, once; [`Harness`] is that dialect, once, under a single `RASAT_*`
//! prefix so the screenshot critic drives any app on the roof the same way.
//!
//! The runner composes what the kit already has — `typography::install_fonts`,
//! `palette::install_host_palettes`, `theme::Theme::apply`,
//! `prefs::schema_toml` — and adds nothing an app could not have written
//! itself; it only stops each app writing it again. It draws nothing, owns no
//! app state, and knows the app's settings only as the schema it prints.
//!
//! Behind the `app` cargo feature (off by default): it is the one module that
//! needs `eframe`, and the kit's standalone one-dependency build — the
//! outside-consumer story — stays exactly that without it.

#[path = "hosting.rs"]
#[cfg(feature = "egui")]
pub mod hosting;

use crate::app::commands::{self, Commands};
use std::ffi::OsString;
use std::path::PathBuf;

#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
mod native_window;
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
pub use native_window::spawn_window;

/// The host's monotonic clock: `std::time::Instant` on the desktop, the
/// browser's performance clock on wasm32, where std's traps at the first
/// `now()`. An app that times anything (a poll throttle, an epoch, a
/// deadline) takes this one and behaves the same on every host; on the
/// desktop it is the same type as std's, not a wrapper.
pub use web_time::Instant;

use crate::app::hosted::Folder;
use crate::app::prefs::PrefSchema;
use crate::app::private::OpenSafe;
use crate::design::palette::Palette;
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

/// One extra typeface beyond the kit's bundled families, reachable as
/// `FontFamily::Name(family)`. Melody's Comic Neue is the one consumer today.
#[derive(Clone, Copy, Debug)]
pub struct Face {
    /// The font's name in egui's font map.
    pub name: &'static str,
    /// The TTF/OTF bytes, `include_bytes!`'d by the app.
    pub bytes: &'static [u8],
    /// The family the face is installed under, at highest priority.
    pub family: &'static str,
}

/// What the app does with a positional argument — the `[FILE]` in its usage
/// line. Declared, not guessed: with [`Positional::None`] the runner refuses
/// one before a window opens, exactly as it refuses an unknown flag. Six apps
/// used to swallow `app notes.txt` in silence; an ignored argument is a bug,
/// not a convenience.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Positional {
    /// The app takes no positional argument; one given is an error.
    #[default]
    None,
    /// A file, with one line saying what kind (`"the text file to open"`).
    File(&'static str),
    /// A directory (`"the folder to browse"`).
    Dir(&'static str),
    /// A file or a directory (`"the image or folder to view"`).
    Path(&'static str),
    /// Something else: `name` is the placeholder in the usage line
    /// (`"PASSAGE"`, `"URL"`), `help` the one line under `Arguments:`.
    Other {
        /// Upper-case placeholder for the usage line.
        name: &'static str,
        /// One line saying what it is.
        help: &'static str,
    },
}

impl Positional {
    /// The usage-line placeholder: `FILE`, `DIR`, `PATH`, or `Other`'s name.
    /// `None` has none.
    #[must_use]
    pub const fn placeholder(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::File(_) => Some("FILE"),
            Self::Dir(_) => Some("DIR"),
            Self::Path(_) => Some("PATH"),
            Self::Other { name, .. } => Some(name),
        }
    }

    /// The one line under `Arguments:`; `None` has none.
    #[must_use]
    pub const fn help(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::File(help) | Self::Dir(help) | Self::Path(help) => Some(help),
            Self::Other { help, .. } => Some(help),
        }
    }
}

/// Which backend eframe draws through. Glow for every app that draws with egui
/// alone; Wgpu for one that renders its own 3-D through `egui_wgpu` and needs the
/// `RenderState` (it reads `cc.wgpu_render_state` in its own `build`).
///
/// Asking for `Wgpu` from a kit built without the `wgpu` feature is an error the
/// runner names before a window opens — a silent fall back to glow would give the
/// app a `None` render state and a blank scene.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Renderer {
    /// `egui_glow` — the family's default.
    #[default]
    Glow,
    /// `egui_wgpu` — needs the kit's `wgpu` feature.
    Wgpu,
}

/// One named thing the app does without a window: `<binary> <name> [args]`
/// runs it, prints what it returns, and exits. This is the argv door of the
/// verb idea; the socket door ([`crate::app::verbs`]) speaks to a RUNNING
/// instance. A socket verb needs the app's state (`next-tab`); a CLI verb
/// must not need any — it answers from the world alone (`generate`,
/// `lookup`, `scan`), so a fresh process can serve it and an agent or a
/// script drives any app the same way.
#[derive(Clone, Copy)]
pub struct CliVerb {
    /// The verb as typed: kebab-case, one or two words. A verb is matched
    /// before a positional, so `-- <name>` stays the way to open a file
    /// spelled like one.
    pub name: &'static str,
    /// The one line `--help` prints beside the name.
    pub help: &'static str,
    /// The action: the arguments after the verb in, text out. `Ok` prints
    /// to stdout (a missing final newline is added) and exits 0; `Err` is
    /// an error naming `--help`, and the process exits nonzero.
    pub run: fn(&[OsString]) -> Result<String, String>,
}

/// Everything a `main` used to say by hand about its window and its seams.
#[derive(Clone, Copy)]
pub struct AppSpec {
    /// Window title and the name eframe knows the app by.
    pub name: &'static str,
    /// One line saying what the app is, under the name in `--help`. Empty
    /// prints nothing; a kit app should not ship empty.
    pub about: &'static str,
    /// What `--version` prints after the name: the consumer crate's own,
    /// `env!("CARGO_PKG_VERSION")`. Empty prints `(version not declared)`
    /// rather than nothing — silence is banned in this family.
    pub version: &'static str,
    /// Reverse-DNS app id: the WM class, and the key for the prefs directory
    /// and the verb socket once those seams ride the runner.
    pub app_id: &'static str,
    /// Initial inner size in points.
    pub size: [f32; 2],
    /// Minimum inner size in points.
    pub min_size: [f32; 2],
    /// Start maximized — unless a harness size was given, which wins.
    pub maximized: bool,
    /// PNG bytes for the window icon; a PNG that does not decode is ignored,
    /// which is what every app's `main` did.
    pub icon: Option<&'static [u8]>,
    /// Extra faces beyond Inter, `JetBrains Mono` and Noto CJK.
    pub fonts: &'static [Face],
    /// Powers `--dump-schema`. `None` prints an empty schema for the app.
    pub schema: Option<fn() -> PrefSchema>,
    /// The app's own look, installed over the kit's built-in themes by id.
    pub host_palettes: Option<&'static [(u8, &'static Palette)]>,
    /// Leading `--flags` the app itself understands, each with the one line
    /// `--help` prints beside it (`("--keymap", "open the ? overlay at
    /// launch")`). They reach the app in `args`; any other leading `--flag`
    /// is an error before a window opens. A pair, not a parallel list: help
    /// that lives beside its name cannot drift from it.
    pub flags: &'static [(&'static str, &'static str)],
    /// The app's CLI verbs, each run without a window; see [`CliVerb`].
    /// Empty (the default) means the app has none and nothing changes.
    pub verbs: &'static [CliVerb],
    /// What the app answers from the command line; see
    /// [`commands`](crate::app::commands). New commands go here, not in `verbs`.
    pub commands: Commands,
    /// What a positional argument is, if the app takes one; see
    /// [`Positional`]. With `None` (the default) a positional is refused.
    pub positional: Positional,
    /// Which backend eframe draws through; see [`Renderer`]. The default is
    /// `Glow` and every app but a 3-D one leaves it alone.
    pub renderer: Renderer,
    /// Where [`Host::store`] is, and by the same name [`Host::cache`].
    ///
    /// [`Host::store`]: crate::app::hosted::Host::store
    /// [`Host::cache`]: crate::app::hosted::Host::cache
    pub keeps: Folder,
    /// The shelves of large files the app has, by name: folders beside its other
    /// work, each of which a person may put on another disk. See [`Host::media`].
    ///
    /// [`Host::media`]: crate::app::hosted::Host::media
    pub media: &'static [&'static str],
    /// Keeps everything the app has in the person's safe, and shows a locked
    /// page while that is locked: see [`private`](crate::app::private). Such
    /// an app is started by a host, or by
    /// [`run_private`](crate::app::hosted::run_private).
    pub private: Option<OpenSafe>,
}

impl Default for AppSpec {
    fn default() -> Self {
        Self {
            name: "Rasat",
            about: "",
            version: "",
            app_id: "io.gitlab.furkanhaney.Rasat",
            size: [960.0, 720.0],
            min_size: [480.0, 360.0],
            maximized: false,
            icon: None,
            fonts: &[],
            schema: None,
            host_palettes: None,
            flags: &[],
            verbs: &[],
            commands: Commands::NONE,
            positional: Positional::None,
            renderer: Renderer::Glow,
            keeps: Folder::Own,
            media: &[],
            private: None,
        }
    }
}

/// What the leading arguments ask for, decided before any window exists.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Seam {
    /// `--dump-schema`: print this and exit 0.
    DumpSchema(String),
    /// `--help`: print [`help`] and exit 0.
    Help,
    /// `--version`: print [`version`] and exit 0.
    Version,
    /// A declared CLI verb: its index in `spec.verbs` and the arguments
    /// after it. Run it, print, exit — no window.
    Verb(usize, Vec<OsString>),
    /// A leading `--flag` neither the runner nor the app knows.
    UnknownFlag(String),
    /// A positional argument to an app whose spec declares
    /// [`Positional::None`].
    UnexpectedArgument(String),
    /// Open the window; these arguments reach the app untouched.
    Launch(Vec<OsString>),
}

/// The seams the runner answers itself, in the order `--help` lists them.
const RUNNER_SEAMS: [(&str, &str); 4] = [
    (
        "--dump-schema",
        "print the preferences schema as TOML and exit",
    ),
    ("--help", "print this and exit"),
    ("--version", "print the app name and version and exit"),
    (
        "--",
        "end flag parsing; what follows reaches the app untouched",
    ),
];

/// The one value `RASAT_HOST` takes. Spelled once, so the help line, the parser and the
/// test all quote the same string instead of three literals free to drift.
pub const HOST_COMPACT: &str = "compact";

/// The harness variables, in the order `--help` lists them. What each does
/// in depth is on [`Harness`].
const HARNESS_VARS: [(&str, &str); 9] = [
    (
        "RASAT_FIXTURE=<name>",
        "open on a named fixture (fake data) instead of the real thing",
    ),
    (
        "RASAT_HOST=compact",
        "draw the phone's chrome on this host: no titlebar, the band carries the name",
    ),
    ("RASAT_SIZE=WxH", "fix the window size, in physical pixels"),
    (
        "RASAT_POS=x,y",
        "outer window position (X11 honours it, Wayland does not)",
    ),
    ("RASAT_ZOOM=<f32>", "pin egui's zoom factor"),
    ("RASAT_SHOT=<png>", "settle, screenshot to this file, exit"),
    (
        "RASAT_SHOT_AT=<f32>",
        "where the app should be, in seconds, before the shot",
    ),
    (
        "RASAT_RECORD=<dir>",
        "one PNG per frame into this directory",
    ),
    (
        "RASAT_RECORD_FROM/TO/FPS",
        "the film's span in seconds and its frame rate",
    ),
];

/// The `--dump-schema`, `--help` and `--version` seams, the unknown-flag
/// rule and the positional rule, as a pure function of the arguments after
/// the program name. `--` ends flag parsing so a file really named `--x` can
/// still be opened — and, for an app that declares [`Positional::None`],
/// `--` followed by anything is that positional, refused.
///
/// Only the leading argument is judged. What follows a flag the app declared
/// is that flag's business (`--cast hello` is a flag with a value, not a
/// positional), so an app with a valued flag and no positional is still
/// honest about both.
#[must_use]
pub fn seam(spec: &AppSpec, args: &[OsString]) -> Seam {
    let Some(first) = args.first() else {
        return Seam::Launch(Vec::new());
    };
    if first == "--dump-schema" {
        let schema = spec.schema.map_or_else(
            || PrefSchema {
                app: spec.name,
                prefs: Vec::new(),
            },
            |schema| schema(),
        );
        return Seam::DumpSchema(crate::app::prefs::schema_toml(&schema));
    }
    if first == "--help" {
        return Seam::Help;
    }
    if first == "--version" {
        return Seam::Version;
    }
    if first == "--" {
        let rest = &args[1..];
        if spec.positional == Positional::None {
            if let Some(positional) = rest.first() {
                return Seam::UnexpectedArgument(positional.to_string_lossy().into_owned());
            }
        }
        return Seam::Launch(rest.to_vec());
    }
    let text = first.to_string_lossy();
    let is_flag = text.starts_with("--") && text.len() > 2;
    if is_flag {
        if !spec.flags.iter().any(|(known, _)| *known == text.as_ref()) {
            return Seam::UnknownFlag(text.into_owned());
        }
    } else if let Some(index) = spec
        .verbs
        .iter()
        .position(|verb| verb.name == text.as_ref())
    {
        return Seam::Verb(index, args[1..].to_vec());
    } else if spec.positional == Positional::None {
        return Seam::UnexpectedArgument(text.into_owned());
    }
    Seam::Launch(args.to_vec())
}

/// What `--version` prints: the app name and the consumer crate's version
/// from the spec, or a plain statement that none was declared.
#[must_use]
pub fn version(spec: &AppSpec) -> String {
    if spec.version.is_empty() {
        format!("{} (version not declared)\n", spec.name)
    } else {
        format!("{} {}\n", spec.name, spec.version)
    }
}

/// What `--help` prints, rendered from the spec: name, version and about
/// line; a usage line under `program` (the binary's file name); the
/// positional, the app's own flags, the runner's seams, and the harness
/// variables — each with its one line.
#[must_use]
pub fn help(spec: &AppSpec, program: &str) -> String {
    let mut out = String::new();
    let mut headline = version(spec);
    headline.pop();
    if !spec.about.is_empty() {
        headline.push_str(" — ");
        headline.push_str(spec.about);
    }
    out.push_str(&headline);
    out.push_str("\n\nUsage: ");
    out.push_str(program);
    if !spec.flags.is_empty() {
        out.push_str(" [--flag]");
    }
    if !spec.verbs.is_empty() {
        out.push_str(" [verb]");
    }
    if let Some(placeholder) = spec.positional.placeholder() {
        out.push_str(" [");
        out.push_str(placeholder);
        out.push(']');
    }
    out.push('\n');
    if let (Some(placeholder), Some(line)) = (spec.positional.placeholder(), spec.positional.help())
    {
        section(&mut out, "Arguments", &[(placeholder, line)]);
    }
    if !spec.flags.is_empty() {
        section(&mut out, "Flags", spec.flags);
    }
    if !spec.verbs.is_empty() {
        let rows: Vec<(&str, &str)> = spec
            .verbs
            .iter()
            .map(|verb| (verb.name, verb.help))
            .collect();
        section(&mut out, "Verbs (act and exit; no window opens)", &rows);
    }
    if !spec.commands.is_empty() {
        let things = spec.commands.things.iter();
        let things = things.map(|thing| (format!("{} list", thing.name), thing.about.to_owned()));
        let actions = spec.commands.actions.iter();
        let actions = actions.map(|act| (act.verb.word().to_owned(), act.about.to_owned()));
        let rows: Vec<(String, String)> = things.chain(actions).collect();
        let title = "Commands (no window opens; --help after one says more)";
        out.push_str(&commands::help_section(title, &rows));
    }
    section(&mut out, "Runner seams (every kit app)", &RUNNER_SEAMS);
    section(
        &mut out,
        "Harness (environment; SIZE, ZOOM, SHOT or RECORD make an isolated run)",
        &HARNESS_VARS,
    );
    if let Some(line) = prefs_summary(spec) {
        out.push('\n');
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// One line on the prefs schema for `--help`, when the app has one: how many
/// settings, in which groups, and where the whole schema is. An app without
/// a schema gets no line rather than a line saying so.
#[must_use]
pub fn prefs_summary(spec: &AppSpec) -> Option<String> {
    let schema = (spec.schema?)();
    let mut groups: Vec<&str> = Vec::new();
    for pref in &schema.prefs {
        if !groups.contains(&pref.group) {
            groups.push(pref.group);
        }
    }
    let count = schema.prefs.len();
    let noun = if count == 1 { "setting" } else { "settings" };
    let mut line = format!("Preferences: {count} {noun}");
    if !groups.is_empty() {
        line.push_str(" (");
        line.push_str(&groups.join(", "));
        line.push(')');
    }
    line.push_str("; --dump-schema prints the schema as TOML.");
    Some(line)
}

/// One `--help` section: a heading, then each row's name padded to the
/// widest so the help lines up.
fn section(out: &mut String, heading: &str, rows: &[(&str, &str)]) {
    let width = rows
        .iter()
        .map(|(name, _)| name.chars().count())
        .max()
        .unwrap_or(0);
    out.push('\n');
    out.push_str(heading);
    out.push_str(":\n");
    for (name, line) in rows {
        out.push_str("  ");
        out.push_str(name);
        for _ in name.chars().count()..width {
            out.push(' ');
        }
        out.push_str("   ");
        out.push_str(line);
        out.push('\n');
    }
}

/// What a host that takes its own pictures does next for a film.
#[cfg(feature = "own-backend")]
pub(crate) enum Film {
    /// None was asked for, or it has no end yet.
    Off,
    Waiting,
    /// Write this frame here.
    Next(PathBuf),
    Done,
}

/// `RASAT_RECORD=<dir>`: a film, one PNG per frame, `f00000.png` onward.
#[derive(Clone, Debug, PartialEq)]
pub struct Recording {
    /// Where the frames go; created on the first recorded frame.
    pub dir: PathBuf,
    /// Start time in seconds (`RASAT_RECORD_FROM`, default 0).
    pub from: f64,
    /// End time in seconds (`RASAT_RECORD_TO`). `None` when the environment
    /// did not say: the app fills it in from what it is playing before the
    /// first frame, and [`Harness::record`] waits until it has.
    pub to: Option<f64>,
    /// Frames per second (`RASAT_RECORD_FPS`, default 30).
    pub fps: f64,
    issued: u64,
    written: u64,
}

impl Recording {
    /// How many frames the film has, once `to` is known.
    #[must_use]
    pub fn total_frames(&self) -> Option<u64> {
        let to = self.to?;
        // A hair under, so 0.1 s at 20 fps is 2 frames, not the 3 that
        // `2.0000000000000018.ceil()` says.
        Some(((to - self.from) * self.fps - 1e-6).ceil().max(0.0) as u64)
    }

    /// Frames written so far.
    #[must_use]
    pub const fn written(&self) -> u64 {
        self.written
    }
}

/// Frames to let the layout settle before asking for the framebuffer — the
/// dozen every app's `capture_if_requested` waited.
const SETTLE_FRAMES: u32 = 12;

/// How long [`Harness::capture_when`] will wait for an app that says it is not
/// ready before shooting anyway.
///
/// A dozen frames is a LAYOUT bound, not a readiness one. Under Xvfb's
/// unthrottled software rendering twelve frames pass in well under a second,
/// so an app whose page is waiting on the world — Settings' Network page shells
/// to `nmcli` — is photographed saying "Reading…". The settled flag fixes that
/// and introduces the opposite failure: a page that never settles would never
/// produce a picture at all, and a sweep of eighteen apps would hang on it. So
/// the wait is bounded, and the bound shoots regardless: a photograph of a
/// page still loading is evidence, a hung sweep is not.
pub const SETTLE_BOUND: std::time::Duration = std::time::Duration::from_secs(10);

/// The shoot-or-wait decision, alone: no context, no clock, no file.
///
/// Both halves must agree before the shutter opens — the layout has settled
/// (`frames`) AND the app says its content has (`settled`) — unless the app
/// has been unready for [`SETTLE_BOUND`], which overrides both.
#[must_use]
pub const fn shot_is_due(frames: u32, settled: bool, waited: std::time::Duration) -> bool {
    if waited.as_nanos() >= SETTLE_BOUND.as_nanos() {
        return true;
    }
    frames >= SETTLE_FRAMES && settled
}

/// The harness: what a script driving the app asked for, read from the
/// environment once and handed to the app. The app never reads these
/// variables itself; two spellings is how a dialect survives.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Harness {
    /// `RASAT_SIZE=WxH`, physical pixels: fixes the window size (a recording
    /// on a bare X server has no window manager to maximize it).
    pub size: Option<[f32; 2]>,
    /// `RASAT_POS=x,y`: outer position, for driving the window onto a chosen
    /// monitor. X11 honors it; Wayland ignores it by design.
    pub pos: Option<[f32; 2]>,
    /// `RASAT_ZOOM=<f32>`: pins egui's zoom factor.
    pub zoom: Option<f32>,
    /// `RASAT_SHOT=<png>`: settle, screenshot, write, exit.
    pub shot: Option<PathBuf>,
    /// `RASAT_SHOT_AT=<f32>`: where the app should be (seconds, for a player)
    /// before it calls [`Harness::capture`].
    pub shot_at: Option<f32>,
    /// `RASAT_RECORD=<dir>` and its `_FROM`/`_TO`/`_FPS` companions.
    pub record: Option<Recording>,
    /// `RASAT_FIXTURE=<name>`: open on a named fixture — fake data the app
    /// ships for screenshots and parity runs — instead of the real thing.
    /// What the names are is the app's business; the runner only carries the
    /// spelling, so `TYPING_FIXTURE` and `ATLAS_SM_FIXTURE` stop being two.
    /// Empty is unset. On its own it does not isolate persistence: a fixture
    /// says what to show, not where the window goes.
    pub fixture: Option<String>,
    /// `RASAT_HOST=compact`: draw the chrome the phone gets, on whatever host
    /// this is. [`crate::app::host::compact`] is a `cfg!` on wasm32 and Android, so
    /// `RASAT_SIZE=420x760` on a desk binary photographs DESK chrome at phone
    /// width and the family's phone screenshots never showed the phone
    /// surface. Parsing it calls [`crate::app::host::set_compact`], which is where
    /// the answer actually changes; the field is what a test reads.
    /// Any other value is no override — this is a seam with one setting, not
    /// a host picker.
    pub compact: bool,
    /// Whether this is a harness run at all: size, zoom, shot or record was
    /// given. Such a run keeps its state in a throwaway file and does not
    /// persist geometry (Melody's rule, now everyone's).
    pub is_harness: bool,
    frames: u32,
    /// When the app first told [`Harness::capture_when`] it was NOT ready.
    /// `None` until that happens, so an app that never reports unreadiness —
    /// every caller of [`Harness::capture`] — never reads a clock at all.
    unsettled_since: Option<Instant>,
    /// Whether the framebuffer has already been asked for. The request goes
    /// out on exactly one frame; before the settled seam that was the frame
    /// number, which no longer identifies it.
    shot_requested: bool,
}

impl Harness {
    /// Read the `RASAT_*` variables from the process environment, once.
    #[must_use]
    pub fn from_env() -> Self {
        Self::parse(|key| std::env::var(key).ok())
    }

    /// [`Harness::from_env`] over any lookup — what the tests drive, since the
    /// kit denies `unsafe` and `set_var` is `unsafe` since Rust 1.82. A value
    /// that does not parse is ignored, as if unset.
    pub fn parse(lookup: impl Fn(&str) -> Option<String>) -> Self {
        let pair = |key: &str, sep: char| -> Option<[f32; 2]> {
            let value = lookup(key)?;
            let (a, b) = value.split_once(sep)?;
            Some([a.trim().parse().ok()?, b.trim().parse().ok()?])
        };
        let float = |key: &str| -> Option<f64> { lookup(key)?.trim().parse().ok() };
        let size = pair("RASAT_SIZE", 'x');
        let pos = pair("RASAT_POS", ',');
        let zoom = lookup("RASAT_ZOOM")
            .and_then(|value| value.trim().parse::<f32>().ok())
            .filter(|zoom| zoom.is_finite() && *zoom > 0.0);
        let shot = lookup("RASAT_SHOT")
            .filter(|path| !path.is_empty())
            .map(PathBuf::from);
        let shot_at = lookup("RASAT_SHOT_AT").and_then(|value| value.trim().parse().ok());
        let record = lookup("RASAT_RECORD")
            .filter(|dir| !dir.is_empty())
            .map(|dir| Recording {
                dir: PathBuf::from(dir),
                from: float("RASAT_RECORD_FROM").unwrap_or(0.0),
                to: float("RASAT_RECORD_TO"),
                fps: float("RASAT_RECORD_FPS")
                    .filter(|fps| *fps > 0.0)
                    .unwrap_or(30.0),
                issued: 0,
                written: 0,
            });
        let fixture = lookup("RASAT_FIXTURE")
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty());
        let compact = lookup("RASAT_HOST").is_some_and(|host| host.trim() == HOST_COMPACT);
        crate::app::host::set_compact(compact);
        let is_harness = size.is_some() || zoom.is_some() || shot.is_some() || record.is_some();
        Self {
            size,
            pos,
            zoom,
            shot,
            shot_at,
            record,
            fixture,
            compact,
            is_harness,
            frames: 0,
            unsettled_since: None,
            shot_requested: false,
        }
    }

    /// Frames since the app first called [`Harness::capture`] or
    /// [`Harness::record`].
    #[must_use]
    pub const fn frames(&self) -> u32 {
        self.frames
    }

    /// [`Harness::record`] for a host that takes its pictures itself and has
    /// each on disk before the next frame. `landed` says one was written since
    /// the last call.
    #[cfg(feature = "own-backend")]
    pub(crate) fn film(&mut self, landed: bool, seek: &mut dyn FnMut(f64)) -> Film {
        let Some(total) = self.record.as_ref().and_then(Recording::total_frames) else {
            return Film::Off;
        };
        self.frames = self.frames.saturating_add(1);
        let Some(recording) = self.record.as_mut() else {
            return Film::Off;
        };
        recording.written += u64::from(landed);
        if recording.written >= total {
            let to = recording.dir.display();
            eprintln!("recorded {} frames to {to}", recording.written);
            return Film::Done;
        }
        // One still on its way is not asked for twice.
        if self.frames < SETTLE_FRAMES / 2 || recording.issued > recording.written {
            return Film::Waiting;
        }
        if recording.issued == 0 {
            std::fs::create_dir_all(&recording.dir).expect("record dir is creatable");
        }
        seek(recording.from + recording.issued as f64 / recording.fps);
        let frame = format!("f{:05}.png", recording.issued);
        recording.issued += 1;
        Film::Next(recording.dir.join(frame))
    }

    /// Counts one frame towards the shot that was asked for, and answers
    /// whether it is time to take it. For a host that takes the picture itself;
    /// it needs the answer once a frame, until it is true.
    pub fn shot_due(&mut self, settled: bool) -> bool {
        // Before the early return, not after: the watch's question is whether the app
        // REACHED a capture call, which it did even on a frame with no shot to take.
        CAPTURE_REACHED.with(|reached| reached.set(true));
        if self.shot.is_none() {
            return false;
        }
        self.frames = self.frames.saturating_add(1);
        shot_is_due(self.frames, settled, self.waited(settled))
    }

    /// How long this run has been waiting on an app that says it is not ready.
    /// The clock starts at the first unsettled frame, not at the first frame:
    /// a settled app never starts it, and never pays for one.
    fn waited(&mut self, settled: bool) -> std::time::Duration {
        if settled {
            return std::time::Duration::ZERO;
        }
        self.unsettled_since
            .get_or_insert_with(Instant::now)
            .elapsed()
    }
}

/// Answers what the command line asks for without a window, such as `--help`,
/// on the terminal. What is left are the arguments to open a window with.
///
/// # Errors
///
/// What the app does not understand, naming `--help`, and a verb that failed.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn answered(spec: &AppSpec) -> Result<Option<Vec<OsString>>, String> {
    let program = program_name();
    let argv: Vec<OsString> = std::env::args_os().skip(1).collect();
    let name = spec.name;
    let words: Vec<String> = argv
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    if let Some(reply) = commands::own(&program, spec, &words) {
        reply.finish();
    }
    match seam(spec, &argv) {
        Seam::DumpSchema(text) => print!("{text}"),
        Seam::Help => print!("{}", help(spec, &program)),
        Seam::Version => print!("{}", version(spec)),
        Seam::Verb(index, rest) => {
            let verb = &spec.verbs[index];
            let output = (verb.run)(&rest).map_err(|message| {
                format!(
                    "{name}: {} failed: {message} (see {program} --help)",
                    verb.name
                )
            })?;
            print!("{output}");
            if !output.is_empty() && !output.ends_with('\n') {
                println!();
            }
        }
        Seam::UnknownFlag(flag) => {
            return Err(format!(
                "{name}: unknown flag {flag} (see {program} --help)"
            ));
        }
        Seam::UnexpectedArgument(argument) => {
            return Err(format!(
                "{name}: takes no argument, got {argument:?} (see {program} --help)"
            ));
        }
        Seam::Launch(args) => return Ok(Some(args)),
    }
    Ok(None)
}

/// The persistence decision: a harness run neither inherits the desktop's
/// remembered geometry and zoom nor leaves its own behind, so it gets
/// `persist_window = false` and a throwaway state file of its own, or one run's zoom would open the next.
/// A real run keeps eframe's defaults (`true`, its own path).
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub fn persistence(app_id: &str, is_harness: bool) -> (bool, Option<PathBuf>) {
    (
        !is_harness,
        is_harness.then(|| {
            let run = std::process::id();
            std::env::temp_dir().join(format!("{app_id}-{run}-harness-state.ron"))
        }),
    )
}

thread_local! {
    /// Whether this thread's app has ever reached [`Harness::capture_when`]. A
    /// thread-local rather than a field because the two halves cannot see each other:
    /// the `Harness` belongs to the APP (the runner hands it over in `build` and never
    /// looks again), while the frame loop belongs to [`Shelled`]. The thread that reads
    /// the harness is the thread that runs the frames — the same reason
    /// [`crate::app::host::set_compact`] is per thread.
    static CAPTURE_REACHED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The runner's shell: the family's title bar, then the app. Every app the kit
/// runs is wrapped in one, on every host.
#[cfg(feature = "egui")]
#[path = "switcher.rs"]
pub(in crate::app) mod app_switcher;

/// The rows every app has, whatever it is: leave, look, and what this build is.
/// Ids are namespaced `kit.` so an app's own ids can never collide with them.
pub(in crate::app) fn kit_menus() -> Vec<crate::components::menu::Menu<'static>> {
    use crate::components::menu::{Item, Menu};
    use crate::text::strings::{word, Word};
    vec![
        Menu::new(
            word(Word::File),
            vec![Item::keyed("kit.quit", word(Word::Quit), "Ctrl+Q")],
        ),
        Menu::new(
            word(Word::View),
            vec![
                Item::keyed("kit.zoom.in", word(Word::ZoomIn), "Ctrl+="),
                Item::keyed("kit.zoom.out", word(Word::ZoomOut), "Ctrl+-"),
                Item::keyed("kit.zoom.reset", word(Word::ActualSize), "Ctrl+0"),
            ],
        ),
        Menu::new(
            word(Word::Help),
            vec![Item::action("kit.about", word(Word::About))],
        ),
    ]
}

/// The kit's menus with the app's rows folded in: matching labels merge (the
/// app's rows first, then a rule, then the kit's), and a menu the kit has no
/// name for lands before Help.
pub(in crate::app) fn merge_menus<'a>(
    kit: Vec<crate::components::menu::Menu<'static>>,
    app: Vec<crate::components::menu::Menu<'a>>,
) -> Vec<crate::components::menu::Menu<'a>> {
    use crate::components::menu::{Item, Menu};
    let mut merged: Vec<Menu<'a>> = Vec::new();
    let mut extra: Vec<Menu<'a>> = Vec::new();
    let mut app: Vec<Option<Menu<'a>>> = app.into_iter().map(Some).collect();
    for own in kit {
        let mut items: Vec<Item<'a>> = Vec::new();
        for slot in &mut app {
            let matches = slot.as_ref().is_some_and(|menu| menu.label == own.label);
            if matches {
                if let Some(menu) = slot.take() {
                    items.extend(menu.items);
                    items.push(Item::Separator);
                }
            }
        }
        items.extend(own.items);
        merged.push(Menu::new(own.label, items));
    }
    for slot in &mut app {
        if let Some(menu) = slot.take() {
            extra.push(menu);
        }
    }
    // Help is last, always: an app's own menus go before it.
    let help = merged.pop();
    merged.extend(extra);
    merged.extend(help);
    merged
}

/// The handle Android passes to `android_main`: re-exported so a consumer's
/// wrapper crate needs no winit of its own.
#[cfg(target_os = "android")]
pub use winit::platform::android::activity::AndroidApp;

/// The id of the `<canvas>` a kit app draws on when it runs in a browser:
/// `<canvas id="rasat">`. One id for every app, so one page template serves
/// the whole family.
pub const CANVAS_ID: &str = "rasat";

/// The id of the element the page shows while the wasm loads; removed once
/// the app is up, and given the error text if it is not. Optional: a page
/// without one is fine.
pub const LOADING_ID: &str = "loading";

/// The zoom that fits the page: the canvas's CSS width over the app's
/// minimum width, at most 1, and never under 0.35 (a floor under which
/// nothing is tappable; a bar that wraps has a small minimum instead).
#[cfg(target_arch = "wasm32")]
fn fit_zoom(canvas: &web_sys::HtmlCanvasElement, min_width: f32) -> f32 {
    let width = canvas.client_width() as f32;
    if width <= 0.0 {
        return 1.0;
    }
    (width / min_width).min(1.0).max(0.35)
}

/// Frame times over the last second: how long the app's `update` took.
#[cfg(target_arch = "wasm32")]
struct FrameClock {
    since: f64,
    count: u32,
    total_ms: f64,
    worst_ms: f64,
    line: String,
}

/// The binary's file name for the usage line and the refusals: `text`, not
/// `/usr/local/bin/text`; `app` when the OS gave nothing.
#[cfg(not(target_arch = "wasm32"))]
pub fn program_name() -> String {
    std::env::args_os()
        .next()
        .and_then(|argv0| {
            std::path::Path::new(&argv0)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "app".to_owned())
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
