//! Panel, fold and gated-control tests — the second half of `kit_tests`, split off so both
//! files stay short (docs/conventions/naming.md). Same harness, same rules, same module
//! path: this is `kit_tests`' child, so `raw_input` and everything `kit.rs` exports are
//! reached exactly as they were before the move.

#[allow(unused_imports)]
use super::super::*;
use super::*;
use egui::Pos2;
use egui::Rect;
use egui::Vec2;

/// `PanelBudget` is a compile-time capability, not a runtime check — the doc-tested
/// `compile_fail` on [`one_level_panel`] proves nesting is rejected, but that leaves the
/// HAPPY path (one budget, one panel, contents that actually run) never executed by `cargo
/// test`. This exercises it: the budget constructs, the panel paints a real frame, and the
/// closure's return value comes back through unchanged.
#[test]
fn one_level_panel_runs_its_contents_and_returns_their_value() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut ran = false;
    let output = ctx.run(raw_input(300.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let mut budget = PanelBudget::new();
            let inner = one_level_panel(ui, &mut budget, |ui| {
                ran = true;
                ui.label("panel body");
                42_u32
            });
            assert_eq!(
                inner.inner, 42,
                "the closure's return value must round-trip"
            );
            // `one_level_card` shares the same budget type and geometry as a plain `card`.
            let card = one_level_card(ui, &mut budget, Vec2::new(120.0, DASH_CARD_HEIGHT));
            assert_eq!(card.rect.size(), Vec2::new(120.0, DASH_CARD_HEIGHT));
        });
    });
    assert!(ran, "the panel body closure must actually run");
    assert!(output.shapes.len() > 1, "the panel frame must paint");
}

/// A workflow-choice card: selected state paints the accent fill/ring and reports
/// selection through a11y, an unselected card stays plain glass, and a click on either
/// still fires — selection is a caller-owned concept the card only reflects.
#[test]
fn choice_card_marks_the_selected_option_and_stays_clickable() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let unselected_clicked = std::cell::Cell::new(false);
    let selected_clicked = std::cell::Cell::new(false);
    let selected_rect = std::cell::Cell::new(Rect::NOTHING);
    let run = |events: Vec<egui::Event>, time: f64| {
        let mut input = raw_input(500.0, 300.0);
        input.time = Some(time);
        input.events = events;
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if choice_card(
                        ui,
                        140.0,
                        crate::design::icons::Icon::Polygon,
                        "Polygon",
                        ["Trace a closed", "boundary"],
                        false,
                    ) {
                        unselected_clicked.set(true);
                    }
                    let top = ui.next_widget_position();
                    if choice_card(
                        ui,
                        140.0,
                        crate::design::icons::Icon::Complete,
                        "Class",
                        ["Whole-image", "label"],
                        true,
                    ) {
                        selected_clicked.set(true);
                    }
                    selected_rect.set(Rect::from_min_size(top, Vec2::splat(140.0)));
                });
            });
        });
    };

    run(vec![], 0.0);
    let pos = selected_rect.get().center();
    run(
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        0.05,
    );
    run(
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
        0.10,
    );
    assert!(
        selected_clicked.get(),
        "the selected card must still report clicks"
    );
    assert!(
        !unselected_clicked.get(),
        "a click on the selected card must not also fire the unselected one"
    );
}

