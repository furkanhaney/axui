//! A part that everything the person does goes to, such as the screen of
//! another computer.
use super::core::Kind;
use super::pane::Pane;
use crate::app::hosted::{Captured, Key, Taken};
use crate::surface::Rect;

pub fn capture(pane: &mut Pane<'_>, rect: Rect, name: &str) -> Captured {
    let (own, response) = pane.sense(rect, Kind::Capture, name, false);
    pane.core.with(|s| {
        if s.menu_open() && s.captures(own) {
            s.drop_focus();
        }
        if !response.focused || !s.captures(own) {
            return Captured::default();
        }
        let mut events = std::mem::take(&mut s.taken);
        for event in &mut events {
            // What is pasted is this computer's, so the far side gets the
            // words and not the keys.
            if let Taken::Key(key) = event {
                if key.down && key.key == Key::V && key.command && !key.alt {
                    *event = Taken::Text(s.clipboard.paste());
                }
            }
        }
        Captured {
            held: true,
            activated: response.activated(),
            events,
            modifiers: s.held_keys,
            buttons: s.buttons,
            pointer: s.pointer(),
            wheel: s.wheel.1,
        }
    })
}
