//! Tests for the kit title bar: response wiring (which control was hit, and that the
//! matching viewport command went out), the dirty dot, the drag region's geometry, and the
//! rects the mark and the slots are handed. Headless, straight from raw events, the way
//! `kit_tests` drives its cards.

use super::*;
use crate::design::palette::Palette;
use crate::design::typography::Token;
use egui::Color32;
use egui::Painter;
use egui::Pos2;
use egui::Rect;
use egui::Vec2;

fn cubic(a: Pos2, b: Pos2, c: Pos2, d: Pos2, t: f32) -> Pos2 {
    let [a, b, c, d] = [a, b, c, d].map(|p| crate::surface::Point::new(p.x, p.y));
    let p = crate::design::icons::cubic(a, b, c, d, t);
    Pos2::new(p.x, p.y)
}

const W: f32 = 900.0;
const H: f32 = 120.0;

fn raw_input(time: f64, events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(W, H))),
        time: Some(time),
        events,
        ..Default::default()
    }
}

fn ctx() -> egui::Context {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    ctx
}

/// Run one frame of a bar built by `spec`, returning what the bar reported and every
/// viewport command the frame sent to the root viewport.
fn frame<'a>(
    ctx: &egui::Context,
    time: f64,
    events: Vec<egui::Event>,
    mut spec: impl FnMut() -> Titlebar<'a>,
) -> (
    TitlebarResponse,
    Vec<egui::ViewportCommand>,
    egui::FullOutput,
) {
    // RefCell, not Cell: the response carries the chosen menu id, so it is no
    // longer Copy.
    let reported = std::cell::RefCell::new(TitlebarResponse::default());
    let output = ctx.run(raw_input(time, events), |ctx| {
        *reported.borrow_mut() = show(ctx, spec());
    });
    let commands = output
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .map(|out| out.commands.clone())
        .unwrap_or_default();
    (reported.into_inner(), commands, output)
}

