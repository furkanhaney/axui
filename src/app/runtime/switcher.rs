//! Asynchronous desktop-window state for the shared title-bar icon.
//!
//! Inside a Rasat Dome the same popup lists Dome's own pages instead of GNOME's
//! windows — [`crate::app::dome`]'s `list`/`show`, run on the same worker thread as the
//! GNOME query, never on the UI thread. Outside a Dome nothing here changes.

use crate::app::windows::{self, AppWindow};
use std::sync::mpsc::{self, Receiver};

enum ResultEvent {
    Listed(Result<Vec<(AppWindow, crate::app::window_identity::Identity)>, String>),
    ListedDome(Result<Vec<(AppWindow, crate::app::window_identity::Identity)>, String>),
    Activated(bool),
    Closed(bool),
}

/// One Dome page as the shared `(AppWindow, Identity)` shape the rest of this
/// module already knows how to turn into an `Entry`: the page id is the window
/// id, the app id is the "class" identity resolution keys off, `current` is focus.
fn dome_page_as_window(
    page: crate::app::dome::Page,
    catalog: &crate::app::window_identity::Catalog,
) -> (AppWindow, crate::app::window_identity::Identity) {
    let window = AppWindow {
        id: page.id,
        class: page.app_id,
        title: page.title,
        focus: page.current,
    };
    let identity = catalog.resolve(&window.class);
    (window, identity)
}

struct Entry {
    window: AppWindow,
    name: String,
    fallback: crate::design::icons::Icon,
    texture: Option<egui::TextureHandle>,
}

#[derive(Default)]
pub(super) struct Switcher {
    windows: Vec<Entry>,
    pending: Option<Receiver<ResultEvent>>,
    status: Option<String>,
    was_open: bool,
}

impl Switcher {
    pub fn poll(&mut self, ctx: &egui::Context, host_app_id: &str) {
        let Some(receiver) = &self.pending else {
            return;
        };
        match receiver.try_recv() {
            Ok(ResultEvent::Listed(Ok(windows))) => {
                // Excludes this app's own windows: GNOME lists every top-level
                // window on the desktop, and switching to yourself is a no-op.
                self.windows = build_entries(ctx, windows, |window| {
                    !is_launcher(&window.class) && !belongs_to_host(&window.class, host_app_id)
                });
                self.status = self
                    .windows
                    .is_empty()
                    .then(|| "No other open apps".to_owned());
                self.pending = None;
            }
            Ok(ResultEvent::ListedDome(Ok(pages))) => {
                // Unlike GNOME's desktop-wide list, every Dome page already
                // belongs to this one Dome, including the one this frame is
                // drawing — kept, and marked current, not filtered out.
                self.windows = build_entries(ctx, pages, |_| true);
                self.status = self.windows.is_empty().then(|| "No other pages".to_owned());
                self.pending = None;
            }
            Ok(ResultEvent::Listed(Err(_)) | ResultEvent::ListedDome(Err(_))) => {
                self.windows.clear();
                self.status = Some("Window switching unavailable".to_owned());
                self.pending = None;
            }
            Ok(ResultEvent::Closed(ok)) => {
                self.status = (!ok).then(|| "That page could not be closed".to_owned());
                self.pending = None;
            }
            Ok(ResultEvent::Activated(ok)) => {
                self.status = (!ok).then(|| "That window could not be opened".to_owned());
                self.pending = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.status = Some("Window switching unavailable".to_owned());
                self.pending = None;
            }
        }
    }

