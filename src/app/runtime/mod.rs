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
pub mod hosting;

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

    /// The settle-and-shoot four apps carried, in one place. Call it every
    /// frame once the app is where the shot should show it (see `shot_at`).
    /// With `RASAT_SHOT` unset it does nothing. Otherwise it repaints through
    /// a dozen settle frames, sends `ViewportCommand::Screenshot`, writes the
    /// framebuffer that comes back to the PNG, asks the window to close, and
    /// returns `true` exactly once — the frame the file was written — so an
    /// app that wants to do something else on exit can.
    pub fn capture(&mut self, ctx: &egui::Context) -> bool {
        self.capture_when(ctx, true)
    }

    /// [`Harness::capture`] with the app's own readiness in the loop: the
    /// shutter waits for the settle frames AND `settled`, or for
    /// [`SETTLE_BOUND`] to run out, whichever comes first.
    ///
    /// `settled` is whatever the page knows and the runner cannot: no request
    /// in flight, no spinner painted, the list actually populated. An app with
    /// nothing asynchronous passes `true` and gets the old behaviour exactly —
    /// which is what [`Harness::capture`] now is.
    ///
    /// [`Harness::record`] deliberately keeps its own shape: a recording is
    /// driven by `seek`, so its frames are timeline positions rather than one
    /// moment to wait for, and there is no readiness question to ask.
    pub fn capture_when(&mut self, ctx: &egui::Context, settled: bool) -> bool {
        let due = self.shot_due(settled);
        let Some(path) = self.shot.clone() else {
            return false;
        };
        self.fit_window(ctx);
        if !self.shot_requested {
            if !due {
                ctx.request_repaint();
                return false;
            }
            self.shot_requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        let Some(framebuffer) = screenshot_event(ctx) else {
            ctx.request_repaint();
            return false;
        };
        write_png(&framebuffer, &path);
        eprintln!("wrote {}", path.display());
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        true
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

    /// One recorded frame per update, Melody's shape: `seek` is told the time
    /// of the next frame, the framebuffer is requested, and the previous
    /// frame's image is written when it arrives. Returns `true` once every
    /// frame up to `to` is on disk (the window is asked to close on that
    /// frame). Does nothing with `RASAT_RECORD` unset, and waits while
    /// `to` is still `None`.
    pub fn record(&mut self, ctx: &egui::Context, mut seek: impl FnMut(f64)) -> bool {
        let Some(total) = self.record.as_ref().and_then(Recording::total_frames) else {
            return false;
        };
        self.tick(ctx);
        ctx.request_repaint();
        if self.frames < SETTLE_FRAMES / 2 {
            return false;
        }
        let Some(recording) = self.record.as_mut() else {
            return false;
        };
        if let Some(framebuffer) = screenshot_event(ctx) {
            if recording.written == 0 {
                std::fs::create_dir_all(&recording.dir).expect("record dir is creatable");
            }
            let frame = recording.dir.join(format!("f{:05}.png", recording.written));
            write_png(&framebuffer, &frame);
            recording.written += 1;
        }
        if recording.written >= total {
            eprintln!(
                "recorded {} frames to {}",
                recording.written,
                recording.dir.display()
            );
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return true;
        }
        if recording.issued < total {
            seek(recording.from + recording.issued as f64 / recording.fps);
            recording.issued += 1;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        false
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

    /// Count the frame, and on the first one re-request the harness size and
    /// zoom at runtime: on a bare X server the creation-time size is not
    /// always honoured, a resize request is (Melody's finding).
    fn tick(&mut self, ctx: &egui::Context) {
        self.frames = self.frames.saturating_add(1);
        self.fit_window(ctx);
    }

    /// Gives the window the size and zoom asked for.
    fn fit_window(&self, ctx: &egui::Context) {
        if self.frames == 1 {
            if let Some([w, h]) = self.size {
                let ppp = ctx.pixels_per_point();
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                    w / ppp,
                    h / ppp,
                )));
            }
        }
        if let Some(zoom) = self.zoom {
            if (ctx.zoom_factor() - zoom).abs() > 1e-3 {
                ctx.set_zoom_factor(zoom);
            }
        }
    }
}

/// The framebuffer a `ViewportCommand::Screenshot` answered with, if this
/// frame's input carries one.
fn screenshot_event(ctx: &egui::Context) -> Option<std::sync::Arc<egui::ColorImage>> {
    ctx.input(|input| {
        input.events.iter().find_map(|event| match event {
            egui::Event::Screenshot { image, .. } => Some(std::sync::Arc::clone(image)),
            _ => None,
        })
    })
}

fn write_png(framebuffer: &egui::ColorImage, path: &std::path::Path) {
    let width = framebuffer.width() as u32;
    let height = framebuffer.height() as u32;
    let bytes: Vec<u8> = framebuffer
        .pixels
        .iter()
        .flat_map(egui::Color32::to_array)
        .collect();
    let image = image::RgbaImage::from_raw(width, height, bytes)
        .expect("framebuffer dimensions match its pixel count");
    image.save(path).expect("capture path is writable");
}

