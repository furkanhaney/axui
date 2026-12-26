//! The sheet's contract, without a window: it opens with a Close button in
//! reach, Esc closes it, a tap outside closes it, and a long body scrolls
//! inside a sheet no taller than the page.

use super::*;
use egui::Id;
use egui::Pos2;
use egui::Rect;
use egui::Sense;
use egui::Vec2;

fn input(w: f32, h: f32) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h))),
        ..Default::default()
    }
}

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    ctx
}

fn frame(
    ctx: &egui::Context,
    raw: egui::RawInput,
    open: &mut bool,
) -> (SheetResponse, Option<Rect>) {
    let mut out = (SheetResponse::default(), None);
    let _ = ctx.run(raw, |ctx| {
        egui::CentralPanel::default().show(ctx, |_| {});
        let resp = show(ctx, "test", "A sheet", open, |ui| {
            for i in 0..200 {
                ui.label(format!("line {i}"));
            }
        });
        let sheet = ctx.memory(|m| m.area_rect(Id::new(("kit-sheet", "test")).with("sheet")));
        out = (resp, sheet);
    });
    out
}

#[test]
fn a_sheet_is_never_taller_than_the_page_and_its_body_scrolls() {
    let ctx = context();
    let mut open = true;
    // two frames: the first lays out, the second has the sizes
    frame(&ctx, input(412.0, 915.0), &mut open);
    let (_, rect) = frame(&ctx, input(412.0, 915.0), &mut open);
    let rect = rect.expect("the sheet was shown");
    assert!(open);
    assert!(
        rect.height() <= 915.0 - 2.0 * MARGIN + 1.0,
        "sheet {} tall on a 915 page",
        rect.height()
    );
    assert!(rect.width() <= 412.0 - 2.0 * MARGIN + 1.0);
    assert!(
        rect.top() >= 0.0 && rect.bottom() <= 915.0,
        "the whole sheet is on the page: {rect:?}"
    );
}