fn press(pos: Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

/// Hover `pos` for a frame, then press and release it across two more frames — the
/// sequence a real click produces. Returns the frame that saw the release.
fn click(
    ctx: &egui::Context,
    pos: Pos2,
    spec: fn() -> Titlebar<'static>,
) -> (TitlebarResponse, Vec<egui::ViewportCommand>) {
    frame(ctx, 0.0, vec![], spec);
    frame(ctx, 0.05, vec![egui::Event::PointerMoved(pos)], spec);
    frame(ctx, 0.10, vec![press(pos, true)], spec);
    let (resp, cmds, _) = frame(ctx, 0.15, vec![press(pos, false)], spec);
    (resp, cmds)
}

fn plain<'a>() -> Titlebar<'a> {
    Titlebar {
        title: "Text",
        ..Default::default()
    }
}

/// Centre of the `n`th window control from the left (0 minimize, 1 maximize, 2 close).
fn control_center(n: f32) -> Pos2 {
    Pos2::new(
        W - WINDOW_CONTROLS_W + WINDOW_CONTROL_W * (n + 0.5),
        HEIGHT / 2.0,
    )
}

fn text_shapes(output: &egui::FullOutput) -> Vec<String> {
    output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_bar_is_the_kit_height_and_the_controls_own_its_right_edge() {
    let ctx = ctx();
    let (resp, _, _) = frame(&ctx, 0.0, vec![], plain);
    // The panel's 1pt edge stroke insets the content rect by one point on every side, the
    // same as every hand-written copy: the bar's own rect is what everything measures from.
    assert_eq!(
        resp.rect,
        Rect::from_min_max(Pos2::new(1.0, 1.0), Pos2::new(W - 1.0, HEIGHT + 1.0))
    );
    assert_eq!(
        resp.drag_rect,
        Rect::from_min_max(
            resp.rect.min,
            Pos2::new(resp.rect.right() - WINDOW_CONTROLS_W, resp.rect.bottom())
        ),
        "with no trailing slot the drag region runs to the window controls"
    );
}

#[test]
fn close_reports_and_sends_close() {
    let ctx = ctx();
    let (resp, cmds) = click(&ctx, control_center(2.0), plain);
    assert!(resp.close, "the close control must report the hit");
    assert!(!resp.minimize && !resp.maximize_toggled);
    assert!(cmds
        .iter()
        .any(|c| matches!(c, egui::ViewportCommand::Close)));
}

#[test]
fn minimize_reports_and_sends_minimized() {
    let ctx = ctx();
    let (resp, cmds) = click(&ctx, control_center(0.0), plain);
    assert!(resp.minimize);
    assert!(!resp.close && !resp.maximize_toggled);
    assert!(cmds
        .iter()
        .any(|c| matches!(c, egui::ViewportCommand::Minimized(true))));
}

#[test]
fn maximize_reports_and_sends_maximized_from_an_unmaximized_window() {
    let ctx = ctx();
    let (resp, cmds) = click(&ctx, control_center(1.0), plain);
    assert!(resp.maximize_toggled);
    assert!(!resp.close && !resp.minimize);
    assert!(cmds
        .iter()
        .any(|c| matches!(c, egui::ViewportCommand::Maximized(true))));
}

#[test]
fn the_maximize_control_is_named_for_the_current_state() {
    let ctx = ctx();
    let (_, _, output) = frame(&ctx, 0.0, vec![], plain);
    let texts = text_shapes(&output);
    assert!(
        texts.iter().any(|t| t == "□"),
        "unmaximized paints the maximize glyph: {texts:?}"
    );
    assert!(!texts.iter().any(|t| t == "❐"));
}

#[test]
fn window_controls_false_paints_and_hits_no_minimize_maximize_or_close() {
    // Rasat Dome owns the window for a page running inside it: the three controls
    // must neither paint nor react, though nothing else about the bar changes.
    let spec = || Titlebar {
        window_controls: false,
        ..plain()
    };
    for n in [0.0, 1.0, 2.0] {
        // `click` always starts its own clock at t=0, so each control gets a fresh
        // context — sharing one would make time run backwards on the second click.
        let ctx = ctx();
        let (resp, cmds) = click(&ctx, control_center(n), spec);
        assert!(!resp.close && !resp.minimize && !resp.maximize_toggled);
        assert!(
            cmds.is_empty(),
            "window_controls: false must send no window-control command, got {cmds:?}"
        );
    }
    let ctx = ctx();
    let (_, _, output) = frame(&ctx, 0.0, vec![], spec);
    let texts = text_shapes(&output);
    for glyph in ["—", "□", "❐", "×"] {
        assert!(
            !texts.iter().any(|t| t == glyph),
            "no window-control glyph paints with window_controls: false: {texts:?}"
        );
    }
}

#[test]
fn double_clicking_the_drag_region_toggles_maximized() {
    let ctx = ctx();
    let pos = Pos2::new(300.0, HEIGHT / 2.0);
    frame(&ctx, 0.0, vec![], plain);
    frame(&ctx, 0.05, vec![egui::Event::PointerMoved(pos)], plain);
    frame(&ctx, 0.10, vec![press(pos, true)], plain);
    frame(&ctx, 0.15, vec![press(pos, false)], plain);
    let (resp, cmds, _) = frame(&ctx, 0.20, vec![press(pos, true)], plain);
    assert!(
        resp.maximize_toggled,
        "a double-click in the drag region toggles maximized"
    );
    assert!(cmds
        .iter()
        .any(|c| matches!(c, egui::ViewportCommand::Maximized(true))));
}

/// The other half of the toggle: a window the viewport already reports as maximized must
/// send `Maximized(false)` on the next double-click, not `Maximized(true)` again.
#[test]
fn double_clicking_an_already_maximized_window_restores_it() {
    let ctx = ctx();
    let pos = Pos2::new(300.0, HEIGHT / 2.0);
    let maximized_input = |time: f64, events: Vec<egui::Event>| {
        let mut input = raw_input(time, events);
        input.viewports.insert(
            egui::ViewportId::ROOT,
            egui::ViewportInfo {
                maximized: Some(true),
                ..Default::default()
            },
        );
        input
    };
    let run = |time: f64, events: Vec<egui::Event>| {
        let reported = std::cell::RefCell::new(TitlebarResponse::default());
        let output = ctx.run(maximized_input(time, events), |ctx| {
            *reported.borrow_mut() = show(ctx, plain());
        });
        let commands = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map(|out| out.commands.clone())
            .unwrap_or_default();
        (reported.into_inner(), commands)
    };
    run(0.0, vec![]);
    run(0.05, vec![egui::Event::PointerMoved(pos)]);
    run(0.10, vec![press(pos, true)]);
    run(0.15, vec![press(pos, false)]);
    let (resp, cmds) = run(0.20, vec![press(pos, true)]);
    assert!(
        resp.maximize_toggled,
        "a double-click on a maximized window still toggles"
    );
    assert!(
        cmds.iter()
            .any(|c| matches!(c, egui::ViewportCommand::Maximized(false))),
        "an already-maximized window must be told to restore, not maximize again: {cmds:?}"
    );
}

#[test]
fn native_double_press_survives_a_consumed_release_and_does_not_start_another_move() {
    let ctx = ctx();
    let pos = Pos2::new(300.0, HEIGHT / 2.0);
    frame(&ctx, 0.0, vec![], plain);
    frame(&ctx, 0.05, vec![egui::Event::PointerMoved(pos)], plain);
    frame(&ctx, 0.10, vec![press(pos, true)], plain);
    // The compositor consumes release during its native move grab.
    let (response, commands, _) = frame(&ctx, 0.20, vec![press(pos, true)], plain);
    assert!(response.maximize_toggled);
    assert!(!response.drag_started);
    assert!(commands
        .iter()
        .any(|command| matches!(command, egui::ViewportCommand::Maximized(true))));
    assert!(!commands
        .iter()
        .any(|command| matches!(command, egui::ViewportCommand::StartDrag)));
    let (response, _, _) = frame(&ctx, 0.25, vec![press(pos, false)], plain);
    assert!(
        !response.maximize_toggled,
        "release must not toggle a second time"
    );
}

#[test]
fn separated_native_presses_start_moves_instead_of_maximizing() {
    for (time, offset) in [(0.5, 0.0), (0.2, 40.0)] {
        let ctx = ctx();
        let pos = Pos2::new(300.0, HEIGHT / 2.0);
        frame(&ctx, 0.0, vec![], plain);
        frame(&ctx, 0.05, vec![egui::Event::PointerMoved(pos)], plain);
        frame(&ctx, 0.10, vec![press(pos, true)], plain);
        let next = pos + Vec2::new(offset, 0.0);
        let (response, _, _) = frame(
            &ctx,
            time,
            vec![egui::Event::PointerMoved(next), press(next, true)],
            plain,
        );
        assert!(response.drag_started);
        assert!(!response.maximize_toggled);
    }
}

#[test]
fn window_drag_is_not_restarted_by_later_pointer_motion() {
    let ctx = ctx();
    let pos = Pos2::new(300.0, HEIGHT / 2.0);
    frame(&ctx, 0.0, vec![], plain);
    frame(&ctx, 0.05, vec![egui::Event::PointerMoved(pos)], plain);
    let (response, _, _) = frame(&ctx, 0.10, vec![press(pos, true)], plain);
    assert!(response.drag_started);
    let (_, commands, _) = frame(
        &ctx,
        0.15,
        vec![egui::Event::PointerMoved(pos + Vec2::new(32.0, 0.0))],
        plain,
    );
    assert!(!commands
        .iter()
        .any(|command| matches!(command, egui::ViewportCommand::StartDrag)));
}

#[test]
fn a_click_on_a_control_is_not_a_drag_region_click() {
    let ctx = ctx();
    let (resp, _) = click(&ctx, control_center(2.0), plain);
    assert!(!resp.drag_started && !resp.maximize_toggled);
}

#[test]
fn the_dirty_dot_paints_only_when_dirty_and_after_the_title() {
    let ctx = ctx();
    let (_, _, clean) = frame(&ctx, 0.0, vec![], || Titlebar {
        title: "Text",
        ..Default::default()
    });
    let (_, _, dirty) = frame(&ctx, 0.05, vec![], || Titlebar {
        title: "Text",
        dirty: true,
        ..Default::default()
    });
    let clean_texts = text_shapes(&clean);
    let dirty_texts = text_shapes(&dirty);
    assert!(!clean_texts.iter().any(|t| t == DIRTY_DOT));
    assert!(dirty_texts.iter().any(|t| t == DIRTY_DOT));
    let position = |output: &egui::FullOutput, needle: &str| {
        output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == needle => Some(text.pos),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{needle} is painted"))
    };
    assert!(
        position(&dirty, DIRTY_DOT).x > position(&dirty, "Text").x,
        "the dot follows the title"
    );
    assert_eq!(
        position(&dirty, "Text"),
        position(&clean, "Text"),
        "the dot never moves what came before it"
    );
}

#[test]
fn a_trailing_slot_gets_its_declared_width_and_shrinks_the_drag_region() {
    let ctx = ctx();
    let slot_rect = std::cell::Cell::new(Rect::NOTHING);
    let reported = std::cell::RefCell::new(TitlebarResponse::default());
    let mut content = |_ui: &mut egui::Ui, rect: Rect| slot_rect.set(rect);
    let _ = ctx.run(raw_input(0.0, vec![]), |ctx| {
        *reported.borrow_mut() = show(
            ctx,
            Titlebar {
                title: "Rasat Files",
                trailing: Some(Slot {
                    width: 174.0,
                    content: &mut content,
                }),
                ..Default::default()
            },
        );
    });
    let resp = reported.into_inner();
    let controls_left = resp.rect.right() - WINDOW_CONTROLS_W;
    assert_eq!(
        slot_rect.get(),
        Rect::from_min_max(
            Pos2::new(controls_left - 174.0, resp.rect.top()),
            Pos2::new(controls_left, resp.rect.bottom())
        )
    );
    assert_eq!(resp.drag_rect.right(), controls_left - 174.0);
}

#[test]
fn a_leading_slot_gets_the_band_between_the_title_and_the_right_edge() {
    let ctx = ctx();
    let band = std::cell::Cell::new(Rect::NOTHING);
    let bar = std::cell::Cell::new(Rect::NOTHING);
    let title_right = std::cell::Cell::new(0.0_f32);
    let mut content = |_ui: &mut egui::Ui, rect: Rect| band.set(rect);
    let output = ctx.run(raw_input(0.0, vec![]), |ctx| {
        bar.set(
            show(
                ctx,
                Titlebar {
                    title: "System Monitor",
                    leading: Some(&mut content),
                    ..Default::default()
                },
            )
            .rect,
        );
    });
    for clipped in &output.shapes {
        if let egui::Shape::Text(text) = &clipped.shape {
            if text.galley.text() == "System Monitor" {
                title_right.set(text.pos.x + text.galley.size().x);
            }
        }
    }
    assert!(title_right.get() > 0.0, "the title is painted");
    assert!(
        band.get().left() > title_right.get(),
        "the band starts after the title"
    );
    assert_eq!(band.get().right(), bar.get().right() - WINDOW_CONTROLS_W);
    assert_eq!(band.get().y_range(), bar.get().y_range());
}

#[test]
fn a_custom_mark_is_handed_the_mark_square() {
    let ctx = ctx();
    let seen = std::cell::Cell::new(Rect::NOTHING);
    let bar = std::cell::Cell::new(Rect::NOTHING);
    let paint = |_: &Painter, rect: Rect, _: &Palette| seen.set(rect);
    let _ = ctx.run(raw_input(0.0, vec![]), |ctx| {
        bar.set(
            show(
                ctx,
                Titlebar {
                    title: "Rasat Files",
                    mark: Mark::Custom(&paint),
                    ..Default::default()
                },
            )
            .rect,
        );
    });
    let rect = seen.get();
    assert_eq!(rect.size(), Vec2::splat(MARK_SIZE));
    assert_eq!(
        rect.center(),
        Pos2::new(bar.get().left() + MARK_CENTER_X, bar.get().center().y)
    );
}

#[test]
fn the_three_marks_all_paint_and_the_title_sits_at_the_same_place() {
    let ctx = ctx();
    let title_x = |mark: fn() -> Mark<'static>| {
        let output = ctx.run(raw_input(0.0, vec![]), |ctx| {
            let _ = show(
                ctx,
                Titlebar {
                    title: "Melody",
                    mark: mark(),
                    ..Default::default()
                },
            );
        });
        output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == "Melody" => Some(text.pos.x),
                _ => None,
            })
            .expect("the title is painted")
    };
    let rasat = title_x(|| Mark::Rasat);
    let icon = title_x(|| Mark::Icon(Icon::Audio));
    assert_eq!(rasat, icon, "the mark never moves the title");
    // Text's copy to the point: mark centred 24 in from the bar's left edge (itself one
    // point inside the panel stroke), 20 wide, then an 11-point gap to the title.
    let bar_left = 1.0;
    assert_eq!(
        rasat,
        bar_left + MARK_CENTER_X + MARK_SIZE / 2.0 + TITLE_GAP
    );
}

