//! What of `host` is drawn with egui, for apps written to egui itself.
use super::*;
use egui::{Id, Pos2, Response};

/// Whether the page is narrow: the content is under [`NARROW`] points wide.
pub fn narrow(ctx: &egui::Context) -> bool {
    ctx.content_rect().width() < NARROW
}

/// Whether the page should drop its titlebar: narrow, on a host that has
/// chrome of its own — or asked for by the harness ([`set_compact`]). The
/// band then carries the app's mark and name.
pub fn compact(ctx: &egui::Context) -> bool {
    forced_compact() || (narrow(ctx) && host_chrome())
}

/// The one thing peeked at, across frames: which response, and where the
/// finger was. Cleared by the next press that lands elsewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Peeked {
    pub(super) id: Id,
    pub(super) at: Pos2,
}

pub(super) fn key() -> Id {
    Id::new("kit-host-peeked")
}

pub(super) fn peeked(ctx: &egui::Context) -> Option<Peeked> {
    ctx.data(|d| d.get_temp(key()))
}

/// Mark `id` as peeked at `at` (what a long touch does through [`peek`]).
/// Public for a test, and for an app that has its own hold gesture.
pub fn latch(ctx: &egui::Context, id: Id, at: Pos2) {
    ctx.data_mut(|d| d.insert_temp(key(), Peeked { id, at }));
}

/// The hover a finger can make: true while the pointer rests on `resp`, and
/// once a touch has been held on it, until the next press lands elsewhere.
/// Call it where `hovered()` would be read for a layer of detail.
pub fn peek(resp: &Response) -> bool {
    peek_at(resp).is_some()
}

/// Where the peek is: the pointer's position while it hovers `resp`, or
/// the point a held finger latched. None when nothing peeks.
pub fn peek_at(resp: &Response) -> Option<Pos2> {
    let ctx = &resp.ctx;
    if resp.long_touched() {
        let at = resp
            .interact_pointer_pos()
            .unwrap_or_else(|| resp.rect.center());
        latch(ctx, resp.id, at);
        return Some(at);
    }
    if let Some(at) = resp.hover_pos() {
        return Some(at);
    }
    let held = peeked(ctx).filter(|p| p.id == resp.id)?;
    // a press anywhere but on this thing ends its peek
    let pressed_elsewhere = ctx.input(|i| {
        i.pointer.any_pressed()
            && !i
                .pointer
                .interact_pos()
                .is_some_and(|p| resp.rect.contains(p))
    });
    if pressed_elsewhere {
        ctx.data_mut(|d| d.remove::<Peeked>(key()));
        return None;
    }
    Some(held.at)
}
