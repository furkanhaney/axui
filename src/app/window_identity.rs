//! Desktop application names and artwork for window switching.
//!
//! Load and resolve on the window-query worker: file access and PNG decoding never
//! belong in a frame. Window titles are deliberately not an input to identity.

use crate::design::icons::Icon;
use std::path::{Path, PathBuf};

pub(super) struct Identity {
    pub name: String,
    pub icon: Option<Artwork>,
    pub fallback: Option<Icon>,
}

/// An app's own picture, its colours not multiplied by their opacity.
pub(super) struct Artwork {
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
}

#[derive(Default)]
pub(super) struct Catalog {
    entries: Vec<Entry>,
    roots: Vec<PathBuf>,
}

struct Entry {
    id: String,
    class: String,
    name: String,
    icon: String,
}

impl Catalog {
    pub fn load() -> Self {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let mut roots = Vec::new();
        if let Some(data) = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home.as_ref().map(|home| home.join(".local/share")))
        {
            roots.push(data);
        }
        // Desktop apps launched from a sandboxed terminal still need the host's
        // user-installed application metadata. The explicit XDG root wins.
        if let Some(home) = &home {
            let host_data = home.join(".local/share");
            if !roots.contains(&host_data) {
                roots.push(host_data);
            }
        }
        roots.extend(std::env::split_paths(
            &std::env::var_os("XDG_DATA_DIRS")
                .unwrap_or_else(|| "/usr/local/share:/usr/share".into()),
        ));
        // Snap and Flatpak exports can be absent from a service's inherited XDG dirs.
        roots.push(PathBuf::from("/var/lib/snapd/desktop"));
        roots.push(PathBuf::from("/var/lib/flatpak/exports/share"));
        if let Some(home) = home {
            roots.push(home.join(".local/share/flatpak/exports/share"));
            roots.push(home.join(".icons"));
        }
        Self::from_roots(roots)
    }

    fn from_roots(roots: Vec<PathBuf>) -> Self {
        let mut entries = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for root in &roots {
            let Ok(dir) = std::fs::read_dir(root.join("applications")) else {
                continue;
            };
            let mut paths: Vec<_> = dir
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .collect();
            paths.sort();
            for path in paths {
                if path.extension().is_none_or(|ext| ext != "desktop") {
                    continue;
                }
                let Some(id) = path.file_stem().and_then(|id| id.to_str()) else {
                    continue;
                };
                if !seen.insert(id.to_ascii_lowercase()) {
                    continue;
                }
                let Ok(meta) = path.metadata() else { continue };
                if meta.len() > 256 * 1024 {
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(&path) else {
                    continue;
                };
                if let Some(entry) = Entry::parse(id, &text) {
                    entries.push(entry);
                }
            }
        }
        Self { entries, roots }
    }

    pub fn resolve(&self, class: &str) -> Identity {
        let key = class
            .trim()
            .trim_end_matches(".desktop")
            .to_ascii_lowercase();
        let tail = key.rsplit('.').next().unwrap_or(&key);
        let builtin = crate::app::identity::resolve(class);
        let prefer_vector = crate::app::identity::prefers_vector(class);
        let short = match tail {
            "code" | "code_code" | "visual studio code" => Some("Code"),
            "firefox" | "firefox_firefox" => Some("Firefox"),
            _ => builtin.map(|(name, _)| name),
        };
        // Exact WM_CLASS beats a filename match; neither guesses from window prose.
        let entry = self
            .entries
            .iter()
            .find(|entry| !entry.class.is_empty() && entry.class.eq_ignore_ascii_case(&key))
            .or_else(|| {
                self.entries
                    .iter()
                    .find(|entry| entry.id.eq_ignore_ascii_case(&key))
            })
            .or_else(|| {
                short.and_then(|short| {
                    self.entries.iter().find(|entry| {
                        matches!(short, "Code" | "Firefox")
                            && ((short == "Code" && entry.class.eq_ignore_ascii_case("code"))
                                || (short == "Firefox"
                                    && matches!(
                                        entry.class.to_ascii_lowercase().as_str(),
                                        "firefox" | "firefox_firefox"
                                    )))
                    })
                })
            });
        let name = short
            .map(str::to_owned)
            .or_else(|| {
                entry.map(|entry| {
                    entry
                        .name
                        .strip_prefix("Rasat ")
                        .unwrap_or(&entry.name)
                        .to_owned()
                })
            })
            .unwrap_or_else(|| {
                if class.trim().is_empty() {
                    "App".to_owned()
                } else {
                    class.to_owned()
                }
            });
        // Explicit app marks keep their header identity; other applications use
        // installed authored artwork before falling back to the registry glyph.
        let icon = entry
            .filter(|_| !prefer_vector)
            .and_then(|entry| self.icon_path(&entry.icon))
            .and_then(|path| decode(&path));
        Identity {
            name,
            icon,
            fallback: builtin.map(|(_, icon)| icon),
        }
    }

    fn icon_path(&self, icon: &str) -> Option<PathBuf> {
        if icon.is_empty() {
            return None;
        }
        let path = Path::new(icon);
        if path.is_absolute() {
            return path.is_file().then(|| path.to_owned());
        }
        // Icon names cannot escape the icon search roots.
        if icon.contains('/') || icon.contains('\\') || icon == ".." {
            return None;
        }
        let filename = if icon.ends_with(".png") {
            icon.to_owned()
        } else {
            format!("{icon}.png")
        };
        for root in &self.roots {
            for candidate in [
                root.join("pixmaps").join(&filename),
                root.join("icons").join(&filename),
                root.join(&filename),
            ] {
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
            let icons = if root.file_name().is_some_and(|name| name == ".icons") {
                root.clone()
            } else {
                root.join("icons")
            };
            let mut themes = vec![icons.join("hicolor")];
            if let Ok(entries) = std::fs::read_dir(&icons) {
                let mut others: Vec<_> = entries
                    .filter_map(Result::ok)
                    .map(|entry| entry.path())
                    .filter(|path| path.is_dir())
                    .collect();
                others.sort();
                themes.extend(others);
            }
            for theme in themes {
                for size in [
                    "48x48", "64x64", "32x32", "128x128", "256x256", "24x24", "16x16", "512x512",
                    "scalable",
                ] {
                    let candidate = theme.join(size).join("apps").join(&filename);
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
        }
        None
    }
}

impl Entry {
    fn parse(id: &str, text: &str) -> Option<Self> {
        let mut entry = Self {
            id: id.to_owned(),
            class: String::new(),
            name: String::new(),
            icon: String::new(),
        };
        let mut desktop = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                desktop = line == "[Desktop Entry]";
                continue;
            }
            if !desktop {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match key {
                "Name" => value.clone_into(&mut entry.name),
                "Icon" => value.clone_into(&mut entry.icon),
                "StartupWMClass" => value.clone_into(&mut entry.class),
                "Hidden" if value == "true" => return None,
                _ => {}
            }
        }
        (!entry.name.is_empty()).then_some(entry)
    }
}

fn decode(path: &Path) -> Option<Artwork> {
    // Bound both compressed input and decoded allocation before reading pixels.
    if std::fs::metadata(path).ok()?.len() > 8 * 1024 * 1024 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?.thumbnail(64, 64).to_rgba8();
    Some(Artwork {
        size: [image.width() as usize, image.height() as usize],
        rgba: image.into_raw(),
    })
}

// Launcher is the summoned switching surface, never a destination in another
// switcher. Match only its identities, not generic third-party "launcher" names.
pub(in crate::app) fn is_launcher(class: &str) -> bool {
    let class = class.trim().to_ascii_lowercase();
    matches!(
        class.strip_suffix(".desktop").unwrap_or(&class),
        "rasat-launcher" | "rasatlauncher" | "io.gitlab.furkanhaney.rasatlauncher"
    )
}

// Native hosts may report the full application ID or an unqualified WM_CLASS.
// Never infer ownership from the focused bit or the window title: both can refer
// to another window by the time an asynchronous snapshot reaches the popup.
pub(in crate::app) fn belongs_to_host(class: &str, app_id: &str) -> bool {
    let class = class.trim().to_ascii_lowercase();
    let class = class.strip_suffix(".desktop").unwrap_or(&class);
    let app_id = app_id.trim().to_ascii_lowercase();
    let app_id = app_id.strip_suffix(".desktop").unwrap_or(&app_id);
    if class.is_empty() || app_id.is_empty() {
        return false;
    }
    if class == app_id {
        return true;
    }
    // A different qualified ID is a different app, even with the same tail.
    if class.contains('.') {
        return false;
    }
    let tail = app_id.rsplit('.').next().unwrap_or(app_id);
    let short = |value: &str| {
        value
            .strip_prefix("rasat-")
            .or_else(|| value.strip_prefix("rasat"))
            .unwrap_or(value)
            .to_owned()
    };
    short(class) == short(tail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_actions_do_not_replace_application_identity() {
        let entry = Entry::parse("code", "[Desktop Entry]\nName=Visual Studio Code\nStartupWMClass=Code\nIcon=/opt/code.png\n[Desktop Action new]\nName=New Window\nIcon=other\n").unwrap();
        assert_eq!(entry.name, "Visual Studio Code");
        assert_eq!(entry.icon, "/opt/code.png");
        assert!(Entry::parse("hidden", "[Desktop Entry]\nName=Hidden\nHidden=true\n").is_none());
    }

    #[test]
    fn code_firefox_and_rasat_classes_have_short_identity() {
        let catalog = Catalog {
            roots: vec![],
            entries: vec![
                Entry::parse(
                    "code_code",
                    "[Desktop Entry]\nName=Visual Studio Code\nStartupWMClass=Code",
                )
                .unwrap(),
                Entry::parse(
                    "firefox_firefox",
                    "[Desktop Entry]\nName=Firefox Web Browser\nStartupWMClass=firefox_firefox",
                )
                .unwrap(),
            ],
        };
        for (class, name) in [
            ("Code", "Code"),
            ("firefox", "Firefox"),
            ("firefox_firefox", "Firefox"),
            ("io.gitlab.furkanhaney.RasatEdit", "Edit"),
            ("io.gitlab.furkanhaney.RasatMelody", "Melody"),
            ("io.gitlab.furkanhaney.RasatSettings", "Settings"),
            ("io.gitlab.furkanhaney.RasatStore", "Store"),
            ("io.gitlab.furkanhaney.RasatFactors", "Factors"),
            ("io.gitlab.furkanhaney.RasatText", "Text"),
            ("rasat-text", "Text"),
            ("dev.furkan.Atlas", "Atlas"),
            ("dev.furkan.Atlas.Development", "Atlas"),
        ] {
            assert_eq!(catalog.resolve(class).name, name);
        }
        assert!(catalog
            .resolve("io.gitlab.furkanhaney.RasatEdit")
            .fallback
            .is_some());
        assert!(matches!(
            catalog.resolve("io.gitlab.furkanhaney.RasatStore").fallback,
            Some(Icon::Cube)
        ));
    }

    #[test]
    fn installed_png_is_decoded_and_missing_icon_keeps_the_app_name() {
        let root = std::env::temp_dir().join(format!("kit-window-identity-{}", std::process::id()));
        std::fs::create_dir_all(root.join("applications")).unwrap();
        std::fs::create_dir_all(root.join("icons/hicolor/48x48/apps")).unwrap();
        image::RgbaImage::from_pixel(2, 2, image::Rgba([7, 8, 9, 255]))
            .save(root.join("icons/hicolor/48x48/apps/editor.png"))
            .unwrap();
        std::fs::write(root.join("applications/editor.desktop"), "[Desktop Entry]\nName=My Editor\nStartupWMClass=EditorClass\nIcon=editor\n[Desktop Action new]\nName=New Window").unwrap();
        std::fs::write(root.join("applications/dev.furkan.Atlas.Development.desktop"), "[Desktop Entry]\nName=Atlas Studio Dev\nStartupWMClass=dev.furkan.Atlas.Development\nIcon=editor").unwrap();
        std::fs::write(root.join("applications/io.gitlab.furkanhaney.RasatEdit.desktop"), "[Desktop Entry]\nName=Edit\nStartupWMClass=io.gitlab.furkanhaney.RasatEdit\nIcon=editor").unwrap();
        let catalog = Catalog::from_roots(vec![root.clone()]);
        let atlas = catalog.resolve("dev.furkan.Atlas.Development");
        assert_eq!(atlas.name, "Atlas");
        let edit = catalog.resolve("io.gitlab.furkanhaney.RasatEdit");
        assert!(
            edit.icon.is_none(),
            "desktop metadata cannot replace the app's pen mark"
        );
        assert!(matches!(edit.fallback, Some(Icon::Pen)));
        assert!(
            atlas.icon.is_none(),
            "legacy tile must not replace the vector mark"
        );
        assert!(matches!(atlas.fallback, Some(Icon::Tag)));
        let identity = catalog.resolve("EditorClass");
        assert_eq!(identity.name, "My Editor");
        assert_eq!(
            identity.icon.unwrap().rgba[..4],
            [7, 8, 9, 255]
        );
        std::fs::remove_file(root.join("icons/hicolor/48x48/apps/editor.png")).unwrap();
        assert_eq!(catalog.resolve("editor.desktop").name, "My Editor");
        assert!(catalog.resolve("EditorClass").icon.is_none());
        std::fs::remove_dir_all(root).unwrap();
    }
}
