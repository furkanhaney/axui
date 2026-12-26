//! Parts that everything the person does goes to: the screen of another
//! computer, and a page some other engine draws.
use super::core::Kind;
use super::pane::Pane;
use crate::app::hosted::parts::Hold;
use crate::app::hosted::{Captured, Embedded, Given, Key, Taken};
use crate::surface::Rect;

pub fn capture(pane: &mut Pane<'_>, rect: Rect, name: &str) -> Captured {
    let (own, response) = pane.stand(rect, Kind::Capture, name, false);
    pane.core.with(|s| {
        // Switched off it lets go, and does not have it back when switched on.
        if (s.menu_open() || !pane.enabled) && s.captures(own) {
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

/// A page some other engine draws. It feels the pointer without the keyboard,
/// and Tab leaves it unless it holds on to that too.
pub fn embed(pane: &mut Pane<'_>, rect: Rect, name: &str, hold: Hold) -> Embedded {
    let kind = if hold.tab { Kind::Cells } else { Kind::Capture };
    let (own, response) = pane.stand(rect, kind, name, false);
    if hold.take && pane.enabled {
        pane.core.with(|s| s.focus_on(own));
    }
    let (hovered, focused) = (response.hover.is_some(), response.focused);
    let felt = |event: &Given| match event {
        Given::Moved(at) | Given::Button { at, .. } | Given::Side { at, .. } => rect.contains(*at),
        Given::Wheel { .. } => hovered,
        _ => focused,
    };
    pane.core.with(|s| {
        let events = std::mem::take(&mut s.given);
        let mut events: Vec<Given> = events
            .into_iter()
            .filter(|event| pane.enabled && felt(event))
            .collect();
        // It is told what these mean, not which keys they are.
        for event in &mut events {
            let Given::Key(key) = event else { continue };
            if !key.down || !key.command || key.alt {
                continue;
            }
            *event = match key.key {
                Key::C => Given::Copy,
                Key::X => Given::Cut,
                Key::V => Given::Paste(s.clipboard.paste()),
                _ => continue,
            };
        }
        Embedded {
            hovered,
            focused,
            modifiers: s.held_keys,
            events,
        }
    })
}
