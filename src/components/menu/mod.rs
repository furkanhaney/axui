//! The family's menu bar: File, View and Help as chips in the title bar.
//!
//! Atlas Studio has worn this bar since the fold, and the roof's other apps wore
//! nothing at all — a window's identity and its commands lived in whatever each
//! app happened to draw, or in the window manager's slab (owner, 2026-09-11:
//! "All apps should inherit the atlas studio context menu too, no? File, View,
//! Help. And consistent version." — and then: "It shouldn't be opt-ins. All apps
//! are mine. Let's force it."). So the bar is the RUNNER's, not the app's: every
//! app gets it by existing, and an app contributes items rather than drawing
//! chrome.
//!
//! The chip geometry is Studio's, verbatim and for its reasons (`menu_ui.rs`):
//! 8 pt of horizontal padding is `VSCode`'s `.menubar-menu-title`, and the row
//! must be told its own height because `MenuBar` sizes itself from
//! `interact_size.y` before any chip exists.

use crate::design::geometry::Height;
use crate::design::icons::Icon;
use crate::surface::{Canvas, Ink};
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

#[cfg(feature = "egui")]
pub(crate) mod kept;
#[cfg(feature = "egui")]
mod keyboard;

/// A menu chip and what drops out of it.
pub struct Menu<'a> {
    pub label: &'a str,
    pub items: Vec<Item<'a>>,
}

impl<'a> Menu<'a> {
    #[must_use]
    pub fn new(label: &'a str, items: Vec<Item<'a>>) -> Self {
        Self { label, items }
    }
}

/// One row of a dropped menu. `id` is what the app hears back; nothing else
/// travels, so an item is data and the handler is one `match`.
pub enum Item<'a> {
    Action {
        id: &'a str,
        label: &'a str,
        shortcut: Option<&'a str>,
        enabled: bool,
    },
    /// A checkable row. The tick is the state, not a second label.
    Toggle {
        id: &'a str,
        label: &'a str,
        on: bool,
    },
    /// An action with more to say than its label.
    Row(MenuRow<'a>),
    /// Says what the rows under it have in common. It is not chosen.
    Heading(&'a str),
    /// A row that opens a menu of its own. Use it in [`Ui::menu`] and in the
    /// menu of a part, not in the title bar's, whose keys do not open it.
    ///
    /// [`Ui::menu`]: crate::app::hosted::Ui::menu
    More(&'a str, Vec<Item<'a>>),
    Separator,
}

/// What a [`MenuRow`] has before its label.
#[derive(Clone, Copy)]
pub enum RowMark<'a> {
    Icon(Icon),
    /// A dot of a colour the person knows it by.
    Dot(Ink),
    /// A box, ticked while it is on. The row is heard as a switch. For one that
    /// needs no more than its label, use [`Item::toggle`].
    Tick(bool),
    /// All of a picture made of pixels, fitted in a square.
    #[cfg(feature = "app")]
    Picture(&'a crate::app::hosted::Image),
    /// The app's own small picture. It gets a square.
    Drawn(&'a dyn Fn(&mut dyn Canvas, crate::surface::Rect)),
}

/// An [`Item::Row`]. Say only what the row needs.
#[derive(Clone, Copy)]
pub struct MenuRow<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub(crate) name: Option<&'a str>,
    pub(crate) mark: Option<RowMark<'a>>,
    pub(crate) keys: Option<&'a str>,
    pub(crate) why: Option<&'a str>,
    pub(crate) about: Option<&'a str>,
    pub(crate) grave: bool,
    pub(crate) chosen: Option<bool>,
}
impl<'a> MenuRow<'a> {
    #[must_use]
    pub const fn new(id: &'a str, label: &'a str) -> Self {
        Self {
            id,
            label,
            name: None,
            mark: None,
            keys: None,
            why: None,
            about: None,
            grave: false,
            chosen: None,
        }
    }
    #[must_use]
    pub const fn mark(mut self, mark: RowMark<'a>) -> Self {
        self.mark = Some(mark);
        self
    }
    /// What a screen reader says, where that is more than the label. The label
    /// must be part of it, so that it can be spoken to choose the row.
    #[must_use]
    pub const fn named(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }
    /// What is heard of it.
    pub(crate) fn heard(&self) -> &'a str {
        let name = self.name.unwrap_or(self.label);
        crate::components::labels::assert_visible_label_in_name(self.label, name);
        name
    }
    /// Whether its box is ticked, if it has one.
    pub(crate) const fn ticked(&self) -> Option<bool> {
        match self.mark {
            Some(RowMark::Tick(on)) => Some(on),
            _ => None,
        }
    }
    /// The keys that do the same.
    #[must_use]
    pub const fn keys(mut self, keys: &'a str) -> Self {
        self.keys = Some(keys);
        self
    }
    /// It refuses while there is a reason `why`, and says it.
    #[must_use]
    pub const fn unless(mut self, why: Option<&'a str>) -> Self {
        self.why = why;
        self
    }
    /// What it does, where the label does not say enough.
    #[must_use]
    pub const fn about(mut self, about: &'a str) -> Self {
        self.about = Some(about);
        self
    }
    /// It destroys something.
    #[must_use]
    pub const fn grave(mut self) -> Self {
        self.grave = true;
        self
    }
    /// It is one of a choice, and whether it is the one now.
    #[must_use]
    pub const fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = Some(chosen);
        self
    }
}
impl<'a> From<MenuRow<'a>> for Item<'a> {
    fn from(row: MenuRow<'a>) -> Self {
        Self::Row(row)
    }
}

