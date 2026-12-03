//! Tests for the navigation-row, gate, dialog-footer, and band-rule primitives declared in
//! `kit_navigation_controls.rs` (spliced into `kit.rs` via `include!`, so its symbols live
//! directly in the `kit` module and are reached the same way every other `kit_tests` sibling
//! reaches them). Split off so `kit_tests.rs` stays short, same convention as
//! `kit_panel_tests` and `kit_pills_tests`.

#[allow(unused_imports)]
use super::super::*;
use super::*;

#[test]
fn compact_state_button_owns_both_semantic_state_families_and_exact_footprint() {
    let palette = crate::design::palette::current();
    let neutral_accent = compact_state_button_style(CompactStateButtonKind::Accent(false));
    let active_accent = compact_state_button_style(CompactStateButtonKind::Accent(true));
    let neutral_completion = compact_state_button_style(CompactStateButtonKind::Completion(false));
    let complete = compact_state_button_style(CompactStateButtonKind::Completion(true));

    assert_eq!(
        neutral_accent,
        (
            crate::design::palette::overstage_button(),
            Stroke::new(1.0, crate::design::palette::overstage_ring()),
            palette.fg_dim,
        )
    );
    assert_eq!(
        active_accent,
        (
            palette.accent_soft,
            Stroke::new(1.0, crate::design::palette::accent()),
            crate::design::palette::gray_tier(palette, 0xe8),
        )
    );
    assert_eq!(
        neutral_completion,
        (
            crate::design::palette::overstage_button(),
            Stroke::new(1.0, crate::design::palette::overstage_ring()),
            palette.fg_dim,
        )
    );
    assert_eq!(
        complete,
        (
            palette.ok.gamma_multiply(0.04),
            Stroke::new(1.0, palette.ok),
            palette.ok,
        )
    );

    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut rect = Rect::NOTHING;
    let output = ctx.run(raw_input(120.0, 80.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            rect = compact_state_button(
                ui,
                "S",
                crate::components::labels::A11y("Solo layer"),
                CompactStateButtonKind::Accent(true),
            )
            .rect;
        });
    });
    assert_eq!(rect.size(), Vec2::splat(24.0));
    assert!(
        output.shapes.iter().any(|shape| {
            matches!(
                &shape.shape,
                egui::Shape::Rect(rect)
                    if rect.rect.size() == Vec2::splat(24.0)
                        && rect.corner_radius == egui::CornerRadius::same(5)
            )
        }),
        "the compact control must paint its inherited 5-point corner inside the 24-point box"
    );
}

/// A nav row's label that cannot fit the rail is cut on a character boundary (already pinned
/// by `ellipsize_cuts_on_char_boundaries_and_reports_the_cut`), and separately — the thing
/// this test pins — the row hands the FULL, uncut label to the tooltip so the truncated name
/// is still readable on hover. `everything_is_visible` is egui's own testing escape hatch for
/// exactly this: it bypasses the pointer-hover and half-second tooltip-delay requirements so
/// the popup paints deterministically in a headless pass instead of racing simulated time.
#[test]
fn a_cut_nav_label_offers_its_full_text_as_a_tooltip() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    ctx.memory_mut(|mem| mem.set_everything_is_visible(true));

    let long_label = "This Nav Label Is Far Too Long For A Narrow Rail To Ever Fit";
    let cut_output = ctx.run(raw_input(140.0, 120.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            nav_item_icon_collapsible_response(ui, long_label, None, false, 0.0, false);
        });
    });

    let fitting_output = ctx.run(raw_input(400.0, 120.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            nav_item_icon_collapsible_response(ui, "Home", None, false, 0.0, false);
        });
    });

    assert!(
        cut_output.shapes.len() > fitting_output.shapes.len(),
        "a cut label must paint an extra tooltip layer the fitting row does not: cut={} fit={}",
        cut_output.shapes.len(),
        fitting_output.shapes.len()
    );
}

