//! Exact UTF-8 editing. The renderer supplies byte offsets; this model owns edits.
use crate::text::unicode::{graphemes, is_boundary, word_segments};
use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Snapshot {
    text: String,
    caret: usize,
    anchor: usize,
}

/// Empties `text` and overwrites what it held, so that a secret is not left in
/// freed memory.
pub(crate) fn wipe(text: &mut String) {
    let mut bytes = std::mem::take(text).into_bytes();
    bytes.fill(0);
    std::hint::black_box(&bytes);
}

/// A document with grapheme-aligned selection and bounded undo/redo history.
/// No GUI, clipboard, filesystem, locale or normalization side effects.
#[derive(Clone, Debug)]
pub struct Document {
    state: Snapshot,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    preedit: Option<String>,
}

impl Document {
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            state: Snapshot {
                text: text.into(),
                caret: 0,
                anchor: 0,
            },
            undo: Vec::new(),
            redo: Vec::new(),
            preedit: None,
        }
    }
    /// Overwrites every copy of the text and drops the history. The selection
    /// stays, for [`Document::remember`].
    pub(crate) fn forget(&mut self) {
        for snapshot in self.undo.iter_mut().chain(&mut self.redo) {
            wipe(&mut snapshot.text);
        }
        self.undo.clear();
        self.redo.clear();
        wipe(&mut self.state.text);
    }
    /// Takes the text up again after [`Document::forget`].
    pub(crate) fn remember(&mut self, text: &str) {
        let (caret, anchor) = (self.state.caret, self.state.anchor);
        self.state.text = text.to_owned();
        self.set_caret(anchor, false);
        self.set_caret(caret, true);
    }
    pub fn text(&self) -> &str {
        &self.state.text
    }
    pub fn anchor(&self) -> usize {
        self.state.anchor
    }
    pub fn caret(&self) -> usize {
        self.state.caret
    }
    pub fn selection(&self) -> Range<usize> {
        self.state.caret.min(self.state.anchor)..self.state.caret.max(self.state.anchor)
    }
    pub fn selected_text(&self) -> &str {
        &self.text()[self.selection()]
    }
    /// Snap a renderer's hit to the nearest extended-grapheme boundary.
    pub fn set_caret(&mut self, byte: usize, extend: bool) {
        let byte = byte.min(self.text().len());
        let snapped = graphemes(self.text())
            .find(|r| r.start < byte && byte < r.end)
            .map_or(byte, |r| {
                if byte - r.start < r.end - byte {
                    r.start
                } else {
                    r.end
                }
            });
        self.state.caret = snapped;
        if !extend {
            self.state.anchor = snapped;
        }
    }
    pub fn select_all(&mut self) {
        self.state.anchor = 0;
        self.state.caret = self.text().len();
    }
    /// Logical previous/next grapheme. Visual navigation belongs to Layout.
    pub fn move_grapheme(&mut self, forward: bool, extend: bool) {
        let range = self.selection();
        if !extend && !range.is_empty() {
            self.set_caret(if forward { range.end } else { range.start }, false);
        } else {
            let next = if forward {
                graphemes(self.text())
                    .find(|r| r.end > self.caret())
                    .map_or(self.text().len(), |r| r.end)
            } else {
                graphemes(self.text())
                    .rev()
                    .find(|r| r.start < self.caret())
                    .map_or(0, |r| r.start)
            };
            self.set_caret(next, extend);
        }
    }
    /// Logical word navigation using the platform's Unicode word boundaries.
    pub fn move_word(&mut self, forward: bool, extend: bool) {
        let caret = self.caret();
        let next = {
            let mut words =
                word_segments(self.text()).filter(|r| !self.text()[r.clone()].trim().is_empty());
            if forward {
                words
                    .find(|r| r.end > caret)
                    .map_or(self.text().len(), |r| r.end)
            } else {
                words
                    .take_while(|r| r.start < caret)
                    .last()
                    .map_or(0, |r| r.start)
            }
        };
        self.set_caret(next, extend);
    }
    pub fn delete_word(&mut self, forward: bool) {
        let before = self.state.clone();
        if self.selection().is_empty() {
            self.move_word(forward, true);
        }
        if self.selection().is_empty() {
            return;
        }
        self.insert("");
        *self.undo.last_mut().expect("insert recorded the edit") = before;
    }
    /// Move through visual layout while retaining logical, grapheme-aligned selection.
    pub fn navigate(
        &mut self,
        layout: &mut crate::text::unicode::Layout,
        system: &mut crate::text::unicode::TextSystem,
        motion: crate::text::unicode::Motion,
        extend: bool,
    ) {
        use crate::text::unicode::Motion;
        let range = self.selection();
        if !extend && !range.is_empty() && matches!(motion, Motion::Left | Motion::Right) {
            let a = layout.caret_rect(range.start);
            let b = layout.caret_rect(range.end);
            let start_first = match (a, b) {
                (Some(a), Some(b)) => (a[1], a[0]) <= (b[1], b[0]),
                _ => true,
            };
            let start = start_first == (motion == Motion::Left);
            self.set_caret(if start { range.start } else { range.end }, false);
        } else {
            let byte = layout.move_caret(system, self.caret(), motion);
            self.set_caret(byte, extend);
        }
    }
    pub fn select_word(&mut self, byte: usize) {
        let r = word_segments(self.text()).find(|r| r.contains(&byte));
        if let Some(r) = r {
            self.set_caret(r.start, false);
            self.set_caret(r.end, true);
        }
    }
    /// Replace the selection verbatim. An inserted combining mark can merge clusters;
    /// the resulting caret is advanced to the next complete boundary.
    pub fn insert(&mut self, text: &str) {
        let range = self.selection();
        if text.is_empty() && range.is_empty() {
            return;
        }
        self.record();
        self.state.text.replace_range(range.clone(), text);
        let pos = range.start + text.len();
        let pos = if is_boundary(self.text(), pos) {
            pos
        } else {
            graphemes(self.text())
                .find(|r| r.end >= pos)
                .map_or(self.text().len(), |r| r.end)
        };
        self.state.caret = pos;
        self.state.anchor = pos;
    }
    /// Has other words, as one step that can be undone.
    #[cfg_attr(
        not(feature = "own-backend"),
        allow(dead_code, reason = "the desktop's toolkit has its own documents")
    )]
    pub(crate) fn become_words(&mut self, words: &str) {
        self.record();
        words.clone_into(&mut self.state.text);
        self.set_caret(self.state.caret, false);
    }
    pub fn delete(&mut self, forward: bool) {
        let before = self.state.clone();
        if self.selection().is_empty() {
            self.move_grapheme(forward, true);
        }
        if self.selection().is_empty() {
            return;
        }
        self.insert("");
        // The temporary selection used to delete a cluster is not the user's
        // pre-edit selection. Undo restores the actual pre-key state.
        *self.undo.last_mut().expect("insert recorded the edit") = before;
    }
    /// Remove one leading tab or four spaces from the active source line.
    /// Matches the source field's existing Shift-Tab policy, as one undoable edit.
    pub fn unindent(&mut self) {
        let range = self.selection();
        let mut next = self.state.clone();
        next.text.replace_range(range.clone(), "");
        let caret = range.start;
        let line = next.text[..caret]
            .char_indices()
            .rev()
            .find(|(_, c)| {
                matches!(
                    c,
                    '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
                )
            })
            .map_or(0, |(byte, c)| byte + c.len_utf8());
        let tail = &next.text[line..];
        let remove = if tail.starts_with('\t') {
            1
        } else if tail.starts_with("    ") {
            4
        } else {
            0
        };
        let remove = if is_boundary(&next.text, line + remove) {
            remove
        } else {
            0
        };
        next.text.replace_range(line..line + remove, "");
        next.caret = caret.saturating_sub(remove).max(line);
        next.anchor = next.caret;
        if next == self.state {
            return;
        }
        self.record();
        self.state = next;
        self.set_caret(self.caret(), false);
    }
    pub fn undo(&mut self) -> bool {
        if let Some(previous) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.state, previous));
            true
        } else {
            false
        }
    }
    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.state, next));
            true
        } else {
            false
        }
    }
    /// Composition is provisional. Persistence and clipboard keep seeing committed text.
    pub fn set_preedit(&mut self, text: &str) {
        self.preedit = Some(text.into());
    }
    pub fn composing(&self) -> bool {
        self.preedit.is_some()
    }
    pub fn cancel_preedit(&mut self) {
        self.preedit = None;
    }
    pub fn commit_preedit(&mut self, text: &str) {
        self.preedit = None;
        self.insert(text);
    }
    pub fn display_text(&self) -> String {
        let mut text = self.state.text.clone();
        if let Some(preedit) = &self.preedit {
            text.replace_range(self.selection(), preedit);
        }
        text
    }
    pub fn display_caret(&self) -> usize {
        self.preedit
            .as_ref()
            .map_or(self.caret(), |s| self.selection().start + s.len())
    }
    fn record(&mut self) {
        self.redo.clear();
        // Bound snapshots by both count and text bytes; the current document is retained.
        self.undo.push(self.state.clone());
        while self.undo.len() > 100
            || (self.undo.len() > 1
                && self.undo.iter().map(|s| s.text.len()).sum::<usize>() > 8 * 1024 * 1024)
        {
            self.undo.remove(0);
        }
    }
}