impl<'a> Item<'a> {
    #[must_use]
    pub const fn action(id: &'a str, label: &'a str) -> Self {
        Self::Action {
            id,
            label,
            shortcut: None,
            enabled: true,
        }
    }

    #[must_use]
    pub const fn keyed(id: &'a str, label: &'a str, shortcut: &'a str) -> Self {
        Self::Action {
            id,
            label,
            shortcut: Some(shortcut),
            enabled: true,
        }
    }

    #[must_use]
    pub const fn toggle(id: &'a str, label: &'a str, on: bool) -> Self {
        Self::Toggle { id, label, on }
    }
}
/// Height of a titlebar menu row, including custom native menu content.
pub const CHIP_H: f32 = Height::Chip.pt();

/// The rows every text surface has, in the order every text surface has had
/// them since Windows 3.1 — undo, a rule, the clipboard three, a rule, select
/// all. `selection` greys the three that need one; `clipboard` greys Paste when
/// there is nothing to paste.
#[must_use]
pub fn text_editing(selection: bool, clipboard: bool) -> Vec<Item<'static>> {
    let gated = |id, label, shortcut, on| Item::Action {
        id,
        label,
        shortcut: Some(shortcut),
        enabled: on,
    };
    use crate::text::strings::{word, Word};
    vec![
        gated("kit.text.undo", word(Word::Undo), "Ctrl+Z", true),
        Item::Separator,
        gated("kit.text.cut", word(Word::Cut), "Ctrl+X", selection),
        gated("kit.text.copy", word(Word::Copy), "Ctrl+C", selection),
        gated("kit.text.paste", word(Word::Paste), "Ctrl+V", clipboard),
        gated("kit.text.delete", word(Word::Delete), "Del", selection),
        Item::Separator,
        gated("kit.text.select_all", word(Word::SelectAll), "Ctrl+A", true),
    ]
}

/// One page tab in the title bar: the pages an app is made of, as the segmented
/// tabs every kit dashboard already uses. Files had Settings and Plugins there
/// before the bar became the runner's; the Store has its categories. A tab is a
/// PLACE (you are on it), where a menu row is an ACTION — which is why these are
/// not View rows.
pub struct Tab<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub selected: bool,
}

impl<'a> Tab<'a> {
    #[must_use]
    pub const fn new(id: &'a str, label: &'a str, selected: bool) -> Self {
        Self {
            id,
            label,
            selected,
        }
    }
}

#[cfg(all(test, feature = "egui"))]
#[path = "tests.rs"]
mod menu_tests;