/// The blocked state's danger ring and its tooltip both key off the SAME condition
/// (`resp.clicked() || …`), so a genuine click — not just a hover — must both ring the
/// control in the danger tone and open its explanation immediately, on top of never letting
/// the action run. `an_available_control_is_gated_without_being_changed` and
/// `a_blocked_control_stays_reachable_refuses_the_action_and_explains_itself` in
/// `kit_panel_tests.rs` already cover the un-clicked shape of this contract; this is the
/// clicked one.
#[test]
fn a_click_on_a_blocked_control_rings_it_and_opens_its_reason_immediately() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    #[cfg(debug_assertions)]
    ctx.style_mut(|style| style.debug.show_interactive_widgets = true);

    let blocked = Availability::Blocked(Blocked {
        reason: "Another export is already running.",
        remediation: None,
    });
    let ran = std::cell::Cell::new(true);
    let button_rect = std::cell::Cell::new(Rect::NOTHING);
    let run = |events: Vec<egui::Event>, time: f64| {
        let mut input = raw_input(400.0, 300.0);
        input.time = Some(time);
        input.events = events;
        ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let resp = button_primary(ui, 160.0, "Export");
                button_rect.set(resp.rect);
                ran.set(gate(ui, &resp, "Export", &blocked));
            });
        })
    };

    let baseline = run(vec![], 0.0);
    let pos = button_rect.get().center();
    run(vec![egui::Event::PointerMoved(pos)], 0.05);
    run(
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        0.10,
    );
    let clicked_output = run(
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
        0.15,
    );

    assert!(
        !ran.get(),
        "a blocked control must never report that its action ran, clicked or not"
    );
    assert!(
        clicked_output.shapes.len() > baseline.shapes.len(),
        "a click on a blocked control must paint its danger ring and open its tooltip: \
         baseline={} clicked={}",
        baseline.shapes.len(),
        clicked_output.shapes.len()
    );
}