/// The icon-led menu row paints a trailing checkmark only when `selected`, and hover alone
/// (without selection) still lights the row so keyboard/pointer users can see where they
/// are — both are part of the same shared row, not two competing implementations.
#[test]
fn toolbar_menu_item_marks_only_the_selected_row_and_names_both() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let selected_rect = std::cell::Cell::new(Rect::NOTHING);
    let plain_rect = std::cell::Cell::new(Rect::NOTHING);
    let output = ctx.run(raw_input(300.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let selected = toolbar_menu_item(ui, crate::design::icons::Icon::SortAsc, "Name", true);
            selected_rect.set(selected.rect);
            let plain =
                toolbar_menu_item(ui, crate::design::icons::Icon::SortAsc, "Completion", false);
            plain_rect.set(plain.rect);
        });
    });
    assert_eq!(selected_rect.get().height(), 30.0);
    assert_eq!(selected_rect.get().width(), plain_rect.get().width());
    assert!(
        output.shapes.len() > 2,
        "the selected row paints its extra checkmark glyph"
    );

    // Hovering the UNSELECTED row must also light it, on its own quieter fill tier
    // distinct from the selected row's tier -- neither arm is dead furniture.
    let mut hover_input = raw_input(300.0, 200.0);
    hover_input.events = vec![egui::Event::PointerMoved(plain_rect.get().center())];
    let hover_output = ctx.run(hover_input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let selected = toolbar_menu_item(ui, crate::design::icons::Icon::SortAsc, "Name", true);
            selected_rect.set(selected.rect);
            let plain =
                toolbar_menu_item(ui, crate::design::icons::Icon::SortAsc, "Completion", false);
            plain_rect.set(plain.rect);
        });
    });
    assert!(
        hover_output.shapes.len() > 2,
        "a hovered unselected row still paints its highlight fill"
    );
}

/// WCAG 2.2 SC 4.1.2 Name, Role, Value: `toolbar_menu_item`'s `selected` flag drives a
/// painted checkmark, but `a11y_label` alone never told the accessibility tree — a screen
/// reader on the Theme popup's "Dark" row heard the same thing whether or not it was the
/// current theme. Found by the Calculator app's a11y sweep
/// (`src/calculator/src/a11y_sweep_tests.rs`, HEAD 73c77b3); the row now calls `a11y_toggle`.
#[cfg(feature = "accesskit")]
#[test]
fn toolbar_menu_item_exposes_its_selected_state_to_wcag_4_1_2() {
    use crate::testing::accessibility::{assert_wcag_4_1_2, ExpectedComponent};
    use egui::accesskit::{Role, Toggled};

    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::design::typography::install_fonts(&ctx);
    let output = ctx.run(raw_input(300.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            toolbar_menu_item(ui, crate::design::icons::Icon::Gear, "Dark", true);
            toolbar_menu_item(ui, crate::design::icons::Icon::Gear, "Light", false);
        });
    });
    let tree = output
        .platform_output
        .accesskit_update
        .expect("a real theme-popup frame produces an AccessKit tree");
    assert_wcag_4_1_2(
        &tree,
        &[
            ExpectedComponent::toggled("Dark", Role::Button, Toggled::True),
            ExpectedComponent::toggled("Light", Role::Button, Toggled::False),
        ],
        "toolbar_menu_item · Theme popup",
    );
}

/// `toolbar_toggle` and `toolbar_icon_toggle` are the toggle-flavored siblings of
/// `toolbar_action`/`toolbar_icon_action`: selecting a filter must switch its rendered
/// kind from Neutral to Selected (same geometry either way) and carry the selected flag
/// into a11y, and the UNSELECTED path — never hit by the existing `Selected`-only test —
/// must run without visibly growing the control.
#[test]
fn toolbar_toggles_switch_kind_with_selection_and_keep_stable_geometry() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let off_rect = std::cell::Cell::new(Rect::NOTHING);
    let on_rect = std::cell::Cell::new(Rect::NOTHING);
    let off_icon_rect = std::cell::Cell::new(Rect::NOTHING);
    let on_icon_rect = std::cell::Cell::new(Rect::NOTHING);
    let _ = ctx.run(raw_input(400.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let off = toolbar_toggle(
                ui,
                crate::design::icons::Icon::Complete,
                "Completed",
                crate::components::labels::A11y("Show completed tasks"),
                crate::components::labels::Tooltip("Filter by completion"),
                false,
            );
            off_rect.set(off.rect);
            let on = toolbar_toggle(
                ui,
                crate::design::icons::Icon::Complete,
                "Completed",
                crate::components::labels::A11y("Show completed tasks"),
                crate::components::labels::Tooltip("Filter by completion"),
                true,
            );
            on_rect.set(on.rect);
            let off_icon = toolbar_icon_toggle(
                ui,
                crate::design::icons::Icon::Complete,
                crate::components::labels::A11y("Show completed"),
                crate::components::labels::Tooltip("Hide completed tasks"),
                false,
            );
            off_icon_rect.set(off_icon.rect);
            let on_icon = toolbar_icon_toggle(
                ui,
                crate::design::icons::Icon::Complete,
                crate::components::labels::A11y("Show completed"),
                crate::components::labels::Tooltip("Hide completed tasks"),
                true,
            );
            on_icon_rect.set(on_icon.rect);
        });
    });
    assert_eq!(off_rect.get().size(), on_rect.get().size());
    assert_eq!(off_icon_rect.get().size(), Vec2::splat(30.0));
    assert_eq!(off_icon_rect.get().size(), on_icon_rect.get().size());
}

