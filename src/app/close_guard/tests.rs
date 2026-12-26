//! The dirty-close contract's state machine and card: a clean window closes untouched, a
//! dirty one is held and asked, each answer means what it says, and `allow` lets the
//! window go exactly once.

use super::*;
use crate::design::geometry::Pad;
use crate::design::typography::Token;
use egui::{ViewportCommand, ViewportEvent, ViewportId, ViewportInfo};

fn raw_input(close_requested: bool) -> egui::RawInput {
    let mut input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::Vec2::new(400.0, 300.0),
        )),
        ..Default::default()
    };
    if close_requested {
        let info = ViewportInfo {
            events: vec![ViewportEvent::Close],
            ..Default::default()
        };
        input.viewports.insert(ViewportId::ROOT, info);
    }
    input
}

/// Run one frame and return the viewport commands the root viewport was sent.
fn frame(
    ctx: &egui::Context,
    close_requested: bool,
    body: impl FnMut(&egui::Context),
) -> Vec<ViewportCommand> {
    let output = ctx.run(raw_input(close_requested), body);
    output
        .viewport_output
        .get(&ViewportId::ROOT)
        .map(|viewport| viewport.commands.clone())
        .unwrap_or_default()
}

fn document_prompt() -> ClosePrompt<'static> {
    ClosePrompt::new("Save changes to untitled?")
        .choice(CloseChoice::Save, "Save")
        .choice(CloseChoice::Discard, "Discard")
        .choice(CloseChoice::Cancel, "Cancel")
        .primary(CloseChoice::Save)
}

fn process_prompt() -> ClosePrompt<'static> {
    ClosePrompt::new("A process is still running — 4s elapsed")
        .detail("Closing sends it SIGINT (Python raises KeyboardInterrupt).")
        .choice(CloseChoice::Discard, "Kill and close")
        .choice(CloseChoice::Cancel, "Keep running")
        .primary(CloseChoice::Cancel)
}

#[test]
fn a_clean_window_closes_untouched() {
    let ctx = egui::Context::default();
    let mut guard = CloseGuard::new();
    let commands = frame(&ctx, true, |ctx| guard.intercept(ctx, false));
    assert!(
        commands.is_empty(),
        "no CancelClose for a clean window: {commands:?}"
    );
    assert!(!guard.armed());
}

#[test]
fn no_close_request_leaves_a_dirty_window_alone() {
    let ctx = egui::Context::default();
    let mut guard = CloseGuard::new();
    let commands = frame(&ctx, false, |ctx| guard.intercept(ctx, true));
    assert!(commands.is_empty());
    assert!(!guard.armed());
}

#[test]
fn a_dirty_window_cancels_the_close_and_arms() {
    let ctx = egui::Context::default();
    let mut guard = CloseGuard::new();
    let commands = frame(&ctx, true, |ctx| guard.intercept(ctx, true));
    assert_eq!(commands, vec![ViewportCommand::CancelClose]);
    assert!(guard.armed());
    assert!(!guard.allowed());
}

#[test]
fn cancel_disarms_and_the_window_stays() {
    let mut guard = CloseGuard::new();
    guard.arm();
    assert_eq!(
        guard.resolve(CloseChoice::Cancel),
        Some(CloseChoice::Cancel)
    );
    assert!(!guard.armed());
    assert!(!guard.allowed(), "Cancel never answers for the work");
}

#[test]
fn save_and_discard_keep_the_card_up_until_the_caller_allows() {
    for choice in [CloseChoice::Save, CloseChoice::Discard] {
        let mut guard = CloseGuard::new();
        guard.arm();
        assert_eq!(guard.resolve(choice), Some(choice));
        assert!(
            guard.armed(),
            "{choice:?}: the question stands until the caller acts"
        );
        assert!(!guard.allowed());
    }
}

#[test]
fn a_disarmed_guard_resolves_nothing() {
    let mut guard = CloseGuard::new();
    assert_eq!(guard.resolve(CloseChoice::Save), None);
    assert_eq!(guard.resolve(CloseChoice::Cancel), None);
}

