//! Multi-selection as a law, not an app detail: the one state machine every
//! list-like surface needs (a file listing, a photo roll, a track list, a label
//! queue), plus the marquee — rectangle selection — that drives it from the
//! pointer. Extracted from Rasat Files' browser, where the shape proved out;
//! any consumer with rows or tiles and stable ids gets platform-grade selection
//! without reimplementing it.
//!
//! The pieces:
//! - [`Selection`] / [`SelectionCommand`] — the pure transition law. Identity is
//!   the caller's `Id: Copy + Ord` (an entry hash, an index, a database key);
//!   transitions take the current *visible order* as a slice so ranges follow
//!   what the user sees through sorting and filtering, never raw storage order.
//! - [`Marquee`] — the rectangle. Widgets hit-test themselves as they paint
//!   ([`Marquee::hit_test`]), which makes list and grid one code path and bounds
//!   the work to whatever a virtualized window actually painted — exactly the
//!   set a screen-space rectangle can cover.
//!
//! What this module deliberately does NOT own: persistence. The kit's one
//! dependency is egui, so a consumer that stores selection durably (Files does)
//! keeps its own serializable struct and delegates the transitions here.

use std::collections::BTreeSet;
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

/// Selected set, range anchor, and keyboard focus — the whole selection truth.
/// `anchor` is where a Shift-range grows from; `focused` is where the keyboard
/// stands. Both survive transitions that don't redefine them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Selection<Id: Copy + Ord> {
    pub selected: BTreeSet<Id>,
    pub anchor: Option<Id>,
    pub focused: Option<Id>,
}

// Hand-written: the derive would demand `Id: Default`, which an id never needs
// to be — an empty selection has no ids in it at all.
impl<Id: Copy + Ord> Default for Selection<Id> {
    fn default() -> Self {
        Self {
            selected: BTreeSet::new(),
            anchor: None,
            focused: None,
        }
    }
}

/// Every way a selection changes. One enum, so a surface's input code emits
/// intent and the law lives in exactly one place.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SelectionCommand<Id> {
    Clear,
    /// Plain click: the selection becomes this one item.
    Replace(Id),
    /// Ctrl+click: membership flips, everything else stands.
    Toggle(Id),
    /// Shift+click: the range from the anchor to `target` in visible order;
    /// `additive` (Ctrl+Shift) keeps what was already selected.
    ExtendTo {
        target: Id,
        additive: bool,
    },
    SelectAll,
    /// Move the keyboard's standing point without touching the selected set.
    FocusOnly(Id),
    /// Right-click: a selected item keeps the multiselection (the menu acts on
    /// all of it); an unselected item becomes the selection first.
    ContextTarget(Id),
    /// The marquee's law: selection becomes exactly `entries` (in visible
    /// order). Re-issued every frame the rectangle moves, so it must be a set
    /// replacement, never an accumulation — an entry the rectangle left is out.
    SetTo(Vec<Id>),
}

impl<Id: Copy + Ord> Selection<Id> {
    /// Returns the next state without coupling the transition to paint order or
    /// row index: ranges resolve through `visible_order`, the ids the surface is
    /// currently presenting, top to bottom.
    #[must_use]
    pub fn transitioned(&self, command: SelectionCommand<Id>, visible_order: &[Id]) -> Self {
        let mut next = self.clone();
        match command {
            SelectionCommand::Clear => next = Self::default(),
            SelectionCommand::Replace(target) => {
                next.selected.clear();
                next.selected.insert(target);
                next.anchor = Some(target);
                next.focused = Some(target);
            }
            SelectionCommand::Toggle(target) => {
                if !next.selected.remove(&target) {
                    next.selected.insert(target);
                }
                // Platform convention (Explorer, Finder): a Ctrl+click re-anchors
                // whether it selected or deselected, so the next Shift+click
                // ranges from the item the user just touched.
                next.anchor = Some(target);
                next.focused = Some(target);
            }
            SelectionCommand::ExtendTo { target, additive } => {
                let anchor = next.anchor.or(next.focused).unwrap_or(target);
                let anchor_index = visible_order.iter().position(|entry| *entry == anchor);
                let target_index = visible_order.iter().position(|entry| *entry == target);
                match (anchor_index, target_index) {
                    (Some(anchor_index), Some(target_index)) => {
                        if !additive {
                            next.selected.clear();
                        }
                        let start = anchor_index.min(target_index);
                        let end = anchor_index.max(target_index);
                        next.selected
                            .extend(visible_order[start..=end].iter().copied());
                        next.anchor = Some(anchor);
                        next.focused = Some(target);
                    }
                    _ => {
                        if !additive {
                            next.selected.clear();
                        }
                        next.selected.insert(target);
                        next.anchor = Some(target);
                        next.focused = Some(target);
                    }
                }
            }
            SelectionCommand::SelectAll => {
                next.selected = visible_order.iter().copied().collect();
                next.anchor = visible_order.first().copied();
                next.focused = visible_order.last().copied();
            }
            SelectionCommand::FocusOnly(target) => next.focused = Some(target),
            SelectionCommand::ContextTarget(target) => {
                if !next.selected.contains(&target) {
                    next.selected.clear();
                    next.selected.insert(target);
                    next.anchor = Some(target);
                }
                next.focused = Some(target);
            }
            SelectionCommand::SetTo(entries) => {
                next.selected = entries.iter().copied().collect();
                // Anchor/focus track the rectangle's extent so a Shift+click
                // after a marquee extends from its first row, matching
                // SelectAll's shape.
                if let (Some(first), Some(last)) = (entries.first(), entries.last()) {
                    next.anchor = Some(*first);
                    next.focused = Some(*last);
                }
            }
        }
        next
    }

    /// The selection with ids that no longer exist pruned out — run it after
    /// the model changes (a delete lands, a refresh drops rows), or ghost ids
    /// linger in `selected` and resurface through additive extends.
    ///
    /// `exists` is existence, deliberately NOT visibility: prune against the
    /// full model, never against a filter's visible order — an item hidden by
    /// a filter is still real and stays selected through it.
    #[must_use]
    pub fn retained(&self, exists: impl Fn(&Id) -> bool) -> Self {
        Self {
            selected: self
                .selected
                .iter()
                .filter(|id| exists(id))
                .copied()
                .collect(),
            anchor: self.anchor.filter(|id| exists(id)),
            focused: self.focused.filter(|id| exists(id)),
        }
    }

    /// Moves keyboard focus by visible order and optionally extends from the
    /// stable anchor — arrow keys, and Shift+arrows growing a range.
    #[must_use]
    pub fn moved_focus(&self, visible_order: &[Id], delta: isize, extend: bool) -> Self {
        if visible_order.is_empty() {
            return self.clone();
        }
        let current = self.focused.and_then(|entry| {
            visible_order
                .iter()
                .position(|candidate| *candidate == entry)
        });
        let destination = current.map_or_else(
            || {
                if delta < 0 {
                    visible_order.len() - 1
                } else {
                    0
                }
            },
            |current| {
                current
                    .saturating_add_signed(delta)
                    .min(visible_order.len().saturating_sub(1))
            },
        );
        let target = visible_order[destination];
        if extend {
            self.transitioned(
                SelectionCommand::ExtendTo {
                    target,
                    additive: false,
                },
                visible_order,
            )
        } else {
            self.transitioned(SelectionCommand::Replace(target), visible_order)
        }
    }
}

#[cfg(all(test, feature = "egui"))]
#[path = "tests.rs"]
mod tests;