// ---------------------------------------------------------------------------------------
// The wordmark chain: the dirty dot sits one named gap after the title.
// The existing dirty-dot test above checks ORDER; this checks the exact offset,
// which is what actually pins DIRTY_GAP
// (mutating any of `+`/`-`/`*` in that arithmetic must move the number).
// ---------------------------------------------------------------------------------------

fn text_pos_and_size(output: &egui::FullOutput, needle: &str) -> (Pos2, Vec2) {
    output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.text() == needle => {
                Some((text.pos, text.galley.size()))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("{needle} is painted"))
}

#[test]
fn the_dirty_dot_sits_exactly_dirty_gap_after_the_title() {
    let ctx = ctx();
    let output = ctx.run(raw_input(0.0, vec![]), |ctx| {
        let _ = show(
            ctx,
            Titlebar {
                title: "Text",
                dirty: true,
                ..Default::default()
            },
        );
    });
    let (title_pos, title_size) = text_pos_and_size(&output, "Text");
    let (dot_pos, _) = text_pos_and_size(&output, DIRTY_DOT);
    assert_eq!(dot_pos.x, title_pos.x + title_size.x + DIRTY_GAP);
}

// ---------------------------------------------------------------------------------------
// Menus and tabs each advance `band_left` for whatever comes after them (the `leading`
// slot here, since it starts at exactly `band_left`). These pin the gap/pad constants
// AND the `!menus.is_empty()` / `!tabs.is_empty()` guards themselves: flip either guard
// to its negation and the band lands back at the pre-menu/pre-tab offset instead.
// ---------------------------------------------------------------------------------------

#[test]
fn menus_advance_band_left_by_the_gap_plus_their_measured_width() {
    let ctx = ctx();
    let plain_left = std::cell::Cell::new(0.0_f32);
    {
        let mut record = |_ui: &mut egui::Ui, rect: Rect| plain_left.set(rect.left());
        let _ = ctx.run(raw_input(0.0, vec![]), |ctx| {
            let _ = show(
                ctx,
                Titlebar {
                    title: "Files",
                    leading: Some(&mut record),
                    ..Default::default()
                },
            );
        });
    }
    let menus = &[crate::components::menu::Menu::new("File", vec![])];
    let measured_width = std::cell::Cell::new(0.0_f32);
    let _ = ctx.run(raw_input(0.05, vec![]), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            measured_width.set(crate::components::menu::width(ui, menus));
        });
    });
    let leading_left = std::cell::Cell::new(0.0_f32);
    {
        let mut record = |_ui: &mut egui::Ui, rect: Rect| leading_left.set(rect.left());
        let _ = ctx.run(raw_input(0.1, vec![]), |ctx| {
            let _ = show(
                ctx,
                Titlebar {
                    title: "Files",
                    menus,
                    leading: Some(&mut record),
                    ..Default::default()
                },
            );
        });
    }
    // With no menus, the leading band starts at title.right() + BAND_GAP (checked
    // above). With menus, it must instead start MENU_GAP after the title, then advance by
    // the chips' measured width, then one more BAND_GAP.
    let title_right = plain_left.get() - BAND_GAP;
    let expected = title_right + MENU_GAP + measured_width.get() + BAND_GAP;
    assert_eq!(leading_left.get(), expected);
}

