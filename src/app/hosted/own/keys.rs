//! Keys as the windowing library names them, to the ones a page knows.
use super::input::{Code, Side};
use crate::app::hosted::Key;
use winit::event::KeyEvent;
use winit::keyboard::{Key as Logical, KeyCode, NamedKey, PhysicalKey};
use winit::window::{CursorIcon, ResizeDirection};

/// What was typed, or where the key sits when that is no letter a page
/// listens for: Ctrl+N must work on a Greek or Hebrew layout too.
pub fn code(event: &KeyEvent) -> Code {
    let named = match &event.logical_key {
        Logical::Named(NamedKey::Tab) => return Code::Tab,
        Logical::Named(named) => name(*named),
        Logical::Character(text) => text.chars().next().and_then(character),
        _ => None,
    };
    let placed = || match event.physical_key {
        PhysicalKey::Code(code) => place(code),
        PhysicalKey::Unidentified(_) => None,
    };
    Code::Of(named.or_else(placed).unwrap_or(Key::Other))
}

fn name(key: NamedKey) -> Option<Key> {
    Some(match key {
        NamedKey::Enter => Key::Enter,
        NamedKey::Backspace => Key::Backspace,
        NamedKey::Escape => Key::Escape,
        NamedKey::Delete => Key::Delete,
        NamedKey::Space => Key::Space,
        NamedKey::F1 => Key::F1,
        NamedKey::ArrowUp => Key::ArrowUp,
        NamedKey::ArrowDown => Key::ArrowDown,
        NamedKey::ArrowLeft => Key::ArrowLeft,
        NamedKey::ArrowRight => Key::ArrowRight,
        NamedKey::Home => Key::Home,
        NamedKey::End => Key::End,
        _ => return None,
    })
}

const LETTERS: [Key; 26] = [
    Key::A,
    Key::B,
    Key::C,
    Key::D,
    Key::E,
    Key::F,
    Key::G,
    Key::H,
    Key::I,
    Key::J,
    Key::K,
    Key::L,
    Key::M,
    Key::N,
    Key::O,
    Key::P,
    Key::Q,
    Key::R,
    Key::S,
    Key::T,
    Key::U,
    Key::V,
    Key::W,
    Key::X,
    Key::Y,
    Key::Z,
];

fn character(c: char) -> Option<Key> {
    Some(match c.to_ascii_lowercase() {
        c @ 'a'..='z' => LETTERS[usize::from(c as u8 - b'a')],
        c @ '0'..='9' => Key::Digit(c as u8 - b'0'),
        '=' => Key::Equals,
        '.' => Key::Period,
        ',' => Key::Comma,
        '+' => Key::Plus,
        '-' | '\u{2212}' => Key::Minus,
        '/' => Key::Slash,
        ' ' => Key::Space,
        '?' => Key::Question,
        _ => return None,
    })
}

fn place(code: KeyCode) -> Option<Key> {
    // The code of a letter or digit is named for it: `KeyN`, `Digit4`.
    let name = format!("{code:?}");
    let last = name.strip_prefix("Key").or(name.strip_prefix("Digit"))?;
    last.chars().next().and_then(character)
}

fn sides(side: Side) -> (ResizeDirection, CursorIcon) {
    match side {
        Side::North => (ResizeDirection::North, CursorIcon::NsResize),
        Side::NorthEast => (ResizeDirection::NorthEast, CursorIcon::NeswResize),
        Side::East => (ResizeDirection::East, CursorIcon::EwResize),
        Side::SouthEast => (ResizeDirection::SouthEast, CursorIcon::NwseResize),
        Side::South => (ResizeDirection::South, CursorIcon::NsResize),
        Side::SouthWest => (ResizeDirection::SouthWest, CursorIcon::NeswResize),
        Side::West => (ResizeDirection::West, CursorIcon::EwResize),
        Side::NorthWest => (ResizeDirection::NorthWest, CursorIcon::NwseResize),
    }
}
pub fn direction(side: Side) -> ResizeDirection {
    sides(side).0
}
pub fn arrows(side: Side) -> CursorIcon {
    sides(side).1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_digits_and_signs_are_found_by_what_they_type() {
        assert!(character('N') == Some(Key::N) && character('z') == Some(Key::Z));
        assert!(character('?') == Some(Key::Question));
        assert!(character('7') == Some(Key::Digit(7)));
        assert!(character('ñ').is_none());
        assert!(place(KeyCode::KeyN) == Some(Key::N));
        assert!(place(KeyCode::Digit4) == Some(Key::Digit(4)));
        assert!(place(KeyCode::ArrowUp).is_none());
    }
}