/// The viewport every `main` built by hand, as a pure function of the spec
/// and the harness: title, app id, size (the harness's wins), min size,
/// maximized only when the spec says so and no harness size was given,
/// decorations always off (the kit's bar is the frame), the icon when it
/// decodes, and the
/// harness position when given.
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub fn viewport(spec: &AppSpec, harness: &Harness) -> egui::ViewportBuilder {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(spec.name)
        .with_app_id(spec.app_id)
        .with_inner_size(harness.size.unwrap_or(spec.size))
        .with_min_inner_size(spec.min_size)
        .with_maximized(spec.maximized && harness.size.is_none())
        // The kit's bar, always. It used to be `decor: Decor::Kit` per app, and
        // half the roof never said it — so half the windows wore GNOME's slab and
        // the other half wore the family's bar (owner, 2026-09-11: "It shouldn't
        // be opt-ins. All apps are mine. Let's force it."). The runner draws the
        // bar now, so the window must not draw one too.
        .with_decorations(false);
    if let Some(icon) = spec
        .icon
        .and_then(|bytes| eframe::icon_data::from_png_bytes(bytes).ok())
    {
        viewport = viewport.with_icon(icon);
    }
    if let Some(pos) = harness.pos {
        viewport = viewport.with_position(pos);
    }
    viewport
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

/// Everything creation used to do before the app's own `new`: the kit fonts
/// plus the spec's extra faces, the host palettes when given, and the kit's
/// default theme applied so the first frame never paints egui's stock
/// visuals. Apps that persist a theme choice apply theirs on top, as before.
pub fn install(spec: &AppSpec, ctx: &egui::Context) {
    // The bar, its menus and the clipboard rows are the RUNNER's copy, so the runner picks
    // their language — from the system locale, which is the answer for 95% of installs and
    // costs an app nothing. An app that owns a language picker calls `text::set_lang` after
    // this and wins, the same way a host palette wins over the built-in set.
    crate::text::strings::set_lang(crate::text::strings::Lang::from_environment());
    crate::design::typography::install_fonts(ctx);
    for face in spec.fonts {
        ctx.add_font(egui::epaint::text::FontInsert::new(
            face.name,
            egui::FontData::from_static(face.bytes),
            vec![egui::epaint::text::InsertFontFamily {
                family: egui::FontFamily::Name(face.family.into()),
                priority: egui::epaint::text::FontPriority::Highest,
            }],
        ));
    }
    if let Some(palettes) = spec.host_palettes {
        crate::design::palette::install_host_palettes(palettes);
    }
    crate::design::theme::Theme::default().apply(ctx);
    crate::components::scroll::install_style(ctx);
}

/// [`AppSpec::renderer`] as eframe says it. Wgpu without the kit's `wgpu` feature
/// is an error here rather than a window drawing nothing. Shared by the desk runner and
/// the Android one.
#[cfg(not(target_arch = "wasm32"))]
fn backend(spec: &AppSpec) -> Result<eframe::Renderer, eframe::Error> {
    match spec.renderer {
        Renderer::Glow => Ok(eframe::Renderer::Glow),
        #[cfg(feature = "wgpu")]
        Renderer::Wgpu => Ok(eframe::Renderer::Wgpu),
        #[cfg(not(feature = "wgpu"))]
        Renderer::Wgpu => Err(eframe::Error::AppCreation(
            format!(
                "{}: spec.renderer is Renderer::Wgpu, but this kit was built without its `wgpu` feature",
                spec.name
            )
            .into(),
        )),
    }
}

/// One `main` for every kit app. In order: the [`seam`] (before any window:
/// `--dump-schema`, `--help` and `--version` print and exit), the
/// [`Harness`] from the environment, the [`viewport`], the [`persistence`]
/// decision, then `eframe::run_native` with [`install`] run before `build`.
///
/// On wasm32 the same `main` starts eframe's web runner on the page's canvas
/// instead (see the `wasm32` [`run`] below): no seam, since a page has no
/// argv, and the harness read off the URL's query string.
///
/// # Errors
///
/// An unknown leading `--flag`, or a positional argument to an app that
/// declares none, is `eframe::Error::AppCreation` naming `--help`, as is
/// anything eframe itself fails on.
#[cfg(not(target_arch = "wasm32"))]
pub fn run(
    spec: AppSpec,
    build: impl FnOnce(&eframe::CreationContext<'_>, Harness, Vec<OsString>) -> Box<dyn KitApp>
        + 'static,
) -> eframe::Result {
    let program = program_name();
    let argv: Vec<OsString> = std::env::args_os().skip(1).collect();
    let args = match seam(&spec, &argv) {
        Seam::DumpSchema(text) => {
            print!("{text}");
            return Ok(());
        }
        Seam::Help => {
            print!("{}", help(&spec, &program));
            return Ok(());
        }
        Seam::Version => {
            print!("{}", version(&spec));
            return Ok(());
        }
        Seam::Verb(index, rest) => {
            let verb = &spec.verbs[index];
            return match (verb.run)(&rest) {
                Ok(output) => {
                    print!("{output}");
                    if !output.is_empty() && !output.ends_with('\n') {
                        println!();
                    }
                    Ok(())
                }
                Err(message) => Err(eframe::Error::AppCreation(
                    format!(
                        "{}: {} failed: {message} (see {program} --help)",
                        spec.name, verb.name
                    )
                    .into(),
                )),
            };
        }
        Seam::UnknownFlag(flag) => {
            return Err(eframe::Error::AppCreation(
                format!("{}: unknown flag {flag} (see {program} --help)", spec.name).into(),
            ));
        }
        Seam::UnexpectedArgument(argument) => {
            return Err(eframe::Error::AppCreation(
                format!(
                    "{}: takes no argument, got {argument:?} (see {program} --help)",
                    spec.name
                )
                .into(),
            ));
        }
        Seam::Launch(args) => args,
    };
    let harness = Harness::from_env();
    let (persist_window, persistence_path) = persistence(spec.app_id, harness.is_harness);
    let throwaway = persistence_path.clone();
    let options = eframe::NativeOptions {
        viewport: viewport(&spec, &harness),
        persist_window,
        persistence_path,
        renderer: backend(&spec)?,
        vsync: crate::app::preferences::launch_vsync(spec.schema, harness.is_harness),
        ..Default::default()
    };
    let result = eframe::run_native(
        spec.name,
        options,
        Box::new(move |cc| {
            install(&spec, &cc.egui_ctx);
            let shot = harness.shot.clone();
            Ok(shell(&spec, build(cc, harness, args), shot.as_ref()))
        }),
    );
    if let Some(path) = throwaway {
        // It is only there if the run got as far as saving.
        let _ = std::fs::remove_file(path);
    }
    result
}

/// What the runner needs from an app beyond drawing: the rows it puts in the
/// family's menus, the id it hears back, and the second line of the title bar.
///
/// Every method has a default, so `impl KitApp for MyApp {}` is the whole cost
/// of the contract — and the contract is not optional, which is the point: the
/// bar, its wordmark and its File/View/Help belong to the runner,
/// and an app that says nothing still wears all four.
pub trait KitApp: eframe::App {
    /// Host chrome above the shared title bar (for example application tabs).
    fn before_titlebar(&mut self, _ctx: &egui::Context) {}

    /// The app itself where it is written to [`crate::app::hosted`], so that a
    /// window without egui can show it. Only that module answers it.
    #[doc(hidden)]
    fn neutral(&mut self) -> Option<&mut dyn crate::app::hosted::App> {
        None
    }

    /// The app itself, for a bench that is to give it back as what it is.
    #[doc(hidden)]
    fn held(&self) -> Option<&dyn std::any::Any> {
        None
    }
    #[doc(hidden)]
    fn held_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        None
    }

    /// Work tabs integrated into the window strip. Some (including an empty
    /// list) replaces the app-name/menu row with tabs, catalogue and controls.
    fn work_tabs(&self) -> Option<Vec<crate::components::tabs::HorizontalTab<'_>>> {
        None
    }

    fn on_work_tab(
        &mut self,
        _ctx: &egui::Context,
        _action: crate::components::tabs::HorizontalTabAction,
    ) {
    }

    /// Some puts an add button after the last work tab, named by this text;
    /// pressing it sends [`crate::components::tabs::HorizontalTabAction::Add`].
    fn work_tab_add(&self) -> Option<String> {
        None
    }

    /// Some gives every work tab the standard right-click menu; choices
    /// arrive in [`KitApp::on_work_tab_command`].
    fn work_tab_menu(&self) -> Option<crate::components::tabs::TabMenu> {
        None
    }

    /// A row chosen from work tab `index`'s right-click menu.
    fn on_work_tab_command(
        &mut self,
        _ctx: &egui::Context,
        _index: usize,
        _command: crate::components::tabs::TabCommand,
    ) {
    }

    /// An explicit app language; None follows the fleet language.
    fn language(&self) -> Option<crate::text::strings::Lang> {
        None
    }

    /// A host-owned application catalogue behind the mark. `None` uses the
    /// desktop window switcher; `Some` routes selections to `on_application`.
    fn applications(&self) -> Option<Vec<crate::components::titlebar::OpenApp<'_>>> {
        None
    }

    fn on_application(&mut self, _id: u64) {}

    /// A panel of the host's own behind the mark, in place of the application
    /// list: its width and the mark's name. `None` (the default) keeps the list.
    fn mark_panel(&self) -> Option<(f32, String)> {
        None
    }

    /// Draw the mark's panel, opened by a click on the mark. Return `true` to
    /// close it (the person chose something). A click outside or Escape also
    /// closes it.
    fn mark_panel_ui(&mut self, _ui: &mut egui::Ui) -> bool {
        false
    }

    /// The host has brought this retained page to the foreground. Restore any
    /// app-owned theme or presentation state here; construction runs only once.
    fn on_activate(&mut self, _ctx: &egui::Context) {}
    /// The host closed this page's tab. The page stays retained and keeps its
    /// state, so reopening is instant; an app holding something another
    /// process may want (a single-writer lock, a device) can save and let go
    /// of it here, and take it back when it next draws.
    fn on_close(&mut self, _ctx: &egui::Context) {}
    /// Another app asked the host to show this one with `args` (a path, say):
    /// open it as a command line would. Called on the page that is kept, so an
    /// editor adds a tab rather than starting over.
    fn open_args(&mut self, _args: Vec<std::ffi::OsString>) {}

    /// Poll an app-owned background provider while this page is not visible.
    /// Do not paint or consume input here. Request another repaint when the
    /// provider needs polling; worker threads keep their own cadence.
    fn background_tick(&mut self, _ctx: &egui::Context) {}

    /// Menus this app contributes. A menu whose label matches one of the kit's
    /// (`File`, `View`, `Help`) has its rows placed at the TOP of that menu,
    /// above a separator and the kit's own; any other menu is inserted before
    /// `Help`, where an app's own menu belongs.
    fn menus(&self) -> Vec<crate::components::menu::Menu<'_>> {
        Vec::new()
    }

    /// A row was chosen. The kit's own rows never reach here.
    fn on_menu(&mut self, _id: &str) {}

    /// The app's pages, as tabs after the menus. A tab is a place, a menu row
    /// is an action; an app made of pages says which it is on here.
    fn tabs(&self) -> Vec<crate::components::menu::Tab<'_>> {
        Vec::new()
    }

    /// A tab was clicked.
    fn on_tab(&mut self, _id: &str) {}

    /// A find field in the shared title bar. Returning owned state keeps the
    /// shell/app boundary simple; changed text returns through
    /// [`Self::on_titlebar_search`].
    fn titlebar_search(&self) -> Option<crate::components::titlebar::Search<'_>> {
        None
    }

    /// Optional semantic providers for the shared titlebar well.
    fn titlebar_federator(&self) -> Option<&crate::components::search::Federator> {
        None
    }
    fn titlebar_search_context(&self) -> crate::components::search::Context {
        crate::components::search::Context::default()
    }
    fn on_titlebar_hit(&mut self, _hit: crate::components::search::Hit) {}

    fn titlebar_scope(&self) -> Option<crate::components::shell::Scope<'_>> {
        None
    }
    fn on_titlebar_scope(&mut self, _event: crate::components::shell::ShellEvent) {}
    /// Opt into shared layout controls. The app owns and renders these panels.
    fn titlebar_layout(&self) -> Option<crate::components::titlebar::LayoutState> {
        None
    }
    fn on_titlebar_layout(&mut self, _layout: crate::components::titlebar::LayoutState) {}
    /// Width reserved for host controls before the native window buttons.
    fn titlebar_controls_width(&self) -> f32 {
        0.0
    }
    /// Paint host controls and return an action; mutations happen after painting.
    fn titlebar_controls(&self, _ui: &mut egui::Ui, _rect: egui::Rect) -> Option<String> {
        None
    }
    fn on_titlebar_control(&mut self, _action: &str) {}

    /// The title-bar query changed, or Enter submitted it.
    fn on_titlebar_search(&mut self, _value: String, _submitted: bool) {}

    /// Unsaved work: closing now would lose something.
    fn dirty(&self) -> bool {
        false
    }

    /// Whether the bar's dot shows. A host leaves out what its store is about
    /// to save by itself; an app leaves this alone.
    fn shows_dirty(&self) -> bool {
        self.dirty()
    }

    /// What sits in the mark square. Default: the Rasat mark.
    fn mark(&self) -> crate::components::titlebar::Mark<'_> {
        crate::components::titlebar::Mark::Rasat
    }

    /// Whether this surface is a WINDOW. Almost everything is, and gets the bar.
    ///
    /// The Launcher is not: it is the one summoned surface, borderless by
    /// design (no dock, no banners, no persistent chrome), and a title bar with
    /// minimize and close on a HUD that dismisses itself on Escape would be
    /// chrome on chrome. This is not the old per-app opt-in coming back — an app
    /// cannot forget to say it, and saying it means "I am not a window".
    fn windowed(&self) -> bool {
        true
    }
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