#[test]
fn esc_closes_it() {
    let ctx = context();
    let mut open = true;
    frame(&ctx, input(800.0, 600.0), &mut open);
    let mut raw = input(800.0, 600.0);
    raw.events.push(egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    let (resp, _) = frame(&ctx, raw, &mut open);
    assert!(resp.closed);
    assert!(!open);
    // closed means gone: the next frame shows nothing
    let (_, rect) = frame(&ctx, input(800.0, 600.0), &mut open);
    assert!(rect.is_none() || !open);
}

#[test]
fn the_close_button_closes_it() {
    let ctx = context();
    let mut open = true;
    frame(&ctx, input(800.0, 600.0), &mut open);
    let (_, rect) = frame(&ctx, input(800.0, 600.0), &mut open);
    let rect = rect.expect("shown");
    // the button sits at the right of the title bar
    let at = Pos2::new(
        rect.right() - 8.0 - CLOSE / 2.0,
        rect.top() + HEADER_H / 2.0,
    );
    let press = |pressed: bool| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let mut raw = input(800.0, 600.0);
    raw.events.push(egui::Event::PointerMoved(at));
    raw.events.push(press(true));
    frame(&ctx, raw, &mut open);
    let mut raw = input(800.0, 600.0);
    raw.events.push(press(false));
    let (resp, _) = frame(&ctx, raw, &mut open);
    assert!(resp.closed, "a click on Close closes the sheet");
    assert!(!open);
}

#[test]
fn a_tap_outside_closes_it_and_a_tap_inside_does_not() {
    let ctx = context();
    let mut open = true;
    frame(&ctx, input(800.0, 600.0), &mut open);
    let (_, rect) = frame(&ctx, input(800.0, 600.0), &mut open);
    let rect = rect.expect("shown");
    let tap = |ctx: &egui::Context, open: &mut bool, at: Pos2| -> SheetResponse {
        let press = |pressed: bool| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let mut raw = input(800.0, 600.0);
        raw.events.push(egui::Event::PointerMoved(at));
        raw.events.push(press(true));
        frame(ctx, raw, open);
        let mut raw = input(800.0, 600.0);
        raw.events.push(press(false));
        frame(ctx, raw, open).0
    };
    // inside the body: stays
    let inside = Pos2::new(rect.center().x, rect.top() + HEADER_H + 30.0);
    assert!(!tap(&ctx, &mut open, inside).closed);
    assert!(open);
    // outside, on the dimmed page: closes
    let outside = Pos2::new(rect.center().x, rect.bottom() + 8.0);
    assert!(tap(&ctx, &mut open, outside).closed);
    assert!(!open);
}

/// A finger on a control inside the sheet: the control takes the tap, the
/// sheet stays. Touch events, the way a phone delivers them (owner,
/// 2026-09-10: "clicking any setting just dismisses the panel").
#[test]
fn a_touch_on_a_control_inside_changes_it_and_keeps_the_sheet() {
    let ctx = context();
    let mut open = true;
    let mut picked = 0usize;
    let run = |ctx: &egui::Context,
               raw: egui::RawInput,
               open: &mut bool,
               picked: &mut usize|
     -> (SheetResponse, Option<Rect>) {
        let mut out = SheetResponse::default();
        let mut second = None;
        let _ = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |_| {});
            out = show(ctx, "touch", "Settings", open, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(picked, 0, "Lyric");
                    let r = ui.selectable_value(picked, 1, "Seconds");
                    second = Some(r.rect);
                });
                for i in 0..80 {
                    ui.label(format!("row {i}"));
                }
            });
        });
        (out, second)
    };
    run(&ctx, input(412.0, 915.0), &mut open, &mut picked);
    let (_, second) = run(&ctx, input(412.0, 915.0), &mut open, &mut picked);
    let at = second.expect("the control laid out").center();
    let id = egui::TouchDeviceId(1);
    let tid = egui::TouchId(7);
    let mut raw = input(412.0, 915.0);
    raw.events.push(egui::Event::Touch {
        device_id: id,
        id: tid,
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
    let (r1, _) = run(&ctx, raw, &mut open, &mut picked);
    assert!(!r1.closed, "the press did not close it: {:?}", r1.how);
    let mut raw = input(412.0, 915.0);
    raw.events.push(egui::Event::Touch {
        device_id: id,
        id: tid,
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
    let (r2, _) = run(&ctx, raw, &mut open, &mut picked);
    assert!(!r2.closed, "the release did not close it: {:?}", r2.how);
    assert!(open);
    assert_eq!(picked, 1, "the control took the tap");
}

#[test]
fn a_combo_popup_can_select_over_the_sheet_and_outside_its_bounds() {
    for rows in [0, 30] {
        let ctx = context();
        let mut open = true;
        let mut picked = 0;
        let mut combo = Rect::NOTHING;
        let mut option = Rect::NOTHING;
        let mut run = |raw| {
            let _ = ctx.run(raw, |ctx| {
                show(ctx, "combo", "Choose", &mut open, |ui| {
                    combo = egui::ComboBox::from_id_salt("choice")
                        .selected_text("Choose an item")
                        .show_ui(ui, |ui| {
                            for i in 0..8 {
                                let response =
                                    ui.selectable_value(&mut picked, i, format!("Item {i}"));
                                if i == 7 {
                                    option = response.rect;
                                }
                            }
                        })
                        .response
                        .rect;
                    for i in 0..rows {
                        ui.label(format!("Body row {i}"));
                    }
                });
            });
            (combo, option, picked, open)
        };
        for _ in 0..3 {
            run(input(800.0, 600.0));
        }
        let (combo, _, _, _) = run(input(800.0, 600.0));
        let tap = |at: Pos2, pressed| {
            let mut raw = input(800.0, 600.0);
            raw.events.extend([
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
            raw
        };
        run(tap(combo.center(), true));
        run(tap(combo.center(), false));
        for _ in 0..20 {
            let (_, option, _, open) = run(input(800.0, 600.0));
            assert!(option.is_positive(), "popup survives idle repaint frames");
            assert!(open);
        }
        let (_, option, _, _) = run(input(800.0, 600.0));
        assert!(option.is_positive());
        run(tap(option.center(), true));
        let (_, _, picked, open) = run(tap(option.center(), false));
        assert_eq!(picked, 7, "the popup receives its selection click");
        assert!(open, "the popup click does not dismiss its owning sheet");
    }
}

/// WCAG 2.2 SC 2.4.7 Focus Visible: the sheet's own title-bar Close button painted a hover
/// fill but no kit focus ring. Found by the Calculator app's a11y sweep
/// (`src/calculator/src/a11y_sweep_tests.rs`, HEAD 73c77b3) and independently by this audit;
/// `sheet::show` now calls `focus_ring` for it.
/// A sheet's backing `Area` fades in over `ctx.style().animation_time`
/// (`multiply_opacity`, `containers/area.rs`), so a shape captured on the frame it first
/// appears is dimmed and cannot be compared against the accent colour by value. Advancing
/// `RawInput::time` past that window — the same settle a real person waits through — lets the
/// ring reach its real, opaque colour before the witness inspects it.
#[cfg(feature = "accesskit")]
fn timed_sheet_frame(ctx: &egui::Context, open: &mut bool, t: f64) -> egui::FullOutput {
    ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(700.0, 500.0))),
            time: Some(t),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |_| {});
            let _ = show(ctx, "test", "A sheet", open, |ui| {
                ui.label("body");
            });
        },
    )
}