#[test]
fn tabs_advance_band_left_by_the_gap_pad_and_measured_labels() {
    let ctx = ctx();
    let plain_left = std::cell::Cell::new(0.0_f32);
    {
        let mut record = |_ui: &mut egui::Ui, rect: Rect| plain_left.set(rect.left());
        let _ = ctx.run(raw_input(0.0, vec![]), |ctx| {
            let _ = show(
                ctx,
                Titlebar {
                    title: "Files",
                    leading: Some(&mut record),
                    ..Default::default()
                },
            );
        });
    }
    let tabs = [
        crate::components::menu::Tab::new("recent", "Recent", true),
        crate::components::menu::Tab::new("starred", "Starred", false),
    ];
    let measured = std::cell::Cell::new(0.0_f32);
    let _ = ctx.run(raw_input(0.05, vec![]), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let palette = crate::design::palette::current();
            let sum: f32 = tabs
                .iter()
                .map(|tab| {
                    Token::Control
                        .layout_no_wrap(ui.painter(), tab.label, palette.fg)
                        .size()
                        .x
                        + TAB_PAD
                })
                .sum();
            measured.set(sum);
        });
    });
    let leading_left = std::cell::Cell::new(0.0_f32);
    {
        let mut record = |_ui: &mut egui::Ui, rect: Rect| leading_left.set(rect.left());
        let _ = ctx.run(raw_input(0.1, vec![]), |ctx| {
            let _ = show(
                ctx,
                Titlebar {
                    title: "Files",
                    tabs: &tabs,
                    leading: Some(&mut record),
                    ..Default::default()
                },
            );
        });
    }
    let band_left_before_tabs = plain_left.get(); // == title.right() + BAND_GAP
    let tabs_band_left = band_left_before_tabs + TAB_GAP;
    let expected = tabs_band_left + measured.get() + BAND_GAP;
    assert_eq!(leading_left.get(), expected);
}

#[test]
fn a_leading_band_that_would_be_zero_wide_is_never_handed_to_the_closure() {
    let ctx = ctx();
    // Measure the bar's right edge and the title's own right edge with no trailing slot,
    // so the measurement is independent of the trailing width we are about to choose.
    let bar_right = std::cell::Cell::new(0.0_f32);
    let output = ctx.run(raw_input(0.0, vec![]), |ctx| {
        let resp = show(
            ctx,
            Titlebar {
                title: "Files",
                ..Default::default()
            },
        );
        bar_right.set(resp.rect.right());
    });
    let (title_pos, title_size) = text_pos_and_size(&output, "Files");
    let band_left = title_pos.x + title_size.x + BAND_GAP;
    let controls_left = bar_right.get() - WINDOW_CONTROLS_W;
    let trailing_w = controls_left - band_left;
    assert!(
        trailing_w > 0.0,
        "sanity: the title must leave room before the controls (got {trailing_w})"
    );

    let called = std::cell::Cell::new(false);
    let mut leading = |_ui: &mut egui::Ui, _rect: Rect| called.set(true);
    let mut slot_content = |_ui: &mut egui::Ui, _rect: Rect| {};
    let _ = ctx.run(raw_input(0.05, vec![]), |ctx| {
        let _ = show(
            ctx,
            Titlebar {
                title: "Files",
                leading: Some(&mut leading),
                trailing: Some(Slot {
                    width: trailing_w,
                    content: &mut slot_content,
                }),
                ..Default::default()
            },
        );
    });
    assert!(
        !called.get(),
        "a zero-width leading band must never be handed to the closure"
    );
}

// ---------------------------------------------------------------------------------------
// `window_control`: the click target's own geometry, and that the destructive glyph turns
// red only on BOTH conditions (destructive and hovered), not either alone.
// ---------------------------------------------------------------------------------------

#[test]
fn window_control_rect_spans_one_control_width_and_the_titlebar_height() {
    let ctx = ctx();
    let title_rect = Rect::from_min_max(Pos2::new(0.0, 3.0), Pos2::new(900.0, 3.0 + HEIGHT));
    let left = 217.0;
    let response_rect = std::cell::Cell::new(Rect::NOTHING);
    let _ = ctx.run(raw_input(0.0, vec![]), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let resp = window_control(ui, left, title_rect, "Minimize", "—", false);
            response_rect.set(resp.rect);
        });
    });
    assert_eq!(
        response_rect.get(),
        Rect::from_min_max(
            Pos2::new(left, title_rect.top()),
            Pos2::new(left + WINDOW_CONTROL_W, title_rect.bottom())
        )
    );
}

#[test]
fn a_destructive_control_only_turns_its_glyph_red_when_also_hovered() {
    let ctx = ctx();
    let title_rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(900.0, HEIGHT));
    let left = 400.0;
    let hover_pos = Pos2::new(left + WINDOW_CONTROL_W / 2.0, HEIGHT / 2.0);
    let glyph_color = |events: Vec<egui::Event>| {
        let color = std::cell::Cell::new(Color32::TRANSPARENT);
        let output = ctx.run(raw_input(0.0, events), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let _ = window_control(ui, left, title_rect, "Close", "×", true);
            });
        });
        for clipped in &output.shapes {
            if let egui::Shape::Text(text) = &clipped.shape {
                if text.galley.text() == "×" {
                    color.set(text.fallback_color);
                }
            }
        }
        color.get()
    };
    let palette = crate::design::palette::current();
    assert_eq!(
        glyph_color(vec![]),
        palette.fg_dim,
        "destructive alone, without hover, must not paint the danger ink"
    );
    assert_eq!(
        glyph_color(vec![egui::Event::PointerMoved(hover_pos)]),
        palette.danger
    );
}

// ---------------------------------------------------------------------------------------
// `cubic`: the Bezier evaluator underneath the mark. Endpoints by definition, and one
// interior point checked against the Bernstein weights worked out by hand.
// ---------------------------------------------------------------------------------------

#[test]
fn cubic_at_t_zero_is_the_first_control_point() {
    let a = Pos2::new(1.0, 2.0);
    let b = Pos2::new(30.0, -8.0);
    let c = Pos2::new(-4.0, 9.0);
    let d = Pos2::new(17.0, 3.0);
    assert_eq!(cubic(a, b, c, d, 0.0), a);
}

#[test]
fn cubic_at_t_one_is_the_last_control_point() {
    let a = Pos2::new(1.0, 2.0);
    let b = Pos2::new(30.0, -8.0);
    let c = Pos2::new(-4.0, 9.0);
    let d = Pos2::new(17.0, 3.0);
    assert_eq!(cubic(a, b, c, d, 1.0), d);
}