/// `dialog_footer` derives each button's width from its own label rather than sharing one
/// fixed size, right-aligns the pair with an 8 pt gap, and hands each `DialogFooter` flag
/// straight through to its own button's click — none of which the wrapper had ever run
/// before, so every line here was previously untouched.
#[test]
fn dialog_footer_derives_widths_from_labels_and_reports_each_click() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);

    let predicted_w = |painter: &egui::Painter, label: &str| -> f32 {
        let text = Token::Control
            .layout_no_wrap(painter, label, Color32::WHITE)
            .size()
            .x;
        (text + 44.0).max(96.0)
    };

    let row_rect = std::cell::Cell::new(Rect::NOTHING);
    let primary_w = std::cell::Cell::new(0.0_f32);
    let secondary_w = std::cell::Cell::new(0.0_f32);
    let outcomes = std::cell::Cell::new((false, false));
    let run = |events: Vec<egui::Event>, time: f64| {
        let mut input = raw_input(500.0, 200.0);
        input.time = Some(time);
        input.events = events;
        ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let avail = ui.available_rect_before_wrap();
                row_rect.set(avail);
                primary_w.set(predicted_w(ui.painter(), "Save changes"));
                secondary_w.set(predicted_w(ui.painter(), "Cancel"));
                let footer = dialog_footer(
                    ui,
                    crate::components::labels::Secondary("Cancel"),
                    crate::components::labels::Primary("Save changes"),
                );
                outcomes.set((footer.primary_clicked, footer.secondary_clicked));
            });
        })
    };

    run(vec![], 0.0);
    assert!(
        primary_w.get() >= 96.0 && secondary_w.get() >= 96.0,
        "both derived widths must respect the 96 pt floor"
    );

    let avail = row_rect.get();
    // The row starts at the cursor, regardless of unused page height.
    let click_at =
        |right_edge: f32, width: f32| Pos2::new(right_edge - width / 2.0, avail.top() + 20.0);

    // The primary button hugs the panel's right edge (it is added first into the
    // right-to-left row).
    let primary_pos = click_at(avail.right(), primary_w.get());
    run(vec![egui::Event::PointerMoved(primary_pos)], 0.05);
    run(
        vec![egui::Event::PointerButton {
            pos: primary_pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        0.10,
    );
    run(
        vec![egui::Event::PointerButton {
            pos: primary_pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
        0.15,
    );
    let (primary_clicked, secondary_clicked) = outcomes.get();
    assert!(
        primary_clicked,
        "clicking the primary button must set primary_clicked"
    );
    assert!(
        !secondary_clicked,
        "clicking the primary button must not also flip secondary"
    );

    // The secondary button sits 8 pt to the primary's left.
    let secondary_right = avail.right() - primary_w.get() - 8.0;
    let secondary_pos = click_at(secondary_right, secondary_w.get());
    run(vec![egui::Event::PointerMoved(secondary_pos)], 0.20);
    run(
        vec![egui::Event::PointerButton {
            pos: secondary_pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        0.25,
    );
    run(
        vec![egui::Event::PointerButton {
            pos: secondary_pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
        0.30,
    );
    let (primary_clicked_again, secondary_clicked) = outcomes.get();
    assert!(
        secondary_clicked,
        "clicking the secondary button must set secondary_clicked"
    );
    assert!(
        !primary_clicked_again,
        "a later frame with no pointer input over primary must not still report its click"
    );
}

/// The reserved-band group divider: two fixed 10 pt shoulders around a 1x16 rule, painted in
/// the current palette's edge color. Never called by any existing test before this.
#[test]
fn band_group_rule_reserves_two_shoulders_around_a_one_point_divider() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let before_x = std::cell::Cell::new(0.0_f32);
    let after_x = std::cell::Cell::new(0.0_f32);
    let item_spacing_x = std::cell::Cell::new(0.0_f32);
    let output = ctx.run(raw_input(400.0, 100.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                item_spacing_x.set(ui.spacing().item_spacing.x);
                before_x.set(ui.next_widget_position().x);
                band_group_rule(ui);
                after_x.set(ui.next_widget_position().x);
            });
        });
    });
    let advanced = after_x.get() - before_x.get();
    // 10pt + 1pt + 10pt for the rule itself, plus the one auto item-spacing egui inserts
    // after the rule's `allocate_exact_size` (there is none after a bare `add_space`).
    let expected = 21.0 + item_spacing_x.get();
    assert!(
        (advanced - expected).abs() < 0.5,
        "two 10pt shoulders plus a 1pt rule (plus one item-spacing gap) must advance the row \
         by {expected}pt, got {advanced}"
    );
    assert!(
        output.shapes.len() > 1,
        "the rule itself must actually paint a shape"
    );
}

/// The rail law itself: two rows in one sequence wearing one icon is a
/// first-frame dev crash, not a review comment ("Empty and same icons —
/// should be forbidden by the tab control in kit basically", owner,
/// 2026-08-31). Release builds skip the ledger; this test runs debug.
// The ledger it convicts is `#[cfg(debug_assertions)]`, so in a release profile
// there is no panic to expect and this test would fail for being right.
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "nav rail duplicate")]
fn a_nav_sequence_rejects_two_rows_wearing_one_icon() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            nav_item_icon(
                ui,
                "First",
                Some(crate::design::icons::Icon::Gear),
                false,
                0.0,
            );
            nav_item_icon(
                ui,
                "Second",
                Some(crate::design::icons::Icon::Gear),
                false,
                0.0,
            );
        });
    });
}

/// The ledger is per-pass: the SAME row repainting next frame is not a duplicate.
#[test]
fn the_same_icon_across_passes_is_not_a_duplicate() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    for _ in 0..3 {
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                nav_item_icon(
                    ui,
                    "Only",
                    Some(crate::design::icons::Icon::Gear),
                    false,
                    0.0,
                );
            });
        });
    }
}

/// Sibling rails are separate sequences: three panes in one row, each with its
/// own Home, is Studio's `nav_row_positions` golden and not a duplicate. egui
/// gives unsalted sibling children one `id`, so the ledger keys on `unique_id`.
#[test]
fn sibling_rails_may_each_wear_the_same_icon() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                for _ in 0..3 {
                    egui::Frame::NONE.show(ui, |ui| {
                        nav_item_icon(
                            ui,
                            "Home",
                            Some(crate::design::icons::Icon::House),
                            false,
                            0.0,
                        );
                        nav_item_icon(
                            ui,
                            "Gear",
                            Some(crate::design::icons::Icon::Gear),
                            false,
                            0.0,
                        );
                    });
                }
            });
        });
    });
}

