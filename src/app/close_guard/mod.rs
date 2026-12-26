//! The dirty-close contract, once: "please don't casually destroy my work."
//!
//! A window whose content is unsaved — an edited buffer, a live process, an unfinished
//! polygon — must not close on a stray click of the title-bar cross. Text and Console
//! each grew this guard on their own and each drew the same card with its own ink; this
//! module is that guard as a component, so the fourth app that needs it (git-workbench,
//! studio) asks the same question the same way.
//!
//! Three parts, none of which knows the app:
//!
//! - [`CloseGuard`] is the state machine. Each frame the app calls
//!   [`CloseGuard::intercept`] with whether it is dirty; a close request over dirty
//!   state is cancelled at the viewport and the guard ARMS. While armed,
//!   [`CloseGuard::show`] draws the card and reports the choice. The caller acts on it —
//!   saves, interrupts, nothing — and then calls [`CloseGuard::allow`], which lets the
//!   window go.
//! - [`ClosePrompt`] is the card's copy: a title, an optional detail line, and two or
//!   three labelled choices in the order they are painted, one of them primary. The
//!   labels are the app's ("Save" / "Discard" / "Cancel" for a document; "Kill and close" /
//!   "Keep running" for a process) because the words ARE the contract the app is making.
//! - [`CloseChoice`] is what a choice MEANS regardless of its label: keep the work and
//!   then close, throw the work away and close, or stay open.
//!
//! The guard only ever cancels the viewport's close; it never closes on its own. A
//! `Save` that fails, or a save dialog that is dismissed, leaves the card up because the
//! question is still unanswered — the caller simply does not call `allow`.
//!
//! ```no_run
//! # use axui::app::close_guard::{CloseChoice, CloseGuard, ClosePrompt};
//! # struct App { guard: CloseGuard, dirty: bool }
//! # impl App { fn save(&mut self) -> bool { true } }
//! # impl App {
//! fn update(&mut self, ctx: &egui::Context) {
//!     self.guard.intercept(ctx, self.dirty);
//!     // …the app's own surface…
//!     let prompt = ClosePrompt::new("Save changes to untitled?")
//!         .choice(CloseChoice::Save, "Save")
//!         .choice(CloseChoice::Discard, "Discard")
//!         .choice(CloseChoice::Cancel, "Cancel")
//!         .primary(CloseChoice::Save);
//!     match self.guard.show(ctx, &prompt) {
//!         Some(CloseChoice::Save) => {
//!             if self.save() {
//!                 self.guard.allow(ctx);
//!             }
//!         }
//!         Some(CloseChoice::Discard) => self.guard.allow(ctx),
//!         Some(CloseChoice::Cancel) | None => {}
//!     }
//! }
//! # }
//! ```

#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

/// What a choice on the card means, independent of the word painted on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseChoice {
    /// Keep the work, then close: write the file, let the process finish — the caller
    /// does that, and calls [`CloseGuard::allow`] only once it has succeeded.
    Save,
    /// Throw the work away and close: the caller destroys what it must (interrupts the
    /// process, drops the buffer) and calls [`CloseGuard::allow`].
    Discard,
    /// Stay open. The guard disarms itself; nothing else happens.
    Cancel,
}

/// The most choices a card carries: keep, discard, stay.
const MAX_CHOICES: usize = 3;

/// The card's copy: what it asks, and the two or three answers it offers.
///
/// Built with the builder methods, in the order the chips are painted left to right.
/// A fourth `choice` is ignored: the contract has exactly three meanings and a card
/// that offers more is asking something else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClosePrompt<'a> {
    title: &'a str,
    detail: Option<&'a str>,
    choices: [Option<(CloseChoice, &'a str)>; MAX_CHOICES],
    primary: Option<CloseChoice>,
}

impl<'a> ClosePrompt<'a> {
    /// A card asking `title` with no choices yet. Add them with [`Self::choice`].
    #[must_use]
    pub const fn new(title: &'a str) -> Self {
        Self {
            title,
            detail: None,
            choices: [None; MAX_CHOICES],
            primary: None,
        }
    }

    /// One dim line under the title: what the choice will do to the work
    /// ("Closing sends it SIGINT").
    #[must_use]
    pub const fn detail(mut self, detail: &'a str) -> Self {
        self.detail = Some(detail);
        self
    }

    /// Append a choice, painted after the ones already added. A choice whose meaning is
    /// already on the card replaces that chip's label in place rather than duplicating
    /// the meaning.
    #[must_use]
    pub fn choice(mut self, meaning: CloseChoice, label: &'a str) -> Self {
        if let Some(slot) = self
            .choices
            .iter_mut()
            .find(|slot| slot.is_some_and(|(have, _)| have == meaning))
        {
            *slot = Some((meaning, label));
        } else if let Some(slot) = self.choices.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some((meaning, label));
        }
        self
    }

    /// The choice painted as the selected chip — the one the eye lands on. Text makes
    /// Save primary; Console makes "Keep running" primary, because there the safe answer
    /// is to stay.
    #[must_use]
    pub const fn primary(mut self, meaning: CloseChoice) -> Self {
        self.primary = Some(meaning);
        self
    }

    /// The choices in paint order.
    pub fn choices(&self) -> impl Iterator<Item = (CloseChoice, &'a str)> + '_ {
        self.choices.iter().flatten().copied()
    }

    /// The title the card asks.
    #[must_use]
    pub const fn title(&self) -> &'a str {
        self.title
    }

    /// The detail line, if the prompt has one.
    #[must_use]
    pub const fn detail_line(&self) -> Option<&'a str> {
        self.detail
    }

    /// Whether `meaning` is the primary chip.
    #[must_use]
    pub fn is_primary(&self, meaning: CloseChoice) -> bool {
        self.primary == Some(meaning)
    }
}

/// The "close was requested while dirty" state. One per window; lives in the app.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CloseGuard {
    /// A close was cancelled and the card is up.
    armed: bool,
    /// The caller has answered for the work: the next close request passes, and the one
    /// [`CloseGuard::allow`] sent is not repeated.
    allowed: bool,
}

impl CloseGuard {
    /// A disarmed guard: closes pass until [`Self::intercept`] sees dirty state.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            armed: false,
            allowed: false,
        }
    }

    /// Put the card up without a close request — a File ▸ Exit menu item, a quit verb —
    /// so a caller-initiated close asks the same question the title-bar cross does.
    pub fn arm(&mut self) {
        self.armed = true;
    }

    /// Take the card down and forget the question. [`CloseChoice::Cancel`] does this by
    /// itself; a caller uses it when the work stopped being dirty by other means.
    pub fn disarm(&mut self) {
        self.armed = false;
    }

    /// The card is up.
    #[must_use]
    pub const fn armed(&self) -> bool {
        self.armed
    }

    /// The work has been answered for and the window may close.
    #[must_use]
    pub const fn allowed(&self) -> bool {
        self.allowed
    }

    /// Apply a chosen meaning to the state: `Cancel` disarms; `Save` and `Discard` leave
    /// the card up until the caller has acted and called [`Self::allow`] (or, for a save
    /// that did not happen, simply leaves it up — the question still stands).
    pub fn resolve(&mut self, choice: CloseChoice) -> Option<CloseChoice> {
        if !self.armed {
            return None;
        }
        if choice == CloseChoice::Cancel {
            self.armed = false;
        }
        Some(choice)
    }
}

#[cfg(all(test, feature = "egui"))]
#[path = "tests.rs"]
mod tests;