/// Armed when `RASAT_SHOT` is set, disarmed the moment the app reaches a capture call —
/// and if it never does, one line on stderr saying so.
///
/// The failure it names cost a sibling repo a silent hour on 2026-09-16. The Launcher is
/// the family's one borderless surface, and its `update` took an early `return` on the
/// `host::compact` branch that skipped the function's last two lines — one of which was
/// `self.harness.capture(ctx)`. Under `RASAT_HOST=compact` the process ran its frames,
/// exited cleanly, wrote no PNG and said nothing; every other app in the sweep wrote one.
/// Nothing in the kit could have caught it, because a capture that is never called looks
/// exactly like an app with no shot to take.
///
/// It is deliberately a complaint and not a behaviour: the runner cannot shoot on the
/// app's behalf (it does not know when the page is where the picture should show it), so
/// the most it can honestly do is refuse to be silent. [`SETTLE_BOUND`] is the wait, the
/// same bound a capture that IS called gives an app that says it is not ready — past it,
/// no honest app is still deciding.
struct ShotWatch {
    path: PathBuf,
    /// The first frame this watch saw. Lazy, so a run that never draws never reads a clock.
    since: Option<Instant>,
    /// Whether the watch has had its say — or been disarmed by a capture call it saw. One
    /// flag for both, because both mean the same thing: this run has nothing left to hear.
    spent: bool,
}