/// A tree of like things repeats one icon per KIND on purpose, and
/// [`list_item_icon`](super::list_item_icon) is how a caller says so. Forty
/// documents in a vault are forty documents; the rail rule is about places.
#[test]
fn a_list_of_like_things_wears_one_icon_per_kind() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            crate::components::list_item_icon(
                ui,
                "Folder",
                Some(crate::design::icons::Icon::Folder),
                false,
                0.0,
            );
            for title in ["Web guide", "Install", "Vault"] {
                crate::components::list_item_icon(
                    ui,
                    title,
                    Some(crate::design::icons::Icon::TextDoc),
                    false,
                    0.0,
                );
            }
        });
    });
}

/// The escape hatch is a different NAME, not a flag: the same repetition still
/// crashes a rail, so an app cannot reach for the list row by accident and
/// quietly lose the rule it was meant to keep.
// The ledger it convicts is `#[cfg(debug_assertions)]`, so in a release profile
// there is no panic to expect and this test would fail for being right.
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "nav rail duplicate")]
fn the_rail_rule_survives_the_list_row_existing() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            crate::components::list_item_icon(
                ui,
                "Doc",
                Some(crate::design::icons::Icon::TextDoc),
                false,
                0.0,
            );
            nav_item_icon(
                ui,
                "Home",
                Some(crate::design::icons::Icon::House),
                false,
                0.0,
            );
            nav_item_icon(
                ui,
                "Also home",
                Some(crate::design::icons::Icon::House),
                false,
                0.0,
            );
        });
    });
}

// --- navigation OUTCOME: a row must actually navigate, not merely glow and name itself ---
//
// Every test above this line is satisfied by a row that paints correctly and registers its
// a11y name. None of them presses a row and checks that navigation happened. An adversary
// specimen (`K05`) changed `row`'s allocation from `Sense::click()` to `Sense::hover()`: the
// fill still eases in, the divider still tightens, `a11y_toggle` still fires — every witness
// above stays green — and the row can never be selected again, because `Response::clicked()`
// is unconditionally false for a hover-only sense. The tests below drive a synthetic pointer
// through a real press-and-release cycle and assert on the thing a caller actually does with
// the return value: pick a different row as selected. They must fail the instant `row`'s
// `Sense::click()` is weakened.

/// A three-row rail behaving exactly like a real caller: `if nav_item(ui, label, selected ==
/// i, 0.0) { selected = i; }`. Clicking a row must report that ROW as the one to select, and
/// clicking a DIFFERENT row on the next frame must select that different one — so this cannot
/// be satisfied by an implementation that always reports the same fixed row as clicked, and
/// cannot be satisfied by a row whose `Sense` never yields a click at all.
#[test]
fn clicking_a_nav_row_selects_it_and_a_different_row_selects_differently() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);

    let labels = ["Home", "Settings", "Library"];
    let rects = [
        std::cell::Cell::new(Rect::NOTHING),
        std::cell::Cell::new(Rect::NOTHING),
        std::cell::Cell::new(Rect::NOTHING),
    ];
    let selected = std::cell::Cell::new(0usize);

    let run = |events: Vec<egui::Event>, time: f64| {
        let mut input = raw_input(240.0, 400.0);
        input.time = Some(time);
        input.events = events;
        ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                for (i, label) in labels.iter().enumerate() {
                    let resp = nav_item_icon_collapsible_response(
                        ui,
                        label,
                        None,
                        selected.get() == i,
                        0.0,
                        false,
                    );
                    rects[i].set(resp.rect);
                    if resp.clicked() {
                        selected.set(i);
                    }
                }
            });
        })
    };

    // Settle geometry with an untouched frame, exactly like the dialog-footer test above.
    run(vec![], 0.0);
    let click_row = |i: usize, t0: f64| {
        let pos = rects[i].get().center();
        run(vec![egui::Event::PointerMoved(pos)], t0);
        run(
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            t0 + 0.05,
        );
        run(
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            t0 + 0.10,
        );
    };

    click_row(1, 0.10);
    assert_eq!(
        selected.get(),
        1,
        "a click on the second row must select the second row, not stay on the first"
    );

    click_row(2, 0.30);
    assert_eq!(
        selected.get(),
        2,
        "a click on the third row must select the THIRD row — a hard-coded 'always row 1' \
         implementation must not pass this"
    );

    click_row(0, 0.50);
    assert_eq!(
        selected.get(),
        0,
        "clicking back on the first row must select it again"
    );
}

