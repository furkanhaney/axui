//! First-party desktop identities shared by switchers and roster validation.
//!
//! Add each new native app here when assigning its `AppSpec` ID. Names describe
//! applications, never their documents, versions, or development profiles.

use crate::design::icons::Icon;

/// A canonical application name, its vector fallback, and native class aliases.
pub struct Application {
    pub name: &'static str,
    pub icon: Icon,
    pub aliases: &'static [&'static str],
}

/// All native applications, including those outside the Launcher tape.
pub const APPLICATIONS: &[Application] = &[
    Application {
        name: "Matrix",
        icon: Icon::Grid,
        aliases: &[
            "io.gitlab.furkanhaney.MatrixRain",
            "matrix-rain",
            "MatrixRain",
        ],
    },
    Application {
        name: "Mail",
        icon: Icon::Queue,
        aliases: &["io.gitlab.furkanhaney.RasatMail", "mail", "RasatMail"],
    },
    Application {
        name: "Tabs",
        icon: Icon::Layers,
        aliases: &["io.gitlab.furkanhaney.RasatTabs", "tabs", "RasatTabs"],
    },
    Application {
        name: "Adze",
        icon: Icon::Wand,
        aliases: &["io.gitlab.furkanhaney.RasatAdze", "adze", "RasatAdze"],
    },
    Application {
        name: "Calculator",
        icon: Icon::Plus,
        aliases: &[
            "io.gitlab.furkanhaney.RasatCalculator",
            "calculator",
            "RasatCalculator",
        ],
    },
    Application {
        name: "Camera",
        icon: Icon::Camera,
        aliases: &["io.gitlab.furkanhaney.RasatCamera", "camera", "RasatCamera"],
    },
    Application {
        name: "Characters",
        icon: Icon::Copy,
        aliases: &[
            "io.gitlab.furkanhaney.RasatCharacters",
            "characters",
            "RasatCharacters",
        ],
    },
    Application {
        name: "Checkers",
        icon: Icon::Ellipse,
        aliases: &[
            "io.gitlab.furkanhaney.RasatCheckers",
            "checkers",
            "RasatCheckers",
        ],
    },
    Application {
        name: "Connections",
        icon: Icon::Swap,
        aliases: &[
            "io.gitlab.furkanhaney.RasatConnections",
            "connections",
            "RasatConnections",
        ],
    },
    Application {
        name: "Console",
        icon: Icon::Forward,
        aliases: &[
            "io.gitlab.furkanhaney.RasatConsole",
            "console",
            "RasatConsole",
        ],
    },
    Application {
        name: "Contacts",
        icon: Icon::Union,
        aliases: &[
            "io.gitlab.furkanhaney.RasatContacts",
            "contacts",
            "RasatContacts",
        ],
    },
    Application {
        name: "Disk Usage",
        icon: Icon::SortDesc,
        aliases: &[
            "io.gitlab.furkanhaney.RasatDiskUsage",
            "disk-usage",
            "Disk Usage",
            "RasatDiskUsage",
        ],
    },
    Application {
        name: "Disks",
        icon: Icon::Sata,
        aliases: &["io.gitlab.furkanhaney.RasatDisks", "disks", "RasatDisks"],
    },
    Application {
        name: "Dome",
        icon: Icon::Intersect,
        aliases: &["io.gitlab.furkanhaney.RasatDome", "dome", "RasatDome"],
    },
    Application {
        name: "Edit",
        icon: Icon::Pen,
        aliases: &["io.gitlab.furkanhaney.RasatEdit", "edit", "RasatEdit"],
    },
    Application {
        name: "Factors",
        icon: Icon::Flag,
        aliases: &[
            "io.gitlab.furkanhaney.RasatFactors",
            "factors",
            "RasatFactors",
        ],
    },
    Application {
        name: "Files",
        icon: Icon::Folder,
        aliases: &[
            "io.gitlab.furkanhaney.RasatFiles",
            "io.gitlab.furkanhaney.RasatFilesDemo",
            "files",
            "RasatFilesDemo",
            "RasatFiles",
            "rasat-files",
        ],
    },
    Application {
        name: "Fitness",
        icon: Icon::Gauge,
        aliases: &[
            "io.gitlab.furkanhaney.RasatFitness",
            "fitness",
            "RasatFitness",
        ],
    },
    Application {
        name: "Font Viewer",
        icon: Icon::Select,
        aliases: &[
            "io.gitlab.furkanhaney.RasatFontViewer",
            "font-viewer",
            "Font Viewer",
            "RasatFontViewer",
        ],
    },
    Application {
        name: "Frontier",
        icon: Icon::Stats,
        aliases: &[
            "io.gitlab.furkanhaney.RasatFrontier",
            "frontier",
            "RasatFrontier",
        ],
    },
    Application {
        name: "Workbench",
        icon: Icon::Difference,
        aliases: &["lernara-git", "git-workbench", "Workbench", "lgit"],
    },
    Application {
        name: "Help",
        icon: Icon::House,
        aliases: &["io.gitlab.furkanhaney.RasatHelp", "help", "RasatHelp"],
    },
    Application {
        name: "Hex",
        icon: Icon::SetOps,
        aliases: &["io.gitlab.furkanhaney.RasatHex", "hex-calc", "RasatHex"],
    },
    Application {
        name: "Inventory",
        icon: Icon::Checklist,
        aliases: &[
            "io.gitlab.furkanhaney.RasatInventory",
            "inventory",
            "RasatInventory",
        ],
    },
    Application {
        name: "Servers",
        icon: Icon::Cpu,
        aliases: &[
            "io.gitlab.furkanhaney.RasatServers",
            "servers",
            "RasatServers",
        ],
    },
    Application {
        name: "Shell",
        icon: Icon::Modules,
        aliases: &[
            "io.gitlab.furkanhaney.RasatShell",
            "RasatShell",
            "rasat-shell",
        ],
    },
    Application {
        name: "Launcher",
        icon: Icon::Modules,
        aliases: &[
            "rasat-launcher",
            "RasatLauncher",
            "io.gitlab.furkanhaney.RasatLauncher",
        ],
    },
    Application {
        name: "Ledger",
        icon: Icon::Complete,
        aliases: &["io.gitlab.furkanhaney.RasatLedger", "ledger", "RasatLedger"],
    },
    Application {
        name: "Lernara",
        icon: Icon::Stats,
        aliases: &[
            "io.gitlab.furkanhaney.Lernara",
            "lernara",
            "lernara-desktop",
        ],
    },
    Application {
        name: "Lines",
        icon: Icon::SortAsc,
        aliases: &["io.gitlab.furkanhaney.RasatLines", "lines", "RasatLines"],
    },
    Application {
        name: "Logs",
        icon: Icon::ArrowDown,
        aliases: &["io.gitlab.furkanhaney.RasatLogs", "logs", "RasatLogs"],
    },
    Application {
        name: "Melody",
        icon: Icon::Audio,
        aliases: &["io.gitlab.furkanhaney.RasatMelody", "melody", "RasatMelody"],
    },
    Application {
        name: "Music",
        icon: Icon::Audio,
        aliases: &["io.gitlab.furkanhaney.RasatMusic", "music", "RasatMusic"],
    },
    Application {
        name: "Pages",
        icon: Icon::Paste,
        aliases: &["io.gitlab.furkanhaney.RasatPages", "pages", "RasatPages"],
    },
    Application {
        name: "Paint",
        icon: Icon::Paint,
        aliases: &["io.gitlab.furkanhaney.RasatPaint", "paint", "RasatPaint"],
    },
    Application {
        name: "Reader",
        icon: Icon::TextDoc,
        aliases: &["lernara-reader", "reader"],
    },
    Application {
        name: "Realm",
        icon: Icon::Cube,
        aliases: &["io.gitlab.furkanhaney.RasatRealm", "realm", "RasatRealm"],
    },
    Application {
        name: "Research",
        icon: Icon::Search,
        aliases: &[
            "io.gitlab.furkanhaney.RasatResearch",
            "research",
            "RasatResearch",
        ],
    },
    Application {
        name: "Settings",
        icon: Icon::Gear,
        aliases: &[
            "io.gitlab.furkanhaney.RasatSettings",
            "settings",
            "RasatSettings",
        ],
    },
    Application {
        name: "Store",
        icon: Icon::Cube,
        aliases: &["io.gitlab.furkanhaney.RasatStore", "store", "RasatStore"],
    },
    Application {
        name: "Atlas",
        icon: Icon::Tag,
        aliases: &[
            "dev.furkan.Atlas",
            "dev.furkan.Atlas.Development",
            "dev.furkan.AtlasMLWorkbench",
            "studio",
            "Atlas",
            "AtlasMLWorkbench",
            "atlas-studio",
        ],
    },
    Application {
        name: "Snake",
        icon: Icon::Polyline,
        aliases: &["io.gitlab.furkanhaney.RasatSnake", "snake", "RasatSnake"],
    },
    Application {
        name: "Sudoku",
        icon: Icon::Dice,
        aliases: &["io.gitlab.furkanhaney.RasatSudoku", "sudoku", "RasatSudoku"],
    },
    Application {
        name: "System",
        icon: Icon::Grid,
        aliases: &["io.gitlab.furkanhaney.RasatSystem", "system", "RasatSystem"],
    },
    Application {
        name: "Monitor",
        icon: Icon::Pulse,
        aliases: &[
            "io.gitlab.furkanhaney.Rasat",
            "system-monitor",
            "Monitor",
            "Rasat",
        ],
    },
    Application {
        name: "Tank",
        icon: Icon::Video,
        aliases: &["io.gitlab.furkanhaney.Tank", "tank"],
    },
    Application {
        name: "Text",
        icon: Icon::TypeT,
        aliases: &["io.gitlab.furkanhaney.RasatText", "text", "RasatText"],
    },
    Application {
        name: "Typing",
        icon: Icon::Keyboard,
        aliases: &["io.gitlab.furkanhaney.Typing", "typing"],
    },
    Application {
        name: "Videos",
        icon: Icon::Camera,
        aliases: &["io.gitlab.furkanhaney.RasatVideos", "videos", "RasatVideos"],
    },
    Application {
        name: "Viewer",
        icon: Icon::Image,
        aliases: &["io.gitlab.furkanhaney.RasatViewer", "viewer", "RasatViewer"],
    },
    Application {
        name: "Web",
        icon: Icon::Language,
        aliases: &["io.gitlab.furkanhaney.RasatWeb", "rasat-web", "RasatWeb"],
    },
    Application {
        name: "World",
        icon: Icon::Cube,
        aliases: &["io.gitlab.furkanhaney.RasatWorld", "world", "RasatWorld"],
    },
    Application {
        name: "World Clock",
        icon: Icon::Rotate,
        aliases: &[
            "io.gitlab.furkanhaney.RasatWorldClock",
            "world-clock",
            "World Clock",
            "RasatWorldClock",
        ],
    },
];