    pub fn entries(&self) -> Vec<crate::components::titlebar::OpenApp<'_>> {
        self.windows
            .iter()
            .map(|entry| crate::components::titlebar::OpenApp {
                id: entry.window.id,
                label: &entry.name,
                current: entry.window.focus,
                window_title: &entry.window.title,
                icon: entry.texture.as_ref().map_or(
                    crate::components::titlebar::AppIcon::Vector(entry.fallback),
                    |texture| crate::components::titlebar::AppIcon::Texture(texture.id()),
                ),
            })
            .collect()
    }

    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    /// Close Dome page `id` from its row: the row leaves at once, and Dome
    /// asks the page to close the way its own close button would.
    pub fn close(&mut self, ctx: &egui::Context, id: u64) {
        self.windows.retain(|entry| entry.window.id != id);
        self.start(ctx, move || {
            ResultEvent::Closed(crate::app::dome::close(id).is_ok())
        });
    }

    pub fn respond(&mut self, ctx: &egui::Context, open: bool, activate: Option<u64>) {
        if let Some(id) = activate {
            if crate::app::dome::inside() {
                self.start(ctx, move || {
                    ResultEvent::Activated(crate::app::dome::show(id).is_ok())
                });
            } else {
                self.start(ctx, move || {
                    ResultEvent::Activated(windows::activate_window(id))
                });
            }
        } else if open && !self.was_open {
            if crate::app::dome::inside() {
                self.status = Some("Loading pages…".to_owned());
                self.start(ctx, || {
                    ResultEvent::ListedDome(crate::app::dome::list().map(|pages| {
                        let catalog = crate::app::window_identity::Catalog::load();
                        pages
                            .into_iter()
                            .map(|page| dome_page_as_window(page, &catalog))
                            .collect()
                    }))
                });
            } else {
                self.status = Some("Loading open apps…".to_owned());
                self.start(ctx, || {
                    let catalog = crate::app::window_identity::Catalog::load();
                    ResultEvent::Listed(windows::query_windows_result().map(|windows| {
                        windows
                            .into_iter()
                            .map(|window| {
                                let identity = catalog.resolve(&window.class);
                                (window, identity)
                            })
                            .collect()
                    }))
                });
            }
        }
        self.was_open = open && activate.is_none();
    }

    fn start(&mut self, ctx: &egui::Context, job: impl FnOnce() -> ResultEvent + Send + 'static) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (sender, receiver) = mpsc::channel();
            let ctx = ctx.clone();
            self.pending = Some(receiver);
            std::thread::spawn(move || {
                let _ = sender.send(job());
                ctx.request_repaint();
            });
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (ctx, job);
            self.status = Some("Window switching unavailable".to_owned());
        }
    }
}