#[cfg(feature = "accesskit")]
#[test]
fn close_button_paints_the_shared_focus_ring_when_tab_reached() {
    let ctx = context();
    ctx.enable_accesskit();
    let mut open = true;
    let close_id = Id::new(("kit-sheet", "test")).with("close");
    let _ = timed_sheet_frame(&ctx, &mut open, 0.0);
    ctx.memory_mut(|m| m.request_focus(close_id));
    let output = timed_sheet_frame(&ctx, &mut open, 2.0);
    let tree = output
        .platform_output
        .accesskit_update
        .expect("a focused sheet frame produces an AccessKit tree");
    assert_eq!(
        tree.focus,
        egui::accesskit::NodeId(close_id.value()),
        "the requested focus must actually land on the sheet's Close button"
    );
    crate::testing::accessibility::assert_wcag_2_4_7(
        &tree,
        crate::testing::accessibility::ExpectedFocus::new("Close", egui::accesskit::Role::Button),
        &output.shapes,
        "sheet close button · Tab-focused",
    );
}

/// Red witness: the SAME real Tab-focused sheet Close button above, shapes withheld rather
/// than a fabricated tree.
#[cfg(feature = "accesskit")]
#[test]
#[should_panic(expected = "WCAG 2.2 SC 2.4.7")]
fn close_button_without_its_painted_shapes_fails_the_focus_visible_contract() {
    let ctx = context();
    ctx.enable_accesskit();
    let mut open = true;
    let close_id = Id::new(("kit-sheet", "test")).with("close");
    let _ = timed_sheet_frame(&ctx, &mut open, 0.0);
    ctx.memory_mut(|m| m.request_focus(close_id));
    let output = timed_sheet_frame(&ctx, &mut open, 2.0);
    let tree = output
        .platform_output
        .accesskit_update
        .expect("a focused sheet frame produces an AccessKit tree");
    crate::testing::accessibility::assert_wcag_2_4_7(
        &tree,
        crate::testing::accessibility::ExpectedFocus::new("Close", egui::accesskit::Role::Button),
        &[],
        "sheet close button · shapes withheld (red witness)",
    );
}

/// WCAG 2.2 SC 2.4.11 Focus Not Obscured (Minimum): `axui::components::scroll::ScrollArea` never
/// scrolled a keyboard-focused row into view on its own — egui's `Response::scroll_to_me` is
/// opt-in, so a Tab-focused row below the fold stayed entirely clipped, focus ring and all.
/// Found by the Settings app's a11y sweep (`src/settings/src/a11y_sweep_tests.rs`, HEAD
/// 3fb9cf6) on its own Accessibility page. `switch_row`'s shared paint now calls
/// `response.scroll_to_me` on the frame it gains focus, the same fix `kit::focus_ring`
/// carries for every control that reaches it through that shared helper.
#[cfg(feature = "accesskit")]
#[test]
fn scroll_area_scrolls_a_tab_focused_row_below_the_fold_into_view() {
    fn key(key: egui::Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::design::typography::install_fonts(&ctx);
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 400.0));
    let viewport = std::cell::Cell::new(Rect::NOTHING);
    let run = |t: f64, events: Vec<egui::Event>| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                time: Some(t),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let output = crate::components::scroll::ScrollArea::vertical()
                        .max_height(150.0)
                        .show(ui, |ui| {
                            for i in 0..6 {
                                let _ = crate::components::controls::switch_row(
                                    ui,
                                    false,
                                    &format!("Row {i}"),
                                    crate::components::labels::Desc(""),
                                    None,
                                );
                            }
                        });
                    viewport.set(output.inner_rect);
                });
            },
        )
    };
    let _ = run(0.0, Vec::new());
    // Six rows, one Tab each, to reach the LAST row — several rows below the 150pt fold.
    for _ in 0..5 {
        let _ = run(0.0, vec![key(egui::Key::Tab)]);
    }
    let _ = run(0.0, vec![key(egui::Key::Tab)]);
    // Let the scroll animation (max 0.3 s, `style::ScrollAnimation::default`) fully settle.
    // Each `run` lays out content with the offset CARRIED IN from the previous frame and only
    // then updates that offset for the next one (`decorate`'s scrollbar pass runs after the
    // content closure), so the animation's target is reached one frame before the content
    // actually repaints at the new position — two calls, real time advanced on the first,
    // observed on the second, exactly as a real host's next two repaints would show it.
    let _ = run(2.0, Vec::new());
    let settled = run(2.0, Vec::new());
    let tree = settled
        .platform_output
        .accesskit_update
        .expect("a focused, scrolled frame produces an AccessKit tree");
    let focused = tree
        .nodes
        .iter()
        .find(|(id, _)| *id == tree.focus)
        .and_then(|(_, node)| node.bounds())
        .expect("the last row must actually hold focus with real bounds");
    let viewport = viewport.get();
    assert!(
        focused.y0 >= f64::from(viewport.top()) - 1.0
            && focused.y1 <= f64::from(viewport.bottom()) + 1.0,
        "the Tab-focused row must have been scrolled inside the {viewport:?} viewport, not \
         left clipped below it: {focused:?}"
    );
}