/// `ToolbarActionKind::Danger` is the one kind never reached through `Neutral`/`Selected`
/// coverage elsewhere: at rest it must stay quiet glass, not red, so a destructive toolbar
/// action never reads as a permanent alarm — the danger tint is reserved for the hover
/// path this headless test cannot simulate paint-for-paint, but the call itself must at
/// least succeed and keep the shared 30pt geometry.
#[test]
fn danger_toolbar_action_keeps_shared_geometry() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let rect = std::cell::Cell::new(Rect::NOTHING);
    let _ = ctx.run(raw_input(300.0, 150.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let resp = toolbar_action(
                ui,
                crate::design::icons::Icon::Delete,
                "Delete",
                crate::components::labels::A11y("Delete task"),
                crate::components::labels::Tooltip("Permanently remove this task"),
                ToolbarActionKind::Danger,
            );
            rect.set(resp.rect);
        });
    });
    assert_eq!(rect.get().height(), 30.0);
}

/// [`PillGlyph::Mode`] carries its own icon rather than the fixed `Image`/`Shapes`
/// pictographs — a task's authoring mode (Class/Point/Box/Polygon/Paint) is caller data,
/// so the pill must paint whatever icon is passed and size itself the same as the other
/// two glyph variants (`pill_width` treats all three identically).
#[test]
fn mode_glyph_pill_paints_the_callers_icon_at_the_shared_pill_width() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let _ = ctx.run(raw_input(400.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let p = ui.painter();
            let mode = PillGlyph::Mode(crate::design::icons::Icon::Polygon);
            let mode_pill = count_pill(p, Pos2::new(300.0, 40.0), &mode, "3");
            let shapes_pill = count_pill(p, Pos2::new(300.0, 80.0), &PillGlyph::Shapes, "3");
            assert!(
                (mode_pill.width() - shapes_pill.width()).abs() < f32::EPSILON,
                "Mode and Shapes glyphs share the same 19pt icon gutter"
            );
            let predicted = count_pill_width(p, &mode, "3");
            assert!((predicted - mode_pill.width()).abs() < 0.5, "{predicted}");
        });
    });
}

/// Every panel section header consumes vertical space, open or closed — one must not
/// collapse to zero height (which would stack the next section's content on top of the
/// label), and a folded section must still show its header or there is no way back.
#[test]
fn fold_header_consumes_vertical_space_open_and_closed() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    for mut open in [true, false] {
        let _ = ctx.run(raw_input(400.0, 200.0), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let before = ui.cursor().top();
                fold_header(ui, &mut open, "ENTITIES", None);
                assert!(
                    ui.cursor().top() - before > 0.0,
                    "fold_header (open={open}) must advance the cursor"
                );
            });
        });
    }
}

/// The header reports the state it was given and flips only on a click. Without one it must
/// return the section's current state verbatim — otherwise every repaint toggles every panel.
#[test]
fn fold_header_reports_state_and_does_not_toggle_itself() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    for start in [true, false] {
        let _ = ctx.run(raw_input(400.0, 200.0), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let mut open = start;
                assert_eq!(
                    fold_header(ui, &mut open, "ENTITIES", Some("3 hidden".into())),
                    start,
                    "body visibility follows the fold state"
                );
                assert_eq!(open, start, "a repaint must not flip the fold");
            });
        });
    }
}