#[test]
fn cubic_at_an_interior_t_matches_the_bernstein_weights_by_hand() {
    // t = 0.25 => u = 0.75; weights [u^3, 3u^2t, 3ut^2, t^3]
    //           = [0.421875, 0.421875, 0.140625, 0.015625] (exact binary fractions).
    let a = Pos2::new(2.0, 3.0);
    let b = Pos2::new(10.0, 20.0);
    let c = Pos2::new(30.0, 5.0);
    let d = Pos2::new(40.0, 7.0);
    let w = [0.421_875_f32, 0.421_875, 0.140_625, 0.015_625];
    let expected = Pos2::new(
        a.x * w[0] + b.x * w[1] + c.x * w[2] + d.x * w[3],
        a.y * w[0] + b.y * w[1] + c.y * w[2] + d.y * w[3],
    );
    assert_eq!(cubic(a, b, c, d, 0.25), expected);
}

// ---------------------------------------------------------------------------------------
// `draw_rasat_mark`: a 48x48 rect makes `scale` exactly 2.0 and `origin` exactly (0, 0)
// (side/24.0 = 2.0; centre (24,24) minus splat(12*2) = (0,0)), so every painted value below
// is `constant * 2.0` with no rounding to fight. Multiplication is not just relabelled
// division here (2x != x/2 for these nonzero constants), so `*` vs `/` mutants are caught
// too, not just `+` ones.
// ---------------------------------------------------------------------------------------

#[test]
fn draw_rasat_mark_places_the_iris_cutout_and_pupil_by_scale() {
    let ctx = ctx();
    let rect = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::splat(48.0));
    let ink = Color32::from_rgb(10, 20, 30);
    let cutout = Color32::from_rgb(40, 50, 60);
    let output = ctx.run(raw_input(0.0, vec![]), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            draw_rasat_mark(ui.painter(), rect, ink, cutout);
        });
    });
    let mut circles = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Circle(c) => Some(c),
            _ => None,
        });
    let iris = circles.next().expect("the iris circle is painted");
    let hole = circles.next().expect("the cutout circle is painted");
    let pupil = circles.next().expect("the pupil circle is painted");
    assert!(circles.next().is_none(), "exactly three circles");

    let scale = 2.0_f32;
    assert_eq!(iris.center, Pos2::new(11.4 * scale, 12.0 * scale));
    assert_eq!(iris.radius, 3.75 * scale);
    assert_eq!(iris.fill, ink);

    assert_eq!(hole.center, Pos2::new(13.25 * scale, 10.85 * scale));
    assert_eq!(hole.radius, 3.45 * scale);
    assert_eq!(hole.fill, cutout);

    assert_eq!(pupil.center, Pos2::new(14.45 * scale, 12.9 * scale));
    assert_eq!(pupil.radius, 0.95 * scale);
    assert_eq!(pupil.fill, ink);
}

#[test]
fn draw_rasat_mark_eye_path_follows_the_two_arcs_at_each_step() {
    let ctx = ctx();
    let rect = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::splat(48.0));
    let ink = Color32::from_rgb(10, 20, 30);
    let cutout = Color32::from_rgb(40, 50, 60);
    let output = ctx.run(raw_input(0.0, vec![]), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            draw_rasat_mark(ui.painter(), rect, ink, cutout);
        });
    });
    let path = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Path(p) => Some(p),
            _ => None,
        })
        .expect("the eye path is painted");
    assert_eq!(
        path.points.len(),
        33,
        "17 points from the first arc, 16 more from the second"
    );
    let scale = 2.0_f32;
    assert_eq!(path.stroke.width, 1.65 * scale);

    let p = |x: f32, y: f32| Pos2::new(x * scale, y * scale);
    // First arc: point(3.7,12.0) -> point(20.3,12.0).
    let (a1, b1, c1, d1) = (p(3.7, 12.0), p(7.4, 5.5), p(16.6, 5.5), p(20.3, 12.0));
    assert_eq!(path.points[0], cubic(a1, b1, c1, d1, 0.0 / 16.0));
    assert_eq!(path.points[8], cubic(a1, b1, c1, d1, 8.0 / 16.0));
    assert_eq!(path.points[16], cubic(a1, b1, c1, d1, 16.0 / 16.0));
    // Second arc: point(20.3,12.0) -> point(3.7,12.0), steps 1..=16.
    let (a2, b2, c2, d2) = (d1, p(16.6, 18.5), p(7.4, 18.5), a1);
    assert_eq!(path.points[17], cubic(a2, b2, c2, d2, 1.0 / 16.0));
    assert_eq!(path.points[24], cubic(a2, b2, c2, d2, 8.0 / 16.0));
    assert_eq!(path.points[32], cubic(a2, b2, c2, d2, 16.0 / 16.0));
}

/// Files and the Store each photographed this at phone width: File/View/Help laid out from
/// the wordmark, ran past the band they were given, and drew straight through the window
/// controls — a stray dash between "Help" and minimize, the resize glyph sitting on "Help".
/// A menu row does not wrap and does not clip, so the band's right edge was a suggestion.
///
/// Read back off the ACCESSIBILITY tree, which is where the rects are, and which is also
/// what a screen reader and a label-driven test see. Two controls that overlap are two
/// controls a finger cannot tell apart.
///
/// Two frames, for `a11y::tree_of`'s reason: egui builds the tree from the LAST frame's
/// widgets, so one frame reports an empty tree and the checks pass having seen nothing.
#[cfg(feature = "accesskit")]
fn bar_controls(width: f32) -> Vec<(String, Rect)> {
    let ctx = ctx();
    ctx.enable_accesskit();
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 760.0));
    let mut tree = None;
    for frame in 0..2 {
        let rows = vec![
            crate::components::menu::Menu::new(
                "File",
                vec![crate::components::menu::Item::action("quit", "Quit")],
            ),
            crate::components::menu::Menu::new(
                "View",
                vec![crate::components::menu::Item::action("zoom", "Zoom in")],
            ),
            crate::components::menu::Menu::new(
                "Help",
                vec![crate::components::menu::Item::action("about", "About")],
            ),
        ];
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                time: Some(f64::from(frame)),
                ..Default::default()
            },
            |ctx| {
                let _ = show(
                    ctx,
                    Titlebar {
                        title: "Files",
                        menus: &rows,
                        ..Default::default()
                    },
                );
            },
        );
        tree = output.platform_output.accesskit_update;
    }
    let tree = tree.expect("egui produced no accessibility tree");
    crate::testing::accessibility::assert_every_control_named(
        &tree,
        "titlebar ▸ the bar at phone width",
    );
    let in_bar: Vec<(String, Rect)> = tree
        .nodes
        .iter()
        .filter(|(_, node)| {
            crate::testing::accessibility::is_interactive(node) && !node.is_hidden()
        })
        .filter_map(|(_, node)| {
            let bounds = node.bounds()?;
            let rect = Rect::from_min_max(
                Pos2::new(bounds.x0 as f32, bounds.y0 as f32),
                Pos2::new(bounds.x1 as f32, bounds.y1 as f32),
            );
            let label = node.label()?.to_owned();
            (rect.top() < HEIGHT).then_some((label, rect))
        })
        .collect();
    assert!(
        in_bar.len() > 3,
        "the three window controls and at least one menu chip must be in the bar: {in_bar:?}"
    );
    for (label, rect) in &in_bar {
        assert!(
            screen.contains_rect(*rect),
            "{label} at {rect:?} is off a {width}x760 screen"
        );
    }
    for (i, (a_label, a)) in in_bar.iter().enumerate() {
        for (b_label, b) in in_bar.iter().skip(i + 1) {
            assert!(
                !a.intersect(*b).is_positive(),
                "{a_label} at {a:?} overlaps {b_label} at {b:?}"
            );
        }
    }
    in_bar
}

