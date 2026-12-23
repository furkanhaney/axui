//! What the keys do to a [`Document`], the same in every host. A host turns its
//! own keys into these, and does what only it can: the clipboard, the focus and
//! an input method.
use super::{Document, Motion, Presentation};

/// The keys that edit or move. A host leaves the others alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EditKey {
    A,
    Y,
    Z,
    Enter,
    Tab,
    Escape,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
}

/// What is held with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct EditMods {
    /// Ctrl, or Cmd on a Mac.
    pub command: bool,
    pub shift: bool,
    /// Whatever makes a key work by the word on this system.
    pub word: bool,
}

/// What a key did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Did {
    /// Nothing here: the page may still want it.
    Nothing,
    /// It changed the document, or moved in it.
    Edit,
    /// It ends the typing, and the page is to hear it too.
    Submit,
    /// It ends the typing.
    Leave,
}

/// Presses a key. `tabs` is whether Tab types one instead of moving the focus.
/// `navigate` moves in the host's layout, which only some keys need:
/// [`Document::navigate`] by this motion, choosing on the way or not.
pub(crate) fn press(
    document: &mut Document,
    key: EditKey,
    mods: EditMods,
    presentation: Presentation,
    tabs: bool,
    navigate: impl FnOnce(&mut Document, Motion, bool),
) -> Did {
    if mods.command {
        match key {
            EditKey::A => document.select_all(),
            EditKey::Z if mods.shift => {
                document.redo();
            }
            EditKey::Z => {
                document.undo();
            }
            EditKey::Y => {
                document.redo();
            }
            EditKey::Home => document.set_caret(0, mods.shift),
            EditKey::End => document.set_caret(document.text().len(), mods.shift),
            _ => return plain(document, key, mods, presentation, tabs, navigate),
        }
        return Did::Edit;
    }
    plain(document, key, mods, presentation, tabs, navigate)
}

fn plain(
    document: &mut Document,
    key: EditKey,
    mods: EditMods,
    presentation: Presentation,
    tabs: bool,
    navigate: impl FnOnce(&mut Document, Motion, bool),
) -> Did {
    let one_line = presentation != Presentation::Paragraphs;
    let motion = match key {
        EditKey::A | EditKey::Y | EditKey::Z => return Did::Nothing,
        EditKey::Tab if !tabs => return Did::Nothing,
        EditKey::Tab if mods.shift => {
            document.unindent();
            return Did::Edit;
        }
        EditKey::Tab => {
            document.insert("\t");
            return Did::Edit;
        }
        EditKey::Escape => return Did::Leave,
        EditKey::Enter if one_line => return Did::Submit,
        EditKey::Enter => {
            document.insert("\n");
            return Did::Edit;
        }
        EditKey::Backspace | EditKey::Delete => {
            let forward = key == EditKey::Delete;
            if mods.word {
                document.delete_word(forward);
            } else {
                document.delete(forward);
            }
            return Did::Edit;
        }
        // These do nothing in one line, so the page may use them.
        EditKey::Up | EditKey::Down | EditKey::PageUp | EditKey::PageDown if one_line => {
            return Did::Nothing;
        }
        // Where its words begin and end is a password's own business.
        EditKey::Left | EditKey::Right if mods.word && presentation == Presentation::Password => {
            document.move_word(key == EditKey::Right, mods.shift);
            return Did::Edit;
        }
        EditKey::Left if mods.word => Motion::LeftWord,
        EditKey::Right if mods.word => Motion::RightWord,
        EditKey::Left => Motion::Left,
        EditKey::Right => Motion::Right,
        EditKey::Up => Motion::Up,
        EditKey::Down => Motion::Down,
        EditKey::Home => Motion::Home,
        EditKey::End => Motion::End,
        EditKey::PageUp => Motion::PageUp,
        EditKey::PageDown => Motion::PageDown,
    };
    navigate(document, motion, mods.shift);
    Did::Edit
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: EditMods = EditMods {
        command: false,
        shift: false,
        word: false,
    };

    fn did(document: &mut Document, key: EditKey, mods: EditMods, how: Presentation) -> Did {
        press(document, key, mods, how, false, |_, _, _| {
            panic!("it needs no layout")
        })
    }

    #[test]
    fn one_line_leaves_the_keys_it_has_no_use_for() {
        let mut document = Document::new("one two");
        document.set_caret(7, false);
        for key in [EditKey::Up, EditKey::PageDown, EditKey::Tab, EditKey::A] {
            let how = Presentation::SingleLine;
            assert_eq!(did(&mut document, key, PLAIN, how), Did::Nothing);
        }
        let how = Presentation::SingleLine;
        assert_eq!(did(&mut document, EditKey::Enter, PLAIN, how), Did::Submit);
        assert_eq!(did(&mut document, EditKey::Escape, PLAIN, how), Did::Leave);
        assert_eq!(document.text(), "one two");
        let how = Presentation::Paragraphs;
        assert_eq!(did(&mut document, EditKey::Enter, PLAIN, how), Did::Edit);
        assert_eq!(document.text(), "one two\n");
    }

    #[test]
    fn the_command_key_undoes_redoes_and_goes_to_the_ends() {
        let mut document = Document::new("");
        document.insert("words");
        let command = EditMods {
            command: true,
            ..PLAIN
        };
        let shift = EditMods {
            shift: true,
            ..command
        };
        let how = Presentation::Paragraphs;
        did(&mut document, EditKey::Z, command, how);
        assert_eq!(document.text(), "");
        did(&mut document, EditKey::Z, shift, how);
        assert_eq!(document.text(), "words");
        did(&mut document, EditKey::Home, shift, how);
        assert_eq!(document.selected_text(), "words");
    }

    #[test]
    fn tab_types_only_where_it_is_asked_to() {
        let mut document = Document::new("a");
        document.set_caret(1, false);
        let how = Presentation::Paragraphs;
        press(&mut document, EditKey::Tab, PLAIN, how, true, |_, _, _| {});
        assert_eq!(document.text(), "a\t");
        document.set_caret(0, false);
        press(&mut document, EditKey::Tab, PLAIN, how, true, |_, _, _| {});
        let back = EditMods {
            shift: true,
            ..PLAIN
        };
        press(&mut document, EditKey::Tab, back, how, true, |_, _, _| {});
        assert_eq!(document.text(), "a\t");
    }
}
