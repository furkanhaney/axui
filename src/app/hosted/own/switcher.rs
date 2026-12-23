//! The windows open on the desktop, for the title bar's list of apps. Asking
//! the desktop for them may take a while, so a thread of its own does.
use super::raster::Picture;
use crate::app::hosted::Waker;
use crate::app::runtime::app_switcher::{belongs_to_host, is_launcher};
use crate::app::window_identity::{Catalog, Identity};
use crate::app::windows::{self, AppWindow};
use crate::design::icons::Icon;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

/// An app in the list.
pub struct Offer {
    pub id: u64,
    pub label: String,
    /// What a window calls itself, where the list is of windows.
    pub title: String,
    pub icon: Icon,
    pub picture: Option<Arc<Picture>>,
    pub current: bool,
}

type Found = Vec<(AppWindow, Identity)>;
enum Answer {
    Listed(Result<Found, String>),
    Shown(bool),
}

#[derive(Default)]
pub struct Switcher {
    pub offers: Vec<Offer>,
    pub status: Option<&'static str>,
    waits: Option<Receiver<Answer>>,
}

impl Switcher {
    /// Asks which windows there are. What was known before is shown meanwhile.
    pub fn look(&mut self, waker: &Waker) {
        self.status = Some("Loading open apps\u{2026}");
        self.ask(waker, || {
            let found = windows::query_windows_result().map(|windows| {
                let catalog = Catalog::load();
                let known = |window: AppWindow| {
                    let identity = catalog.resolve(&window.class);
                    (window, identity)
                };
                windows.into_iter().map(known).collect()
            });
            Answer::Listed(found)
        });
    }
    pub fn go(&mut self, id: u64, waker: &Waker) {
        self.ask(waker, move || Answer::Shown(windows::activate_window(id)));
    }

    fn ask(&mut self, waker: &Waker, job: impl FnOnce() -> Answer + Send + 'static) {
        let (sender, receiver) = channel();
        let waker = waker.clone();
        self.waits = Some(receiver);
        std::thread::spawn(move || {
            // It fails only once nobody waits for it.
            let _ = sender.send(job());
            waker.wake();
        });
    }

    /// Takes what was answered since. `app_id` is this app's: its own windows
    /// are not listed.
    pub fn poll(&mut self, app_id: &str) {
        let Some(waits) = &self.waits else { return };
        let answer = match waits.try_recv() {
            Ok(answer) => answer,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Answer::Listed(Err(String::new())),
        };
        self.waits = None;
        self.take(answer, app_id);
    }
    fn take(&mut self, answer: Answer, app_id: &str) {
        self.status = match answer {
            Answer::Listed(Ok(found)) => {
                let other = |(window, _): &(AppWindow, Identity)| {
                    !is_launcher(&window.class) && !belongs_to_host(&window.class, app_id)
                };
                self.offers = found.into_iter().filter(other).map(offer).collect();
                self.offers.is_empty().then_some("No other open apps")
            }
            Answer::Listed(Err(_)) => {
                self.offers.clear();
                Some("Window switching unavailable")
            }
            Answer::Shown(true) => None,
            Answer::Shown(false) => Some("That window could not be opened"),
        };
    }
}

fn offer((window, identity): (AppWindow, Identity)) -> Offer {
    let picture = identity.icon.map(|icon| {
        let [width, height] = icon.size;
        let pixels = icon.pixels.iter().map(|c| c.to_srgba_unmultiplied());
        let mut picture = Picture::new(width, height, super::colors::pixels(pixels));
        picture.reduced = true;
        Arc::new(picture)
    });
    Offer {
        id: window.id,
        label: identity.name,
        title: window.title,
        icon: identity.fallback.unwrap_or(Icon::Modules),
        picture,
        current: window.focus,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_windows_of_other_apps_are_offered_and_a_failure_is_said() {
        let window = |id, class: &str| {
            let window = AppWindow {
                id,
                class: class.to_owned(),
                title: "A title".to_owned(),
                focus: false,
            };
            let identity = Identity {
                name: class.to_owned(),
                icon: Some(egui::ColorImage::filled([2, 1], egui::Color32::RED)),
                fallback: None,
            };
            (window, identity)
        };
        let mut switcher = Switcher::default();
        let found = [window(1, "own.app"), window(2, "other.app")];
        switcher.take(Answer::Listed(Ok(found.into())), "own.app");
        assert_eq!(switcher.offers.len(), 1);
        let offer = &switcher.offers[0];
        assert_eq!((offer.id, offer.label.as_str()), (2, "other.app"));
        let picture = offer.picture.as_ref().unwrap();
        assert_eq!(picture.pixels[..4], [255, 0, 0, 255]);
        assert!(switcher.status.is_none());
        switcher.take(Answer::Listed(Err("no bus".into())), "own.app");
        assert!(switcher.offers.is_empty() && switcher.status.is_some());
    }
}