/// The crowded bar: a narrow window's 320 points and an app name. Three
/// chips do not fit what is left, so they become one — and the one is named, because an
/// icon with no word is a control a screen reader cannot announce.
#[cfg(feature = "accesskit")]
#[test]
fn at_phone_width_the_menu_chips_collapse_instead_of_reaching_the_window_controls() {
    let in_bar = bar_controls(320.0);
    let labels: Vec<&str> = in_bar.iter().map(|(label, _)| label.as_str()).collect();
    assert!(
        labels.contains(&crate::text::strings::word(
            crate::text::strings::Word::More
        )),
        "the chips must collapse into the compact one: {labels:?}"
    );
    for gone in ["File", "View", "Help"] {
        assert!(
            !labels.contains(&gone),
            "{gone} is still in the bar beside the compact chip: {labels:?}"
        );
    }
}

/// The other half of the clamp, and the reason it is not just "always collapse": a bar
/// with room draws the three chips. A rule that folds a desk window into one hamburger
/// would pass every overlap check ever written and be wrong on every screen.
#[cfg(feature = "accesskit")]
#[test]
fn a_bar_with_room_still_wears_its_three_chips() {
    let in_bar = bar_controls(W);
    let labels: Vec<&str> = in_bar.iter().map(|(label, _)| label.as_str()).collect();
    for chip in ["File", "View", "Help"] {
        assert!(labels.contains(&chip), "{chip} is missing: {labels:?}");
    }
    assert!(
        !labels.contains(&crate::text::strings::word(
            crate::text::strings::Word::More
        )),
        "nothing was crowded, so nothing should have collapsed: {labels:?}"
    );
}

#[cfg(feature = "accesskit")]
#[test]
fn an_opted_in_search_field_is_named_and_stays_left_of_window_controls() {
    let ctx = ctx();
    ctx.enable_accesskit();
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(W, H));
    let mut tree = None;
    for frame in 0..2 {
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                time: Some(f64::from(frame)),
                ..Default::default()
            },
            |ctx| {
                let _ = show(
                    ctx,
                    Titlebar {
                        title: "Text",
                        search: Some(Search {
                            value: "needle".to_owned(),
                            a11y: "Find in document",
                            focus: false,
                        }),
                        ..Default::default()
                    },
                );
            },
        );
        tree = output.platform_output.accesskit_update;
    }
    let tree = tree.expect("egui produced no accessibility tree");
    let (_, field) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some("Find in document"))
        .expect("the opted-in title-bar search field exists");
    let bounds = field.bounds().expect("the search field has bounds");
    assert!(bounds.x1 <= f64::from(W - WINDOW_CONTROLS_W));
}

#[cfg(feature = "accesskit")]
#[test]
fn a_sticky_search_focus_request_does_not_reclaim_focus_after_tab() {
    let mut session = crate::testing::drive::Session::new(crate::testing::drive::Screen::DESK);
    let paint = |ctx: &egui::Context| {
        let _ = show(
            ctx,
            Titlebar {
                title: "Text",
                search: Some(Search {
                    value: "needle".to_owned(),
                    a11y: "Find in document",
                    // This is intentionally true on every frame: consumers can retain a
                    // request after Ctrl+F or a submitted search. The title bar must treat
                    // that as one request, not override a user's later Tab navigation.
                    focus: true,
                }),
                ..Default::default()
            },
        );
    };

    session.settle(paint);
    assert_eq!(session.focused().as_deref(), Some("Find in document"));

    session.key(egui::Key::Tab, egui::Modifiers::NONE, paint);
    session.frame(Vec::new(), paint);
    assert_ne!(
        session.focused().as_deref(),
        Some("Find in document"),
        "a retained focus request must not steal focus back after unmodified Tab"
    );
}

#[test]
fn app_icon_opens_switcher_and_selecting_a_window_reports_its_id() {
    static APPS: [OpenApp<'static>; 2] = [
        OpenApp {
            id: 10,
            label: "Melody",
            current: true,
            icon: AppIcon::Vector(Icon::Audio),
            window_title: "Melody",
        },
        OpenApp {
            id: 20,
            label: "Settings",
            current: false,
            icon: AppIcon::Vector(Icon::Gear),
            window_title: "Settings",
        },
    ];
    fn spec() -> Titlebar<'static> {
        Titlebar {
            title: "Melody",
            app_switcher: Some(AppSwitcher {
                entries: &APPS,
                status: None,
                closable: false,
            }),
            ..Default::default()
        }
    }
    let ctx = ctx();
    let (response, commands) = click(&ctx, Pos2::new(MARK_CENTER_X, HEIGHT / 2.0), spec);
    assert!(response.switcher_open);
    assert!(!response.drag_started);
    assert!(!commands
        .iter()
        .any(|command| matches!(command, egui::ViewportCommand::StartDrag)));
    let (_, _, output) = frame(&ctx, 0.5, vec![], spec);
    let (position, size) = text_pos_and_size(&output, "Settings");
    let at = position + size / 2.0;
    frame(
        &ctx,
        0.6,
        vec![egui::Event::PointerMoved(at), press(at, true)],
        spec,
    );
    let (response, _, _) = frame(&ctx, 0.7, vec![press(at, false)], spec);
    assert_eq!(response.activate_window, Some(20));
    let (response, _, _) = frame(&ctx, 0.8, vec![], spec);
    assert!(!response.switcher_open);
}

