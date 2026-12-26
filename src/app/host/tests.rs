//! The host's three answers, without a window: the width class at the
//! threshold, the chrome rule on this host, and a peek that a held finger
//! leaves behind until a press lands elsewhere.

use super::*;
use egui::Response;
use egui::{Pos2, Rect, Vec2};

fn input(width: f32) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 700.0))),
        ..Default::default()
    }
}

#[test]
fn a_phone_is_narrow_and_a_desk_is_not() {
    let ctx = egui::Context::default();
    let _ = ctx.run(input(800.0), |ctx| {
        assert!(narrow(ctx), "800 pt is a phone");
    });
    let _ = ctx.run(input(NARROW - 1.0), |ctx| {
        assert!(narrow(ctx), "just under the line");
    });
    let _ = ctx.run(input(NARROW), |ctx| {
        assert!(!narrow(ctx), "the line itself is not narrow");
    });
    let _ = ctx.run(input(1920.0), |ctx| assert!(!narrow(ctx), "a desk"));
}

#[test]
fn the_desktop_keeps_its_titlebar_however_narrow() {
    // this test runs on the desk (not wasm, not android): no host chrome,
    // so no page is compact, however narrow it gets
    let ctx = egui::Context::default();
    let _ = ctx.run(input(400.0), |ctx| {
        assert!(narrow(ctx));
        assert_eq!(compact(ctx), host_chrome());
        assert!(!compact(ctx));
    });
}

#[test]
fn the_harness_override_forces_compact_and_can_be_cleared_again() {
    let ctx = egui::Context::default();
    set_compact(false);
    assert!(!forced_compact());

    set_compact(true);
    assert!(
        forced_compact(),
        "the setter must retain the harness override"
    );
    let _ = ctx.run(input(1920.0), |ctx| {
        assert!(
            compact(ctx),
            "the override wins even on a wide desktop with no host chrome"
        );
    });

    set_compact(false);
    assert!(
        !forced_compact(),
        "parsing a normal harness clears the override"
    );
}

/// One frame: a button in a panel; `f` sees its response.
fn frame(ctx: &egui::Context, raw: egui::RawInput, f: impl FnOnce(&Response)) {
    let mut f = Some(f);
    let _ = ctx.run(raw, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let r = ui.add_sized(Vec2::new(120.0, 40.0), egui::Button::new("peek me"));
            if let Some(f) = f.take() {
                f(&r);
            }
        });
    });
}

#[test]
fn nothing_peeks_until_something_hovers_or_holds() {
    let ctx = egui::Context::default();
    frame(&ctx, input(800.0), |r| {
        assert!(!peek(r));
        assert_eq!(peek_at(r), None);
    });
}