impl ShotWatch {
    /// `None` unless `RASAT_SHOT` was given: there is nothing to be silent about otherwise.
    fn new(shot: Option<&PathBuf>) -> Option<Self> {
        shot.map(|path| Self {
            path: path.clone(),
            since: None,
            spent: false,
        })
    }

    /// The line, once, or nothing. `reached` is whether the app has called a capture by
    /// now; once it has, the watch has nothing left to say for the rest of the run.
    fn complaint(&mut self, reached: bool) -> Option<String> {
        if self.spent {
            return None;
        }
        if reached {
            // Disarmed, not merely quiet this frame. `capture_when` is called from inside
            // a branch, so a later frame may take a different one — and a watch that
            // re-armed would then complain about an app that has already been seen doing
            // the right thing.
            self.spent = true;
            return None;
        }
        let since = *self.since.get_or_insert_with(Instant::now);
        if since.elapsed() < SETTLE_BOUND {
            return None;
        }
        self.spent = true;
        Some(format!(
            "RASAT_SHOT is set to {}, and {} seconds of frames have run without this app \
             reaching Harness::capture or Harness::capture_when — no screenshot will be \
             written. A branch of the app's update is returning before the capture call.",
            self.path.display(),
            SETTLE_BOUND.as_secs()
        ))
    }
}

/// The runner's shell: the family's title bar, then the app. Every app the kit
/// runs is wrapped in one, on every host.
#[path = "switcher.rs"]
pub(in crate::app) mod app_switcher;

pub(crate) struct Shelled {
    inner: Box<dyn KitApp>,
    name: &'static str,
    version: &'static str,
    about: &'static str,
    app_id: &'static str,
    about_open: bool,
    switcher: app_switcher::Switcher,
    /// The host's mark panel is open (see `KitApp::mark_panel`).
    mark_open: bool,
    fleet: crate::app::prefs::Store,
    shot_watch: Option<ShotWatch>,
}

fn titlebar_fleet_store() -> crate::app::prefs::Store {
    #[cfg(test)]
    {
        crate::app::prefs::Store::ephemeral(crate::design::theme::fleet_schema())
    }
    #[cfg(not(test))]
    {
        crate::design::theme::open_fleet_store()
    }
}

impl Shelled {
    /// The host's panel, hung flush from the mark like the application list.
    fn show_mark_panel(&mut self, ctx: &egui::Context, anchor: egui::Rect, width: f32) {
        let palette = crate::design::palette::current();
        let frame = crate::components::menu::popup_frame()
            .inner_margin(16.0)
            .stroke(egui::Stroke::NONE)
            .fill(palette.well)
            .corner_radius(egui::CornerRadius {
                nw: 0,
                ne: 8,
                sw: 8,
                se: 8,
            });
        let inner = &mut self.inner;
        let shown = egui::Area::new(egui::Id::new("kit-mark-panel"))
            .sense(egui::Sense::hover())
            .order(egui::Order::Foreground)
            .fixed_pos(anchor.left_bottom())
            .show(ctx, |ui| {
                frame
                    .show(ui, |ui| {
                        ui.set_width(width);
                        inner.mark_panel_ui(ui)
                    })
                    .inner
            });
        let outside = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|at| !shown.response.rect.contains(at) && !anchor.contains(at))
        });
        let escape = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if shown.inner || outside || escape {
            self.mark_open = false;
        }
    }

    /// For [`crate::testing::bench`]: it reads none of the person's settings.
    #[cfg(feature = "accesskit")]
    pub(crate) fn on_a_bench(spec: &AppSpec, inner: Box<dyn KitApp>) -> Self {
        let fleet = crate::app::prefs::Store::ephemeral(crate::design::theme::fleet_schema());
        Self::with_fleet(spec, inner, None, fleet)
    }
    #[cfg(feature = "accesskit")]
    pub(crate) fn page(&self) -> &dyn KitApp {
        &*self.inner
    }
    #[cfg(feature = "accesskit")]
    pub(crate) fn page_mut(&mut self) -> &mut dyn KitApp {
        &mut *self.inner
    }

    fn new(spec: &AppSpec, inner: Box<dyn KitApp>, shot: Option<&PathBuf>) -> Self {
        Self::with_fleet(spec, inner, shot, titlebar_fleet_store())
    }
    fn with_fleet(
        spec: &AppSpec,
        inner: Box<dyn KitApp>,
        shot: Option<&PathBuf>,
        fleet: crate::app::prefs::Store,
    ) -> Self {
        Self {
            inner,
            name: spec.name,
            version: spec.version,
            about: spec.about,
            app_id: spec.app_id,
            about_open: false,
            switcher: app_switcher::Switcher::default(),
            mark_open: false,
            fleet,
            shot_watch: ShotWatch::new(shot),
        }
    }
}

