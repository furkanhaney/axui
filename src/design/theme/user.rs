//! Themes made by people, not compiled in: one file per family under
//! `<config_root>/_fleet/themes/<slug>.toml`, read at run time.
//!
//! A new theme used to mean an Axui release: [`Family`](super::Family) was a closed
//! list and every palette a constant. The built-ins stay compiled in (a fresh machine
//! must look right with no files at all), but any number of families can now sit
//! beside them as data. The Themes app writes these files; Settings lists them with
//! the built-ins; every app resolves them through the same [`palette`] call.
//!
//! The file:
//!
//! ```toml
//! name = "Cosmic"
//!
//! [light]
//! bg = "#fff8e7"
//! fg = "#000718"
//! # … any of the seventeen tokens; one left out takes Graphite's value.
//!
//! [dark]
//! bg = "#000718"
//! ```
//!
//! Ids: family `i` (in load order, stable for the life of the process) is dark at
//! `USER_FIRST + 2i` and light at `USER_FIRST + 2i + 1`. Hosts own `16..USER_FIRST`.
//!
//! Palettes are handed out as `&'static`, like the built-ins, so a family's palettes
//! are leaked when it is loaded or changed. A person edits a handful of themes, so
//! the leak is a few hundred bytes a save; the alternative, a lifetime on every
//! palette read in every component, costs far more.

use super::Mode;
use crate::design::palette::{self, Palette};
use egui::Color32;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};

/// The first palette id that belongs to a theme file.
pub const USER_FIRST: u8 = 128;
/// How many families the files may add: two ids a family, up to [`DRAFT_DARK`].
pub const USER_MAX: usize = 63;
/// The palette ids of the draft being edited: see [`set_draft`].
pub const DRAFT_DARK: u8 = 254;
pub const DRAFT_LIGHT: u8 = 255;
/// The folder under the fleet's config directory that holds theme files.
pub const THEMES_DIR: &str = "themes";

/// One theme file, parsed: what the Themes app edits and saves.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeFile {
    /// The file's stem, which is also the start of the stored value ("cosmic" →
    /// "cosmic-dark"). Lowercase letters, digits and dashes.
    pub slug: String,
    /// The name a picker shows.
    pub name: String,
    pub light: Palette,
    pub dark: Palette,
}

