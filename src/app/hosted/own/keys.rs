//! Keys as the windowing library names them, to the ones a page knows.
use super::input::{Mods, Side};
use crate::app::hosted::{Cursor, Key, KeyMove};
use winit::event::{ElementState, KeyEvent};
use winit::keyboard::{Key as Logical, KeyCode, ModifiersState, NamedKey, PhysicalKey};
use winit::window::{CursorIcon, ResizeDirection};

/// What was typed, or where the key sits when that is nothing a page listens
/// for: Ctrl+N must work on a Greek or Hebrew layout too.
pub fn key(event: &KeyEvent) -> Key {
    let named = match &event.logical_key {
        Logical::Named(named) => name(*named),
        Logical::Character(text) => text.chars().next().and_then(character),
        _ => None,
    };
    named.unwrap_or_else(|| place_of(event))
}

/// The key at this place on a US keyboard.
fn place_of(event: &KeyEvent) -> Key {
    let place = match event.physical_key {
        PhysicalKey::Code(code) => place(code),
        PhysicalKey::Unidentified(_) => None,
    };
    place.unwrap_or(Key::Other)
}

/// The key going down or coming up, for a page that plays the keyboard.
pub fn moved(event: &KeyEvent, held: ModifiersState) -> KeyMove {
    let mods = mods(held);
    KeyMove {
        place: place_of(event),
        key: key(event),
        down: event.state == ElementState::Pressed,
        repeat: event.repeat,
        shift: mods.shift,
        alt: mods.alt,
        command: mods.command,
        ctrl: held.control_key(),
        meta: cfg!(target_os = "macos") && held.super_key(),
    }
}

pub fn mods(held: ModifiersState) -> Mods {
    Mods {
        command: if cfg!(target_os = "macos") {
            held.super_key()
        } else {
            held.control_key()
        },
        shift: held.shift_key(),
        alt: held.alt_key(),
    }
}

/// Shift, Ctrl, Alt and Command, each as it is held.
pub fn held(held: ModifiersState) -> [bool; 4] {
    let command = cfg!(target_os = "macos") && held.super_key();
    [
        held.shift_key(),
        held.control_key(),
        held.alt_key(),
        command,
    ]
}

fn name(key: NamedKey) -> Option<Key> {
    Some(match key {
        NamedKey::Enter => Key::Enter,
        NamedKey::Backspace => Key::Backspace,
        NamedKey::Escape => Key::Escape,
        NamedKey::Delete => Key::Delete,
        NamedKey::Space => Key::Space,
        NamedKey::Tab => Key::Tab,
        NamedKey::Insert => Key::Insert,
        NamedKey::PageUp => Key::PageUp,
        NamedKey::PageDown => Key::PageDown,
        NamedKey::F1 => Key::F1,
        NamedKey::F2 => Key::F2,
        NamedKey::F3 => Key::F3,
        NamedKey::F4 => Key::F4,
        NamedKey::F5 => Key::F5,
        NamedKey::F6 => Key::F6,
        NamedKey::F7 => Key::F7,
        NamedKey::F8 => Key::F8,
        NamedKey::F9 => Key::F9,
        NamedKey::F10 => Key::F10,
        NamedKey::F11 => Key::F11,
        NamedKey::F12 => Key::F12,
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
        ':' => Key::Colon,
        '!' => Key::Exclamation,
        '|' => Key::Pipe,
        '{' => Key::OpenBrace,
        '}' => Key::CloseBrace,
        ';' => Key::Semicolon,
        '\'' => Key::Quote,
        '[' => Key::OpenBracket,
        ']' => Key::CloseBracket,
        '\\' => Key::Backslash,
        '`' => Key::Backtick,
        _ => return None,
    })
}

fn place(code: KeyCode) -> Option<Key> {
    // The code of a letter or digit is named for it: `KeyN`, `Digit4`.
    let name = format!("{code:?}");
    if let Some(last) = name.strip_prefix("Key").or(name.strip_prefix("Digit")) {
        return last.chars().next().and_then(character);
    }
    Some(match code {
        KeyCode::Enter | KeyCode::NumpadEnter => Key::Enter,
        KeyCode::Backspace => Key::Backspace,
        KeyCode::Escape => Key::Escape,
        KeyCode::Delete => Key::Delete,
        KeyCode::Insert => Key::Insert,
        KeyCode::Space => Key::Space,
        KeyCode::Tab => Key::Tab,
        KeyCode::Equal => Key::Equals,
        KeyCode::Minus => Key::Minus,
        KeyCode::Period => Key::Period,
        KeyCode::Comma => Key::Comma,
        KeyCode::Slash => Key::Slash,
        KeyCode::Semicolon => Key::Semicolon,
        KeyCode::Quote => Key::Quote,
        KeyCode::BracketLeft => Key::OpenBracket,
        KeyCode::BracketRight => Key::CloseBracket,
        KeyCode::Backslash => Key::Backslash,
        KeyCode::Backquote => Key::Backtick,
        KeyCode::ArrowUp => Key::ArrowUp,
        KeyCode::ArrowDown => Key::ArrowDown,
        KeyCode::ArrowLeft => Key::ArrowLeft,
        KeyCode::ArrowRight => Key::ArrowRight,
        KeyCode::Home => Key::Home,
        KeyCode::End => Key::End,
        KeyCode::PageUp => Key::PageUp,
        KeyCode::PageDown => Key::PageDown,
        _ => return None,
    })
}

/// The system's pointer for one a page asked for; None hides it.
pub fn pointer(cursor: Cursor) -> Option<CursorIcon> {
    Some(match cursor {
        Cursor::Arrow => CursorIcon::Default,
        Cursor::Hand => CursorIcon::Pointer,
        Cursor::Crosshair => CursorIcon::Crosshair,
        Cursor::Cell => CursorIcon::Cell,
        Cursor::Grab => CursorIcon::Grab,
        Cursor::Grabbing => CursorIcon::Grabbing,
        Cursor::ResizeAcross => CursorIcon::EwResize,
        Cursor::ResizeDown => CursorIcon::NsResize,
        Cursor::ResizeRising => CursorIcon::NeswResize,
        Cursor::ResizeFalling => CursorIcon::NwseResize,
        Cursor::ResizeColumn => CursorIcon::ColResize,
        Cursor::ResizeRow => CursorIcon::RowResize,
        Cursor::Text => CursorIcon::Text,
        Cursor::TextDown => CursorIcon::VerticalText,
        Cursor::Help => CursorIcon::Help,
        Cursor::Menu => CursorIcon::ContextMenu,
        Cursor::Working => CursorIcon::Progress,
        Cursor::Wait => CursorIcon::Wait,
        Cursor::Link => CursorIcon::Alias,
        Cursor::Copy => CursorIcon::Copy,
        Cursor::Move => CursorIcon::Move,
        Cursor::Refused => CursorIcon::NotAllowed,
        Cursor::PanAnywhere => CursorIcon::AllScroll,
        Cursor::ZoomIn => CursorIcon::ZoomIn,
        Cursor::ZoomOut => CursorIcon::ZoomOut,
        Cursor::Hidden => return None,
    })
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
        assert!(character('|') == Some(Key::Pipe) && character('{') == Some(Key::OpenBrace));
        assert!(character('7') == Some(Key::Digit(7)));
        assert!(character('ñ').is_none());
        assert!(place(KeyCode::KeyN) == Some(Key::N));
        assert!(place(KeyCode::Digit4) == Some(Key::Digit(4)));
        assert!(place(KeyCode::Quote) == Some(Key::Quote));
        assert!(place(KeyCode::ShiftLeft).is_none());
    }
}