/// Put a [`KitApp`] inside the same family shell as [`run`].
///
/// Most applications should call [`run`] and never need this seam. It exists for a native
/// host that must construct its own [`eframe::NativeOptions`] for an identity or persistence
/// contract the runner cannot express. Such a host still enters here before handing the app
/// to `eframe::run_native`, so the shared title bar, menus, shortcuts and About sheet cannot
/// silently disappear.
#[must_use]
pub fn shell(
    spec: &AppSpec,
    inner: Box<dyn KitApp>,
    shot: Option<&PathBuf>,
) -> Box<dyn eframe::App> {
    Box::new(Shelled::new(spec, inner, shot))
}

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

/// Whether this frame gets the family's title bar. Two surfaces do not: one
/// that is not a window (the Launcher), and a narrow page on a host that draws
/// chrome of its own — a browser's bar, a phone's system bar — where the kit's
/// would be a second one ([`crate::app::host::compact`]). The app's band carries the
/// mark and the name there instead, which is what every app did by hand before
/// the bar was the runner's.
const fn wears_the_bar(windowed: bool, compact: bool) -> bool {
    windowed && !compact
}

impl eframe::App for Shelled {
    #[cfg(target_arch = "wasm32")]
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        self.inner.as_any_mut()
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.shelled(ctx, frame);
        // After the body and outside it, because the body has an early return of its own
        // — the very shape this watches for.
        if let Some(watch) = self.shot_watch.as_mut() {
            if let Some(line) = watch.complaint(CAPTURE_REACHED.with(std::cell::Cell::get)) {
                eprintln!("{line}");
            }
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.inner.save(storage);
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.inner.on_exit(gl);
    }

    fn auto_save_interval(&self) -> std::time::Duration {
        self.inner.auto_save_interval()
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        self.inner.clear_color(visuals)
    }

    fn persist_egui_memory(&self) -> bool {
        self.inner.persist_egui_memory()
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.inner.raw_input_hook(ctx, raw_input);
    }
}

impl Shelled {
    fn shelled(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if !wears_the_bar(self.inner.windowed(), crate::app::host::compact(ctx)) {
            self.inner.update(ctx, frame);
            return;
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::Q)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let _ = self.fleet.poll_throttled(crate::app::prefs::POLL_INTERVAL);
        ctx.request_repaint_after(crate::app::prefs::POLL_INTERVAL);
        self.inner.before_titlebar(ctx);
        let language = self
            .inner
            .language()
            .or_else(|| crate::app::preferences::language(&self.fleet))
            .unwrap_or_else(crate::text::strings::Lang::from_environment);
        crate::text::strings::set_lang(language);
        let mark_panel = self.inner.mark_panel();
        let catalogue = self.inner.applications();
        let hosted_catalogue = catalogue.is_some();
        if !hosted_catalogue {
            self.switcher.poll(ctx, self.app_id);
        }
        let open_apps = catalogue.unwrap_or_else(|| self.switcher.entries());
        let work_tabs = self.inner.work_tabs();
        let work_tab_add = self.inner.work_tab_add();
        let work_tab_menu = self.inner.work_tab_menu();
        let unified = work_tabs.is_some();
        let menus = if unified {
            Vec::new()
        } else {
            merge_menus(kit_menus(), self.inner.menus())
        };
        let tabs = self.inner.tabs();
        let search = self.inner.titlebar_search();
        let controls_width = self.inner.titlebar_controls_width();
        let mut control_action = None;
        let mut controls = |ui: &mut egui::Ui, rect| {
            control_action = self.inner.titlebar_controls(ui, rect);
        };
        let response = crate::components::titlebar::show(
            ctx,
            crate::components::titlebar::Titlebar {
                title: self.name,
                show_title: !unified && crate::components::chrome::show_app_name(&self.fleet),
                dirty: self.inner.shows_dirty(),
                mark: self.inner.mark(),
                app_switcher: Some(crate::components::titlebar::AppSwitcher {
                    entries: &open_apps,
                    status: if hosted_catalogue {
                        None
                    } else {
                        self.switcher.status()
                    },
                    closable: !hosted_catalogue && crate::app::dome::inside(),
                }),
                mark_panel: mark_panel.as_ref().map(|(_, label)| {
                    crate::components::titlebar::MarkPanel {
                        open: self.mark_open,
                        label,
                    }
                }),
                menus: &menus,
                tabs: &tabs,
                work_tabs: work_tabs.as_deref(),
                work_tab_add: work_tab_add.as_deref(),
                work_tab_menu,
                search,
                search_federator: self.inner.titlebar_federator(),
                search_context: self.inner.titlebar_search_context(),
                search_scope: self.inner.titlebar_scope(),
                layout: self.inner.titlebar_layout(),
                trailing: (controls_width > 0.0).then_some(crate::components::titlebar::Slot {
                    width: controls_width,
                    content: &mut controls,
                }),
                ..Default::default()
            },
        );
        drop(open_apps);
        drop(menus);
        drop(tabs);
        drop(work_tabs);
        if let Some((width, _)) = mark_panel {
            if response.mark_panel_toggled {
                self.mark_open = !self.mark_open;
            }
            if self.mark_open {
                self.show_mark_panel(ctx, response.mark_anchor, width);
            }
        }
        if let Some(action) = response.work_tab {
            self.inner.on_work_tab(ctx, action);
        }
        if let Some((index, command)) = response.work_tab_command {
            self.inner.on_work_tab_command(ctx, index, command);
        }
        if hosted_catalogue {
            if let Some(id) = response.activate_window {
                self.inner.on_application(id);
            }
        } else {
            self.switcher
                .respond(ctx, response.switcher_open, response.activate_window);
            if let Some(id) = response.close_window {
                self.switcher.close(ctx, id);
            }
        }
        if let Some(layout) = response.layout {
            self.inner.on_titlebar_layout(layout);
        }
        if let Some(action) = control_action {
            self.inner.on_titlebar_control(&action);
        }
        if let Some(event) = response.scope_event {
            self.inner.on_titlebar_scope(event);
        }
        if let Some(id) = response.tab {
            self.inner.on_tab(&id);
        }
        if let Some(id) = response.menu {
            match id.as_str() {
                "kit.quit" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                "kit.zoom.in" => ctx.set_zoom_factor((ctx.zoom_factor() + 0.1).min(4.0)),
                "kit.zoom.out" => ctx.set_zoom_factor((ctx.zoom_factor() - 0.1).max(0.4)),
                "kit.zoom.reset" => ctx.set_zoom_factor(1.0),
                "kit.about" => self.about_open = true,
                other => self.inner.on_menu(other),
            }
        }
        if let Some(search) = response.search {
            self.inner
                .on_titlebar_search(search.value, search.submitted);
            if let Some(hit) = search.hit {
                self.inner.on_titlebar_hit(hit);
            }
        }
        let (name, version, about, app_id) = (self.name, self.version, self.about, self.app_id);
        crate::components::sheet::show(ctx, "kit-about", name, &mut self.about_open, |ui| {
            let pal = crate::design::palette::current();
            ui.label(
                crate::design::typography::Token::Body
                    .rich(about, pal)
                    .color(pal.fg),
            );
            ui.add_space(10.0);
            for (label, value) in [
                (
                    crate::text::strings::word(crate::text::strings::Word::Version),
                    version,
                ),
                (
                    crate::text::strings::word(crate::text::strings::Word::Id),
                    app_id,
                ),
            ] {
                ui.horizontal(|ui| {
                    ui.label(
                        crate::design::typography::Token::Metadata
                            .rich(label, pal)
                            .color(pal.fg_dim),
                    );
                    ui.label(
                        crate::design::typography::Token::Mono
                            .rich(value, pal)
                            .color(pal.fg),
                    );
                });
            }
        });
        self.inner.update(ctx, frame);
    }
}