/// Resolve an application ID or `WM_CLASS`; unrelated qualified IDs stay unrelated.
pub fn resolve(class: &str) -> Option<(&'static str, Icon)> {
    let key = class.trim().to_ascii_lowercase();
    let key = key.strip_suffix(".desktop").unwrap_or(&key);
    APPLICATIONS
        .iter()
        .find(|app| {
            app.aliases.iter().any(|alias| {
                alias.eq_ignore_ascii_case(key)
                    || key
                        .strip_prefix("rasat-")
                        .is_some_and(|short| alias.eq_ignore_ascii_case(short))
            })
        })
        .map(|app| (app.name, app.icon))
}

/// Explicit app marks remain identical in the header and switcher. Other apps
/// use their authored transparent desktop artwork when it is installed.
pub fn prefers_vector(class: &str) -> bool {
    matches!(
        resolve(class).map(|(name, _)| name),
        Some(
            "Atlas"
                | "Edit"
                | "Text"
                | "Melody"
                | "Settings"
                | "Store"
                | "Factors"
                | "Fitness"
                | "Frontier"
                | "Inventory"
                | "Paint"
                | "Sudoku"
                | "World"
        )
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restored_native_apps_have_named_switcher_fallbacks() {
        for (id, name) in [
            ("io.gitlab.furkanhaney.MatrixRain", "Matrix"),
            ("io.gitlab.furkanhaney.RasatMail", "Mail"),
            ("io.gitlab.furkanhaney.RasatTabs", "Tabs"),
        ] {
            assert_eq!(resolve(id).map(|(name, _)| name), Some(name));
        }
    }
    #[test]
    fn every_native_alias_has_one_short_identity() {
        let mut aliases = std::collections::HashSet::new();
        for app in APPLICATIONS {
            assert!(!app.name.contains('.') && !app.name.starts_with("Rasat "));
            for alias in app.aliases {
                assert!(
                    aliases.insert(alias.to_ascii_lowercase()),
                    "duplicate {alias}"
                );
                for input in [
                    alias.to_string(),
                    format!(" {}.DESKTOP ", alias.to_uppercase()),
                ] {
                    assert_eq!(resolve(&input), Some((app.name, app.icon)));
                }
            }
        }
        assert_eq!(
            resolve("io.gitlab.furkanhaney.RasatPages"),
            Some(("Pages", Icon::Paste))
        );
        assert!(!prefers_vector("io.gitlab.furkanhaney.RasatPages"));
        assert_eq!(resolve("org.other.Pages"), None);
        assert_eq!(resolve("org.other.Text"), None);
        assert_eq!(resolve("org.other.Lernara"), None);
    }

    #[test]
    fn system_has_its_own_identity_apart_from_monitor() {
        assert_eq!(
            resolve("io.gitlab.furkanhaney.RasatSystem"),
            Some(("System", Icon::Grid))
        );
        assert_eq!(resolve("rasat-system"), Some(("System", Icon::Grid)));
        assert_eq!(resolve("system-monitor"), Some(("Monitor", Icon::Pulse)));
        assert_eq!(resolve("org.other.System"), None);
    }
}