struct Entry {
    slug: &'static str,
    name: &'static str,
    values: [&'static str; 2],
    labels: [&'static str; 2],
    dark: &'static Palette,
    light: &'static Palette,
    /// False once its file is gone: the id keeps resolving (a tab still wearing it
    /// does not flash), but pickers no longer offer it.
    present: bool,
}

static REGISTRY: RwLock<Vec<Entry>> = RwLock::new(Vec::new());
static LOADED: std::sync::Once = std::sync::Once::new();
/// The last unknown value [`find_or_reload`] went to disk for, so a value that names
/// no file does not rescan the folder every time it is read.
static LAST_MISS: Mutex<String> = Mutex::new(String::new());

static DIR_OVERRIDE: RwLock<Option<PathBuf>> = RwLock::new(None);

/// Read and write theme files in `dir` from now on, instead of the fleet's folder, and
/// reload from it. For an app's tests, which must never touch the person's own themes
/// (and cannot set `RASAT_CONFIG_DIR` safely once threads run).
pub fn use_dir(dir: PathBuf) {
    *DIR_OVERRIDE
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(dir);
    reload();
}

/// `<config_root>/_fleet/themes`, unless [`use_dir`] chose another.
#[must_use]
pub fn themes_dir() -> PathBuf {
    if let Some(dir) = DIR_OVERRIDE
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
    {
        return dir;
    }
    // Tests share one process-wide registry, so they share one folder too, never the
    // person's own.
    if cfg!(test) {
        return std::env::temp_dir().join(format!("axui-theme-files-{}", std::process::id()));
    }
    crate::app::prefs::config_dir(super::FLEET_APP).join(THEMES_DIR)
}

fn ensure_loaded() {
    LOADED.call_once(|| {
        reload();
    });
}

/// Rescan the themes folder: add new files, adopt changed ones, retire deleted ones.
/// Returns whether anything changed. Cheap enough to call after every save.
pub fn reload() -> bool {
    // One at a time: a listing made before another thread's save must not be
    // adopted after it, or that thread's theme would go missing.
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let files = read_dir(&themes_dir());
    adopt(&files)
}

/// [`reload`], at most once every two seconds: for a picker to call each frame, so
/// a theme saved in another process shows up while the picker is open.
pub fn refresh() {
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    // A browser has no clock std can read and no folder to watch.
    if cfg!(target_arch = "wasm32") {
        return;
    }
    let now = std::time::Instant::now();
    {
        let mut last = LAST
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if last.is_some_and(|last| now.duration_since(last) < std::time::Duration::from_secs(2)) {
            return;
        }
        *last = Some(now);
    }
    reload();
}

/// Every theme file in `dir`, sorted by slug. Files that fail to parse are skipped,
/// with a line on stderr naming them.
#[must_use]
pub fn read_dir(dir: &Path) -> Vec<ThemeFile> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<ThemeFile> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
        .filter_map(|path| {
            let slug = path.file_stem()?.to_str()?.to_owned();
            let text = std::fs::read_to_string(&path).ok()?;
            let parsed = parse(&slug, &text);
            if parsed.is_none() {
                eprintln!("themes: skipping {}: not a theme file", path.display());
            }
            parsed
        })
        .collect();
    files.sort_by(|a, b| a.slug.cmp(&b.slug));
    files
}

fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn adopt(files: &[ThemeFile]) -> bool {
    let mut registry = REGISTRY
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut changed = false;
    for entry in registry.iter_mut() {
        let present = files.iter().any(|file| file.slug == entry.slug);
        changed |= entry.present != present;
        entry.present = present;
    }
    for file in files {
        if super::Theme::builtin_from_value(&format!("{}-dark", file.slug)).is_some()
            || super::Theme::builtin_from_value(&file.slug).is_some()
        {
            eprintln!("themes: {}.toml shares a built-in theme's name", file.slug);
            continue;
        }
        let len = registry.len();
        match registry.iter_mut().find(|entry| entry.slug == file.slug) {
            Some(entry) => {
                if entry.name != file.name || *entry.dark != file.dark || *entry.light != file.light
                {
                    *entry = make_entry(entry.slug, file);
                    changed = true;
                }
            }
            None if len < USER_MAX => {
                let slug = leak(file.slug.clone());
                registry.push(make_entry(slug, file));
                changed = true;
            }
            None => eprintln!(
                "themes: more than {USER_MAX} families; {} skipped",
                file.slug
            ),
        }
    }
    changed
}

fn make_entry(slug: &'static str, file: &ThemeFile) -> Entry {
    Entry {
        slug,
        name: leak(file.name.clone()),
        values: [leak(format!("{slug}-dark")), leak(format!("{slug}-light"))],
        labels: [
            leak(format!("{} Dark", file.name)),
            leak(format!("{} Light", file.name)),
        ],
        dark: Box::leak(Box::new(Palette {
            is_light: false,
            ..file.dark
        })),
        light: Box::leak(Box::new(Palette {
            is_light: true,
            ..file.light
        })),
        present: true,
    }
}

const fn mode_index(mode: Mode) -> usize {
    match mode {
        Mode::Dark => 0,
        Mode::Light => 1,
    }
}

/// The present families' indices, ordered by name.
pub(super) fn families() -> Vec<u8> {
    ensure_loaded();
    let registry = REGISTRY
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut present: Vec<(u8, &str)> = registry
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.present)
        .filter_map(|(index, entry)| Some((u8::try_from(index).ok()?, entry.name)))
        .collect();
    present.sort_by_key(|(_, name)| name.to_lowercase());
    present.into_iter().map(|(index, _)| index).collect()
}

fn with_entry<T>(index: u8, read: impl FnOnce(&Entry) -> T) -> Option<T> {
    ensure_loaded();
    let registry = REGISTRY
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    registry.get(usize::from(index)).map(read)
}

pub(super) fn name(index: u8) -> &'static str {
    with_entry(index, |entry| entry.name).unwrap_or("Unknown")
}