/// The handle Android passes to `android_main`: re-exported so a consumer's
/// wrapper crate needs no winit of its own.
#[cfg(target_os = "android")]
pub use winit::platform::android::activity::AndroidApp;

/// The same `main`, on Android: the OS loads the consumer's cdylib and calls
/// its `android_main(app)`, which hands the handle here. [`install`] before
/// `build`, the [`Harness`] from the environment (empty on a phone), egui's
/// memory parked in the app's internal storage, and the system bars kept off
/// the page: the activity's content rect becomes egui's safe area every
/// frame (egui-winit fills it on iOS only). No seam and no positional
/// arguments; the app starts as if launched bare. The one thing a consumer
/// writes is the `android_main` shell — see Melody's `android/` crate.
#[cfg(target_os = "android")]
pub fn run_android(
    spec: AppSpec,
    build: impl FnOnce(&eframe::CreationContext<'_>, Harness, Vec<OsString>) -> Box<dyn KitApp>
        + 'static,
    android_app: AndroidApp,
) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("rasat"),
    );
    log::info!("{}: android_main start", spec.name);
    // a panic on a phone is otherwise a process that vanishes: name it in
    // logcat first (the hook runs before the abort)
    std::panic::set_hook(Box::new(|info| {
        log::error!("rasat: panic: {info}");
    }));
    // A phone has no home directory: the app's internal storage is it. The
    // kit's prefs (XDG config), an app's history and likes (home) all land
    // there instead of a read-only "/".
    if let Some(internal) = android_app.internal_data_path() {
        std::env::set_var("HOME", &internal);
        std::env::set_var("XDG_CONFIG_HOME", internal.join("config"));
        std::env::set_var("XDG_DATA_HOME", internal.join("data"));
        std::env::set_var("XDG_CACHE_HOME", internal.join("cache"));
    }
    let harness = Harness::from_env();
    let persistence_path = android_app
        .internal_data_path()
        .map(|internal| internal.join("egui"));
    let handle = android_app.clone();
    // The phone honours `spec.renderer` the way the desk does. eframe's own default
    // would pick wgpu the moment both backends are compiled in, which makes the choice
    // depend on what some other page in the same APK happened to enable — so it is
    // stated here instead. A spec asking for a backend this build lacks is a build
    // mistake, and it says so in logcat rather than drawing nothing.
    let renderer = match backend(&spec) {
        Ok(renderer) => renderer,
        Err(error) => {
            log::error!("rasat: {error}");
            eframe::Renderer::default()
        }
    };
    let options = eframe::NativeOptions {
        android_app: Some(android_app),
        persistence_path,
        renderer,
        ..Default::default()
    };
    let name = spec.name;
    let result = eframe::run_native(
        name,
        options,
        Box::new(move |cc| {
            install(&spec, &cc.egui_ctx);
            cc.egui_ctx.style_mut(|s| {
                s.visuals.popup_shadow = egui::epaint::Shadow::NONE;
                s.visuals.window_shadow = egui::epaint::Shadow::NONE;
            });
            let shot = harness.shot.clone();
            let inner: Box<dyn eframe::App> = Box::new(Shelled::new(
                &spec,
                build(cc, harness, Vec::new()),
                shot.as_ref(),
            ));
            Ok(Box::new(Insetted {
                inner,
                app: handle,
                last: None,
                frames: (0, 0.0, 0.0),
                idle_tick: 0.0,
            }))
        }),
    );
    // winit cannot make a second event loop in one process. Android calls
    // android_main again when it recreates the activity (a launch that
    // clears the task, memory pressure), and the first loop is by then a
    // window-less zombie spinning at full CPU (seen on the Pixel): the
    // process is spent either way, and leaving lets the next launch start
    // clean. A returned Ok means the person closed the app.
    if let Err(error) = result {
        log::error!("{name}: eframe exited with error: {error}; leaving the process");
        std::process::exit(0);
    }
}