#[test]
fn allow_sends_close_once_and_lets_the_next_request_through() {
    let ctx = egui::Context::default();
    let mut guard = CloseGuard::new();
    let _ = frame(&ctx, true, |ctx| guard.intercept(ctx, true));
    assert!(guard.armed());

    let commands = frame(&ctx, false, |ctx| {
        guard.allow(ctx);
        guard.allow(ctx);
    });
    assert_eq!(commands, vec![ViewportCommand::Close], "exactly one Close");
    assert!(!guard.armed());
    assert!(guard.allowed());

    // The platform answers Close with another close request; it must pass this time.
    let commands = frame(&ctx, true, |ctx| guard.intercept(ctx, true));
    assert!(
        commands.is_empty(),
        "an allowed close is not cancelled again: {commands:?}"
    );
    assert!(!guard.armed());
}

#[test]
fn a_disarmed_guard_draws_no_card() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut guard = CloseGuard::new();
    let prompt = document_prompt();
    let _ = frame(&ctx, false, |ctx| {
        assert_eq!(guard.show(ctx, &prompt), None);
    });
    let card = ctx.memory(|memory| memory.area_rect(egui::Id::new(CARD_ID)));
    assert!(card.is_none(), "no card while disarmed");
}

#[test]
fn an_armed_guard_draws_the_card_centred_and_reports_nothing_unclicked() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut guard = CloseGuard::new();
    guard.arm();
    let prompt = document_prompt();
    // An anchored area learns its size on its first frame and sits centred from the next.
    for _ in 0..2 {
        let _ = frame(&ctx, false, |ctx| {
            assert_eq!(guard.show(ctx, &prompt), None);
        });
    }
    let card = ctx
        .memory(|memory| memory.area_rect(egui::Id::new(CARD_ID)))
        .expect("the card is up");
    let screen = ctx.content_rect();
    assert!((card.center().x - screen.center().x).abs() < 1.0);
    assert!((card.center().y - screen.center().y).abs() < 1.0);
    assert!(guard.armed());
}

/// Where each chip sits on the card, by the same arithmetic the card paints with: the
/// chips are the card's last row, left to right, `Pad::Snug` apart, `band_chip_width`
/// wide, `BAND_CONTROL_H` tall, inside `Pad::Dialog` of padding.
fn chip_centres(ctx: &egui::Context, prompt: &ClosePrompt<'_>) -> Vec<egui::Pos2> {
    let card = ctx
        .memory(|memory| memory.area_rect(egui::Id::new(CARD_ID)))
        .expect("the card is up");
    let pad = f32::from(Pad::Dialog.pt());
    let y = card.bottom() - pad - crate::components::BAND_CONTROL_H / 2.0;
    let painter = ctx.layer_painter(egui::LayerId::background());
    let mut x = card.left() + pad;
    let mut centres = Vec::new();
    for (i, (_, label)) in prompt.choices().enumerate() {
        if i > 0 {
            x += f32::from(Pad::Snug.pt());
        }
        let w = Token::Control
            .layout_no_wrap(&painter, label, egui::Color32::WHITE)
            .size()
            .x
            + 26.0;
        centres.push(egui::Pos2::new(x + w / 2.0, y));
        x += w;
    }
    centres
}

/// Press and release on `pos` over two frames, drawing `body` in both: egui reports a
/// click only on the widget the press began on, so the card must be up for the press.
fn click(ctx: &egui::Context, pos: egui::Pos2, time: f64, mut body: impl FnMut(&egui::Context)) {
    let mut input = raw_input(false);
    input.time = Some(time);
    input.events = vec![egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    }];
    let _ = ctx.run(input, &mut body);
    let mut input = raw_input(false);
    input.time = Some(time + 0.05);
    input.events = vec![egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    }];
    let _ = ctx.run(input, body);
}