#[test]
fn a_closable_row_reports_its_close_button_without_activating_the_window() {
    static APPS: [OpenApp<'static>; 2] = [
        OpenApp {
            id: 10,
            label: "Melody",
            current: true,
            icon: AppIcon::Vector(Icon::Audio),
            window_title: "Melody",
        },
        OpenApp {
            id: 20,
            label: "Settings",
            current: false,
            icon: AppIcon::Vector(Icon::Gear),
            window_title: "Settings",
        },
    ];
    fn spec() -> Titlebar<'static> {
        Titlebar {
            title: "Melody",
            app_switcher: Some(AppSwitcher {
                entries: &APPS,
                status: None,
                closable: true,
            }),
            ..Default::default()
        }
    }
    let ctx = ctx();
    click(&ctx, Pos2::new(MARK_CENTER_X, HEIGHT / 2.0), spec);
    let (_, _, output) = frame(&ctx, 0.5, vec![], spec);
    let (position, size) = text_pos_and_size(&output, "Settings");
    // The label starts 40 px into a 240 px row; the close button is its last 30 px.
    let at = Pos2::new(position.x + 185.0, position.y + size.y / 2.0);
    frame(
        &ctx,
        0.6,
        vec![egui::Event::PointerMoved(at), press(at, true)],
        spec,
    );
    let (response, _, _) = frame(&ctx, 0.7, vec![press(at, false)], spec);
    assert_eq!(response.close_window, Some(20));
    assert_eq!(response.activate_window, None);
    let (response, _, _) = frame(&ctx, 0.8, vec![], spec);
    assert!(response.switcher_open, "closing a row keeps the menu open");
}

#[test]
fn app_name_and_menu_text_share_vertical_center() {
    let ctx = ctx();
    let menus = &[crate::components::menu::Menu::new("File", vec![])];
    let (_, _, output) = frame(&ctx, 0.0, vec![], || Titlebar {
        title: "Melody",
        show_title: true,
        menus,
        ..Default::default()
    });
    let (name, name_size) = text_pos_and_size(&output, "Melody");
    let (menu, menu_size) = text_pos_and_size(&output, "File");
    assert!(((name.y + name_size.y / 2.0) - (menu.y + menu_size.y / 2.0)).abs() <= 1.0);
}

#[test]
fn native_window_drag_starts_on_primary_press_not_after_motion() {
    let ctx = ctx();
    let menus = &[crate::components::menu::Menu::new("File", vec![])];
    let spec = || Titlebar { menus, ..plain() };
    let pos = Pos2::new(450.0, HEIGHT / 2.0);
    frame(&ctx, 0.0, vec![], spec);
    frame(&ctx, 0.05, vec![egui::Event::PointerMoved(pos)], spec);
    let (response, commands, _) = frame(&ctx, 0.10, vec![press(pos, true)], spec);
    assert!(
        response.drag_started,
        "native move requires the original button press"
    );
    assert!(commands
        .iter()
        .any(|command| matches!(command, egui::ViewportCommand::StartDrag)));
}

#[test]
fn native_window_resize_begins_on_edge_and_corner_press() {
    use egui::viewport::ResizeDirection as D;
    for (pos, direction) in [
        (Pos2::new(1.0, 1.0), D::NorthWest),
        (Pos2::new(W / 2.0, 1.0), D::North),
        (Pos2::new(W - 1.0, 1.0), D::NorthEast),
        (Pos2::new(W - 1.0, H / 2.0), D::East),
        (Pos2::new(W - 1.0, H - 1.0), D::SouthEast),
        (Pos2::new(W / 2.0, H - 1.0), D::South),
        (Pos2::new(1.0, H - 1.0), D::SouthWest),
        (Pos2::new(1.0, H / 2.0), D::West),
    ] {
        let ctx = ctx();
        frame(&ctx, 0.0, vec![], plain);
        frame(&ctx, 0.05, vec![egui::Event::PointerMoved(pos)], plain);
        let (_, commands, _) = frame(&ctx, 0.10, vec![press(pos, true)], plain);
        assert!(
            commands.iter().any(|command| matches!(command,
            egui::ViewportCommand::BeginResize(actual) if *actual == direction)),
            "missing resize command for {direction:?}: {commands:?}"
        );
        assert!(!commands
            .iter()
            .any(|command| matches!(command, egui::ViewportCommand::StartDrag)));
    }
}

#[test]
fn native_window_drag_does_not_steal_menu_or_window_button_presses() {
    let menus = &[crate::components::menu::Menu::new("File", vec![])];
    for pos in [
        Pos2::new(66.0, HEIGHT / 2.0),
        control_center(0.0),
        control_center(1.0),
        control_center(2.0),
    ] {
        let ctx = ctx();
        let spec = || Titlebar {
            menus,
            show_title: false,
            ..plain()
        };
        frame(&ctx, 0.0, vec![], spec);
        frame(&ctx, 0.05, vec![egui::Event::PointerMoved(pos)], spec);
        let (_, commands, _) = frame(&ctx, 0.10, vec![press(pos, true)], spec);
        assert!(
            !commands
                .iter()
                .any(|command| matches!(command, egui::ViewportCommand::StartDrag)),
            "interactive titlebar control started a move at {pos:?}"
        );
    }
}

#[test]
fn maximized_and_fullscreen_windows_have_no_resize_handles() {
    for fullscreen in [false, true] {
        let ctx = ctx();
        let pos = Pos2::new(W - 1.0, H - 1.0);
        for (time, events) in [
            (0.0, vec![]),
            (0.05, vec![egui::Event::PointerMoved(pos)]),
            (0.10, vec![press(pos, true)]),
        ] {
            let mut input = raw_input(time, events);
            let viewport = input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap();
            viewport.maximized = Some(!fullscreen);
            viewport.fullscreen = Some(fullscreen);
            let output = ctx.run(input, |ctx| {
                show(ctx, plain());
            });
            assert!(!output.viewport_output[&egui::ViewportId::ROOT]
                .commands
                .iter()
                .any(|command| matches!(command, egui::ViewportCommand::BeginResize(_))));
        }
    }
}