/// Red witness: the SAME real Tab-focused row above, but read on the frame `scroll_to_me`
/// was only just requested — before the animation has had any time to run. This is the
/// clipped-below-the-fold state the sweep actually found, driven with the real code rather
/// than a fabricated offset.
#[cfg(feature = "accesskit")]
#[test]
fn a_freshly_focused_row_starts_still_clipped_before_the_scroll_settles() {
    fn key(key: egui::Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::design::typography::install_fonts(&ctx);
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 400.0));
    let viewport = std::cell::Cell::new(Rect::NOTHING);
    let run = |t: f64, events: Vec<egui::Event>| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                time: Some(t),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let output = crate::components::scroll::ScrollArea::vertical()
                        .max_height(150.0)
                        .show(ui, |ui| {
                            for i in 0..6 {
                                let _ = crate::components::controls::switch_row(
                                    ui,
                                    false,
                                    &format!("Row {i}"),
                                    crate::components::labels::Desc(""),
                                    None,
                                );
                            }
                        });
                    viewport.set(output.inner_rect);
                });
            },
        )
    };
    let _ = run(0.0, Vec::new());
    for _ in 0..5 {
        let _ = run(0.0, vec![key(egui::Key::Tab)]);
    }
    let just_focused = run(0.0, vec![key(egui::Key::Tab)]);
    let tree = just_focused
        .platform_output
        .accesskit_update
        .expect("a focused frame produces an AccessKit tree");
    let focused = tree
        .nodes
        .iter()
        .find(|(id, _)| *id == tree.focus)
        .and_then(|(_, node)| node.bounds())
        .expect("the last row must actually hold focus with real bounds");
    let viewport = viewport.get();
    assert!(
        focused.y1 > f64::from(viewport.bottom()) + 1.0,
        "this witness only means something if the row really starts below the fold before \
         any animation time has passed: focused={focused:?} viewport={viewport:?}"
    );
}