/// Turn a worker's raw `(AppWindow, Identity)` results into the popup's rows,
/// loading each icon as a texture on the calling (UI) thread — `poll` runs once a
/// frame, never on the worker. `keep` is the source's own filter: GNOME excludes
/// this app's other windows, Dome excludes nothing (its current page belongs in
/// the list too, marked rather than hidden).
fn build_entries(
    ctx: &egui::Context,
    windows: Vec<(AppWindow, crate::app::window_identity::Identity)>,
    keep: impl Fn(&AppWindow) -> bool,
) -> Vec<Entry> {
    windows
        .into_iter()
        .filter(|(window, _)| keep(window))
        .map(|(window, identity)| Entry {
            texture: identity.icon.map(|image| {
                ctx.load_texture(
                    format!("window-icon:{}", window.class),
                    image,
                    egui::TextureOptions::LINEAR,
                )
            }),
            name: identity.name,
            fallback: identity
                .fallback
                .unwrap_or(crate::design::icons::Icon::Modules),
            window,
        })
        .collect()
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
    fn refresh_is_one_shot_and_results_keep_current_window_identity() {
        let mut state = Switcher::default();
        let (tx, rx) = mpsc::channel();
        state.pending = Some(rx);
        tx.send(ResultEvent::Listed(Ok(vec![(
            AppWindow {
                id: 42,
                class: "Edit".into(),
                title: "".into(),
                focus: true,
            },
            crate::app::window_identity::Identity {
                name: "Edit".into(),
                icon: None,
                fallback: Some(crate::design::icons::Icon::Pen),
            },
        )])))
        .unwrap();
        state.poll(
            &egui::Context::default(),
            "io.gitlab.furkanhaney.RasatMelody",
        );
        let entries = state.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].label, "Edit");
        assert!(entries[0].current);
        assert!(state.pending.is_none());
        state.was_open = true;
        state.respond(&egui::Context::default(), true, None);
        assert!(
            state.pending.is_none(),
            "an open popup must not spawn a worker every frame"
        );
    }

    #[test]
    fn dome_pages_keep_the_current_page_marked_instead_of_filtering_it_like_a_gnome_window() {
        let mut state = Switcher::default();
        let (tx, rx) = mpsc::channel();
        state.pending = Some(rx);
        let page = |id, class: &str, focus| {
            (
                AppWindow {
                    id,
                    class: class.into(),
                    title: "".into(),
                    focus,
                },
                crate::app::window_identity::Identity {
                    name: class.into(),
                    icon: None,
                    fallback: None,
                },
            )
        };
        tx.send(ResultEvent::ListedDome(Ok(vec![
            page(1, "io.gitlab.furkanhaney.RasatText", true),
            page(2, "io.gitlab.furkanhaney.RasatMelody", false),
        ])))
        .unwrap();
        // GNOME's own filter (`belongs_to_host`) would drop id 1 as the host's own
        // window; Dome's list is scoped to one Dome already, so nothing is dropped.
        state.poll(&egui::Context::default(), "io.gitlab.furkanhaney.RasatText");
        let entries = state.entries();
        assert_eq!(
            entries.iter().map(|entry| entry.id).collect::<Vec<_>>(),
            [1, 2]
        );
        assert!(entries[0].current);
        assert!(!entries[1].current);
    }

    #[test]
    fn a_failed_dome_list_clears_the_popup_like_a_failed_gnome_query() {
        let mut state = Switcher::default();
        let (tx, rx) = mpsc::channel();
        state.pending = Some(rx);
        tx.send(ResultEvent::ListedDome(Err("Dome unavailable".to_owned())))
            .unwrap();
        state.poll(&egui::Context::default(), "io.gitlab.furkanhaney.RasatText");
        assert!(state.entries().is_empty());
        assert_eq!(state.status(), Some("Window switching unavailable"));
    }

    #[test]
    fn dome_page_as_window_carries_id_app_id_title_and_current_through() {
        let catalog = crate::app::window_identity::Catalog::default();
        let (window, identity) = dome_page_as_window(
            crate::app::dome::Page {
                id: 7,
                current: true,
                app_id: "io.gitlab.furkanhaney.RasatText".to_owned(),
                title: "Text".to_owned(),
            },
            &catalog,
        );
        assert_eq!(window.id, 7);
        assert_eq!(window.class, "io.gitlab.furkanhaney.RasatText");
        assert_eq!(window.title, "Text");
        assert!(window.focus);
        assert_eq!(identity.name, "Text");
    }

    #[test]
    fn host_identity_matches_native_class_aliases_without_using_display_names() {
        let host = "io.gitlab.furkanhaney.RasatMelody";
        for class in [
            host,
            "IO.GITLAB.FURKANHANEY.RASATMELODY.desktop",
            "RasatMelody",
            "melody",
            "rasat-melody",
        ] {
            assert!(belongs_to_host(class, host), "{class}");
        }
        for class in [
            "",
            "Edit",
            "firefox",
            "org.other.Melody",
            "org.other.RasatMelody",
            "Melody Player",
        ] {
            assert!(!belongs_to_host(class, host), "{class}");
        }
    }

    #[test]
    fn launcher_is_never_a_destination_regardless_of_host() {
        let classes = [
            "rasat-launcher",
            "RASAT-LAUNCHER.desktop",
            "RasatLauncher",
            "io.gitlab.furkanhaney.RasatLauncher.desktop",
            "launcher",
            "org.other.RasatLauncher",
            "rasat-launcher-editor",
            "Edit",
        ];
        for host in [
            "io.gitlab.furkanhaney.RasatMelody",
            "org.example.Viewer",
            "",
        ] {
            let mut state = Switcher::default();
            let (tx, rx) = mpsc::channel();
            state.pending = Some(rx);
            tx.send(ResultEvent::Listed(Ok(classes
                .iter()
                .enumerate()
                .map(|(id, class)| {
                    (
                        AppWindow {
                            id: id as u64,
                            class: (*class).into(),
                            title: "Launcher".into(),
                            focus: false,
                        },
                        crate::app::window_identity::Identity {
                            name: (*class).into(),
                            icon: None,
                            fallback: None,
                        },
                    )
                })
                .collect())))
                .unwrap();
            state.poll(&egui::Context::default(), host);
            assert_eq!(
                state
                    .entries()
                    .iter()
                    .map(|entry| entry.id)
                    .collect::<Vec<_>>(),
                [4, 5, 6, 7],
                "{host}"
            );
        }
    }

    #[test]
    fn list_omits_every_host_window_even_when_another_app_has_focus() {
        let mut state = Switcher::default();
        let (tx, rx) = mpsc::channel();
        state.pending = Some(rx);
        let window = |id, class: &str, focus| {
            (
                AppWindow {
                    id,
                    class: class.into(),
                    title: "Melody".into(),
                    focus,
                },
                crate::app::window_identity::Identity {
                    name: class.into(),
                    icon: None,
                    fallback: None,
                },
            )
        };
        tx.send(ResultEvent::Listed(Ok(vec![
            window(1, "Melody", false),
            window(2, "io.gitlab.furkanhaney.RasatMelody", false),
            window(3, "Edit", true),
            window(4, "firefox", false),
        ])))
        .unwrap();
        state.poll(
            &egui::Context::default(),
            "io.gitlab.furkanhaney.RasatMelody",
        );
        assert_eq!(
            state
                .entries()
                .iter()
                .map(|entry| entry.id)
                .collect::<Vec<_>>(),
            [3, 4]
        );
        assert!(
            state.entries()[0].current,
            "another app's focus is retained, never used to filter"
        );
        assert!(state.status().is_none());
        let (tx, rx) = mpsc::channel();
        state.pending = Some(rx);
        tx.send(ResultEvent::Listed(Ok(vec![window(1, "Melody", false)])))
            .unwrap();
        state.poll(
            &egui::Context::default(),
            "io.gitlab.furkanhaney.RasatMelody",
        );
        assert!(state.entries().is_empty());
        assert_eq!(state.status(), Some("No other open apps"));
    }
}