/// The app on Android, laid out under the system bars: the activity's
/// content rect, read every frame, becomes egui's safe-area insets, from
/// which egui derives `content_rect()` for every panel. Self-measuring: a
/// device that already insets the surface reports zeros.
#[cfg(target_os = "android")]
struct Insetted {
    inner: Box<dyn eframe::App>,
    app: AndroidApp,
    last: Option<[f32; 4]>,
    /// Frames since the last line, and when that was: one logcat line every
    /// five seconds says how the loop breathes (a phone is judged by it).
    frames: (u32, f64, f64),
    /// When the app last ticked without a window (behind the home screen).
    idle_tick: f64,
}

#[cfg(target_os = "android")]
impl eframe::App for Insetted {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // Behind the home screen the activity has no window, and nothing is
        // seen: the app ticks twice a second (its media keys and its sound
        // keep working through the session) instead of drawing fifty frames
        // nobody looks at. The next touch on the app brings the window back.
        // (a stopped activity may keep its window on newer Android: the
        // focus going is the other sign — but a frame that carries input is
        // never skipped: a permission dialog at launch took the focus, winit
        // never gave it back, and the app sat at two ticks a second dropping
        // every tap until a force quit, 2026-09-09)
        let (has_input, t) = ctx.input(|i| (!i.events.is_empty() || i.pointer.any_down(), i.time));
        let gone = self.app.native_window().is_none();
        let unfocused = ctx.input(|i| i.viewport().focused == Some(false));
        if !has_input && (gone || unfocused) {
            let period = if gone { 0.5 } else { 0.1 };
            if t - self.idle_tick < period {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(period));
                return;
            }
            self.idle_tick = t;
        }
        let started = Instant::now();
        self.inner.update(ctx, frame);
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        let t = ctx.input(|i| i.time);
        self.frames.0 += 1;
        self.frames.2 = self.frames.2.max(ms);
        if t - self.frames.1 >= 5.0 {
            log::info!(
                "rasat: {} frames in {:.1} s, worst update {:.0} ms",
                self.frames.0,
                t - self.frames.1,
                self.frames.2
            );
            self.frames = (0, t, 0.0);
        }
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        let native_ppp = raw_input
            .viewports
            .get(&raw_input.viewport_id)
            .and_then(|v| v.native_pixels_per_point)
            .unwrap_or(1.0);
        // egui's points are zoomed points: the insets must be in those
        let ppp = native_ppp * ctx.zoom_factor();
        let Some(window) = self.app.native_window() else {
            return;
        };
        let rect = self.app.content_rect();
        let (w, h) = (window.width(), window.height());
        let plausible = w > 0
            && h > 0
            && rect.right > rect.left
            && rect.bottom > rect.top
            && rect.left >= 0
            && rect.top >= 0
            && rect.right <= w
            && rect.bottom <= h
            // more than half the surface gone is a stale rect, not a bar
            && (rect.right - rect.left) * 2 > w
            && (rect.bottom - rect.top) * 2 > h;
        if !plausible {
            return;
        }
        let insets = [
            rect.left as f32 / ppp,
            (w - rect.right) as f32 / ppp,
            rect.top as f32 / ppp,
            (h - rect.bottom) as f32 / ppp,
        ];
        if self.last != Some(insets) {
            log::info!(
                "rasat: safe-area insets (pt) l={} r={} t={} b={} (rect {rect:?} in {w}x{h}, ppp {ppp})",
                insets[0],
                insets[1],
                insets[2],
                insets[3]
            );
            self.last = Some(insets);
        }
        raw_input.safe_area_insets = Some(egui::SafeAreaInsets(egui::epaint::MarginF32 {
            left: insets[0],
            right: insets[1],
            top: insets[2],
            bottom: insets[3],
        }));
        self.inner.raw_input_hook(ctx, raw_input);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.inner.save(storage);
    }

    fn auto_save_interval(&self) -> std::time::Duration {
        self.inner.auto_save_interval()
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        self.inner.clear_color(visuals)
    }

    fn persist_egui_memory(&self) -> bool {
        self.inner.persist_egui_memory()
    }
}

/// The id of the `<canvas>` a kit app draws on when it runs in a browser:
/// `<canvas id="rasat">`. One id for every app, so one page template serves
/// the whole family.
pub const CANVAS_ID: &str = "rasat";

/// The id of the element the page shows while the wasm loads; removed once
/// the app is up, and given the error text if it is not. Optional: a page
/// without one is fine.
pub const LOADING_ID: &str = "loading";

