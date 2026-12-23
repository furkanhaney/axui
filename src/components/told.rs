//! What a part tells assistive technology beyond egui's own `WidgetInfo`,
//! which has no words for these. Call them after the part has its name.
#[cfg(feature = "accesskit")]
use egui::accesskit::{Node, Role};
#[cfg(feature = "app")]
use egui::Rect;
use egui::{Id, Response};

#[cfg(feature = "accesskit")]
fn tell(ctx: &egui::Context, id: Id, say: impl FnOnce(&mut Node)) {
    ctx.accesskit_node_builder(id, say);
}

/// The tip of a control as its description, unless it only repeats the name.
/// The control may still get its name after this: see [`named`].
pub(crate) fn describe_control(resp: &Response, words: &str) {
    #[cfg(feature = "accesskit")]
    if resp.sense.is_focusable() && !words.is_empty() {
        tell(&resp.ctx, resp.id, |node| describe_node(node, words));
        return;
    }
    describe(&resp.ctx, resp.id, words);
}
/// To be called by what names a control: its tip may have come first.
pub(crate) fn named(resp: &Response) {
    #[cfg(feature = "accesskit")]
    tell(&resp.ctx, resp.id, |node| {
        if node.label().is_some() && node.label() == node.description() {
            node.clear_description();
        }
    });
    #[cfg(not(feature = "accesskit"))]
    let _ = resp;
}
#[cfg(feature = "accesskit")]
fn describe_node(node: &mut Node, words: &str) {
    let repeats = node.label() == Some(words) || node.value() == Some(words);
    if !repeats && node.description().is_none() {
        node.set_description(words);
    }
}

/// Whether a part has said anything yet. Asking for its node would make one.
#[cfg(feature = "accesskit")]
fn is_told(ctx: &egui::Context, id: Id) -> bool {
    ctx.viewport(|v| {
        let state = v.this_pass.accesskit_state.as_ref();
        let node = state.and_then(|state| state.nodes.get(&id));
        node.is_some_and(|node| node.label().or(node.value()).is_some_and(|s| !s.is_empty()))
    })
}

/// A part's tip as its description, unless it only repeats the name.
pub(crate) fn describe(ctx: &egui::Context, id: Id, words: &str) {
    #[cfg(feature = "accesskit")]
    if !words.is_empty() && is_told(ctx, id) {
        tell(ctx, id, |node| describe_node(node, words));
    }
    #[cfg(not(feature = "accesskit"))]
    let _ = (ctx, id, words);
}

/// How many parts the layer has yet, for [`describe_one`].
#[cfg(feature = "app")]
pub(crate) fn so_far(ui: &egui::Ui) -> usize {
    let layer = ui.layer_id();
    ui.ctx()
        .viewport(|v| v.this_pass.widgets.get_layer(layer).count())
}

/// The room the parts after the first `met` take together.
#[cfg(feature = "app")]
pub(crate) fn room_since(ui: &egui::Ui, met: usize) -> Rect {
    let layer = ui.layer_id();
    ui.ctx().viewport(|v| {
        let parts = v.this_pass.widgets.get_layer(layer).skip(met);
        parts.fold(Rect::NOTHING, |all, part| all.union(part.rect))
    })
}

/// Describes the part drawn after the first `met`, when it is the only one: of
/// several, none is what the tip is about.
#[cfg(feature = "app")]
pub(crate) fn describe_one(ui: &egui::Ui, met: usize, words: &str) {
    let ids = spoken(ui, met, |_| true);
    if let [only] = ids[..] {
        describe(ui.ctx(), only, words);
    }
}

/// Describes the last part put at exactly `rect`.
#[cfg(feature = "app")]
pub(crate) fn describe_at(ui: &egui::Ui, rect: Rect, words: &str) {
    let there = |at: Rect| at.min.distance(rect.min) < 0.5 && at.max.distance(rect.max) < 0.5;
    if let Some(&last) = spoken(ui, 0, there).last() {
        describe(ui.ctx(), last, words);
    }
}

#[cfg(feature = "app")]
fn spoken(ui: &egui::Ui, met: usize, at: impl Fn(Rect) -> bool) -> Vec<Id> {
    let layer = ui.layer_id();
    let ids: Vec<Id> = ui.ctx().viewport(|v| {
        let parts = v.this_pass.widgets.get_layer(layer).skip(met);
        parts.filter(|p| at(p.rect)).map(|p| p.id).collect()
    });
    #[cfg(feature = "accesskit")]
    return ids
        .into_iter()
        .filter(|&id| is_told(ui.ctx(), id))
        .collect();
    #[cfg(not(feature = "accesskit"))]
    ids
}

/// What a value is in words, such as "Fast" for the third stop of a slider.
pub(crate) fn a11y_value(resp: &Response, words: &str) {
    #[cfg(feature = "accesskit")]
    tell(&resp.ctx, resp.id, |node| node.set_value(words));
    #[cfg(not(feature = "accesskit"))]
    let _ = (resp, words);
}

/// A part that opens a list or a panel of its own, and whether that is open. It
/// is not on or off.
pub(crate) fn a11y_opens(resp: &Response, open: bool) {
    #[cfg(feature = "accesskit")]
    tell(&resp.ctx, resp.id, |node| {
        node.clear_toggled();
        node.set_expanded(open);
    });
    #[cfg(not(feature = "accesskit"))]
    let _ = (resp, open);
}

/// How far something has come.
pub(crate) fn a11y_progress(resp: &Response, now: f64, full: f64) {
    #[cfg(feature = "accesskit")]
    tell(&resp.ctx, resp.id, |node| {
        node.set_min_numeric_value(0.);
        node.set_max_numeric_value(full);
        node.set_numeric_value(now);
    });
    #[cfg(not(feature = "accesskit"))]
    let _ = (resp, now, full);
}

/// The edge of a panel, which is dragged.
pub(crate) fn a11y_splitter(resp: &Response) {
    #[cfg(feature = "accesskit")]
    tell(&resp.ctx, resp.id, |node| node.set_role(Role::Splitter));
    #[cfg(not(feature = "accesskit"))]
    let _ = resp;
}

/// A text of many lines, to type in or to read.
#[cfg(feature = "app")]
pub(crate) fn a11y_lines(resp: &Response) {
    #[cfg(feature = "accesskit")]
    tell(&resp.ctx, resp.id, |node| {
        node.set_role(Role::MultilineTextInput)
    });
    #[cfg(not(feature = "accesskit"))]
    let _ = resp;
}

/// A value that is not pressed. A change to it is read out in its turn.
#[cfg(feature = "app")]
pub(crate) fn a11y_status(resp: &Response) {
    #[cfg(feature = "accesskit")]
    tell(&resp.ctx, resp.id, |node| {
        node.set_role(Role::Status);
        node.set_live(egui::accesskit::Live::Polite);
    });
    #[cfg(not(feature = "accesskit"))]
    let _ = resp;
}
