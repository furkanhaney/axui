//! Keyboard ownership for the existing egui menu widgets.
use super::{Fit, Item, Menu, MenuRow};

#[derive(Clone, Default)]
pub(crate) struct Keyboard {
    pub active: bool,
    pub menu: usize,
    pub row: Option<usize>,
    pub nested: bool,
    pub open: bool,
    popup: Option<egui::Id>,
    compact: bool,
    previous_focus: Option<egui::Id>,
}

impl Keyboard {
    pub fn begin(&mut self, ctx: &egui::Context, menus: &[Menu<'_>], fit: Fit) -> Option<String> {
        self.open = false;
        // A pointer gesture takes custody without restoring yesterday's editor
        // over the widget the user just clicked.
        if self.active && ctx.input(|input| input.pointer.any_pressed()) {
            self.active = false;
            self.previous_focus = None;
            self.popup = None;
        }
        if self.active
            && (fit == Fit::Nothing
                || self.menu >= menus.len()
                || self
                    .popup
                    .is_some_and(|id| !egui::Popup::is_id_open(ctx, id)))
        {
            self.finish(ctx);
        }
        if fit == Fit::Nothing {
            return None;
        }
        if self.active && self.compact != (fit == Fit::Compact) {
            self.finish(ctx);
        }
        if take(ctx, egui::Key::F10) {
            if self.active {
                self.finish(ctx);
                return None;
            }
            self.previous_focus = ctx.memory(egui::Memory::focused);
            self.active = true;
            self.menu = 0;
            self.compact = fit == Fit::Compact;
            self.nested = fit == Fit::Chips;
            self.row = first(&menus[0].items);
            self.open = true;
        }
        if !self.active {
            return None;
        }
        if take(ctx, egui::Key::Escape) {
            self.finish(ctx);
            return None;
        }
        if self.row.is_some_and(|row| {
            menus[self.menu]
                .items
                .get(row)
                .is_none_or(|item| !enabled(item))
        }) {
            self.row = first(&menus[self.menu].items);
        }
        let down = take(ctx, egui::Key::ArrowDown);
        let up = take(ctx, egui::Key::ArrowUp);
        if down || up {
            if self.nested {
                self.row = next(&menus[self.menu].items, self.row, up);
            } else {
                self.menu = step(self.menu, menus.len(), up);
            }
        }
        let left = take(ctx, egui::Key::ArrowLeft);
        let right = take(ctx, egui::Key::ArrowRight);
        let enter = take(ctx, egui::Key::Enter) || take(ctx, egui::Key::Space);
        if fit == Fit::Compact {
            if left {
                self.nested = false;
            } else if !self.nested && (right || enter) {
                self.nested = true;
                self.row = first(&menus[self.menu].items);
                return None;
            }
        } else if left || right {
            self.menu = step(self.menu, menus.len(), left);
            self.row = first(&menus[self.menu].items);
            self.open = true;
        }
        if enter && self.nested {
            let action = self
                .row
                .and_then(|row| menus[self.menu].items.get(row))
                .and_then(|item| match item {
                    Item::Action {
                        id, enabled: true, ..
                    }
                    | Item::Toggle { id, .. }
                    | Item::Row(MenuRow { id, why: None, .. }) => Some((*id).to_owned()),
                    _ => None,
                });
            if action.is_some() {
                self.finish(ctx);
            }
            return action;
        }
        None
    }

    pub fn attached(&mut self, response: &egui::Response) {
        self.popup = Some(egui::Popup::default_response_id(response));
    }

    pub fn focus(&self, response: &egui::Response, selected: bool) {
        if self.active && selected {
            response.request_focus();
        }
    }

    pub fn finish(&mut self, ctx: &egui::Context) {
        if let Some(id) = self.popup.take() {
            egui::Popup::close_id(ctx, id);
        }
        if let Some(id) = self.previous_focus.take() {
            ctx.memory_mut(|memory| memory.request_focus(id));
        }
        self.active = false;
        self.open = false;
    }
}

fn take(ctx: &egui::Context, key: egui::Key) -> bool {
    // consume_key deliberately permits extra Shift/Alt; menu entry must not.
    ctx.input_mut(|input| {
        let pressed = input.events.iter().any(|event| matches!(event, egui::Event::Key {
            key: event_key, pressed: true, modifiers, repeat, ..
        } if *event_key == key && *modifiers == egui::Modifiers::NONE && (key != egui::Key::F10 || !repeat)));
        if pressed { input.events.retain(|event| !matches!(event, egui::Event::Key { key: event_key, modifiers, .. } if *event_key == key && *modifiers == egui::Modifiers::NONE)); }
        pressed
    })
}
fn first(items: &[Item<'_>]) -> Option<usize> {
    items.iter().position(enabled)
}
fn enabled(item: &Item<'_>) -> bool {
    matches!(
        item,
        Item::Action { enabled: true, .. }
            | Item::Toggle { .. }
            | Item::Row(MenuRow { why: None, .. })
    )
}
fn next(items: &[Item<'_>], current: Option<usize>, backwards: bool) -> Option<usize> {
    let mut index = current.unwrap_or(if backwards {
        0
    } else {
        items.len().saturating_sub(1)
    });
    for _ in items {
        index = step(index, items.len(), backwards);
        if enabled(&items[index]) {
            return Some(index);
        }
    }
    None
}
fn step(index: usize, len: usize, backwards: bool) -> usize {
    if backwards {
        (index + len - 1) % len
    } else {
        (index + 1) % len
    }
}