#[test]
fn a_hold_stays_peeked_until_a_press_lands_elsewhere() {
    let ctx = egui::Context::default();
    let at = Pos2::new(30.0, 20.0);
    // the hold: what a long touch does through peek_at
    frame(&ctx, input(800.0), |r| {
        latch(&r.ctx, r.id, at);
        assert!(peek(r));
    });
    // the next frame, finger lifted, nothing hovering: still peeked, at the point held
    frame(&ctx, input(800.0), |r| {
        assert_eq!(peek_at(r), Some(at));
    });
    // a press far away ends it
    let mut raw = input(800.0);
    let far = Pos2::new(700.0, 600.0);
    raw.events.push(egui::Event::PointerMoved(far));
    raw.events.push(egui::Event::PointerButton {
        pos: far,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    frame(&ctx, raw, |r| {
        assert!(!peek(r), "a press elsewhere ends the peek");
    });
    frame(&ctx, input(800.0), |r| {
        assert!(!peek(r), "and it stays ended");
    });
}

#[test]
fn a_press_on_the_peeked_thing_keeps_its_peek() {
    let ctx = egui::Context::default();
    let mut on: Option<Pos2> = None;
    frame(&ctx, input(800.0), |r| {
        latch(&r.ctx, r.id, r.rect.center());
        on = Some(r.rect.center());
    });
    let on = on.expect("a rect");
    let mut raw = input(800.0);
    raw.events.push(egui::Event::PointerMoved(on));
    raw.events.push(egui::Event::PointerButton {
        pos: on,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    frame(&ctx, raw, |r| {
        assert!(peek(r), "pressing the thing itself is not elsewhere");
    });
}

/// The tests above prove `latch` and the persisted-peek mechanism work — but they call
/// `latch` by hand, never through a REAL `resp.long_touched()` frame. That leaves
/// `peek_at`'s own long-touch branch (the `if resp.long_touched() { .. }` block) provably
/// unexercised: a mutation that breaks it — never latching, or latching the wrong point —
/// would leave every other test here green, because they never drive a long touch at all.
///
/// This drives one for real: an actual finger held past egui's own long-press threshold
/// (`max_click_duration`, 0.8s by default), the same event shape `sheet_tests.rs` uses for
/// a touch tap, but held rather than released. `at` is deliberately NOT the button's centre,
/// so a mutant that always latches `rect.center()` instead of the finger's real position is
/// caught too.
#[test]
fn a_real_long_touch_latches_through_peek_ats_own_branch_not_a_manual_latch() {
    let ctx = egui::Context::default();

    // Frame 0: learn the button's rect. No touch yet.
    let mut rect = None;
    frame(&ctx, input(800.0), |r| {
        rect = Some(r.rect);
        assert!(!r.long_touched(), "nothing has touched it yet");
    });
    let rect = rect.expect("the button laid out");
    // A point inside the button but off its centre, so a specimen that always reports the
    // rect's centre (ignoring where the finger actually is) is caught below.
    let at = rect.left_top() + Vec2::new(10.0, 8.0);
    let device = egui::TouchDeviceId(11);
    let id = egui::TouchId(3);

    // Frame 1: the finger goes down. Not long yet — a fresh press is a click in waiting.
    let mut raw = input(800.0);
    raw.time = Some(0.0);
    raw.events.push(egui::Event::Touch {
        device_id: device,
        id,
        phase: egui::TouchPhase::Start,
        pos: at,
        force: None,
    });
    raw.events.push(egui::Event::PointerMoved(at));
    raw.events.push(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    frame(&ctx, raw, |r| {
        assert!(!r.long_touched(), "a fresh press is not yet a long touch");
    });

    // Frame 2: the same finger, still down, no new events — but enough time has passed
    // (> max_click_duration) that egui itself now reports this response as long-touched.
    let mut raw = input(800.0);
    raw.time = Some(0.9);
    frame(&ctx, raw, |r| {
        assert!(
            r.long_touched(),
            "held past the click threshold, egui must report a long touch \
             (if this fails, the touch/timing recipe itself broke, not peek_at)"
        );
        assert_eq!(
            peek_at(r),
            Some(at),
            "peek_at's own long-touch branch must report exactly where the finger held"
        );
    });

    // Frame 3: the finger lifts and the pointer leaves entirely.
    let mut raw = input(800.0);
    raw.time = Some(1.0);
    raw.events.push(egui::Event::Touch {
        device_id: device,
        id,
        phase: egui::TouchPhase::End,
        pos: at,
        force: None,
    });
    raw.events.push(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    raw.events.push(egui::Event::PointerGone);
    frame(&ctx, raw, |_| {});

    // Frame 4: nothing touching, nothing hovering, nothing pressed anywhere. The ONLY way
    // this can still read as peeked is if frame 2's long-touch branch itself called latch —
    // proving the branch does its own job, not merely that latch()/the persistence work.
    frame(&ctx, input(800.0), |r| {
        assert_eq!(
            peek_at(r),
            Some(at),
            "the real long touch must have latched on its own; nothing here called latch by hand"
        );
    });
}