/// The same `main`, in a browser: eframe's `WebRunner` on the page's canvas
/// ([`CANVAS_ID`]), [`install`] before `build`, and the [`Harness`] parsed
/// from the URL's query string under the same names the environment uses
/// (`?RASAT_FIXTURE=…&RASAT_ZOOM=…`), so a page is driven the way a process
/// is. There is no argv, so no seam and no positional arguments; the app
/// starts as if launched bare. The future is spawned onto the page's event
/// loop and this returns at once; the page keeps the app alive.
///
/// # Errors
///
/// Never, from here: a failure to find the canvas or to start the runner is
/// written into the page's [`LOADING_ID`] element and the browser console,
/// because a returned error has nobody to read it on the web.
#[cfg(target_arch = "wasm32")]
pub fn run(
    spec: AppSpec,
    build: impl FnOnce(&eframe::CreationContext<'_>, Harness, Vec<OsString>) -> Box<dyn KitApp>
        + 'static,
) -> eframe::Result {
    use wasm_bindgen::JsCast;

    wasm_bindgen_futures::spawn_local(async move {
        let document = web_sys::window().and_then(|window| window.document());
        let loading = document
            .as_ref()
            .and_then(|document| document.get_element_by_id(LOADING_ID));
        let canvas = document
            .as_ref()
            .and_then(|document| document.get_element_by_id(CANVAS_ID))
            .and_then(|element| element.dyn_into::<web_sys::HtmlCanvasElement>().ok());
        let Some(canvas) = canvas else {
            let message = format!("{}: the page has no <canvas id=\"{CANVAS_ID}\">", spec.name);
            if let Some(loading) = &loading {
                loading.set_text_content(Some(&message));
            }
            web_sys::console::error_1(&message.into());
            return;
        };
        // A phone is narrower than any app's minimum width. Rather than let the
        // layout pile up, the page shrinks to fit: the zoom becomes the ratio of
        // the canvas to the spec's minimum, and the phone's pixel density keeps
        // the small text legible — the way a desktop site reads on a phone,
        // whole and small. The canvas is measured EVERY frame (`Fitted`): the
        // width at start is not the width after the browser settles its bars,
        // and a phone turns. A query `RASAT_ZOOM` pins the zoom instead, and a
        // canvas at least as wide as the minimum is left at 1.
        crate::app::browser::take(spec.app_id).await;
        let min_width = spec.min_size[0].max(1.0);
        let measure = canvas.clone();
        let started = eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(move |cc| {
                    let query = &cc.integration_info.web_info.location.query_map;
                    let mut harness = Harness::parse(|key| {
                        query.get(key).and_then(|values| values.first()).cloned()
                    });
                    let pinned = harness.zoom.is_some();
                    let zoom = fit_zoom(&measure, min_width);
                    if !pinned && zoom < 0.999 {
                        // set here, not left to the harness: the harness applies
                        // its settings only on a harness run, and a phone is not one
                        cc.egui_ctx.set_zoom_factor(zoom);
                        harness.zoom = Some(zoom);
                    }
                    install(&spec, &cc.egui_ctx);
                    let shot = harness.shot.clone();
                    let inner: Box<dyn eframe::App> = Box::new(Shelled::new(
                        &spec,
                        build(cc, harness, Vec::new()),
                        shot.as_ref(),
                    ));
                    let frames = query.contains_key("RASAT_FRAMES").then(|| FrameClock {
                        since: 0.0,
                        count: 0,
                        total_ms: 0.0,
                        worst_ms: 0.0,
                        line: String::new(),
                    });
                    Ok(Box::new(Fitted {
                        inner,
                        canvas: measure,
                        min_width,
                        pinned,
                        fitted_for: -1.0,
                        frames,
                    }))
                }),
            )
            .await;
        match started {
            Ok(()) => {
                if let Some(loading) = loading {
                    loading.remove();
                }
            }
            Err(error) => {
                let message = format!("the app did not start: {error:?}");
                if let Some(loading) = &loading {
                    loading.set_text_content(Some(&message));
                }
                web_sys::console::error_1(&message.into());
            }
        }
    });
    Ok(())
}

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

/// The app on a page, re-fitted to the canvas every frame: the browser's bars
/// come and go, the phone turns, and the page's zoom follows (`host::narrow`
/// then sees the true width in points). A `RASAT_ZOOM` on the query pins it.
#[cfg(target_arch = "wasm32")]
struct Fitted {
    inner: Box<dyn eframe::App>,
    canvas: web_sys::HtmlCanvasElement,
    min_width: f32,
    pinned: bool,
    /// The canvas width last fitted: the DOM is asked again only when egui's
    /// own screen size moved (a resize, a rotation), not every frame.
    fitted_for: f32,
    /// `RASAT_FRAMES` on the query: the app's frame time, on the page and on
    /// the console once a second — the number a phone is judged by.
    frames: Option<FrameClock>,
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

#[cfg(target_arch = "wasm32")]
impl eframe::App for Fitted {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if !self.pinned {
            let now = ctx.viewport_rect().width() * ctx.pixels_per_point();
            if (now - self.fitted_for).abs() > 0.5 {
                self.fitted_for = now;
                let zoom = fit_zoom(&self.canvas, self.min_width);
                if (ctx.zoom_factor() - zoom).abs() > 0.005 {
                    ctx.set_zoom_factor(zoom);
                }
            }
        }
        let started = self.frames.as_ref().map(|_| Instant::now());
        self.inner.update(ctx, frame);
        if let (Some(clock), Some(started)) = (self.frames.as_mut(), started) {
            let ms = started.elapsed().as_secs_f64() * 1000.0;
            clock.count += 1;
            clock.total_ms += ms;
            clock.worst_ms = clock.worst_ms.max(ms);
            let t = ctx.input(|i| i.time);
            if t - clock.since >= 1.0 {
                clock.line = format!(
                    "{} fps · {:.1} ms avg · {:.0} ms worst · {}×{} @{:.2}",
                    clock.count,
                    clock.total_ms / f64::from(clock.count.max(1)),
                    clock.worst_ms,
                    ctx.viewport_rect().width().round(),
                    ctx.viewport_rect().height().round(),
                    ctx.pixels_per_point(),
                );
                web_sys::console::log_1(&format!("frames: {}", clock.line).into());
                clock.since = t;
                clock.count = 0;
                clock.total_ms = 0.0;
                clock.worst_ms = 0.0;
            }
            egui::Area::new(egui::Id::new("kit-frames"))
                .order(egui::Order::Tooltip)
                .fixed_pos(ctx.viewport_rect().left_top() + egui::vec2(6.0, 6.0))
                .interactable(false)
                .show(ctx, |ui| {
                    ui.label(
                        egui::RichText::new(&clock.line)
                            .monospace()
                            .small()
                            .background_color(egui::Color32::from_black_alpha(160)),
                    );
                });
            ctx.request_repaint();
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.inner.save(storage);
    }

    fn auto_save_interval(&self) -> std::time::Duration {
        self.inner.auto_save_interval()
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        self.inner.clear_color(visuals)
    }

    fn persist_egui_memory(&self) -> bool {
        self.inner.persist_egui_memory()
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.inner.raw_input_hook(ctx, raw_input);
    }
}

/// The binary's file name for the usage line and the refusals: `text`, not
/// `/usr/local/bin/text`; `app` when the OS gave nothing.
#[cfg(not(target_arch = "wasm32"))]
fn program_name() -> String {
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