/// The other half of the same contract: a row that is only ever HOVERED — pointer parked over
/// it, never pressed — must never become the selected one. This is what the K05 specimen's own
/// comment claims survives ("the row still glows... and never navigates"): under
/// `Sense::hover()` this test would still pass, because hovering never selects anything either
/// way. It exists so the pair with `clicking_a_nav_row_selects_it_and_a_different_row_selects_
/// differently` cannot both be satisfied by a row that never distinguishes hover from click —
/// that test requires an actual selection change, which a hover-only sense can never produce.
#[test]
fn hovering_a_nav_row_never_selects_it() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);

    let rect = std::cell::Cell::new(Rect::NOTHING);
    let selected = std::cell::Cell::new(0usize);
    let clicked_flag = std::cell::Cell::new(false);

    let run = |events: Vec<egui::Event>, time: f64| {
        let mut input = raw_input(240.0, 200.0);
        input.time = Some(time);
        input.events = events;
        ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let resp = nav_item_icon_collapsible_response(
                    ui,
                    "Library",
                    None,
                    selected.get() == 1,
                    0.0,
                    false,
                );
                rect.set(resp.rect);
                if resp.clicked() {
                    clicked_flag.set(true);
                    selected.set(1);
                }
            });
        })
    };

    run(vec![], 0.0);
    let pos = rect.get().center();
    // Sit the pointer over the row across several frames — long enough for `hover_t`'s ease
    // and any animation to fully settle — without ever pressing the button.
    for i in 0..10 {
        run(
            vec![egui::Event::PointerMoved(pos)],
            0.02 * (f64::from(i) + 1.0),
        );
    }

    assert!(
        !clicked_flag.get(),
        "hovering a nav row for many frames must never report a click"
    );
    assert_eq!(
        selected.get(),
        0,
        "hovering alone must never change which row is selected"
    );
}

/// Names the acceptance contract directly against the `Response`-returning form used by
/// callers that need hover/context-menu/drag state: `resp.clicked()` must flip true after a
/// genuine press-then-release on the row, and stay false through a hover-only cycle on the
/// same row — the exact two conditions `Sense::click()` vs `Sense::hover()` split apart. A row
/// downgraded to `Sense::hover()` sets `resp.clicked()` to `false` unconditionally (egui derives
/// `clicked` from `sense.click`), so this fails immediately under the K05 specimen.
#[test]
fn a_nav_row_reports_clicked_on_press_release_and_not_on_hover_alone() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);

    let rect = std::cell::Cell::new(Rect::NOTHING);
    let run = |events: Vec<egui::Event>, time: f64| -> bool {
        let mut input = raw_input(240.0, 200.0);
        input.time = Some(time);
        input.events = events;
        let clicked = std::cell::Cell::new(false);
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let resp = nav_item_icon_collapsible_response(ui, "Home", None, false, 0.0, false);
                rect.set(resp.rect);
                clicked.set(resp.clicked());
            });
        });
        clicked.get()
    };

    assert!(
        !run(vec![], 0.0),
        "an untouched row must not read as clicked"
    );
    let pos = rect.get().center();

    // Hover only, several frames: never clicked.
    for i in 0..5 {
        assert!(
            !run(
                vec![egui::Event::PointerMoved(pos)],
                0.02 * (f64::from(i) + 1.0)
            ),
            "a merely-hovered row must not report clicked()"
        );
    }

    // A real press-then-release cycle on the SAME row.
    assert!(!run(
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        0.20,
    ));
    assert!(
        run(
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            0.25,
        ),
        "a full press-then-release over the row must report resp.clicked() == true"
    );
}

