//! The keyboard while a list, a menu or a box is open over the page: Tab goes
//! round what is in it, Escape puts it away and nothing else, and what had the
//! keyboard when it opened gets it back.
//!
//! egui moves the focus before anything is drawn, from any part to the next one,
//! and drops it on Escape. So the keys are taken out of the input while
//! something is open, and handed to that.
use egui::{Context, Event, Id, Key, Modifiers, RawInput, ViewportId, ViewportIdMap};

/// What was pressed for the one that is open. A late frame may hear of several.
#[derive(Default)]
struct Pressed {
    /// Which way each step went: true is back.
    steps: Vec<bool>,
    escape: bool,
}

#[derive(Default)]
struct Window {
    /// The one that was drawn last, which is the one in front.
    open: Option<Taker>,
    drawn: Option<Taker>,
    pressed: Pressed,
    /// The part that a step led to, until it was drawn again.
    came: Option<Id>,
}

#[derive(Clone, Copy, PartialEq)]
struct Taker {
    id: Id,
    /// The arrows walk it as well.
    arrows: bool,
}

#[derive(Default)]
struct Keys(ViewportIdMap<Window>);
impl Keys {
    fn window(&mut self, id: ViewportId) -> &mut Window {
        self.0.entry(id).or_default()
    }
}
impl egui::Plugin for Keys {
    fn debug_name(&self) -> &'static str {
        "axui open list"
    }
    fn input_hook(&mut self, input: &mut RawInput) {
        let Some(window) = self.0.get_mut(&input.viewport_id) else {
            return;
        };
        let Some(open) = window.open else { return };
        input.events.retain(|event| {
            let Event::Key {
                key,
                pressed,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            let plain = *modifiers == Modifiers::NONE;
            let back = match key {
                Key::Escape if plain => {
                    window.pressed.escape |= pressed;
                    return false;
                }
                Key::Tab if plain => false,
                Key::Tab if modifiers.shift_only() => true,
                Key::ArrowDown if plain && open.arrows => false,
                Key::ArrowUp if plain && open.arrows => true,
                _ => return true,
            };
            if *pressed {
                window.pressed.steps.push(back);
            }
            false
        });
    }
    fn on_end_pass(&mut self, ctx: &Context) {
        let window = self.window(ctx.viewport_id());
        window.open = window.drawn.take();
        window.pressed = Pressed::default();
    }
}

/// How the keys walk what is open.
#[derive(Clone, Copy)]
pub(crate) struct Walk {
    /// The arrows walk it as well as Tab.
    pub arrows: bool,
    /// Its first part has the keyboard from the start, if that opened it.
    pub enters: bool,
}

/// Something that opens over the page, by the id of its popup.
pub(crate) struct Kept {
    ctx: Context,
    id: Id,
    was_open: bool,
}
impl Kept {
    /// To be called before the popup is shown, which opens now if it is `opened`.
    pub fn new(ctx: &Context, id: Id, opened: bool) -> Self {
        let was_open = egui::Popup::is_id_open(ctx, id);
        if opened && !was_open {
            let focused = ctx.memory(egui::Memory::focused);
            ctx.data_mut(|data| data.insert_temp(id.with("from"), focused));
            if let Some(focused) = focused {
                ctx.memory_mut(|memory| memory.surrender_focus(focused));
            }
        }
        Self {
            ctx: ctx.clone(),
            id,
            was_open,
        }
    }
    /// To be called once the popup was shown. Gives the keyboard back if it was
    /// put away, unless that was by a press beside it: that means another part.
    pub fn leave(&self, chosen: bool) {
        let open = egui::Popup::is_id_open(&self.ctx, self.id);
        if !self.was_open || open || by_pointer(&self.ctx) && !chosen {
            return;
        }
        let from = self.id.with("from");
        let held: Option<Option<Id>> = self.ctx.data(|data| data.get_temp(from));
        if let Some(held) = held.flatten() {
            self.ctx.memory_mut(|memory| memory.request_focus(held));
        }
    }
}

/// Draws what is in the popup `id` and walks it. Answers whether Escape was
/// pressed, which means this one.
pub(crate) fn walked(
    ui: &mut egui::Ui,
    id: Id,
    walk: Walk,
    draw: impl FnOnce(&mut egui::Ui),
) -> bool {
    let ctx = ui.ctx().clone();
    ctx.add_plugin(Keys::default());
    let window = ctx.viewport_id();
    // Before what is in it, so that a menu that opens from there is in front.
    let pressed = ctx.with_plugin(|keys: &mut Keys| {
        let window = keys.window(window);
        window.drawn = Some(Taker {
            id,
            arrows: walk.arrows,
        });
        let mine = window.open.is_some_and(|open| open.id == id);
        mine.then(|| std::mem::take(&mut window.pressed))
    });
    let pressed = pressed.flatten().unwrap_or_default();
    let seen = id.with("seen");
    let pass = ctx.cumulative_pass_nr();
    let last = ctx.data(|data| data.get_temp::<u64>(seen));
    ctx.data_mut(|data| data.insert_temp(seen, pass));
    let enters = id.with("enters");
    if last.is_none_or(|last| last + 1 < pass) {
        let keyed = walk.enters && !by_pointer(&ctx);
        ctx.data_mut(|data| data.insert_temp(enters, keyed));
    }
    draw(ui);
    if pressed.escape {
        return true;
    }
    // There are none on the first pass, in which egui measures the box.
    let stops = stops(ui);
    if stops.is_empty() {
        return false;
    }
    let focused = ctx.memory(egui::Memory::focused);
    let mut at = stops.iter().position(|stop| Some(*stop) == focused);
    if ctx.data_mut(|data| data.remove_temp(enters)) == Some(true) {
        at = Some(0);
    }
    for back in pressed.steps {
        at = Some(match (at, back) {
            (None, false) => 0,
            (None, true) => stops.len() - 1,
            (Some(at), false) => (at + 1) % stops.len(),
            (Some(at), true) => (at + stops.len() - 1) % stops.len(),
        });
    }
    let to = at.map(|at| stops[at]).filter(|to| Some(*to) != focused);
    if let Some(to) = to {
        ctx.memory_mut(|memory| memory.request_focus(to));
        ctx.with_plugin(|keys: &mut Keys| keys.window(window).came = Some(to));
        ctx.request_repaint();
    }
    false
}

/// Scrolls to a row that the keys just led to.
pub(crate) fn in_sight(row: &egui::Response) {
    let window = row.ctx.viewport_id();
    let came = row.ctx.with_plugin(|keys: &mut Keys| {
        let came = &mut keys.window(window).came;
        came.take_if(|came| *came == row.id).is_some()
    });
    if came == Some(true) {
        row.scroll_to_me(None);
    }
}

fn by_pointer(ctx: &Context) -> bool {
    ctx.input(|i| i.pointer.any_click() || i.pointer.is_decidedly_dragging())
}

/// The parts of the layer that Tab can come to, in the order they were drawn.
/// The box they are in is none, though egui lets it be moved and clicked.
fn stops(ui: &egui::Ui) -> Vec<Id> {
    let layer = ui.layer_id();
    let around = layer.id.with("move");
    ui.ctx().viewport(|view| {
        let parts = view.this_pass.widgets.get_layer(layer);
        let stops =
            parts.filter(|part| part.enabled && part.sense.is_focusable() && part.id != around);
        stops.map(|part| part.id).collect()
    })
}