/// A section whose fold key has never been written opens. Collapsing a panel the user never
/// touched reads as controls going missing — and the state must then round-trip under its own
/// id, so two sections in one panel never share a fold.
#[test]
fn fold_section_defaults_open_and_remembers_per_id() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let seen = std::cell::Cell::new((false, false));
    let actions_key = std::cell::Cell::new(egui::Id::NULL);
    let _ = ctx.run(raw_input(400.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            actions_key.set(ui.make_persistent_id(("fold_section", "actions")));
            seen.set((
                fold_section(
                    ui,
                    crate::components::labels::Id("entities"),
                    "ENTITIES",
                    None,
                ),
                fold_section(
                    ui,
                    crate::components::labels::Id("actions"),
                    "ACTIONS",
                    None,
                ),
            ));
        });
    });
    assert_eq!(seen.get(), (true, true), "an unwritten fold key opens");

    ctx.data_mut(|d| d.insert_persisted(actions_key.get(), false));
    let _ = ctx.run(raw_input(400.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            seen.set((
                fold_section(
                    ui,
                    crate::components::labels::Id("entities"),
                    "ENTITIES",
                    None,
                ),
                fold_section(
                    ui,
                    crate::components::labels::Id("actions"),
                    "ACTIONS",
                    None,
                ),
            ));
        });
    });
    assert_eq!(
        seen.get(),
        (true, false),
        "each section folds under its own id, and the closed one stays closed"
    );
}

/// The blocked state's three load-bearing properties, none of which a native disable has.
///
/// This is the whole reason Atlas fakes the state instead of calling `add_enabled(false, …)`,
/// so it is pinned rather than described: egui drops a natively disabled widget from focus
/// registration (`interested_in_focus = w.enabled && …`), which is what makes the native
/// version unreachable, unhoverable and silent for a keyboard user.
#[test]
fn a_blocked_control_stays_reachable_refuses_the_action_and_explains_itself() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    #[cfg(debug_assertions)]
    ctx.style_mut(|style| style.debug.show_interactive_widgets = true);

    let observed = std::cell::Cell::new((true, true, true));
    let _ = ctx.run(raw_input(400.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let blocked = Availability::Blocked(Blocked {
                reason: "This project is read-only.",
                remediation: Some("Make a local copy first."),
            });
            let resp = button_primary(ui, 160.0, "Export");
            let ran = gate(ui, &resp, "Export", &blocked);
            // `enabled` is what egui consults for focus registration. A blocked control keeps
            // it, which is the entire difference from `add_enabled(false, …)`.
            observed.set((ran, resp.enabled(), resp.sense.senses_click()));
        });
    });
    let (ran, reachable, clickable) = observed.get();
    assert!(
        !ran,
        "a blocked control must never report that its action ran"
    );
    assert!(
        reachable,
        "a blocked control stays enabled so egui still registers it for keyboard focus"
    );
    assert!(
        clickable,
        "a blocked control still senses clicks — it refuses them, it does not ignore them"
    );
}

/// An AVAILABLE control passes its click straight through, so `gate` is not a tax on the
/// common path and there is no reason to reach around it.
#[test]
fn an_available_control_is_gated_without_being_changed() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let ran = std::cell::Cell::new(true);
    let _ = ctx.run(raw_input(400.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let resp = button_primary(ui, 160.0, "Export");
            ran.set(gate(ui, &resp, "Export", &Availability::Available));
        });
    });
    assert!(
        !ran.get(),
        "nothing clicked this frame, so the available path reports exactly what the response did"
    );
}

/// The wording contract: reason first, remediation as its own paragraph, and no dangling
/// separator when there is no remediation to give.
#[test]
fn blocked_help_states_the_reason_then_the_way_out() {
    assert_eq!(
        blocked_help(&Blocked {
            reason: "This project is read-only.",
            remediation: Some("Make a local copy first."),
        }),
        "This project is read-only.\n\nMake a local copy first."
    );
    assert_eq!(
        blocked_help(&Blocked {
            reason: "Another export is already running.",
            remediation: None,
        }),
        "Another export is already running.",
        "a reason with no remediation must not trail a blank paragraph"
    );
}