// --- What a screen reader is TOLD, which nothing in this file had ever asked ------------

/// Four controls in this file report a selected state to assistive technology, and until
/// now no test here read the accessibility tree at all — `tree_of` appeared zero times.
/// Measured 2026-09-14, each specimen confirmed in the file before the run:
///
///   `a11y_toggle(&resp, label, !selected)` in `row`            -> 609 passed, 0 failed
///   `a11y_toggle(&resp, "Item", selected)` in `row`            -> 609 passed, 0 failed
///   `a11y_toggle(&resp, accessible_label, !selected)` in
///       `toolbar_toggle`                                       -> 609 passed, 0 failed
///
/// The kit's own sweep (`a11y::assert_every_control_named`) is donated to all eighteen apps
/// and enforces that a control HAS a name. It cannot see that the name is the wrong one, or
/// that the state is the opposite of the truth. A nav rail that tells a screen-reader user
/// the wrong page is open passes every gate this crate ships — and the rail is on every
/// screen of every app in the family.
///
/// This is the fourth surface in one campaign with the same gap (`color_kit`'s swatches,
/// `settings_kit`'s theme picker, the splitter's boundary, and now the rail), which is why it
/// is asserted here as a SWEEP over the file's state-reporting controls rather than as one
/// test about one control.
#[cfg(feature = "accesskit")]
#[test]
fn every_nav_control_names_itself_and_reports_its_true_selected_state() {
    use egui::accesskit::{Role, Toggled};

    let tree = crate::testing::accessibility::tree_of(|ui| {
        // A rail where exactly the middle row is the open one. Distinct icons per row,
        // because the kit's own duplicate-icon rule is a debug panic and it caught the
        // first draft of this test — which is the rule doing exactly its job.
        for (label, icon, selected) in [
            ("Shelf", crate::design::icons::Icon::Audio, false),
            ("Library", crate::design::icons::Icon::TextDoc, true),
            ("Settings", crate::design::icons::Icon::Gear, false),
        ] {
            let _ = nav_item_icon_collapsible(ui, label, Some(icon), selected, 0.0, false);
        }
        // And the COLLAPSED rail, which is a separate early-return branch in `row` with its
        // own `a11y_toggle` call. The first draft of this test passed `collapsed: false`
        // only, and inverting the state in the collapsed branch stayed green — a sweep that
        // looks exhaustive because nobody counted the branches, which is the third time
        // that shape has turned up in this campaign.
        for (label, icon, selected) in [
            ("Inbox", crate::design::icons::Icon::Image, true),
            ("Archive", crate::design::icons::Icon::Video, false),
        ] {
            let _ = nav_item_icon_collapsible(ui, label, Some(icon), selected, 0.0, true);
        }
        let _ = toolbar_toggle(
            ui,
            crate::design::icons::Icon::Grid,
            "Grid",
            crate::components::labels::A11y("Show the grid"),
            crate::components::labels::Tooltip("Show the grid"),
            true,
        );
        let _ = toolbar_icon_toggle(
            ui,
            crate::design::icons::Icon::Hand,
            crate::components::labels::A11y("Pan the canvas"),
            crate::components::labels::Tooltip("Pan the canvas"),
            false,
        );
        let _ = compact_state_button(
            ui,
            "S",
            crate::components::labels::A11y("Solo layer"),
            CompactStateButtonKind::Accent(true),
        );
    });

    crate::testing::accessibility::assert_every_control_named(&tree, "nav rail + toolbar toggles");

    let reported: Vec<(Option<&str>, Option<Toggled>)> = tree
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == Role::Button && node.toggled().is_some())
        .map(|(_, node)| (node.label(), node.toggled()))
        .collect();

    // Each control must appear under the CALLER's own words, carrying the state the caller
    // actually passed. A counterfeit naming everything "Item" fails the lookup; one
    // inverting the state fails the comparison.
    for (label, want) in [
        ("Shelf", Toggled::False),
        ("Library", Toggled::True),
        ("Settings", Toggled::False),
        ("Show the grid", Toggled::True),
        ("Pan the canvas", Toggled::False),
        ("Solo layer", Toggled::True),
        ("Inbox", Toggled::True),
        ("Archive", Toggled::False),
    ] {
        let found = reported
            .iter()
            .find(|(name, _)| *name == Some(label))
            .unwrap_or_else(|| {
                panic!("no state-reporting control named {label:?}; the tree holds {reported:?}")
            });
        assert_eq!(
            found.1,
            Some(want),
            "{label} must report the state its caller passed, not the opposite"
        );
    }

    // And the states must not be uniform: a control that answers the same for every caller
    // would satisfy any single-row assertion above.
    let trues = reported
        .iter()
        .filter(|(_, t)| *t == Some(Toggled::True))
        .count();
    assert_eq!(
        trues, 4,
        "exactly the four selected controls report true, got {reported:?}"
    );
}

