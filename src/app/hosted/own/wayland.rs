//! The clipboard of a Wayland desktop, reached over the window's own
//! connection. Other ways go round by an X server, which need not be there,
//! or ask for what GNOME does not offer.
use smithay_clipboard::Clipboard;
use winit::event_loop::OwnedDisplayHandle;
use winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};

/// It carries words only. The fields are dropped in this order.
pub struct Wayland {
    clipboard: Clipboard,
    /// Keeps the connection open for as long as the clipboard uses it.
    _display: OwnedDisplayHandle,
}

impl Wayland {
    /// None on a desktop that is not Wayland's.
    pub fn open(display: OwnedDisplayHandle) -> Option<Self> {
        let RawDisplayHandle::Wayland(raw) = display.display_handle().ok()?.as_raw() else {
            return None;
        };
        #[allow(unsafe_code, reason = "the crate takes the connection as a pointer")]
        // SAFETY: the pointer is to the connection that `display` owns, and
        // `display` is kept beside the clipboard and dropped after it.
        let clipboard = unsafe { Clipboard::new(raw.display.as_ptr()) };
        Some(Self {
            clipboard,
            _display: display,
        })
    }
    pub fn copy(&self, words: &str) {
        self.clipboard.store(words);
    }
    /// Empty when nothing was copied, or no words.
    pub fn paste(&self) -> String {
        self.clipboard.load().unwrap_or_default()
    }
}
