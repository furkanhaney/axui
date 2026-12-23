//! What was copied. Off until a window asks for the system's, so a test never
//! touches what the person has copied.
use std::fmt;

#[derive(Default)]
pub struct Clipboard {
    system: System,
    /// What was copied here last, for when there is no system's.
    own: String,
    /// The same as news, for a bench.
    news: Option<Copied>,
}

/// What was copied: words, or a picture: its size and pixels.
#[derive(Clone, Debug, PartialEq)]
pub enum Copied {
    Words(String),
    Picture(usize, usize, Vec<u8>),
}

#[derive(Default)]
enum System {
    #[default]
    Off,
    /// Asked for, and opened when something is first copied or pasted.
    Closed,
    Open(arboard::Clipboard),
}

impl Clipboard {
    /// Uses the system's from now on.
    pub fn connect(&mut self) {
        self.system = System::Closed;
    }
    fn system(&mut self) -> Option<&mut arboard::Clipboard> {
        if matches!(self.system, System::Closed) {
            self.system = match arboard::Clipboard::new() {
                Ok(open) => System::Open(open),
                Err(error) => {
                    complain(&error);
                    System::Off
                }
            };
        }
        match &mut self.system {
            System::Open(open) => Some(open),
            _ => None,
        }
    }
    pub fn copy(&mut self, words: String) {
        if let Some(Err(error)) = self.system().map(|open| open.set_text(words.as_str())) {
            complain(&error);
        }
        self.news = Some(Copied::Words(words.clone()));
        self.own = words;
    }
    /// Has `words` there as if another app had copied them.
    #[cfg(feature = "accesskit")]
    pub fn hold(&mut self, words: String) {
        self.own = words;
    }
    /// What was copied last, once.
    #[cfg(feature = "accesskit")]
    pub fn take_news(&mut self) -> Option<Copied> {
        self.news.take()
    }
    pub fn copy_image(&mut self, width: usize, height: usize, pixels: Vec<u8>) {
        let image = arboard::ImageData {
            width,
            height,
            bytes: pixels.as_slice().into(),
        };
        if let Some(Err(error)) = self.system().map(|open| open.set_image(image)) {
            complain(&error);
        }
        self.news = Some(Copied::Picture(width, height, pixels));
        // What was copied before is no longer what is pasted.
        self.own.clear();
    }
    /// What was copied, here or in another app; empty when that is no text.
    pub fn paste(&mut self) -> String {
        match self.system() {
            Some(open) => open.get_text().unwrap_or_default(),
            None => self.own.clone(),
        }
    }
}

fn complain(error: &dyn fmt::Display) {
    eprintln!("the clipboard does not answer: {error}");
}