#[test]
fn side_rail_navigation_fills_and_accepts_clicks_through_frame_padding() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut row_rect = Rect::NOTHING;
    for (index, event) in [None, Some(true), Some(false)].into_iter().enumerate() {
        let mut input = raw_input(420.0, 180.0);
        input.time = Some(index as f64 * 0.1);
        let pos = Pos2::new(2.0, 35.0);
        input.events.push(egui::Event::PointerMoved(pos));
        if let Some(pressed) = event {
            input.events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        let mut clicked = false;
        let output = ctx.run(input, |ctx| {
            crate::components::page::Band::left("full-rail")
                .width(220.0)
                .frame(egui::Frame::NONE.inner_margin(16.0))
                .show(ctx, |ui| {
                    let response =
                        nav_item_icon_collapsible_response(ui, "Sound", None, true, 0.0, false);
                    row_rect = response.rect;
                    clicked = response.clicked();
                    let list = list_item_icon(ui, "Document", None, true, 0.0);
                    assert_eq!(list.rect.x_range(), egui::emath::Rangef::new(16.0, 204.0));
                });
        });
        assert_eq!(row_rect.x_range(), egui::emath::Rangef::new(0.0, 220.0));
        assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,egui::Shape::Rect(r) if r.rect == row_rect && r.fill == crate::design::palette::gray_tier(crate::design::palette::current(),0x20)) && shape.clip_rect.contains_rect(row_rect)));
        assert_eq!(clicked, index == 2);
    }
}

#[test]
fn side_rail_navigation_respects_nested_viewport_clip() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let output = ctx.run(raw_input(420.0, 180.0), |ctx| {
        crate::components::page::Band::left("clipped-rail")
            .width(220.0)
            .frame(egui::Frame::NONE.inner_margin(16.0))
            .show(ctx, |ui| {
                let mut clip = ui.clip_rect();
                clip.min.x = 7.0;
                clip.max.x = 200.0;
                ui.set_clip_rect(clip);
                let response =
                    nav_item_icon_collapsible_response(ui, "Sound", None, true, 0.0, false);
                assert_eq!(
                    response.rect.x_range(),
                    egui::emath::Rangef::new(7.0, 200.0)
                );
            });
    });
    assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Rect(r) if r.fill == crate::design::palette::gray_tier(crate::design::palette::current(),0x20) && r.rect.left() == 7.0 && r.rect.right() == 200.0 && shape.clip_rect.contains_rect(r.rect))));
}

#[test]
fn dialog_footer_occupies_only_its_button_row_on_a_tall_page() {
    for height in [400.0, 1400.0] {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let used = std::cell::Cell::new(0.0_f32);
        let _ = ctx.run(raw_input(560.0, height), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.label("Score: 33");
                let before = ui.cursor().top();
                dialog_footer(
                    ui,
                    crate::components::labels::Secondary("Close"),
                    crate::components::labels::Primary("New game"),
                );
                used.set(ui.cursor().top() - before);
            });
        });
        assert!(
            used.get() >= 40.0 && used.get() < 60.0,
            "footer must not consume spare page height: {}",
            used.get()
        );
    }
}
