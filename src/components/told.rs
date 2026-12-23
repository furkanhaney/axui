//! What a part tells assistive technology beyond egui's own `WidgetInfo`,
//! which has no words for these. Call them after the part has its name.
#[cfg(feature = "accesskit")]
use egui::accesskit::{Node, Role};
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

/// How many parts the layer has yet.
pub(crate) fn so_far(ui: &egui::Ui) -> usize {
    let layer = ui.layer_id();
    ui.ctx()
        .viewport(|v| v.this_pass.widgets.get_layer(layer).count())
}

/// The room the parts after the first `met` take together.
#[cfg(feature = "app")]
fn room_since(ui: &egui::Ui, met: usize) -> egui::Rect {
    let layer = ui.layer_id();
    ui.ctx().viewport(|v| {
        let parts = v.this_pass.widgets.get_layer(layer).skip(met);
        parts.fold(egui::Rect::NOTHING, |all, part| all.union(part.rect))
    })
}

/// Draws what a tip is about, and says the tip of it: of the one part drawn, or
/// of a group around them where there are several. Answers their room, and an id
/// for the tip.
#[cfg(feature = "app")]
pub(crate) fn about(
    ui: &mut egui::Ui,
    words: &str,
    draw: impl FnOnce(&mut egui::Ui),
) -> (egui::Rect, Id) {
    let met = so_far(ui);
    let wraps = ui.layout().main_wrap();
    let held = held_by(ui);
    let (rect, own) = if wraps {
        // Its parts go on to the next line by themselves, which they would not
        // do in a part of their own.
        draw(ui);
        (room_since(ui, met), ui.unique_id().with(("tip", met)))
    } else {
        let shown = ui.scope(|ui| draw(ui)).response;
        (shown.rect, shown.id)
    };
    let ids = spoken(ui, met, |_| true);
    let mut ids = ids.into_iter().filter(|&id| id != own);
    match (ids.next(), ids.next()) {
        (Some(only), None) => describe(ui.ctx(), only, words),
        (Some(_), Some(_)) => {
            if wraps {
                gather(ui, held, own);
            }
            group(ui, own, words);
            enclose(ui, own, rect);
        }
        _ => {}
    }
    (rect, own)
}

#[cfg(feature = "app")]
fn group(ui: &egui::Ui, own: Id, words: &str) {
    #[cfg(feature = "accesskit")]
    tell(ui.ctx(), own, |node| {
        node.set_role(Role::Group);
        node.set_description(words);
    });
    #[cfg(not(feature = "accesskit"))]
    let _ = (ui, own, words);
}

/// How many parts `ui` is told to hold yet.
#[cfg(feature = "app")]
fn held_by(ui: &egui::Ui) -> usize {
    #[cfg(feature = "accesskit")]
    return ui.ctx().viewport(|v| {
        let state = v.this_pass.accesskit_state.as_ref();
        let node = state.and_then(|state| state.nodes.get(&ui.unique_id()));
        node.map_or(0, |node| node.children().len())
    });
    #[cfg(not(feature = "accesskit"))]
    {
        let _ = ui;
        0
    }
}

/// Has the new part `own` hold what `ui` holds past the first `before`, in their
/// place. egui takes what holds a part from where that is drawn.
#[cfg(feature = "app")]
fn gather(ui: &egui::Ui, before: usize, own: Id) {
    #[cfg(feature = "accesskit")]
    {
        let (ctx, around) = (ui.ctx(), ui.unique_id());
        let node_id = egui::accesskit::NodeId(own.value());
        let mut within = Vec::new();
        tell(ctx, around, |node| {
            let mut all = node.children().to_vec();
            within = all.split_off(before.min(all.len()));
            all.push(node_id);
            node.set_children(all);
        });
        tell(ctx, own, |node| node.set_children(within));
        // Being new, it was also put in the window itself.
        tell(ctx, egui::accesskit_root_id(), |node| {
            let held = node.children().iter().copied();
            let others: Vec<_> = held.filter(|&child| child != node_id).collect();
            node.set_children(others);
        });
    }
    #[cfg(not(feature = "accesskit"))]
    let _ = (ui, before, own);
}
/// Says where a part is that was told of before it was laid out.
fn enclose(ui: &egui::Ui, id: Id, rect: egui::Rect) {
    #[cfg(feature = "accesskit")]
    tell(ui.ctx(), id, |node| {
        node.set_bounds(egui::accesskit::Rect {
            x0: rect.min.x.into(),
            y0: rect.min.y.into(),
            x1: rect.max.x.into(),
            y1: rect.max.y.into(),
        });
    });
    #[cfg(not(feature = "accesskit"))]
    let _ = (ui, id, rect);
}

/// Draws words that belong together, such as a name and its value, and has them
/// heard as one text: `words`.
pub(crate) fn as_one(ui: &mut egui::Ui, words: &str, draw: impl FnOnce(&mut egui::Ui)) {
    let met = so_far(ui);
    let shown = ui.scope(|ui| {
        #[cfg(feature = "accesskit")]
        tell(ui.ctx(), ui.unique_id(), |node| {
            node.set_role(Role::Label);
            node.set_value(words);
        });
        draw(ui);
    });
    let own = shown.response.id;
    enclose(ui, own, shown.response.rect);
    #[cfg(feature = "accesskit")]
    for id in spoken(ui, met, |_| true) {
        if id != own {
            tell(ui.ctx(), id, Node::set_hidden);
        }
    }
    #[cfg(not(feature = "accesskit"))]
    let _ = (words, met);
}

/// Describes the last part put at exactly `rect`.
#[cfg(feature = "app")]
pub(crate) fn describe_at(ui: &egui::Ui, rect: egui::Rect, words: &str) {
    let there = |at: egui::Rect| at.min.distance(rect.min) < 0.5 && at.max.distance(rect.max) < 0.5;
    if let Some(&last) = spoken(ui, 0, there).last() {
        describe(ui.ctx(), last, words);
    }
}

#[cfg(any(feature = "app", feature = "accesskit"))]
fn spoken(ui: &egui::Ui, met: usize, at: impl Fn(egui::Rect) -> bool) -> Vec<Id> {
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