#[test]
fn clicking_each_chip_reports_its_meaning() {
    for (prompt, expected) in [
        (
            document_prompt(),
            vec![CloseChoice::Save, CloseChoice::Discard, CloseChoice::Cancel],
        ),
        (
            process_prompt(),
            vec![CloseChoice::Discard, CloseChoice::Cancel],
        ),
    ] {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut guard = CloseGuard::new();
        guard.arm();
        // A settle frame so the area has a rect, and the chips a position.
        for _ in 0..2 {
            let _ = frame(&ctx, false, |ctx| {
                let _ = guard.show(ctx, &prompt);
            });
        }
        let centres = chip_centres(&ctx, &prompt);
        assert_eq!(centres.len(), expected.len());
        for (i, ((pos, want), tick)) in centres.iter().zip(&expected).zip(1u8..).enumerate() {
            guard.arm();
            let got = std::cell::Cell::new(None);
            click(&ctx, *pos, f64::from(tick), |ctx| {
                got.set(guard.show(ctx, &prompt));
            });
            assert_eq!(got.get(), Some(*want), "chip {i} of {:?}", prompt.title());
            assert_eq!(guard.armed(), *want != CloseChoice::Cancel);
        }
    }
}

#[test]
fn a_prompt_holds_two_or_three_choices_in_paint_order_and_one_primary() {
    let document = document_prompt();
    assert_eq!(document.title(), "Save changes to untitled?");
    assert_eq!(
        document.choices().collect::<Vec<_>>(),
        vec![
            (CloseChoice::Save, "Save"),
            (CloseChoice::Discard, "Discard"),
            (CloseChoice::Cancel, "Cancel"),
        ]
    );
    assert!(document.is_primary(CloseChoice::Save));
    assert!(!document.is_primary(CloseChoice::Cancel));
    assert_eq!(document.detail_line(), None);

    let process = process_prompt();
    assert_eq!(process.title(), "A process is still running — 4s elapsed");
    assert_eq!(
        process.choices().collect::<Vec<_>>(),
        vec![
            (CloseChoice::Discard, "Kill and close"),
            (CloseChoice::Cancel, "Keep running"),
        ]
    );
    assert!(process.is_primary(CloseChoice::Cancel));
    assert!(process.detail_line().is_some());
}

#[test]
fn a_repeated_meaning_relabels_its_chip_instead_of_duplicating_it() {
    let prompt = ClosePrompt::new("?")
        .choice(CloseChoice::Save, "Save")
        .choice(CloseChoice::Cancel, "Cancel")
        .choice(CloseChoice::Save, "Keep");
    assert_eq!(
        prompt.choices().collect::<Vec<_>>(),
        vec![(CloseChoice::Save, "Keep"), (CloseChoice::Cancel, "Cancel")]
    );
}

#[test]
fn every_pair_of_choice_chips_has_the_snug_gap() {
    fn card_width(prompt: &ClosePrompt<'_>) -> (f32, f32, f32) {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        for _ in 0..2 {
            let _ = frame(&ctx, false, |ctx| {
                let _ = close_guard_card(ctx, prompt);
            });
        }
        let card = ctx
            .memory(|memory| memory.area_rect(egui::Id::new(CARD_ID)))
            .expect("the card is up");
        let painter = ctx.layer_painter(egui::LayerId::background());
        let chip_width = Token::Control
            .layout_no_wrap(&painter, "AAAAAAAAAAAA", egui::Color32::WHITE)
            .size()
            .x
            + 26.0;
        (card.width(), chip_width, ctx.style().spacing.item_spacing.x)
    }

    let one = ClosePrompt::new("?").choice(CloseChoice::Save, "AAAAAAAAAAAA");
    let three = ClosePrompt::new("?")
        .choice(CloseChoice::Save, "AAAAAAAAAAAA")
        .choice(CloseChoice::Discard, "AAAAAAAAAAAA")
        .choice(CloseChoice::Cancel, "AAAAAAAAAAAA");
    let (one_width, chip_width, item_gap) = card_width(&one);
    let (three_width, _, _) = card_width(&three);
    let expected_growth = 2.0 * chip_width + 2.0 * (f32::from(Pad::Snug.pt()) + item_gap);
    assert!(
        ((three_width - one_width) - expected_growth).abs() < 1.0,
        "one={one_width}, three={three_width}, chip={chip_width}"
    );
}