pub(super) fn slug(index: u8) -> &'static str {
    with_entry(index, |entry| entry.slug).unwrap_or("unknown")
}

pub(super) fn label(index: u8, mode: Mode) -> &'static str {
    with_entry(index, |entry| entry.labels[mode_index(mode)]).unwrap_or("Unknown")
}

pub(super) fn value(index: u8, mode: Mode) -> &'static str {
    with_entry(index, |entry| entry.values[mode_index(mode)]).unwrap_or("unknown")
}

/// Whether an index names a family this process has loaded.
pub(super) fn exists(index: u8) -> bool {
    with_entry(index, |_| ()).is_some()
}

static DRAFT: RwLock<Option<(&'static Palette, &'static Palette)>> = RwLock::new(None);

/// Show an unsaved theme under [`DRAFT_DARK`] and [`DRAFT_LIGHT`], so an editor can
/// paint real components in it (`palette::set_current_theme(DRAFT_DARK)` around the
/// preview, as the Components app does for a fixed theme). Each distinct draft is
/// leaked: a few hundred bytes an edit, which a person's editing never adds up.
pub fn set_draft(dark: &Palette, light: &Palette) {
    let mut draft = DRAFT
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if draft.is_some_and(|(d, l)| d == dark && l == light) {
        return;
    }
    *draft = Some((
        Box::leak(Box::new(Palette {
            is_light: false,
            ..*dark
        })),
        Box::leak(Box::new(Palette {
            is_light: true,
            ..*light
        })),
    ));
}

/// The palette for a user id (`USER_FIRST..`), if one is loaded.
#[must_use]
pub fn palette(id: u8) -> Option<&'static Palette> {
    if id >= DRAFT_DARK {
        let draft = DRAFT
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        return draft.map(|(dark, light)| if id == DRAFT_DARK { dark } else { light });
    }
    let offset = id.checked_sub(USER_FIRST)?;
    let mode = if offset % 2 == 0 {
        Mode::Dark
    } else {
        Mode::Light
    };
    with_entry(offset / 2, |entry| match mode {
        Mode::Dark => entry.dark,
        Mode::Light => entry.light,
    })
}

/// The family and mode a stored value such as "cosmic-dark" names, among loaded files.
pub(super) fn find(value: &str) -> Option<(u8, Mode)> {
    ensure_loaded();
    let registry = REGISTRY
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    registry.iter().enumerate().find_map(|(index, entry)| {
        let index = u8::try_from(index).ok()?;
        if entry.values[0] == value {
            Some((index, Mode::Dark))
        } else if entry.values[1] == value {
            Some((index, Mode::Light))
        } else {
            None
        }
    })
}

/// [`find`], and on a miss, one rescan of the folder: a theme saved after this
/// process started (in another app, or another process) is picked up the first
/// time it is chosen. A value that still names nothing is remembered, so reading
/// it again does not rescan.
pub(super) fn find_or_reload(value: &str) -> Option<(u8, Mode)> {
    if let Some(found) = find(value) {
        return Some(found);
    }
    if value.is_empty() {
        return None;
    }
    {
        let mut last = LAST_MISS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *last == value {
            return None;
        }
        value.clone_into(&mut last);
    }
    reload();
    find(value)
}

// ---- the file format ----------------------------------------------------------------

/// The seventeen colour tokens, as a theme file spells them.
pub const TOKENS: [&str; 17] = [
    "bg",
    "panel",
    "well",
    "edge",
    "fg",
    "fg_dim",
    "fg_faint",
    "accent",
    "accent_soft",
    "ok",
    "danger",
    "danger_fill",
    "danger_wash",
    "danger_edge",
    "warn",
    "on_accent",
    "star",
];