#[cfg(feature = "accesskit")]
#[test]
fn switcher_grows_with_async_results_and_scrolls_only_for_screen_overflow() {
    let names = [
        "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten",
    ];
    let apps: Vec<_> = names
        .iter()
        .enumerate()
        .map(|(i, &name)| OpenApp {
            id: i as u64,
            label: name,
            current: false,
            icon: AppIcon::Vector(Icon::TextDoc),
            window_title: name,
        })
        .collect();
    let count = std::cell::Cell::new(2);
    let paint = |ctx: &egui::Context| {
        show(
            ctx,
            Titlebar {
                app_switcher: Some(AppSwitcher {
                    entries: &apps[..count.get()],
                    status: None,
                    closable: false,
                }),
                ..Default::default()
            },
        );
    };
    let mut session = crate::testing::drive::Session::new(crate::testing::drive::Screen::DESK);
    session.settle(paint);
    session.tap_named("Switch app", paint);
    session.settle(paint);
    assert!(!crate::testing::drive::named_controls(session.tree())
        .iter()
        .any(|(name, _)| name.starts_with("Scroll ")));
    count.set(10);
    session.settle(paint);
    let controls = crate::testing::drive::named_controls(session.tree());
    assert!(
        !controls.iter().any(|(name, _)| name.starts_with("Scroll ")),
        "all ten fit the screen: {controls:?}"
    );
    for name in names {
        let row = controls
            .iter()
            .find(|(label, _)| label == name)
            .expect("every row is available")
            .1;
        assert!(row.y >= HEIGHT && row.bottom() <= 900.0, "{name}: {row:?}");
    }

    let mut short =
        crate::testing::drive::Session::new(crate::testing::drive::Screen::new(900.0, 260.0));
    short.settle(paint);
    short.tap_named("Switch app", paint);
    short.settle(paint);
    let controls = crate::testing::drive::named_controls(short.tree());
    let end = controls
        .iter()
        .find(|(name, _)| name == "Scroll to bottom")
        .expect("real overflow uses shared controls")
        .1;
    assert!(
        end.y >= HEIGHT && end.bottom() <= 260.0,
        "controls stay on screen: {end:?}"
    );
    short.tap_named("Scroll to bottom", paint);
    short.settle(paint);
    let controls = crate::testing::drive::named_controls(short.tree());
    let last = controls
        .iter()
        .find(|(name, _)| name == "Ten")
        .expect("last row reachable")
        .1;
    assert!(
        last.y >= HEIGHT && last.bottom() <= 260.0,
        "last row fits after jumping: {last:?}"
    );
}

/// WCAG 2.2 SC 2.4.7 Focus Visible: `window_control` (minimize/maximize/close) painted a
/// hover wash and its glyph but no kit focus ring at all — the one titlebar control this
/// module's own audit found unfixed alongside `band_chip`/the shared well. Tab-focused on a
/// real frame, `focus_ring` now paints it.
#[cfg(feature = "accesskit")]
#[test]
fn window_control_paints_the_shared_focus_ring_when_tab_reached() {
    // All three window controls share this one function; a row of all three, Tab-walked in
    // order, is what the commit message actually claims — not the Close variant alone.
    let ctx = ctx();
    ctx.enable_accesskit();
    let title_rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(900.0, HEIGHT));
    let run = |events: Vec<egui::Event>| {
        ctx.run(raw_input(0.0, events), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let _ = window_control(ui, 300.0, title_rect, "Minimize", "\u{2212}", false);
                let _ = window_control(ui, 340.0, title_rect, "Maximize", "\u{25a1}", false);
                let _ = window_control(ui, 380.0, title_rect, "Close", "\u{d7}", true);
            });
        })
    };
    let _ = run(Vec::new());
    let key = egui::Event::Key {
        key: egui::Key::Tab,
        physical_key: Some(egui::Key::Tab),
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    for name in ["Minimize", "Maximize", "Close"] {
        let output = run(vec![key.clone()]);
        let tree = output
            .platform_output
            .accesskit_update
            .expect("a real Tab-focused frame produces an AccessKit tree");
        crate::testing::accessibility::assert_wcag_2_4_7(
            &tree,
            crate::testing::accessibility::ExpectedFocus::new(name, egui::accesskit::Role::Button),
            &output.shapes,
            &format!("window_control · {name} · Tab-focused"),
        );
    }
}

/// Red witness: the SAME real Tab-focused window control above, shapes withheld rather than
/// a fabricated tree.
#[cfg(feature = "accesskit")]
#[test]
#[should_panic(expected = "WCAG 2.2 SC 2.4.7")]
fn window_control_without_its_painted_shapes_fails_the_focus_visible_contract() {
    let ctx = ctx();
    ctx.enable_accesskit();
    let title_rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(900.0, HEIGHT));
    let left = 400.0;
    let run = |events: Vec<egui::Event>| {
        ctx.run(raw_input(0.0, events), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let _ = window_control(ui, left, title_rect, "Close", "\u{d7}", true);
            });
        })
    };
    let _ = run(Vec::new());
    let key = egui::Event::Key {
        key: egui::Key::Tab,
        physical_key: Some(egui::Key::Tab),
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    let output = run(vec![key]);
    let tree = output
        .platform_output
        .accesskit_update
        .expect("a real Tab-focused frame produces an AccessKit tree");
    crate::testing::accessibility::assert_wcag_2_4_7(
        &tree,
        crate::testing::accessibility::ExpectedFocus::new("Close", egui::accesskit::Role::Button),
        &[],
        "window_control · shapes withheld (red witness)",
    );
}

#[cfg(feature = "accesskit")]
#[test]
fn native_move_and_resize_targets_are_pointer_only_not_unnamed_tab_stops() {
    let ctx = ctx();
    ctx.enable_accesskit();
    for tick in 0..3 {
        let (_, _, output) = frame(&ctx, tick as f64 / 60.0, vec![], plain);
        let tree = output.platform_output.accesskit_update.unwrap();
        let faults = crate::testing::accessibility::wcag_4_1_2_faults(&tree);
        assert!(faults.is_empty(), "native titlebar: {faults:#?}");
        for label in ["Minimize", "Maximize", "Close"] {
            assert!(
                tree.nodes
                    .iter()
                    .any(|(_, node)| node.label() == Some(label)),
                "window command lost: {label}"
            );
        }
    }
}

#[test]
fn a_named_brand_action_clicks_without_starting_a_window_drag() {
    let ctx = ctx();
    let spec = || Titlebar {
        title: "Atlas",
        mark_action: Some("Home"),
        ..Default::default()
    };
    let (response, commands) = click(&ctx, Pos2::new(24., HEIGHT / 2.), spec);
    assert!(response.mark_clicked);
    assert!(!response.drag_started);
    assert!(!commands
        .iter()
        .any(|c| matches!(c, egui::ViewportCommand::StartDrag)));
}

#[test]
fn layout_buttons_change_only_their_panel_without_window_commands() {
    fn spec() -> Titlebar<'static> {
        Titlebar {
            layout: Some(LayoutState::default()),
            ..plain()
        }
    }
    for index in 1..=3 {
        let ctx = ctx();
        let pos = Pos2::new(
            W - 1.0 - WINDOW_CONTROLS_W - layout::WIDTH + (index as f32 + 0.5) * 36.0,
            HEIGHT / 2.0,
        );
        frame(&ctx, 0.0, vec![], spec);
        frame(&ctx, 0.05, vec![egui::Event::PointerMoved(pos)], spec);
        let (down, commands, _) = frame(&ctx, 0.1, vec![press(pos, true)], spec);
        assert!(!down.drag_started);
        assert!(commands.is_empty());
        let (up, commands, _) = frame(&ctx, 0.15, vec![press(pos, false)], spec);
        assert_eq!(
            up.layout,
            Some(LayoutState {
                left_sidebar: index == 1,
                bottom_panel: index == 2,
                right_sidebar: index == 3
            })
        );
        assert!(commands.is_empty());
    }
}
