//! What the host gives the page, and the family's one answer to each.
//!
//! A Rasat app is one crate on every host: the desktop, a browser tab, a
//! phone. Owner, 2026-09-09, with Melody on the Pixel: "not a web rewrite …
//! don't invent a separate mobile Melody; take this actual interface and
//! start cutting until the phone form becomes obvious" — and every cut is
//! the kit's, so the next app inherits it instead of finding it again. Three
//! questions a host answers, asked here so each app answers them alike:
//!
//! - **Is the page narrow?** Under [`NARROW`] points of content width (a
//!   phone either way up, a half screen on the desk) a rail folds into the
//!   band, a transport takes two rows, a bar of tiles wraps into rows. The
//!   app decides what folds; the width class is one, [`narrow`].
//! - **Does the host own the chrome?** A tab has the browser's bar and its
//!   back; a phone has the system's. There the kit titlebar is a second
//!   chrome, and a narrow page drops it — the band carries the mark and the
//!   name ([`compact`]). The desktop keeps its titlebar at any width: it is
//!   the window's only handle.
//! - **Is there a hover?** The family keeps the numbers one hover deeper
//!   (layered semantics); a finger has no hover. [`peek`] is the one gesture
//!   for both: the pointer resting on a thing, or a finger held on it
//!   (egui's long touch), which then stays peeked until the next touch
//!   lands elsewhere. What a hover would show, a hold shows; a tap still
//!   does what a click does.

use egui::{Id, Pos2, Response};

/// The content width, in points, under which a page is narrow.
///
/// Melody's transport was the measure: the clock, five buttons, like and
/// dislike, the views and the gear need about a thousand points in one row.
/// A phone lands well under this either way up; a maximized desktop window
/// well over; a half screen on a laptop under, which is meant.
pub const NARROW: f32 = 1150.0;

/// Whether the page is narrow: the content is under [`NARROW`] points wide.
pub fn narrow(ctx: &egui::Context) -> bool {
    ctx.content_rect().width() < NARROW
}

/// Whether the host draws chrome of its own around the page — a browser's
/// bar and back, a phone's system bar — so the kit titlebar would be a
/// second one.
pub fn host_chrome() -> bool {
    cfg!(any(target_arch = "wasm32", target_os = "android"))
}

/// Whether the page should drop its titlebar: narrow, on a host that has
/// chrome of its own — or asked for by the harness ([`set_compact`]). The
/// band then carries the app's mark and name.
pub fn compact(ctx: &egui::Context) -> bool {
    forced_compact() || (narrow(ctx) && host_chrome())
}

thread_local! {
    /// The harness override, per thread — see [`set_compact`].
    static FORCED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Make [`compact`] answer `on` on THIS thread whatever the target is:
/// `RASAT_HOST=compact`, read by `app::Harness::parse` with the other `RASAT_*`
/// variables. Parsing the harness sets it either way, so reading a harness without
/// the variable is what CLEARS it — one read of the environment, one answer.
///
/// [`host_chrome`] is a `cfg!` — true on wasm32 and Android, false on the desk — so a
/// desk binary run at `RASAT_SIZE=420x760` draws DESK chrome at phone width, and the
/// family's phone screenshots have never shown the phone surface at all (the launcher's
/// phone list among them). Compiling each app to wasm to photograph it is not a sweep.
///
/// A harness seam, not a user setting: nothing in the fleet's prefs reaches it and no
/// menu row toggles it. It is per THREAD because the thread that reads the harness is
/// the thread that then runs the frames — `run` parses before it hands the loop to
/// eframe, the web runner and `run_android` parse inside their creation closure — and a
/// thread-local costs a test no isolation it would otherwise have had.
pub fn set_compact(on: bool) {
    FORCED.with(|forced| forced.set(on));
}

/// Whether [`set_compact`] turned the override on for this thread.
#[must_use]
pub fn forced_compact() -> bool {
    FORCED.with(std::cell::Cell::get)
}

/// The one thing peeked at, across frames: which response, and where the
/// finger was. Cleared by the next press that lands elsewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Peeked {
    id: Id,
    at: Pos2,
}

fn key() -> Id {
    Id::new("kit-host-peeked")
}

fn peeked(ctx: &egui::Context) -> Option<Peeked> {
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

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