/// A palette's token by its file name, for reading and for the Themes app's editor.
#[must_use]
pub fn token(palette: &Palette, name: &str) -> Option<Color32> {
    Some(match name {
        "bg" => palette.bg,
        "panel" => palette.panel,
        "well" => palette.well,
        "edge" => palette.edge,
        "fg" => palette.fg,
        "fg_dim" => palette.fg_dim,
        "fg_faint" => palette.fg_faint,
        "accent" => palette.accent,
        "accent_soft" => palette.accent_soft,
        "ok" => palette.ok,
        "danger" => palette.danger,
        "danger_fill" => palette.danger_fill,
        "danger_wash" => palette.danger_wash,
        "danger_edge" => palette.danger_edge,
        "warn" => palette.warn,
        "on_accent" => palette.on_accent,
        "star" => palette.star,
        _ => return None,
    })
}

/// Set a palette's token by its file name. Returns false for an unknown name.
pub fn set_token(palette: &mut Palette, name: &str, color: Color32) -> bool {
    let slot = match name {
        "bg" => &mut palette.bg,
        "panel" => &mut palette.panel,
        "well" => &mut palette.well,
        "edge" => &mut palette.edge,
        "fg" => &mut palette.fg,
        "fg_dim" => &mut palette.fg_dim,
        "fg_faint" => &mut palette.fg_faint,
        "accent" => &mut palette.accent,
        "accent_soft" => &mut palette.accent_soft,
        "ok" => &mut palette.ok,
        "danger" => &mut palette.danger,
        "danger_fill" => &mut palette.danger_fill,
        "danger_wash" => &mut palette.danger_wash,
        "danger_edge" => &mut palette.danger_edge,
        "warn" => &mut palette.warn,
        "on_accent" => &mut palette.on_accent,
        "star" => &mut palette.star,
        _ => return false,
    };
    *slot = color;
    true
}

/// `#rrggbb` (case-insensitive, `#` optional).
#[must_use]
pub fn parse_hex(text: &str) -> Option<Color32> {
    let hex = text.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let channel = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
    Some(Color32::from_rgb(channel(0)?, channel(2)?, channel(4)?))
}

#[must_use]
pub fn hex(color: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
}

/// Whether `slug` can name a theme file: lowercase ASCII letters, digits and inner
/// dashes, and not ending in a mode ("-dark"/"-light" would make values ambiguous).
#[must_use]
pub fn valid_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 40
        && slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !slug.starts_with('-')
        && !slug.ends_with('-')
        && !slug.ends_with("-dark")
        && !slug.ends_with("-light")
}

/// A slug for a display name: "Cosmic Latte" → "cosmic-latte".
#[must_use]
pub fn slug_for(name: &str) -> String {
    let mut slug = String::new();
    for ch in name.chars().flat_map(char::to_lowercase) {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-').to_owned();
    if slug.is_empty() {
        "theme".to_owned()
    } else {
        slug
    }
}

/// Parse a theme file. `None` when the slug is invalid, there is no name, a line is
/// not `key = "value"` or a `[section]`, a colour is not `#rrggbb`, or a key is not a
/// token. Unknown sections are refused too: a typo there would silently drop a mode.
#[must_use]
pub fn parse(slug: &str, text: &str) -> Option<ThemeFile> {
    if !valid_slug(slug) {
        return None;
    }
    let mut name = None;
    let mut light = palette::LIGHT;
    let mut dark = palette::DARK;
    let mut section: Option<Mode> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(header) = line.strip_prefix('[') {
            section = Some(match header.strip_suffix(']')?.trim() {
                "light" => Mode::Light,
                "dark" => Mode::Dark,
                _ => return None,
            });
            continue;
        }
        let (key, value) = line.split_once('=')?;
        let key = key.trim();
        let value = value.trim();
        let value = value.strip_prefix('"')?.strip_suffix('"')?;
        match section {
            None if key == "name" => name = Some(value.to_owned()),
            None => return None,
            Some(mode) => {
                let color = parse_hex(value)?;
                let target = match mode {
                    Mode::Light => &mut light,
                    Mode::Dark => &mut dark,
                };
                if !set_token(target, key, color) {
                    return None;
                }
            }
        }
    }
    let name = name.filter(|name| !name.trim().is_empty())?;
    if name.contains(['"', '\\', '\n']) {
        return None;
    }
    light.is_light = true;
    dark.is_light = false;
    Some(ThemeFile {
        slug: slug.to_owned(),
        name,
        light,
        dark,
    })
}