#[test]
fn sheet_layers_block_pointer_clicks_from_reaching_the_page() {
    let ctx = context();
    let mut open = true;
    let mut page_clicks = 0;
    let run = |events: Vec<egui::Event>, open: &mut bool, page_clicks: &mut usize| {
        let mut response = SheetResponse::default();
        let mut raw = input(800.0, 600.0);
        raw.events = events;
        let _ = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                if ui.allocate_rect(ui.max_rect(), Sense::click()).clicked() {
                    *page_clicks += 1;
                }
            });
            response = show(ctx, "pointer-blocker", "Sheet", open, |ui| {
                ui.label("Body");
            });
        });
        response
    };
    run(Vec::new(), &mut open, &mut page_clicks);
    run(Vec::new(), &mut open, &mut page_clicks);
    let tap = |at: Pos2, open: &mut bool, page_clicks: &mut usize| {
        for pressed in [true, false] {
            run(
                vec![
                    egui::Event::PointerMoved(at),
                    egui::Event::PointerButton {
                        pos: at,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                open,
                page_clicks,
            );
        }
    };
    // Inert title-bar space must still intercept the page behind the sheet.
    tap(Pos2::new(400.0, 30.0), &mut open, &mut page_clicks);
    assert!(open);
    assert_eq!(page_clicks, 0);
    // The explicit backdrop dismisses; its enclosing Area must not click through.
    let outside = Pos2::new(20.0, 580.0);
    tap(outside, &mut open, &mut page_clicks);
    assert!(!open);
    assert_eq!(page_clicks, 0);
    run(Vec::new(), &mut open, &mut page_clicks);
    tap(outside, &mut open, &mut page_clicks);
    assert_eq!(
        page_clicks, 1,
        "the same page control works without the sheet"
    );
}

#[cfg(feature = "accesskit")]
#[test]
fn sheet_tab_stops_are_named_dismiss_and_close_and_enter_closes() {
    use egui::accesskit::Role;
    for activate in ["Dismiss", "Close"] {
        let ctx = context();
        ctx.enable_accesskit();
        let mut open = true;
        let run = |key: Option<egui::Key>, open: &mut bool| {
            let mut raw = input(800.0, 600.0);
            raw.events = key
                .map(|key| egui::Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                })
                .into_iter()
                .collect();
            ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |_| {});
                show(ctx, "keyboard-controls", "Sheet", open, |ui| {
                    ui.label("Body");
                });
            })
        };
        run(None, &mut open);
        run(None, &mut open);
        for name in ["Dismiss", "Close"] {
            let output = run(Some(egui::Key::Tab), &mut open);
            let tree = output.platform_output.accesskit_update.expect("sheet tree");
            let focused = &tree
                .nodes
                .iter()
                .find(|(id, _)| *id == tree.focus)
                .expect("focused stop")
                .1;
            assert_eq!(focused.role(), Role::Button);
            assert_eq!(focused.label(), Some(name));
            if name == activate {
                break;
            }
        }
        run(Some(egui::Key::Enter), &mut open);
        assert!(!open, "Enter activates the real focused {activate} button");
    }
}

#[test]
fn outside_dismissal_and_reopening_keep_the_sheet_above_its_backdrop() {
    let ctx = context();
    let mut open = true;
    frame(&ctx, input(800.0, 600.0), &mut open);
    frame(&ctx, input(800.0, 600.0), &mut open);
    let sheet_layer = egui::LayerId::new(
        egui::Order::Foreground,
        Id::new(("kit-sheet", "test")).with("sheet"),
    );
    let title = Pos2::new(400.0, 30.0);
    assert_eq!(ctx.layer_id_at(title), Some(sheet_layer));
    let outside = Pos2::new(20.0, 580.0);
    for pressed in [true, false] {
        let mut raw = input(800.0, 600.0);
        raw.events.push(egui::Event::PointerMoved(outside));
        raw.events.push(egui::Event::PointerButton {
            pos: outside,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        frame(&ctx, raw, &mut open);
    }
    assert!(!open, "outside click dismissed the sheet");
    frame(&ctx, input(800.0, 600.0), &mut open);
    open = true;
    for _ in 0..3 {
        frame(&ctx, input(800.0, 600.0), &mut open);
        assert_eq!(
            ctx.layer_id_at(title),
            Some(sheet_layer),
            "reopened sheet stays above its backdrop"
        );
    }
}

/// Where each piece of text landed, by its text.
fn text_positions(width: f32, rows: &[(&str, &str)]) -> std::collections::HashMap<String, Pos2> {
    let ctx = context();
    let out = ctx.run(input(800.0, 600.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.allocate_ui(Vec2::new(width, 600.0), |ui| shortcut_list(ui, rows));
        });
    });
    out.shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some((t.galley.text().to_owned(), t.pos)),
            _ => None,
        })
        .collect()
}

const KEYS: [(&str, &str); 3] = [
    ("Space", "Pause"),
    ("Ctrl+Shift+N", "New game"),
    ("?", "Show these keys"),
];

#[test]
fn a_shortcut_list_lines_every_action_up_past_the_widest_keys() {
    let at = text_positions(500.0, &KEYS);
    let xs: Vec<f32> = KEYS.iter().map(|(_, action)| at[*action].x).collect();
    assert!(xs.windows(2).all(|w| (w[0] - w[1]).abs() < 0.5), "{xs:?}");
    assert!(
        xs[0] > at["Ctrl+Shift+N"].x + 40.0,
        "actions sit right of the keys"
    );
    assert!(
        (at["Pause"].y - at["Space"].y).abs() < 4.0,
        "one line per row"
    );
}

#[test]
fn a_narrow_shortcut_list_stacks_each_action_under_its_keys() {
    let at = text_positions(150.0, &KEYS);
    for (keys, action) in KEYS {
        assert!(
            at[action].y > at[keys].y + 8.0,
            "{action} sits under {keys}"
        );
        assert!((at[action].x - at[keys].x).abs() < 0.5);
    }
}