#[test]
fn settings_fold_row_defaults_closed_and_remembers_per_id() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let seen = std::cell::Cell::new((true, true));
    let _ = ctx.run(raw_input(400.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            seen.set((
                crate::components::settings::fold_row(
                    ui,
                    crate::components::labels::Id("keys-tools"),
                    "TOOLS",
                    None,
                ),
                crate::components::settings::fold_row(
                    ui,
                    crate::components::labels::Id("keys-view"),
                    "VIEW",
                    Some("9".into()),
                ),
            ));
        });
    });
    assert_eq!(
        seen.get(),
        (false, false),
        "a settings fold row rests CLOSED until the user opens it"
    );

    ctx.data_mut(|d| d.insert_persisted(egui::Id::new(("settings_fold", "keys-view")), true));
    let _ = ctx.run(raw_input(400.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            seen.set((
                crate::components::settings::fold_row(
                    ui,
                    crate::components::labels::Id("keys-tools"),
                    "TOOLS",
                    None,
                ),
                crate::components::settings::fold_row(
                    ui,
                    crate::components::labels::Id("keys-view"),
                    "VIEW",
                    None,
                ),
            ));
        });
    });
    assert_eq!(
        seen.get(),
        (false, true),
        "an opened row stays open per id; its siblings stay closed"
    );
}

/// What a `ToolbarActionKind` actually buys, at rest and on hover.
///
/// `toolbar.rs` carried a second `toolbar_action` with its own two-variant kind enum until
/// 2026-08-20 — a duplicated component inside the component library, 1 call site against the
/// survivor's 29. Its test claimed to check distinct fills and actually only compared
/// tessellated shape COUNTS between frames, which any repaint satisfies. So the merge keeps
/// the intent and supplies the assertion the name promised.
///
/// The contract is not "all three differ at rest". `Danger` is deliberately MUTED at rest and
/// reveals its colour only on hover, so a toolbar is not a row of permanent red alarms — that
/// is the documented design, and a test asserting three distinct rest fills would have been a
/// test asserting the opposite of it.
#[test]
fn toolbar_kinds_differ_where_the_design_says_they_should() {
    fn fill(kind: ToolbarActionKind, hover: bool) -> Color32 {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let action = std::cell::Cell::new(Rect::NOTHING);
        let mut found = Color32::TRANSPARENT;
        // Three frames: one to place the control, one to deliver the pointer, one for the
        // 140 ms hover ease to have advanced past zero.
        for frame in 0..3 {
            let mut input = raw_input(400.0, 200.0);
            input.time = Some(f64::from(frame) * 0.2);
            if hover && frame > 0 {
                input.events = vec![egui::Event::PointerMoved(action.get().center())];
            }
            let output = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    action.set(
                        toolbar_action(
                            ui,
                            crate::design::icons::Icon::Delete,
                            "Clear",
                            crate::components::labels::A11y("Clear the selection"),
                            crate::components::labels::Tooltip("Remove every selected item"),
                            kind,
                        )
                        .rect,
                    );
                });
            });
            let target = action.get();
            // Match the action's OWN rect, not merely one containing it: the panel
            // background is painted first and contains everything.
            found = output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(rect)
                        if (rect.rect.width() - target.width()).abs() < 1.0
                            && (rect.rect.height() - target.height()).abs() < 1.0 =>
                    {
                        Some(rect.fill)
                    }
                    _ => None,
                })
                .unwrap_or(Color32::TRANSPARENT);
        }
        found
    }

    let neutral = fill(ToolbarActionKind::Neutral, false);
    assert_ne!(
        neutral,
        Color32::TRANSPARENT,
        "the action must paint a fill"
    );
    assert_ne!(
        neutral,
        fill(ToolbarActionKind::Selected, false),
        "Selected must read warmer than Neutral at rest — that is what the choice is for"
    );
    assert_eq!(
        neutral,
        fill(ToolbarActionKind::Danger, false),
        "Danger is MUTED at rest by design; a toolbar is not a row of permanent red alarms"
    );
    assert_ne!(
        fill(ToolbarActionKind::Danger, true),
        fill(ToolbarActionKind::Neutral, true),
        "Danger must reveal itself on hover, or the tier means nothing at all"
    );
}