impl ThemeFile {
    /// The file's text: every token of both modes, so a saved file never depends on
    /// what the fallback palettes happen to be.
    #[must_use]
    pub fn to_toml(&self) -> String {
        let mut out = format!("name = \"{}\"\n", self.name.replace(['"', '\\', '\n'], ""));
        for (header, palette) in [("light", &self.light), ("dark", &self.dark)] {
            out.push_str(&format!("\n[{header}]\n"));
            for name in TOKENS {
                if let Some(color) = token(palette, name) {
                    out.push_str(&format!("{name} = \"{}\"\n", hex(color)));
                }
            }
        }
        out
    }

    /// Write `<themes_dir>/<slug>.toml` (through a temporary file, so a reader never
    /// sees half of it) and reload, so this process wears the change at once.
    pub fn save(&self) -> std::io::Result<()> {
        self.save_in(&themes_dir())?;
        reload();
        Ok(())
    }

    /// [`Self::save`] into a given folder, without reloading.
    pub fn save_in(&self, dir: &Path) -> std::io::Result<()> {
        if !valid_slug(&self.slug) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "not a valid theme slug",
            ));
        }
        std::fs::create_dir_all(dir)?;
        let path = dir.join(format!("{}.toml", self.slug));
        let tmp = dir.join(format!(".{}.toml.tmp", self.slug));
        write_file(&tmp, &self.to_toml())?;
        std::fs::rename(&tmp, path)
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "temp sibling then rename: crash-atomic by construction"
)]
fn write_file(path: &Path, text: &str) -> std::io::Result<()> {
    std::fs::write(path, text)
}

/// Delete a theme file and reload. The family stops being offered; a tab still
/// wearing it keeps its colours until it changes theme.
pub fn delete(slug: &str) -> std::io::Result<()> {
    if !valid_slug(slug) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "not a valid theme slug",
        ));
    }
    std::fs::remove_file(themes_dir().join(format!("{slug}.toml")))?;
    reload();
    Ok(())
}

/// The loaded file for a family, rebuilt from the registry: what the Themes app
/// opens for editing.
#[must_use]
pub fn file_of(family: super::Family) -> Option<ThemeFile> {
    let super::Family::User(index) = family else {
        return None;
    };
    with_entry(index, |entry| ThemeFile {
        slug: entry.slug.to_owned(),
        name: entry.name.to_owned(),
        light: Palette { ..*entry.light },
        dark: Palette { ..*entry.dark },
    })
}

// ---- checking a palette --------------------------------------------------------------

/// One pair of tokens that does not reach its contrast floor.
#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    /// The ink's token name, such as "fg_faint".
    pub ink: &'static str,
    /// The ground's token name, such as "panel".
    pub ground: &'static str,
    pub ratio: f32,
    pub floor: f32,
}

/// The pairs a palette must keep readable, with WCAG's floors: 4.5:1 for text
/// (SC 1.4.3) and 3:1 for the accent as a control's colour (SC 1.4.11). The
/// built-in palettes pass all of them; the Themes app shows the faults of a palette
/// being edited and will not save one that has any.
pub const CHECKS: [(&str, &str, f32); 12] = [
    ("fg", "bg", 4.5),
    ("fg", "panel", 4.5),
    ("fg", "well", 4.5),
    ("fg_dim", "panel", 4.5),
    ("fg_dim", "bg", 4.5),
    ("fg_faint", "panel", 4.5),
    ("fg_faint", "bg", 4.5),
    ("on_accent", "accent", 4.5),
    ("fg", "accent_soft", 4.5),
    ("fg", "danger_wash", 4.5),
    ("accent", "panel", 3.0),
    ("accent", "bg", 3.0),
];

/// Every [`CHECKS`] pair the palette falls short on.
#[must_use]
pub fn faults(palette: &Palette) -> Vec<Fault> {
    CHECKS
        .iter()
        .filter_map(|&(ink, ground, floor)| {
            let ratio = palette::contrast_ratio(token(palette, ink)?, token(palette, ground)?);
            (ratio < floor).then_some(Fault {
                ink,
                ground,
                ratio,
                floor,
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "user_tests.rs"]
mod tests;