/// The frame Text's card was drawn with, token for token: egui's popup frame on the
/// panel ground with dialog padding.
#[test]
fn the_card_frame_is_the_popup_surface_on_panel_ground_with_dialog_padding() {
    let ctx = egui::Context::default();
    let style = ctx.style();
    let frame = close_guard_frame(&style);
    let popup = egui::Frame::popup(&style);
    assert_eq!(frame.fill, crate::design::palette::current().panel);
    assert_eq!(frame.inner_margin, egui::Margin::same(18));
    assert_eq!(frame.corner_radius, popup.corner_radius);
    assert_eq!(frame.stroke, popup.stroke);
    assert_eq!(frame.shadow, popup.shadow);
}

/// `disarm` is the caller's way to take the card down when the work stopped being dirty by
/// other means — the app saved, or the process the card was asking about exited on its own.
/// It had never been CALLED by a test. Three tests in this file carry "disarm" in their
/// names, and all three exercise the Cancel path or the already-disarmed state; none of them
/// touch `CloseGuard::disarm`. Measured 2026-09-14 by `cargo llvm-cov`: never executed.
///
/// Make the body a no-op and all thirteen tests here stay green — while an app that saves
/// the file and disarms leaves the close card up forever, and the window can no longer be
/// closed the ordinary way. Its sibling `arm` is defended, but only incidentally: three
/// tests use it as a setup step, so a no-op `arm` breaks them. Nothing ever needed `disarm`
/// to work in order to set something else up, so nothing noticed it could stop.
#[test]
fn disarm_takes_the_card_down_and_the_guard_can_be_armed_again() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut guard = CloseGuard::new();
    let prompt = document_prompt();

    guard.arm();
    assert!(guard.armed(), "arm puts the question up");
    let _ = frame(&ctx, false, |ctx| {
        assert_eq!(guard.show(ctx, &prompt), None, "the card is up, unanswered");
    });
    assert!(
        ctx.memory(|memory| memory.area_rect(egui::Id::new(CARD_ID)))
            .is_some(),
        "an armed guard really draws the card"
    );

    guard.disarm();
    assert!(!guard.armed(), "disarm forgets the question");

    // And the card is really gone from the next frame, not merely flagged down: a `disarm`
    // that cleared the flag without the card following would leave the scrim swallowing
    // clicks over a window the user believes is theirs again.
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let _ = frame(&ctx, false, |ctx| {
        assert_eq!(
            guard.show(ctx, &prompt),
            None,
            "a disarmed guard answers nothing"
        );
    });
    assert!(
        ctx.memory(|memory| memory.area_rect(egui::Id::new(CARD_ID)))
            .is_none(),
        "no card once disarmed"
    );

    // Disarming is not a one-way door: the same guard must be able to ask again.
    guard.arm();
    assert!(guard.armed(), "a disarmed guard can be armed again");
}

#[test]
fn queued_menu_or_titlebar_close_obeys_dirty_guard_and_allow() {
    let ctx = egui::Context::default();
    let mut guard = CloseGuard::new();
    let commands = frame(&ctx, false, |ctx| {
        ctx.send_viewport_cmd(ViewportCommand::Close);
        guard.intercept(ctx, true);
    });
    assert_eq!(
        commands,
        vec![ViewportCommand::Close, ViewportCommand::CancelClose]
    );
    assert!(guard.armed());
    let commands = frame(&ctx, false, |ctx| {
        guard.allow(ctx);
        guard.intercept(ctx, true);
    });
    assert_eq!(commands, vec![ViewportCommand::Close]);
    assert!(!guard.armed());
    let mut clean = CloseGuard::new();
    let commands = frame(&ctx, false, |ctx| {
        ctx.send_viewport_cmd(ViewportCommand::Close);
        clean.intercept(ctx, false);
    });
    assert_eq!(commands, vec![ViewportCommand::Close]);
    assert!(!clean.armed());
}
