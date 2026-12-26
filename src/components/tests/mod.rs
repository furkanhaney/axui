use super::*;
use crate::design::typography::Token;
use egui::Pos2;
use egui::Rect;
use egui::Sense;
use egui::TextureId;
use egui::Vec2;

fn raw_input(width: f32, height: f32) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height))),
        ..Default::default()
    }
}

#[test]
fn dashboard_grid_is_fluid_and_capped_at_four_columns() {
    assert_eq!(dashboard_card_grid(0.0), (1, 0.0));
    assert_eq!(dashboard_card_grid(330.0), (1, 330.0));

    let (two_cols, two_w) = dashboard_card_grid(720.0);
    assert_eq!(two_cols, 2);
    assert!((two_w * 2.0 + DASH_CARD_GAP - 720.0).abs() < f32::EPSILON);

    let (three_cols, three_w) = dashboard_card_grid(1_000.0);
    assert_eq!(three_cols, 3);
    assert!((three_w * 3.0 + DASH_CARD_GAP * 2.0 - 1_000.0).abs() < 0.01);

    // 1185 pt is the dev Mac's real dashboard body width — the case that motivated the
    // fourth column, and the one an innocent-looking MIN_W bump would silently take away.
    let (four_cols, four_w) = dashboard_card_grid(1_185.0);
    assert_eq!(
        four_cols, 4,
        "the dev Mac's 1185 pt body must fit four cards"
    );
    assert!((four_w * 4.0 + DASH_CARD_GAP * 3.0 - 1_185.0).abs() < 0.01);
    assert!(four_w >= DASH_CARD_MIN_W);

    let (capped, _) = dashboard_card_grid(10_000.0);
    assert_eq!(capped, 4);
}

#[test]
fn compact_stat_grid_keeps_four_project_facts_on_one_row() {
    // The real 175%-scale Home body is about 843 logical pt: entity cards must use three
    // columns while number-only summary facts still have room for all four.
    assert_eq!(dashboard_card_grid(843.0).0, 3);
    let (cols, tile_w) = dashboard_stat_grid(843.0);
    assert_eq!(cols, 4);
    assert!(tile_w >= DASH_STAT_MIN_W);
}

#[test]
fn thumbnail_perimeter_clamps_radius_segments_and_square_corners() {
    let rect = Rect::from_min_size(Pos2::ZERO, Vec2::splat(52.0));
    let points = rounded_rect_perimeter(rect, 12.0, 5);
    assert_eq!(points.len(), 24);
    assert!(points.iter().all(|p| rect.contains(*p)));
    for corner in [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ] {
        assert!(points.iter().all(|p| p.distance(corner) > 0.1));
    }

    let clamped = rounded_rect_perimeter(rect, 200.0, 0);
    assert_eq!(clamped.len(), 8);
    assert!(clamped.iter().all(|p| rect.contains(*p)));
}

#[test]
fn rounded_image_rejects_empty_geometry_and_builds_a_closed_fan() {
    let ctx = egui::Context::default();
    let output = ctx.run(raw_input(240.0, 180.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let before = ui.painter().clone();
            paint_rounded_image(
                &before,
                Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::ZERO),
                TextureId::Managed(1),
                12.0,
            );
            paint_rounded_image(
                &before,
                Rect::from_min_size(Pos2::new(30.0, 30.0), Vec2::splat(64.0)),
                TextureId::Managed(2),
                12.0,
            );
        });
    });
    assert_eq!(
        output.shapes.len(),
        2,
        "panel plus one non-empty image mesh"
    );
}

#[test]
fn color_blend_clamps_and_interpolates_every_channel() {
    let a = Color32::from_rgba_unmultiplied(10, 20, 30, 40);
    let b = Color32::from_rgba_unmultiplied(110, 220, 130, 240);
    assert_eq!(lerp_color(a, b, -2.0), a);
    assert_eq!(lerp_color(a, b, 2.0), b);
    let a_channels = a.to_srgba_unmultiplied();
    let b_channels = b.to_srgba_unmultiplied();
    let midpoint = lerp_color(a, b, 0.5).to_srgba_unmultiplied();
    for channel in 0..4 {
        let expected =
            ((u16::from(a_channels[channel]) + u16::from(b_channels[channel])) / 2) as u8;
        assert!(
            midpoint[channel].abs_diff(expected) <= 1,
            "channel {channel}: midpoint={} expected={expected}",
            midpoint[channel]
        );
    }
}

/// Pointer hover drives the shared ease: the card reports `hovered` and a running `t`
/// (which paints the lift shadow and accent ring), and the create tile brightens and
/// still CLICKS — the whole interactive layer works headless, straight from raw events.
#[test]
fn hover_lifts_the_card_and_a_click_fires_the_create_tile() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let card_rect = std::cell::Cell::new(Rect::NOTHING);
    let create_rect = std::cell::Cell::new(Rect::NOTHING);
    let card_state = std::cell::Cell::new((false, 0.0_f32));
    let created = std::cell::Cell::new(false);
    let run = |events: Vec<egui::Event>, time: f64| {
        let mut input = raw_input(800.0, 600.0);
        input.time = Some(time);
        input.events = events;
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let c = card(ui, Vec2::new(220.0, 80.0));
                card_state.set((c.resp.hovered(), c.t));
                card_rect.set(c.rect);
                let top = ui.next_widget_position();
                if dashboard_create_card(ui, 220.0, "New task") {
                    created.set(true);
                }
                create_rect.set(Rect::from_min_size(top, Vec2::new(220.0, DASH_CARD_HEIGHT)));
            });
        });
    };

    // Frame 1 lays the widgets out; hover resolves against the previous frame's layers.
    run(vec![], 0.0);
    let over_card = card_rect.get().center();
    run(vec![egui::Event::PointerMoved(over_card)], 0.05);
    run(vec![], 0.10);
    let (hovered, t) = card_state.get();
    assert!(hovered, "pointer over the card must hover it");
    assert!(t > 0.0, "the hover ease must be running");

    let over_create = create_rect.get().center();
    run(vec![egui::Event::PointerMoved(over_create)], 0.15);
    run(
        vec![egui::Event::PointerButton {
            pos: over_create,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        0.20,
    );
    run(
        vec![egui::Event::PointerButton {
            pos: over_create,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
        0.25,
    );
    assert!(created.get(), "a click on the create tile must report true");
}

/// Toolbar actions keep dashboard controls dense without giving up icon, hover, tooltip,
/// click, or selected-state semantics. Geometry is part of that contract: a dialog-height
/// button creeping back into this row is the visual regression this primitive exists to stop.
#[test]
fn toolbar_actions_are_compact_hoverable_and_clickable() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    #[cfg(debug_assertions)]
    ctx.style_mut(|style| style.debug.show_interactive_widgets = true);
    let action_rect = std::cell::Cell::new(Rect::NOTHING);
    let icon_rect = std::cell::Cell::new(Rect::NOTHING);
    let short_selector_rect = std::cell::Cell::new(Rect::NOTHING);
    let long_selector_rect = std::cell::Cell::new(Rect::NOTHING);
    let split_primary_rect = std::cell::Cell::new(Rect::NOTHING);
    let split_secondary_rect = std::cell::Cell::new(Rect::NOTHING);
    let hovered = std::cell::Cell::new(false);
    let clicked = std::cell::Cell::new(false);
    let run = |events: Vec<egui::Event>, time: f64| {
        let mut input = raw_input(600.0, 240.0);
        input.time = Some(time);
        input.events = events;
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let action = toolbar_action(
                    ui,
                    crate::design::icons::Icon::Sparkle,
                    "Upscale",
                    crate::components::labels::A11y("Upscale project"),
                    crate::components::labels::Tooltip("Precompute enhanced images"),
                    ToolbarActionKind::Neutral,
                );
                action_rect.set(action.rect);
                hovered.set(action.hovered());
                clicked.set(clicked.get() || action.clicked());
                let direction = toolbar_icon_action(
                    ui,
                    crate::design::icons::Icon::ArrowDown,
                    crate::components::labels::A11y("Sort direction"),
                    crate::components::labels::Tooltip("Most images first"),
                    ToolbarActionKind::Neutral,
                );
                icon_rect.set(direction.rect);
                let short_selector = toolbar_action_min_width(
                    ui,
                    crate::design::icons::Icon::SortAsc,
                    "Name",
                    crate::components::labels::A11y("Sort tasks by Name"),
                    crate::components::labels::Tooltip("Choose how tasks are ordered"),
                    ToolbarActionKind::Neutral,
                    132.0,
                );
                short_selector_rect.set(short_selector.rect);
                let long_selector = toolbar_action_min_width(
                    ui,
                    crate::design::icons::Icon::SortAsc,
                    "Completion",
                    crate::components::labels::A11y("Sort tasks by Completion"),
                    crate::components::labels::Tooltip("Choose how tasks are ordered"),
                    ToolbarActionKind::Neutral,
                    132.0,
                );
                long_selector_rect.set(long_selector.rect);
                let split = toolbar_split_action(
                    ui,
                    ToolbarSplitSegment {
                        icon: crate::design::icons::Icon::Image,
                        accessible_label: "Sort tasks by Images",
                        tooltip: "Choose how tasks are ordered",
                    },
                    "Images",
                    ToolbarSplitSegment {
                        icon: crate::design::icons::Icon::ArrowDown,
                        accessible_label: "Sort direction: Most images first",
                        tooltip: "Most images first",
                    },
                    132.0,
                );
                split_primary_rect.set(split.primary.rect);
                split_secondary_rect.set(split.secondary.rect);
                let selected = toolbar_icon_toggle(
                    ui,
                    crate::design::icons::Icon::Complete,
                    crate::components::labels::A11y("Show completed"),
                    crate::components::labels::Tooltip("Hide completed tasks"),
                    true,
                );
                assert_eq!(selected.rect.size(), Vec2::splat(30.0));
            });
        });
    };

    run(vec![], 0.0);
    assert_eq!(action_rect.get().height(), 30.0);
    assert_eq!(icon_rect.get().size(), Vec2::splat(30.0));
    assert_eq!(short_selector_rect.get().width(), 132.0);
    assert_eq!(
        short_selector_rect.get().width(),
        long_selector_rect.get().width()
    );
    assert_eq!(split_primary_rect.get().width(), 132.0);
    assert_eq!(split_secondary_rect.get().width(), 32.0);
    assert_eq!(
        split_primary_rect.get().right(),
        split_secondary_rect.get().left()
    );
    assert_eq!(
        split_primary_rect.get().center().y,
        split_secondary_rect.get().center().y
    );
    let pos = action_rect.get().center();
    run(vec![egui::Event::PointerMoved(pos)], 0.05);
    assert!(
        hovered.get(),
        "the compact action must react to pointer hover"
    );
    run(
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        0.10,
    );
    run(
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
        0.15,
    );
    assert!(
        clicked.get(),
        "the painted toolbar action must remain clickable"
    );
}

/// The completeness meter answers both card questions in one pill: `done == 0` (or an
/// empty task) falls back to the plain count pill — byte-identical width, no empty
/// progress furniture — while real progress leads with the moving number, keeps the
/// 8 pt fill floor legible at 4/256, and flips to the ok tint on completion.
#[test]
fn meter_pill_reads_progress_and_falls_back_when_untouched() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let _ = ctx.run(raw_input(600.0, 400.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let p = ui.painter();
            let untouched = meter_pill(p, Pos2::new(300.0, 40.0), &PillGlyph::Image, 0, 12);
            let plain = count_pill(p, Pos2::new(300.0, 70.0), &PillGlyph::Image, "12");
            assert!(
                (untouched.width() - plain.width()).abs() < f32::EPSILON,
                "an untouched task carries no meter furniture"
            );
            let empty_total = meter_pill(p, Pos2::new(300.0, 100.0), &PillGlyph::Shapes, 3, 0);
            assert!(empty_total.width() > 20.0);

            // barely started: the fill hits its 8 pt legibility floor
            let barely = meter_pill(p, Pos2::new(300.0, 130.0), &PillGlyph::Image, 4, 256);
            // complete: the lead figure and fill flip to the ok tint
            let done = meter_pill(p, Pos2::new(300.0, 160.0), &PillGlyph::Shapes, 9, 9);
            // mid-flight: bright lead, quiet "/total", partial accent fill
            let mid = meter_pill(p, Pos2::new(300.0, 190.0), &PillGlyph::Image, 128, 256);
            assert!(
                barely.width() > plain.width(),
                "done/total reads wider than a bare count"
            );
            assert!(done.height() == 26.0 && mid.height() == 26.0);

            // The width predictor agrees with the rect the pill actually paints.
            let predicted = count_pill_width(p, &PillGlyph::Image, "12");
            assert!((predicted - plain.width()).abs() < 0.5, "{predicted}");
        });
    });
}

/// The collapsed rail is the SAME row function: icon-only and centred, the selected row's
/// icon flips to the accent, and the label survives as the accessible name. Icon action
/// buttons paint both emphasis tiers at explicit positions. With interactive-widget
/// debugging on, every `widget_info` closure actually evaluates, so the a11y naming layer
/// itself is exercised rather than merely registered.
#[test]
fn collapsed_nav_and_icon_buttons_expose_names_and_selection() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    #[cfg(debug_assertions)]
    ctx.style_mut(|style| style.debug.show_interactive_widgets = true);
    let _ = ctx.run(raw_input(400.0, 600.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            // Distinct icons per row: the nav ledger (assert_distinct_nav_icon)
            // forbids two rows wearing one glyph in the same sequence, and this
            // test paints one sequence — so it obeys the law it lives under.
            assert!(!nav_item_icon_collapsible(
                ui,
                "Home",
                Some(crate::design::icons::Icon::Polygon),
                true,
                16.0,
                true
            ));
            assert!(!nav_item_icon_collapsible(
                ui,
                "Tasks",
                Some(crate::design::icons::Icon::Checklist),
                false,
                16.0,
                true
            ));
            assert!(!nav_item_icon_collapsible(
                ui, "Bare", None, false, 16.0, true
            ));
            // expanded + selected: the leading icon echoes the accent bar
            assert!(!nav_item_icon(
                ui,
                "Scenes",
                Some(crate::design::icons::Icon::Cube),
                true,
                16.0
            ));

            let icon = crate::design::icons::Icon::Polygon;
            let primary = icon_button_at(
                ui,
                Pos2::new(60.0, 400.0),
                "primary-act",
                icon,
                "Open",
                crate::components::labels::Tooltip("Open this project"),
                &IconButtonKind::Primary,
            );
            let secondary = icon_button_at(
                ui,
                Pos2::new(100.0, 400.0),
                "secondary-act",
                icon,
                "Details",
                crate::components::labels::Tooltip("Task details and history"),
                &IconButtonKind::Secondary,
            );
            assert!(!primary.clicked() && !secondary.clicked());
            assert_eq!(primary.rect.size(), Vec2::splat(26.0));

            // The six a11y hooks, with their info closures evaluated this time.
            let (_, r) = ui.allocate_exact_size(Vec2::new(80.0, 20.0), Sense::hover());
            a11y_label(&r, "Action");
            let (_, r) = ui.allocate_exact_size(Vec2::new(80.0, 20.0), Sense::hover());
            a11y_toggle(&r, "Choice", true);
            let (_, r) = ui.allocate_exact_size(Vec2::new(80.0, 20.0), Sense::hover());
            a11y_switch(&r, "Enabled", false);
            let (_, r) = ui.allocate_exact_size(Vec2::new(80.0, 20.0), Sense::hover());
            a11y_combo(&r, "Entity");
            let (_, mut r) = ui.allocate_exact_size(Vec2::new(80.0, 20.0), Sense::hover());
            let mut name = String::new();
            a11y_text_field(ui, &mut r, "Name", &mut name);
            let (_, r) = ui.allocate_exact_size(Vec2::new(80.0, 20.0), Sense::hover());
            a11y_slider(&r, "Timeline", 3.0);
        });
    });
}

#[test]
fn navigation_rows_share_edges_and_keep_the_icon_inside_the_slot() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let _ = ctx.run(raw_input(240.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            // Prove the component owns sequence geometry even in a host with the stock
            // four-point widget gap (Rasat) rather than relying on caller spacing.
            assert!(ui.spacing().item_spacing.y > 0.0);
            let rows = [
                nav_item_icon_collapsible_response(
                    ui,
                    "Home",
                    Some(crate::design::icons::Icon::House),
                    false,
                    0.0,
                    false,
                ),
                nav_item_icon_collapsible_response(
                    ui,
                    "Monitor",
                    Some(crate::design::icons::Icon::Stats),
                    true,
                    0.0,
                    false,
                ),
                nav_item_icon_collapsible_response(
                    ui,
                    "Settings",
                    Some(crate::design::icons::Icon::Gear),
                    false,
                    0.0,
                    false,
                ),
            ];
            for row in &rows {
                assert_eq!(row.rect.height(), NAV_ROW_HEIGHT);
            }
            assert_eq!(rows[0].rect.bottom(), rows[1].rect.top());
            assert_eq!(rows[1].rect.bottom(), rows[2].rect.top());
            assert_eq!(NAV_ROW_GAP, 0.0);
            const { assert!(NAV_CONTENT_INSET >= 10.0) };
        });
    });
}

/// A name that cannot fit is cut on a CHARACTER boundary with an ellipsis and reported as
/// cut (the caller owes a tooltip); a fitting name comes back untouched, and a zero-width
/// cell yields nothing to paint but still reports the cut for non-empty text.
#[test]
fn ellipsize_cuts_on_char_boundaries_and_reports_the_cut() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let _ = ctx.run(raw_input(400.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let p = ui.painter();
            assert_eq!(
                ellipsize(p, Token::Overline, "Bone Marrow", 0.0),
                (String::new(), true)
            );
            assert_eq!(
                ellipsize(p, Token::Overline, "", 0.0),
                (String::new(), false)
            );
            assert_eq!(
                ellipsize(p, Token::Overline, "Rings", 500.0),
                ("Rings".to_string(), false)
            );

            let full = "Bone Marrow Cytology Reference Atlas";
            let (cut, was_cut) = ellipsize(p, Token::CardTitle, full, 90.0);
            assert!(was_cut);
            assert!(cut.ends_with('…'), "{cut}");
            assert!(full.starts_with(cut.trim_end_matches('…')), "{cut}");
            let width = Token::CardTitle
                .layout_no_wrap(p, cut, Color32::WHITE)
                .size()
                .x;
            assert!(width <= 90.0, "the cut text must actually fit: {width}");

            // Multi-byte chars: the binary search lands on char boundaries by construction.
            let (greek, was_cut) = ellipsize(p, Token::CardTitle, "αβγδεζηθικλμνξοπρ", 40.0);
            assert!(was_cut && greek.ends_with('…'), "{greek}");
        });
    });
}

#[test]
fn component_catalog_renders_every_state_without_window_or_gpu() {
    // Paints `thumb_tile` and icons, so it must not observe another test's armed switch.
    let _lock = crate::testing::SWITCH_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut returned_from_scope = false;
    let output = ctx.run(raw_input(1_200.0, 2_400.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            page_header(ui, "Projects");
            section_header(ui, "Summary");

            let plain = Rect::from_min_size(Pos2::new(900.0, 20.0), Vec2::new(100.0, 50.0));
            card_bg(ui.painter(), plain, false);
            card_bg(ui.painter(), plain.translate(Vec2::new(0.0, 60.0)), true);
            let card = card(ui, Vec2::new(240.0, DASH_CARD_HEIGHT));
            assert!(card.t <= 1.0);
            assert!(!card.resp.clicked());
            assert!(!dashboard_create_card(ui, 240.0, "New project"));

            let fallback = Rect::from_min_size(Pos2::new(900.0, 150.0), Vec2::splat(64.0));
            thumb_tile(ui.painter(), fallback, None, 'a', 0.0);
            thumb_tile(
                ui.painter(),
                fallback.translate(Vec2::new(80.0, 0.0)),
                Some(TextureId::Managed(7)),
                'b',
                1.0,
            );
            let first = count_pill(
                ui.painter(),
                Pos2::new(1_150.0, 250.0),
                &PillGlyph::Image,
                "12",
            );
            let second = count_pill(
                ui.painter(),
                Pos2::new(1_150.0, 280.0),
                &PillGlyph::Shapes,
                "34",
            );
            assert!(first.width() > 20.0 && second.width() > 20.0);
            stat_value(
                ui.painter(),
                Rect::from_min_size(Pos2::new(900.0, 310.0), Vec2::new(120.0, 60.0)),
                crate::components::labels::Value("7"),
                "TASKS",
                true,
            );
            stat_value(
                ui.painter(),
                Rect::from_min_size(Pos2::new(1_030.0, 310.0), Vec2::new(120.0, 60.0)),
                crate::components::labels::Value("0"),
                "RINGS",
                false,
            );
            image_glyph(
                ui.painter(),
                Rect::from_min_size(Pos2::new(900.0, 390.0), Vec2::new(22.0, 18.0)),
                Color32::WHITE,
            );

            assert_ne!(glass_btn(), Color32::TRANSPARENT);
            assert_ne!(glass_btn_hover(), Color32::TRANSPARENT);
            assert_ne!(glass_ring(), Color32::TRANSPARENT);
            assert_eq!(preview_canvas_bg(), Color32::from_rgb(0x0a, 0x0b, 0x0e));

            ui.horizontal(|ui| {
                assert!(!choice_pill(
                    ui,
                    "Active",
                    true,
                    crate::design::geometry::PillGeometry {
                        rounding: 12.0,
                        height: 30.0,
                        hpad: 24.0
                    },
                ));
                assert!(!choice_pill(
                    ui,
                    "Idle",
                    false,
                    crate::design::geometry::PillGeometry {
                        rounding: 8.0,
                        height: 26.0,
                        hpad: 20.0
                    },
                ));
                assert!(!segmented_tab(ui, "Tab", true));
            });
            assert!(!nav_item(ui, "Projects", true, 16.0));
            assert!(!nav_item_icon(
                ui,
                "Tasks",
                Some(crate::design::icons::Icon::Polygon),
                false,
                16.0,
            ));
            assert!(!nav_item_icon(ui, "Settings", None, false, 16.0));

            let (_, label_resp) = ui.allocate_exact_size(Vec2::new(80.0, 20.0), Sense::hover());
            a11y_label(&label_resp, "Action");
            let (_, toggle_resp) = ui.allocate_exact_size(Vec2::new(80.0, 20.0), Sense::hover());
            a11y_toggle(&toggle_resp, "Choice", true);
            let (_, switch_resp) = ui.allocate_exact_size(Vec2::new(80.0, 20.0), Sense::hover());
            a11y_switch(&switch_resp, "Enabled", false);
            let (_, combo_resp) = ui.allocate_exact_size(Vec2::new(80.0, 20.0), Sense::hover());
            a11y_combo(&combo_resp, "Entity");
            let (_, mut text_resp) = ui.allocate_exact_size(Vec2::new(80.0, 20.0), Sense::hover());
            let mut name = String::new();
            a11y_text_field(ui, &mut text_resp, "Name", &mut name);
            let (_, slider_resp) = ui.allocate_exact_size(Vec2::new(80.0, 20.0), Sense::hover());
            a11y_slider(&slider_resp, "Timeline", 3.0);

            assert!(!button_primary(ui, 160.0, "Save").clicked());
            assert!(!button_secondary(ui, 160.0, "Cancel").clicked());
            ui.horizontal(|ui| {
                assert!(!chip(ui, "Reveal", ChipKind::Neutral).clicked());
                assert!(!chip(ui, "Complete", ChipKind::Success).clicked());
                assert!(!chip(ui, "Delete", ChipKind::Danger).clicked());
            });
            assert!(!chip_at(
                ui,
                Pos2::new(900.0, 450.0),
                "explicit-chip",
                "Pinned",
                ChipKind::Neutral,
            )
            .clicked());

            let marker = overstage_scope(ui, |ui| {
                assert_eq!(
                    ui.style().visuals.dark_mode,
                    crate::design::palette::current_theme() != 1
                );
                button_secondary(ui, 140.0, "Stage action");
                17_u8
            });
            returned_from_scope = marker == 17;
            overstage(ui);
            assert_eq!(
                ui.style().visuals.dark_mode,
                crate::design::palette::current_theme() != 1
            );

            assert!(!switch_row(
                ui,
                false,
                "Annotation",
                crate::components::labels::Desc("Vector tools"),
                None
            ));
            assert!(!switch_row(
                ui,
                true,
                "Compute",
                crate::components::labels::Desc("Model proposals"),
                Some(("Requires Annotation", true))
            ));
            assert!(!switch_row(
                ui,
                true,
                "Export",
                crate::components::labels::Desc("Dataset writers"),
                Some(("Ready", false))
            ));
            assert_eq!(
                stepped_slider(
                    ui,
                    "Interface scale",
                    &[(100.0, "100%"), (125.0, "125%"), (150.0, "150%")],
                    1,
                ),
                None,
            );
        });
    });

    assert!(returned_from_scope);
    assert!(
        output.shapes.len() > 80,
        "component catalog painted too little"
    );
}

/// `control_row` reserves the FULL available width at exactly `height` and centers its
/// tenant inside that fixed lane — a short child must not hug the top the way a bare
/// `ui.horizontal` would, and the row's return value must be the closure's own result,
/// unmodified.
#[test]
fn control_row_reserves_full_width_and_vertically_centers_a_short_child() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let child_rect = std::cell::Cell::new(Rect::NOTHING);
    let lane_top = std::cell::Cell::new(0.0_f32);
    let lane_width = std::cell::Cell::new(0.0_f32);
    let _ = ctx.run(raw_input(500.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            lane_top.set(ui.next_widget_position().y);
            lane_width.set(ui.available_width());
            let returned = control_row(ui, 40.0, |ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::new(20.0, 10.0), Sense::hover());
                child_rect.set(r);
                7_u8
            });
            assert_eq!(
                returned, 7,
                "control_row must hand back the closure's result"
            );
        });
    });
    let child = child_rect.get();
    let lane_center_y = lane_top.get() + 20.0;
    assert!(
        (child.center().y - lane_center_y).abs() < 0.5,
        "a short tenant must sit centered in the fixed lane: child={child:?} lane_center_y={lane_center_y}"
    );
    assert!(
        lane_width.get() > 400.0,
        "control_row must reserve the panel's full available width"
    );
}

/// `control_row_w` reserves an EXPLICIT width rather than the parent's full remaining
/// width — the one thing that differs from `control_row`. Same fixed-height, centered lane.
#[test]
fn control_row_w_reserves_only_the_requested_width() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let child_rect = std::cell::Cell::new(Rect::NOTHING);
    let start = std::cell::Cell::new(Pos2::ZERO);
    let _ = ctx.run(raw_input(500.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            start.set(ui.next_widget_position());
            control_row_w(ui, 120.0, 24.0, |ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::new(10.0, 8.0), Sense::hover());
                child_rect.set(r);
            });
        });
    });
    let child = child_rect.get();
    let left = start.get().x;
    assert!(
        child.left() >= left && child.left() < left + 120.0,
        "the tenant must be laid out inside the requested 120 pt lane"
    );
}

/// The no-thumbnails switch is a bare process-global toggle: it starts disarmed, reports
/// exactly what was last stored, and both states round-trip.
#[test]
fn no_thumbnails_switch_reports_the_last_value_stored() {
    let _lock = crate::testing::SWITCH_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let initial = no_thumbnails();
    set_no_thumbnails(true);
    assert!(no_thumbnails(), "arming the switch must be observable");
    set_no_thumbnails(false);
    assert!(!no_thumbnails(), "disarming the switch must be observable");
    set_no_thumbnails(initial);
}

/// Under the no-thumbnails switch, `thumb_tile` keeps its geometry and ring but paints
/// neither the image nor the monogram fallback — the switch withholds identity, not layout.
#[test]
fn thumb_tile_under_no_thumbnails_keeps_geometry_but_drops_identity() {
    let _lock = crate::testing::SWITCH_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let initial = no_thumbnails();
    set_no_thumbnails(true);
    let output = ctx.run(raw_input(200.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::splat(64.0));
            thumb_tile(ui.painter(), rect, Some(TextureId::Managed(9)), 'z', 1.0);
        });
    });
    set_no_thumbnails(initial);
    // Panel background + the fallback-fill rect + the ring stroke — no image mesh, no glyph.
    assert!(
        output.shapes.len() <= 3,
        "no_thumbnails must suppress both the image and the monogram: {} shapes",
        output.shapes.len()
    );
}

/// `fold_header_sized` paints a hover wash and a brighter triangle/title ink only while the
/// pointer sits over the row, and a click on that row is the ONE thing that flips the caller's
/// `open` flag — everywhere else the header must report state without touching it (covered by
/// `fold_header_reports_state_and_does_not_toggle_itself` above).
#[test]
fn fold_header_paints_hover_and_flips_open_only_on_click() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut open = true;
    let header_rect = std::cell::Cell::new(Rect::NOTHING);
    let run = |events: Vec<egui::Event>, time: f64, open: &mut bool| {
        let mut input = raw_input(400.0, 200.0);
        input.time = Some(time);
        input.events = events;
        let mut opened = *open;
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let top = ui.next_widget_position();
                let width = ui.available_width();
                fold_header(ui, &mut opened, "ENTITIES", Some("3 hidden".into()));
                header_rect.set(Rect::from_min_size(top, Vec2::new(width, 18.0)));
            });
        });
        *open = opened;
    };

    run(vec![], 0.0, &mut open);
    let pos = header_rect.get().center();
    run(vec![egui::Event::PointerMoved(pos)], 0.05, &mut open);
    assert!(open, "hovering alone must not toggle the fold");

    run(
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        0.10,
        &mut open,
    );
    run(
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
        0.15,
        &mut open,
    );
    assert!(!open, "a click on the fold header must flip its state");
}

/// The reserved-band chip family: `band_chip`, its accessible-name variant, its counted
/// sibling, and both width predictors, in both selected states. A counted chip must measure
/// and paint at the SAME width — the predictor exists so band tenants can elide before
/// painting, and a drift between the two would paint a chip cut mid-count.
#[test]
fn band_chip_family_paints_both_states_and_predicts_its_own_width() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let widths = std::cell::Cell::new((0.0_f32, 0.0_f32, 0.0_f32));
    let clicks = std::cell::Cell::new((false, false, false, false));
    let _ = ctx.run(raw_input(600.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let plain_w = band_chip_width(ui, "SATA");
            let counted_w =
                band_chip_counted_width(ui, "SATA", crate::components::labels::Count("3"));
            assert!(
                counted_w > plain_w,
                "a name+count chip must measure wider than the bare name"
            );

            ui.horizontal(|ui| {
                let plain_clicked = band_chip(ui, "Completed", false);
                let selected_clicked = band_chip(ui, "Completed", true);
                let named_clicked = band_chip_named(
                    ui,
                    "Completed",
                    crate::components::labels::A11y("Show completed tasks"),
                    true,
                );

                let top = ui.next_widget_position();
                let counted_clicked =
                    band_chip_counted(ui, "SATA", crate::components::labels::Count("3"), false);
                let counted_rect = Rect::from_min_size(top, Vec2::new(counted_w, BAND_CONTROL_H));
                let _ = band_chip_counted(ui, "SATA", crate::components::labels::Count("3"), true);
                clicks.set((
                    plain_clicked,
                    selected_clicked,
                    named_clicked,
                    counted_clicked,
                ));
                widths.set((plain_w, counted_w, counted_rect.width()));
            });
        });
    });
    let (plain_clicked, selected_clicked, named_clicked, counted_clicked) = clicks.get();
    assert!(
        !plain_clicked && !selected_clicked && !named_clicked && !counted_clicked,
        "no pointer input was fed in, so nothing must report a click"
    );
    let (plain_w, predicted_counted_w, allocated_counted_w) = widths.get();
    assert!(plain_w > 26.0, "a chip must be wider than its own padding");
    assert!(
        (predicted_counted_w - allocated_counted_w).abs() < 0.5,
        "band_chip_counted_width must predict what band_chip_counted actually paints: \
         predicted={predicted_counted_w} allocated={allocated_counted_w}"
    );
}

/// A control under test, boxed so one table can hold several different closures.
type ResponseControl = Box<dyn FnMut(&mut egui::Ui) -> egui::Response>;
/// A control that answers with a value rather than a `Response`.
type LayoutControl = Box<dyn FnMut(&mut egui::Ui)>;

/// The ink a control paints, and the rect it reported to the layout.
///
/// Drawn in an `Area`, which paints no background of its own, so every tessellated vertex
/// belongs to the control under test. Two frames: the first settles the area's position.
fn painted_vs_allocated(mut build: impl FnMut(&mut egui::Ui) -> egui::Response) -> (Rect, Rect) {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut allocated = Rect::NOTHING;
    let mut frame = |ctx: &egui::Context| {
        egui::Area::new("control-under-test".into())
            .fixed_pos(Pos2::new(100.0, 100.0))
            .show(ctx, |ui| {
                allocated = build(ui).rect;
            });
    };
    let _ = ctx.run(raw_input(600.0, 600.0), &mut frame);
    let output = ctx.run(raw_input(600.0, 600.0), &mut frame);

    let mut ink = Rect::NOTHING;
    for primitive in &ctx.tessellate(output.shapes, 1.0) {
        if let egui::epaint::Primitive::Mesh(mesh) = &primitive.primitive {
            for vertex in &mesh.vertices {
                ink.extend_with(vertex.pos);
            }
        }
    }
    (allocated, ink)
}

/// Same measurement for a control that reports through the layout instead of a `Response`:
/// `min_rect` is what the surrounding `Ui` grew to contain, which is the space the caller
/// loses to it.
fn painted_vs_min_rect(mut build: impl FnMut(&mut egui::Ui)) -> (Rect, Rect) {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut allocated = Rect::NOTHING;
    let mut frame = |ctx: &egui::Context| {
        egui::Area::new("control-under-test".into())
            .fixed_pos(Pos2::new(100.0, 100.0))
            .show(ctx, |ui| {
                ui.set_max_width(200.0);
                build(ui);
                allocated = ui.min_rect();
            });
    };
    let _ = ctx.run(raw_input(600.0, 600.0), &mut frame);
    let output = ctx.run(raw_input(600.0, 600.0), &mut frame);

    let mut ink = Rect::NOTHING;
    for primitive in &ctx.tessellate(output.shapes, 1.0) {
        if let egui::epaint::Primitive::Mesh(mesh) = &primitive.primitive {
            for vertex in &mesh.vertices {
                ink.extend_with(vertex.pos);
            }
        }
    }
    (allocated, ink)
}

/// A control paints inside the rect it told the layout it occupies.
///
/// The rect a control returns is what every caller lays out against: the gap to the next
/// control, the alignment against a panel edge, the clip boundary of the scroll area it
/// sits in. Ink beyond it is ink the caller did not budget for, so two controls set flush
/// against each other overlap, and one against a clip edge has its ring shaved.
///
/// The tolerance is 0.6 px because antialiasing has a floor: a plain `rect_filled` with no
/// border already feathers 0.5 px past its own edge, and no stroke placement can avoid that.
/// What it does not have to be is 1.5 px, which is what `StrokeKind::Middle` costs — it
/// centres the ring ON the boundary and puts half of it, plus its feather, outside. The same
/// ring as `StrokeKind::Inside` measures exactly at the 0.5 px floor.
#[test]
fn a_control_paints_inside_the_rect_it_allocates() {
    crate::design::palette::set_current_theme(0);
    const FEATHER: f32 = 0.6;
    let cases: Vec<(&str, ResponseControl)> = vec![
        (
            "chip",
            Box::new(|ui: &mut egui::Ui| chip(ui, "Export", ChipKind::Neutral)),
        ),
        (
            "button_primary",
            Box::new(|ui: &mut egui::Ui| button_primary(ui, 120.0, "Save")),
        ),
        (
            "button_secondary",
            Box::new(|ui: &mut egui::Ui| button_secondary(ui, 120.0, "Cancel")),
        ),
        (
            "toolbar_toggle",
            Box::new(|ui: &mut egui::Ui| {
                toolbar_toggle(
                    ui,
                    crate::design::icons::Icon::Lock,
                    "Lock",
                    crate::components::labels::A11y("Lock"),
                    crate::components::labels::Tooltip("Lock"),
                    true,
                )
            }),
        ),
        (
            "toolbar_icon_toggle",
            Box::new(|ui: &mut egui::Ui| {
                toolbar_icon_toggle(
                    ui,
                    crate::design::icons::Icon::Lock,
                    crate::components::labels::A11y("Lock"),
                    crate::components::labels::Tooltip("Lock"),
                    false,
                )
            }),
        ),
        (
            "text_field",
            Box::new(|ui: &mut egui::Ui| {
                let mut text = "value".to_string();
                crate::components::controls::text_field(
                    ui,
                    &mut text,
                    160.0,
                    crate::components::labels::A11y("Name"),
                    crate::components::labels::Placeholder("Name"),
                )
            }),
        ),
        (
            "search_field",
            Box::new(|ui: &mut egui::Ui| {
                let mut text = "query".to_string();
                crate::components::controls::search_field(
                    ui,
                    &mut text,
                    160.0,
                    crate::components::labels::A11y("Search"),
                    crate::components::labels::ClearLabel("Clear"),
                    crate::components::labels::Placeholder("Search"),
                )
            }),
        ),
        (
            "icon_button_at",
            Box::new(|ui: &mut egui::Ui| {
                let at = ui.cursor().min;
                let resp = icon_button_at(
                    ui,
                    at,
                    "id",
                    crate::design::icons::Icon::Lock,
                    "Lock",
                    crate::components::labels::Tooltip("Lock"),
                    &IconButtonKind::Secondary,
                );
                ui.advance_cursor_after_rect(resp.rect);
                resp
            }),
        ),
    ];

    let mut bleeding = Vec::new();
    for (name, mut build) in cases {
        let (allocated, ink) = painted_vs_allocated(&mut build);
        let over = (allocated.left() - ink.left())
            .max(allocated.top() - ink.top())
            .max(ink.right() - allocated.right())
            .max(ink.bottom() - allocated.bottom());
        if over > FEATHER {
            bleeding.push(format!("{name} by {over:.2}px"));
        }
    }
    assert!(
        bleeding.is_empty(),
        "controls painting outside the rect they allocated: {bleeding:?}"
    );
}

/// [`a_control_paints_inside_the_rect_it_allocates`], for the controls that answer with a
/// value rather than a `Response` and so report their extent only through the layout.
#[test]
fn a_layout_reporting_control_paints_inside_the_space_it_takes() {
    crate::design::palette::set_current_theme(0);
    const FEATHER: f32 = 0.6;
    let cases: Vec<(&str, LayoutControl)> = vec![
        (
            "nav_item",
            Box::new(|ui: &mut egui::Ui| {
                nav_item(ui, "Projects", true, 0.0);
            }),
        ),
        (
            "switch_row",
            Box::new(|ui: &mut egui::Ui| {
                crate::components::controls::switch_row(
                    ui,
                    true,
                    "Sync",
                    crate::components::labels::Desc("Keep in step"),
                    None,
                );
            }),
        ),
        (
            "stepped_slider",
            Box::new(|ui: &mut egui::Ui| {
                crate::components::controls::stepped_slider(
                    ui,
                    "Speed",
                    &[(1.0, "Slow"), (2.0, "Fast")],
                    1,
                );
            }),
        ),
    ];

    let mut bleeding = Vec::new();
    for (name, mut build) in cases {
        let (allocated, ink) = painted_vs_min_rect(&mut build);
        let over = (allocated.left() - ink.left())
            .max(allocated.top() - ink.top())
            .max(ink.right() - allocated.right())
            .max(ink.bottom() - allocated.bottom());
        if over > FEATHER {
            bleeding.push(format!("{name} by {over:.2}px"));
        }
    }
    assert!(
        bleeding.is_empty(),
        "controls painting outside the space they take: {bleeding:?}"
    );
}

// ── mutation-kill additions below ───────────────────────────────────────────
// Each test recomputes its function's arithmetic independently (same formula,
// written separately here) and compares against what was actually painted or
// returned. A single-operator mutation in the source then disagrees with the
// independently-computed expectation and the assertion fails.

/// `card_grid`'s column count is `floor((available+GAP)/(min_w+GAP))` clamped to 1..=4.
/// Every existing boundary check happens to land on the same clamped column count whether
/// the denominator adds or subtracts the gap (both floor to the same integer for those
/// particular widths), so a `min_w + GAP` -> `min_w - GAP` mutation survived undetected.
/// 838 pt is chosen so the two denominators (284 vs 260) straddle a different integer
/// (2 vs 3), which no existing sample width did.
#[test]
fn card_grid_denominator_uses_min_width_plus_gap_not_minus() {
    assert_eq!(
        dashboard_card_grid(838.0).0,
        2,
        "(838+12)/(272+12) floors to 2; a min_w-GAP denominator would floor to 3"
    );
}

/// `card_bg` is the whole implementation behind every glass card fill+border; replacing its
/// body with `()` must be observable as "nothing painted at this rect".
#[test]
fn card_bg_paints_a_fill_and_a_border_rect_at_the_given_rect() {
    let ctx = egui::Context::default();
    let rect = Rect::from_min_size(Pos2::new(5.0, 5.0), Vec2::new(40.0, 30.0));
    let output = ctx.run(raw_input(200.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            card_bg(ui.painter(), rect, false);
        });
    });
    let matching = output
        .shapes
        .iter()
        .filter(|cs| matches!(&cs.shape, egui::epaint::Shape::Rect(r) if r.rect == rect))
        .count();
    assert_eq!(
        matching, 2,
        "card_bg must paint exactly a fill rect and a border rect at `rect`"
    );
}

/// `page_header` reduced to `()` would paint nothing and reserve no space.
#[test]
fn page_header_lays_out_and_paints_its_title() {
    let (allocated, ink) = painted_vs_min_rect(|ui| {
        page_header(ui, "Projects");
    });
    assert!(
        allocated.height() > 0.0,
        "page_header must reserve vertical space for its title"
    );
    assert_ne!(ink, Rect::NOTHING, "page_header must actually paint ink");
}

/// `section_header` reduced to `()` would paint nothing and reserve no space.
#[test]
fn section_header_lays_out_and_paints_its_accent_tick() {
    let (allocated, ink) = painted_vs_min_rect(|ui| {
        section_header(ui, "Summary");
    });
    assert!(
        allocated.height() > 0.0,
        "section_header must reserve vertical space"
    );
    assert_ne!(ink, Rect::NOTHING, "section_header must actually paint ink");
}

/// `thumb_tile`'s ring color is `accent().gamma_multiply(0.35 + 0.65*ring_t)` once
/// `ring_t > 0.0`, and the plain gray ring otherwise. Testing both `ring_t == 0.0` and
/// `ring_t > 0.0` pins the branch boundary (kills `>` -> `==`/`>=`/`<`) as well as the two
/// multipliers in the blend formula.
#[test]
fn thumb_tile_ring_color_matches_hand_computed_accent_blend() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::splat(64.0));

    let untouched = ctx.run(raw_input(200.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            thumb_tile(ui.painter(), rect, None, 'a', 0.0);
        });
    });
    let expected_untouched_ring = crate::design::palette::current().edge;
    assert!(
        untouched.shapes.iter().any(|cs| matches!(
            &cs.shape,
            egui::epaint::Shape::Rect(r)
                if r.rect == rect && r.stroke.width > 0.0 && r.stroke.color == expected_untouched_ring
        )),
        "ring_t == 0.0 must paint the plain gray ring, not the accent blend"
    );

    let hovered = ctx.run(raw_input(200.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            thumb_tile(ui.painter(), rect, None, 'a', 0.4);
        });
    });
    let expected_hovered_ring =
        crate::design::palette::accent().gamma_multiply(0.35 + 0.65 * 0.4_f32);
    assert!(
        hovered.shapes.iter().any(|cs| matches!(
            &cs.shape,
            egui::epaint::Shape::Rect(r)
                if r.rect == rect && r.stroke.width > 0.0 && r.stroke.color == expected_hovered_ring
        )),
        "ring_t > 0.0 must paint accent().gamma_multiply(0.35 + 0.65*ring_t)"
    );
}

/// `image_glyph` paints a frame, a sun dot, and two roofline segments at fractions of `r`
/// computed by hand here independently of the source's own arithmetic.
#[test]
fn image_glyph_paints_frame_sun_and_roofline_at_hand_computed_points() {
    let ctx = egui::Context::default();
    let r = Rect::from_min_size(Pos2::new(2.0, 3.0), Vec2::new(20.0, 10.0));
    let ink = Color32::from_rgb(10, 20, 30);
    let output = ctx.run(raw_input(200.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            image_glyph(ui.painter(), r, ink);
        });
    });

    let expected_sun = Pos2::new(r.left() + r.width() * 0.30, r.top() + r.height() * 0.32);
    let base = r.bottom() - 1.2;
    let expected_peak = Pos2::new(r.left() + r.width() * 0.45, r.top() + r.height() * 0.45);
    let expected_left_foot = Pos2::new(r.left() + 1.5, base);
    let expected_right_foot = Pos2::new(r.right() - 1.5, base);
    let close = |a: Pos2, b: Pos2| (a - b).length() < 1e-3;

    let mut found_frame = false;
    let mut found_sun = false;
    let mut lines: Vec<[Pos2; 2]> = Vec::new();
    for cs in &output.shapes {
        match &cs.shape {
            egui::epaint::Shape::Rect(rs) if rs.rect == r => found_frame = true,
            egui::epaint::Shape::Circle(c) if close(c.center, expected_sun) => found_sun = true,
            egui::epaint::Shape::LineSegment { points, .. } => lines.push(*points),
            _ => {}
        }
    }
    assert!(
        found_frame,
        "image_glyph must stroke the frame rect exactly"
    );
    assert!(
        found_sun,
        "sun must sit at ({}, {})",
        expected_sun.x, expected_sun.y
    );
    assert!(
        lines
            .iter()
            .any(|pts| close(pts[0], expected_left_foot) && close(pts[1], expected_peak)),
        "left roofline must run {expected_left_foot:?} -> {expected_peak:?}, got {lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|pts| close(pts[0], expected_peak) && close(pts[1], expected_right_foot)),
        "right roofline must run {expected_peak:?} -> {expected_right_foot:?}, got {lines:?}"
    );
}

/// `stat_value` places its number and label using a pixel-rounded formula built from
/// `VALUE_RISE`/`LABEL_DROP` and the ACTUAL measured galley sizes (read back off the painted
/// shapes themselves, so this does not depend on reproducing font metrics) — and clips both
/// to a band 24pt taller than `rect` on each side.
#[test]
fn stat_value_paints_value_and_label_at_hand_computed_pixel_positions() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let rect = Rect::from_min_size(Pos2::new(40.0, 60.0), Vec2::new(140.0, 60.0));
    let ppp = std::cell::Cell::new(1.0_f32);
    let output = ctx.run(raw_input(600.0, 400.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            ppp.set(ui.painter().pixels_per_point());
            stat_value(
                ui.painter(),
                rect,
                crate::components::labels::Value("128"),
                "TASKS",
                true,
            );
        });
    });

    let pal = crate::design::palette::current();
    let value_ink = pal.fg;
    let label_ink = pal.fg_faint;

    let mut value_shape = None;
    let mut label_shape = None;
    for cs in &output.shapes {
        if let egui::epaint::Shape::Text(t) = &cs.shape {
            if t.fallback_color == value_ink {
                value_shape = Some((t.pos, t.galley.size(), cs.clip_rect));
            } else if t.fallback_color == label_ink {
                label_shape = Some((t.pos, t.galley.size(), cs.clip_rect));
            }
        }
    }
    let (value_pos, value_size, value_clip) = value_shape.expect("value text painted");
    let (label_pos, label_size, label_clip) = label_shape.expect("label text painted");

    use egui::emath::GuiRounding as _;
    let vx = (rect.center().x - value_size.x * 0.5).round_to_pixels(ppp.get());
    let value_centre = vx + value_size.x * 0.5;
    let lx = (value_centre - label_size.x * 0.5).round_to_pixels(ppp.get());
    let vy = rect.center().y - crate::components::stat::VALUE_RISE - value_size.y * 0.5;
    let ly = rect.center().y + crate::components::stat::LABEL_DROP - label_size.y * 0.5;

    assert!(
        (value_pos.x - vx).abs() < 0.01 && (value_pos.y - vy).abs() < 0.01,
        "value painted at {value_pos:?}, expected ({vx}, {vy})"
    );
    assert!(
        (label_pos.x - lx).abs() < 0.01 && (label_pos.y - ly).abs() < 0.01,
        "label painted at {label_pos:?}, expected ({lx}, {ly})"
    );

    let expected_clip = Rect::from_min_max(
        Pos2::new(rect.left(), rect.top() - 24.0),
        Pos2::new(rect.right(), rect.bottom() + 24.0),
    );
    assert_eq!(value_clip, expected_clip, "value's horizontal clip band");
    assert_eq!(label_clip, expected_clip, "label's horizontal clip band");
}

/// `rounded_rect_perimeter`'s corner centers, radius clamp, and per-step angle are
/// reimplemented here from the doc comment's own description and checked point-for-point.
/// The requested radius (100) exceeds the rect's half-min-dimension (15) on purpose, so the
/// clamp on line 593 actually binds — an unclamped or wrongly-clamped radius moves every
/// corner center, which this catches even though the final per-axis `.clamp(...)` would
/// otherwise hide a too-large radius by pinning stray points back onto the rect edge.
#[test]
fn rounded_rect_perimeter_matches_independently_recomputed_geometry() {
    let rect = Rect::from_min_size(Pos2::new(2.0, 3.0), Vec2::new(50.0, 30.0));
    let requested_radius = 100.0_f32;
    let segments_per_corner = 4usize;
    let points = rounded_rect_perimeter(rect, requested_radius, segments_per_corner);

    let radius = requested_radius.clamp(0.0, rect.width().min(rect.height()) * 0.5);
    let segments = segments_per_corner.max(1);
    let corners = [
        (
            Pos2::new(rect.left() + radius, rect.top() + radius),
            std::f32::consts::PI,
        ),
        (
            Pos2::new(rect.right() - radius, rect.top() + radius),
            std::f32::consts::PI * 1.5,
        ),
        (
            Pos2::new(rect.right() - radius, rect.bottom() - radius),
            0.0,
        ),
        (
            Pos2::new(rect.left() + radius, rect.bottom() - radius),
            std::f32::consts::FRAC_PI_2,
        ),
    ];
    let mut expected = Vec::with_capacity(corners.len() * (segments + 1));
    for (center, start) in corners {
        for step in 0..=segments {
            let angle = start + std::f32::consts::FRAC_PI_2 * step as f32 / segments as f32;
            expected.push(Pos2::new(
                (center.x + radius * angle.cos()).clamp(rect.left(), rect.right()),
                (center.y + radius * angle.sin()).clamp(rect.top(), rect.bottom()),
            ));
        }
    }

    assert_eq!(points.len(), expected.len());
    for (i, (p, e)) in points.iter().zip(expected.iter()).enumerate() {
        assert!(
            (p.x - e.x).abs() < 1e-3 && (p.y - e.y).abs() < 1e-3,
            "point {i}: got {p:?}, expected {e:?}"
        );
    }
}

/// `paint_rounded_image`'s early-return guard is `len<3 || width<=0.0 || height<=0.0`. A
/// zero WIDTH but positive height (or vice versa) isolates the `||`s from each other: if
/// either got mutated to `&&`, the now-conjunctive first clause (`len<3 && width<=0.0`,
/// always false since len is never <3 here) would swallow that operand and the guard would
/// wrongly let a degenerate rect through.
#[test]
fn rounded_image_returns_early_for_either_zero_dimension_alone() {
    let ctx = egui::Context::default();
    let output = ctx.run(raw_input(200.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let p = ui.painter().clone();
            paint_rounded_image(
                &p,
                Rect::from_min_size(Pos2::new(5.0, 5.0), Vec2::new(0.0, 40.0)),
                TextureId::Managed(31),
                8.0,
            );
            paint_rounded_image(
                &p,
                Rect::from_min_size(Pos2::new(5.0, 60.0), Vec2::new(40.0, 0.0)),
                TextureId::Managed(32),
                8.0,
            );
        });
    });
    let mesh_count = output
        .shapes
        .iter()
        .filter(|cs| matches!(cs.shape, egui::epaint::Shape::Mesh(_)))
        .count();
    assert_eq!(
        mesh_count, 0,
        "a rect that is degenerate on either axis alone must still paint no mesh"
    );
}

/// `paint_rounded_image`'s uv mapping (`(pos-left)/width`, `(pos-top)/height`) and its fan
/// index list (`[0, 1+edge, 1+(edge+1)%edge_count]`) are recomputed here from every actual
/// vertex position and compared exactly.
#[test]
fn rounded_image_mesh_uv_and_fan_indices_match_hand_computed_values() {
    let ctx = egui::Context::default();
    let rect = Rect::from_min_size(Pos2::new(3.0, 4.0), Vec2::new(40.0, 30.0));
    let output = ctx.run(raw_input(200.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let p = ui.painter().clone();
            paint_rounded_image(&p, rect, TextureId::Managed(21), 8.0);
        });
    });
    let mesh = output
        .shapes
        .iter()
        .find_map(|cs| match &cs.shape {
            egui::epaint::Shape::Mesh(m) => Some(m.clone()),
            _ => None,
        })
        .expect("a mesh must be painted for a non-degenerate rect");

    assert_eq!(mesh.vertices[0].pos, rect.center());
    assert_eq!(mesh.vertices[0].uv, Pos2::new(0.5, 0.5));

    for v in mesh.vertices.iter().skip(1) {
        let expected_uv = Pos2::new(
            (v.pos.x - rect.left()) / rect.width(),
            (v.pos.y - rect.top()) / rect.height(),
        );
        assert!(
            (v.uv.x - expected_uv.x).abs() < 1e-4 && (v.uv.y - expected_uv.y).abs() < 1e-4,
            "vertex at {:?} has uv {:?}, expected {:?}",
            v.pos,
            v.uv,
            expected_uv
        );
    }

    let edge_count = mesh.vertices.len() - 1;
    let mut expected_indices = Vec::new();
    for edge in 0..edge_count {
        let current = 1 + edge;
        let next = 1 + (edge + 1) % edge_count;
        expected_indices.extend_from_slice(&[0u32, current as u32, next as u32]);
    }
    assert_eq!(mesh.indices, expected_indices);
}

/// `card`'s hover geometry: the lifted rect (`rect.expand(2.0*t)`), the two shadow halo
/// alphas (`(26.0*t) as u8`, `(36.0*t) as u8`), and the accent ring color
/// (`accent().gamma_multiply(0.55*t)`) are all recomputed from the card's OWN reported `t`
/// and `rect` and checked against what was actually painted.
#[test]
fn card_hover_geometry_matches_hand_computed_shadow_and_ring() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let card_rect = std::cell::Cell::new(Rect::NOTHING);
    let card_t = std::cell::Cell::new(0.0_f32);
    let run = |events: Vec<egui::Event>, time: f64| {
        let mut input = raw_input(400.0, 300.0);
        input.time = Some(time);
        input.events = events;
        ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let c = card(ui, Vec2::new(160.0, 80.0));
                card_rect.set(c.rect);
                card_t.set(c.t);
            });
        })
    };
    let initial = run(vec![], 0.0);
    assert_eq!(
        card_t.get(),
        0.0,
        "an unhovered first frame must report t == 0.0"
    );
    let has_shadow_at_zero = initial.shapes.iter().any(|cs| {
        matches!(&cs.shape, egui::epaint::Shape::Rect(r) if r.corner_radius.nw == 15 || r.corner_radius.nw == 12)
    });
    assert!(
        !has_shadow_at_zero,
        "no shadow halo may be painted while t == 0.0 (pins `t > 0.0`, not `>=`/`==`/`<`)"
    );
    let stroked_radius10_at_zero = initial
        .shapes
        .iter()
        .filter(|cs| {
            matches!(&cs.shape, egui::epaint::Shape::Rect(r) if r.corner_radius.nw == 10 && r.stroke.width > 0.0)
        })
        .count();
    assert_eq!(
        stroked_radius10_at_zero, 1,
        "only card_bg's own border may stroke at radius 10 while t == 0.0 — no extra hover ring"
    );

    let over = card_rect.get().center();
    let _ = run(vec![egui::Event::PointerMoved(over)], 0.05);
    let output = run(vec![], 0.5);

    let t = card_t.get();
    assert!(t > 0.0, "the hover ease must have started");
    let rect = card_rect.get();
    let expected_lift = rect.expand(2.0 * t);
    let expected_alpha1 = (26.0 * t) as u8;
    let expected_alpha2 = (36.0 * t) as u8;
    let expected_ring_color = crate::design::palette::accent().gamma_multiply(0.55 * t);

    let mut lift_rect = None;
    let mut shadow_outer_alpha = None;
    let mut shadow_inner_alpha = None;
    let mut ring_found = false;
    for cs in &output.shapes {
        if let egui::epaint::Shape::Rect(r) = &cs.shape {
            if r.corner_radius.nw == 15 {
                shadow_outer_alpha = Some(r.fill.a());
            }
            if r.corner_radius.nw == 12 {
                shadow_inner_alpha = Some(r.fill.a());
            }
            if r.corner_radius.nw == 10 {
                lift_rect.get_or_insert(r.rect);
                if r.stroke.width > 0.0 && r.stroke.color == expected_ring_color {
                    ring_found = true;
                }
            }
        }
    }
    assert_eq!(
        shadow_outer_alpha,
        Some(expected_alpha1),
        "outer shadow halo alpha must be (26.0*t) as u8"
    );
    assert_eq!(
        shadow_inner_alpha,
        Some(expected_alpha2),
        "inner shadow halo alpha must be (36.0*t) as u8"
    );
    assert!(
        ring_found,
        "the hover ring must be accent().gamma_multiply(0.55*t) == {expected_ring_color:?}"
    );
    let lift_rect = lift_rect.expect("a radius-10 rect (card_bg or the ring) must be painted");
    assert!(
        (lift_rect.min - expected_lift.min).length() < 0.01
            && (lift_rect.max - expected_lift.max).length() < 0.01,
        "lifted rect must equal rect.expand(2.0*t): got {lift_rect:?}, expected {expected_lift:?}"
    );
}

/// `dashboard_create_card_with_height` centers `"+   {label}"` on the card and paints the
/// "+" and the label at x-offsets computed from that centering. Both offsets are recomputed
/// here from the same two independent galley measurements the source itself would produce.
#[test]
fn create_card_plus_and_label_sit_at_hand_computed_x_offsets() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let top = std::cell::Cell::new(Pos2::ZERO);
    let plus_w = std::cell::Cell::new(0.0_f32);
    let text_w = std::cell::Cell::new(0.0_f32);
    let output = ctx.run(raw_input(400.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            top.set(ui.next_widget_position());
            let ink = crate::design::palette::current().fg_dim;
            plus_w.set(
                Token::CardTitle
                    .layout_no_wrap(ui.painter(), "+   ", ink)
                    .size()
                    .x,
            );
            text_w.set(
                Token::CardTitle
                    .layout_no_wrap(ui.painter(), "+   New task", ink)
                    .size()
                    .x,
            );
            let _ = dashboard_create_card_with_height(ui, Vec2::new(220.0, 90.0), "New task");
        });
    });
    let rect = Rect::from_min_size(top.get(), Vec2::new(220.0, 90.0));

    let mut plus_pos = None;
    let mut label_pos = None;
    for cs in &output.shapes {
        if let egui::epaint::Shape::Text(t) = &cs.shape {
            match t.galley.text() {
                "+" => plus_pos = Some(t.pos),
                "New task" => label_pos = Some(t.pos),
                _ => {}
            }
        }
    }
    let plus_pos = plus_pos.expect("+ glyph painted");
    let label_pos = label_pos.expect("label painted");

    let expected_left = rect.center().x - text_w.get() * 0.5;
    assert!(
        (plus_pos.x - expected_left).abs() < 0.05,
        "+ glyph painted at x={}, expected {expected_left}",
        plus_pos.x
    );
    let expected_label_x = plus_pos.x + plus_w.get();
    assert!(
        (label_pos.x - expected_label_x).abs() < 0.05,
        "label painted at x={}, expected {expected_label_x}",
        label_pos.x
    );
}

/// `choice_card`'s title and both explanation lines are painted `CENTER_CENTER` at
/// `card.rect.top() + side*{0.48, 0.67, 0.78}`. The actual anchor position is recovered from
/// each painted shape's own `pos + galley.size()*0.5` (no font-metric reproduction needed),
/// then compared to the fraction computed independently here.
#[test]
fn choice_card_title_and_explanations_sit_at_hand_computed_fractions_of_side() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let side = 160.0_f32;
    let top = std::cell::Cell::new(Pos2::ZERO);
    let output = ctx.run(raw_input(400.0, 400.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            top.set(ui.next_widget_position());
            let _ = choice_card(
                ui,
                side,
                crate::design::icons::Icon::Polygon,
                "Widget Studio",
                ["First explanation line", "Second explanation line"],
                false,
            );
        });
    });
    let rect = Rect::from_min_size(top.get(), Vec2::splat(side));

    let mut title_center = None;
    let mut line1_center = None;
    let mut line2_center = None;
    for cs in &output.shapes {
        if let egui::epaint::Shape::Text(t) = &cs.shape {
            let center = t.pos + t.galley.size() * 0.5;
            match t.galley.text() {
                "Widget Studio" => title_center = Some(center),
                "First explanation line" => line1_center = Some(center),
                "Second explanation line" => line2_center = Some(center),
                _ => {}
            }
        }
    }
    let title_center = title_center.expect("title painted");
    let line1_center = line1_center.expect("first explanation line painted");
    let line2_center = line2_center.expect("second explanation line painted");

    let expected_title_y = rect.top() + side * 0.48;
    let expected_line1_y = rect.top() + side * 0.67;
    let expected_line2_y = rect.top() + side * 0.78;

    assert!(
        (title_center.x - rect.center().x).abs() < 0.05
            && (title_center.y - expected_title_y).abs() < 0.05,
        "title centered at {title_center:?}, expected ({}, {expected_title_y})",
        rect.center().x
    );
    assert!(
        (line1_center.x - rect.center().x).abs() < 0.05
            && (line1_center.y - expected_line1_y).abs() < 0.05,
        "first explanation line centered at {line1_center:?}, expected ({}, {expected_line1_y})",
        rect.center().x
    );
    assert!(
        (line2_center.x - rect.center().x).abs() < 0.05
            && (line2_center.y - expected_line2_y).abs() < 0.05,
        "second explanation line centered at {line2_center:?}, expected ({}, {expected_line2_y})",
        rect.center().x
    );
}

/// `fold_header_sized` paints a disclosure triangle centered at `(rect.left()+6, center_y)`,
/// a title at `rect.left()+15`, and a status right-anchored at `rect.right()-2`. The
/// triangle's three points average to its center's x for the open-state polygon (the two
/// `-s*0.6` points cancel the `+s` point's contribution symmetrically in x), so no font
/// metrics are needed to recover it.
#[test]
fn fold_header_triangle_title_and_status_sit_at_hand_computed_x_offsets() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let top = std::cell::Cell::new(Pos2::ZERO);
    let width = std::cell::Cell::new(0.0_f32);
    let mut open = true;
    let output = ctx.run(raw_input(400.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            top.set(ui.next_widget_position());
            width.set(ui.available_width());
            fold_header_sized(ui, &mut open, "ENTITIES", Some("3 hidden".into()), 18.0);
        });
    });
    let rect = Rect::from_min_size(top.get(), Vec2::new(width.get(), 18.0));

    let mut triangle_avg_x = None;
    let mut title_x = None;
    let mut status_right_x = None;
    for cs in &output.shapes {
        match &cs.shape {
            egui::epaint::Shape::Path(path) if path.points.len() == 3 => {
                triangle_avg_x =
                    Some((path.points[0].x + path.points[1].x + path.points[2].x) / 3.0);
            }
            egui::epaint::Shape::Text(t) => match t.galley.text() {
                "ENTITIES" => title_x = Some(t.pos.x),
                "3 hidden" => status_right_x = Some(t.pos.x + t.galley.size().x),
                _ => {}
            },
            _ => {}
        }
    }

    let expected_c_x = rect.left() + 6.0;
    assert!(
        (triangle_avg_x.expect("triangle painted") - expected_c_x).abs() < 0.05,
        "triangle centered at x={triangle_avg_x:?}, expected {expected_c_x}"
    );
    let expected_title_x = rect.left() + 15.0;
    assert!(
        (title_x.expect("title painted") - expected_title_x).abs() < 0.05,
        "title painted at x={title_x:?}, expected {expected_title_x}"
    );
    let expected_status_x = rect.right() - 2.0;
    assert!(
        (status_right_x.expect("status painted") - expected_status_x).abs() < 0.05,
        "status right edge at x={status_right_x:?}, expected {expected_status_x}"
    );
}

/// `band_chip_counted_width`'s prediction is `name.x + GAP + tally.x + 26.0`, recomputed
/// here from two independent layout measurements using the same tokens the source uses.
#[test]
fn band_chip_counted_width_matches_hand_measured_name_and_tally_plus_padding() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let _ = ctx.run(raw_input(300.0, 100.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let name = Token::Control.layout_no_wrap(ui.painter(), "SATA", Color32::WHITE);
            let tally = Token::Metadata.layout_no_wrap(ui.painter(), "12", Color32::WHITE);
            let expected = name.size().x + BAND_CHIP_COUNT_GAP + tally.size().x + 26.0;
            let actual =
                band_chip_counted_width(ui, "SATA", crate::components::labels::Count("12"));
            assert!(
                (actual - expected).abs() < 0.01,
                "band_chip_counted_width={actual}, expected {expected}"
            );
        });
    });
}

/// `band_chip_named` delegates to `choice_pill_impl` with a rounding of `H/2.0`. A whole-body
/// `-> false` replacement paints nothing at all; a wrong operator on `H/2.0` paints the wrong
/// corner radius. Both are visible on the painted capsule rect.
#[test]
fn band_chip_named_paints_a_capsule_rounded_by_half_the_band_height() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let output = ctx.run(raw_input(300.0, 100.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let _ = band_chip_named(
                ui,
                "Completed",
                crate::components::labels::A11y("Show completed tasks"),
                false,
            );
        });
    });
    const H: f32 = crate::components::controls::BAND_CONTROL_H;
    let capsule_rects: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|cs| match &cs.shape {
            egui::epaint::Shape::Rect(r) if (r.rect.height() - H).abs() < 0.01 => Some(r.clone()),
            _ => None,
        })
        .collect();
    assert!(
        !capsule_rects.is_empty(),
        "band_chip_named must paint a capsule exactly H pt tall"
    );
    for r in &capsule_rects {
        assert_eq!(
            r.corner_radius.nw, 15,
            "a band capsule must round by exactly H/2.0 == 15, got {:?}",
            r.corner_radius
        );
    }
}

/// `band_chip_counted`'s allocated width (`text_w + 26.0`), corner radius (`H/2.0`), and both
/// text x-positions (`rect.center().x - text_w/2.0`, and that plus `name.x + GAP`) are all
/// recomputed here from the actually-painted galley sizes.
#[test]
fn band_chip_counted_geometry_matches_hand_computed_text_layout() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let output = ctx.run(raw_input(400.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let _ = band_chip_counted(ui, "SATA", crate::components::labels::Count("12"), false);
        });
    });

    let mut name_size = None;
    let mut tally_size = None;
    let mut name_pos_x = None;
    let mut tally_pos_x = None;
    let mut rects = Vec::new();
    for cs in &output.shapes {
        match &cs.shape {
            egui::epaint::Shape::Rect(r) => rects.push(r.clone()),
            egui::epaint::Shape::Text(t) => match t.galley.text() {
                "SATA" => {
                    name_size = Some(t.galley.size());
                    name_pos_x = Some(t.pos.x);
                }
                "12" => {
                    tally_size = Some(t.galley.size());
                    tally_pos_x = Some(t.pos.x);
                }
                _ => {}
            },
            _ => {}
        }
    }
    let name_size = name_size.expect("name painted");
    let tally_size = tally_size.expect("tally painted");
    let name_pos_x = name_pos_x.expect("name painted");
    let tally_pos_x = tally_pos_x.expect("tally painted");

    const H: f32 = crate::components::controls::BAND_CONTROL_H;
    let text_w = name_size.x + BAND_CHIP_COUNT_GAP + tally_size.x;
    let expected_width = text_w + 26.0;

    let matching_rects: Vec<_> = rects
        .iter()
        .filter(|r| {
            (r.rect.width() - expected_width).abs() < 0.05 && (r.rect.height() - H).abs() < 0.01
        })
        .collect();
    assert_eq!(
        matching_rects.len(),
        2,
        "fill and border must both be (text_w + 26.0) wide by H tall: painted widths {:?}",
        rects.iter().map(|r| r.rect.size()).collect::<Vec<_>>()
    );
    for r in &matching_rects {
        assert_eq!(
            r.corner_radius.nw, 15,
            "corner radius must be H/2.0 == 15, got {:?}",
            r.corner_radius
        );
    }

    let rect = matching_rects[0].rect;
    let expected_left = rect.center().x - text_w / 2.0;
    assert!(
        (name_pos_x - expected_left).abs() < 0.05,
        "name painted at x={name_pos_x}, expected {expected_left}"
    );
    let expected_tally_x = expected_left + name_size.x + BAND_CHIP_COUNT_GAP;
    assert!(
        (tally_pos_x - expected_tally_x).abs() < 0.05,
        "tally painted at x={tally_pos_x}, expected {expected_tally_x}"
    );
}

// The panel/fold/gated-control half lives beside this file so both stay short; declared here
// rather than from `kit.rs` so its module path (`kit::tests::kit_panel_tests`) says where it
// belongs. Same siting convention as `sync_tests` -> `sync_coverage_tests`.
#[path = "panels.rs"]
mod kit_panel_tests;

// The pill/meter family (`kit_pills.rs`, itself `include!`-spliced into this module) lives
// beside this file for the same reason `kit_panel_tests` does.
#[path = "pills.rs"]
mod kit_pills_tests;

// The nav-row/gate/dialog-footer/band-rule family (`kit_navigation_controls.rs`, itself
// `include!`-spliced into this module) lives beside this file for the same reason
// `kit_panel_tests` does.
#[path = "navigation.rs"]
mod kit_navigation_controls_tests;

// --- the two-column fact row --------------------------------------------------------------
//
// Seven sites in one campaign, three repos, every one the same shape: a second `ui.label`
// handed unbounded width inside `ui.horizontal`. Two apps wrote a local helper, the third
// copied a sibling's. The witnesses below are the contrast, not smoke: the same arbitrary
// string through the kit's row stays inside the panel, and through a bare `ui.horizontal`
// does not.

/// A value an app READS rather than authors, at the length the real ones came in at: a mount
/// path from World's `photo` field and Settings' Storage rows, the class that ran 230 pt past
/// World's panel edge.
const RUNAWAY: &str =
    "/mnt/fast980/projects/src/rasat/scratch/captures/2026-09-16-doga-icin-cal-take-11.png";

/// The panel these rows are judged against: World's own inspector, the narrowest real one in
/// the family, so a row that fits here fits every wider panel.
const PANEL: Vec2 = Vec2::new(248.0, 400.0);

/// What one frame of `row` painted inside a `PANEL`-wide panel: the union of everything
/// drawn, and the row's OWN rect.
///
/// `ctx.used_rect()` is filtered to no accesskit role and no widget kind, which is why both
/// apps that hand-rolled this row drove their witnesses on it: a runaway label is a geometry
/// fact before it is an accessibility one. It is also clamped to the panel VERTICALLY — the
/// `CentralPanel` fills the screen, so `used_rect().height()` is the screen's height no
/// matter what the row did, and a height assertion on it passes vacuously. The row's own
/// rect is the second return for exactly that reason.
fn panel_row(mut row: impl FnMut(&mut egui::Ui) -> egui::Response) -> (Rect, Rect) {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let seen = std::cell::Cell::new(Rect::NOTHING);
    let mut used = Rect::NOTHING;
    for _ in 0..2 {
        let _ = ctx.run(raw_input(PANEL.x, PANEL.y), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| seen.set(row(ui).rect));
        });
        used = ctx.used_rect();
    }
    (used, seen.get())
}

/// **The contrast.** The same arbitrary string in the same panel, laid out two ways. Through
/// `label_value_row` it stays inside the panel; through the bare `ui.horizontal` every one of
/// the seven sites was written as, it runs past the edge — and by a distance nobody would
/// call a rounding error.
#[test]
fn a_runaway_value_stays_in_the_panel_through_the_row_and_runs_without_it() {
    let (bare, bare_row) = panel_row(|ui| {
        ui.horizontal(|ui| {
            ui.label("photo");
            ui.label(RUNAWAY);
        })
        .response
    });
    assert!(
        bare.right() > PANEL.x + 50.0 && bare_row.right() > PANEL.x + 50.0,
        "the shape under test must really run past the panel, or the row below proves \
         nothing — it painted to {:.1} pt and laid out to {:.1} in a {:.1} pt panel",
        bare.right(),
        bare_row.right(),
        PANEL.x
    );

    let (used, row) = panel_row(|ui| label_value_row(ui, "photo", RUNAWAY));
    assert!(
        used.right() <= PANEL.x + 0.5 && row.right() <= PANEL.x + 0.5,
        "the kit's row must keep the same string inside the same panel — it painted to \
         {:.1} pt and laid out to {:.1} of {:.1}",
        used.right(),
        row.right(),
        PANEL.x
    );
    // And it wrapped rather than clipped: the whole value is still on the surface, which is
    // the promise `Overflow::Wrap` makes.
    assert!(
        row.height() > 40.0,
        "an 86-character value wrapped into a 165 pt column takes several lines; {:.1} pt is \
         one or two, so something clipped instead of wrapping",
        row.height()
    );
}

/// The LABEL column is bounded too, which is the half Settings' first fix missed: a long
/// label with a short value pushed the value off the screen instead, and the sweep found it
/// a round later.
#[test]
fn a_runaway_label_is_bounded_the_same_way_the_value_is() {
    let (used, row) = panel_row(|ui| label_value_row(ui, RUNAWAY, "hand"));
    assert!(
        used.right() <= PANEL.x + 0.5 && row.right() <= PANEL.x + 0.5,
        "both columns are bounded or neither is: the label painted to {:.1} pt and laid out \
         to {:.1} of {:.1}",
        used.right(),
        row.right(),
        PANEL.x
    );
}

/// `Overflow::Cut` keeps the row ONE line, which is the whole reason a list wants it: an
/// equal row height is what makes a column of paths scannable. The wrapping default on the
/// same string is taller, and that difference is the test — a `Cut` that quietly wrapped
/// would pass any assertion about staying inside the panel.
#[test]
fn a_cut_row_keeps_its_height_where_a_wrapped_one_grows() {
    let (used, cut) =
        panel_row(|ui| label_value_row_at(ui, Token::Body, "path", RUNAWAY, Overflow::Cut));
    let (_, wrapped) =
        panel_row(|ui| label_value_row_at(ui, Token::Body, "path", RUNAWAY, Overflow::Wrap));
    assert!(
        used.right() <= PANEL.x + 0.5 && cut.right() <= PANEL.x + 0.5,
        "a cut row stays in the panel: painted to {:.1} pt, laid out to {:.1} of {:.1}",
        used.right(),
        cut.right(),
        PANEL.x
    );
    assert!(
        cut.height() < wrapped.height(),
        "a cut row is shorter than the wrapped one, or the cut did not happen: {:.1} vs {:.1}",
        cut.height(),
        wrapped.height()
    );
    assert!(
        cut.height() < 30.0,
        "and it is ONE line: {:.1} pt",
        cut.height()
    );
}

/// The split is derived, not typed: the label column is a third of the row at every width,
/// so the row survives a panel that narrows instead of holding a number chosen for one.
#[test]
fn the_label_column_is_a_third_of_the_row_at_any_width() {
    assert!((LABEL_SHARE - 1.0 / 3.0).abs() < f32::EPSILON);
    let mut widths = Vec::new();
    for panel in [200.0_f32, 400.0, 900.0] {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let seen = std::cell::Cell::new(Rect::NOTHING);
        for _ in 0..2 {
            let _ = ctx.run(raw_input(panel, 200.0), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    // A label long enough to fill its whole column, so the painted rect
                    // reports the column's width rather than the label's.
                    seen.set(
                        label_value_row_at(ui, Token::Body, RUNAWAY, "hand", Overflow::Cut).rect,
                    );
                });
            });
        }
        widths.push((panel, seen.get().width()));
    }
    for window in widths.windows(2) {
        assert!(
            window[1].1 > window[0].1,
            "a wider panel must give the row more to split: {:?} then {:?}",
            window[0],
            window[1]
        );
    }
    // A third, measured: the label column's own share of the widest row, within the point a
    // glyph boundary costs.
    let (panel, row) = widths[2];
    assert!(
        (row - panel * LABEL_SHARE).abs() < 6.0,
        "a cut label fills exactly its column, so a row of label + short value is about a \
         third of {panel:.0} pt plus the value: got {row:.1}"
    );
}

/// WCAG 2.2 SC 2.4.7 Focus Visible: `band_chip`'s selected-state chrome (`choice_pill_impl`)
/// and its counted sibling `band_chip_counted` must not stand in for the shared kit focus
/// ring. The Text app's a11y sweep (`d811ff1..afce85d`, `src/a11y_sweep_tests.rs`) found the
/// close-guard card's Save/Discard/Cancel — all `band_chip`/`choice_pill_impl` under the
/// hood — painting zero focus pixels on a real Tab-focused frame; `band_chip_counted` shared
/// the identical omission in the same file. Both now call `focus_ring`/`focus_ring_at`.
#[cfg(feature = "accesskit")]
fn key_event(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// Drive real keyboard Tab through a row of `band_chip` + `band_chip_counted`, returning the
/// settled AccessKit tree and painted shapes after each stop. No response is fabricated: the
/// only way to reach either state is the ordinary egui focus advance one real Tab press makes.
#[cfg(feature = "accesskit")]
fn tab_through_band_chip_row() -> [(egui::accesskit::TreeUpdate, Vec<egui::epaint::ClippedShape>); 2]
{
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::design::typography::install_fonts(&ctx);
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 160.0));
    let run = |events: Vec<egui::Event>| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        let _ = band_chip(ui, "Completed", true);
                        let _ = band_chip_counted(
                            ui,
                            "SATA",
                            crate::components::labels::Count("3"),
                            false,
                        );
                    });
                });
            },
        )
    };
    let _ = run(Vec::new());
    let chip = run(vec![key_event(egui::Key::Tab, egui::Modifiers::NONE)]);
    let counted = run(vec![key_event(egui::Key::Tab, egui::Modifiers::NONE)]);
    [chip, counted].map(|output| {
        let tree = output
            .platform_output
            .accesskit_update
            .expect("a real Tab-focused frame produces an AccessKit tree");
        (tree, output.shapes)
    })
}

#[cfg(feature = "accesskit")]
#[test]
fn band_chip_and_counted_chip_paint_the_shared_focus_ring_when_tab_reached() {
    use crate::testing::accessibility::{assert_wcag_2_4_7, ExpectedFocus};
    use egui::accesskit::Role;

    let [(chip_tree, chip_shapes), (counted_tree, counted_shapes)] = tab_through_band_chip_row();
    assert_wcag_2_4_7(
        &chip_tree,
        ExpectedFocus::new("Completed", Role::Button),
        &chip_shapes,
        "band_chip · selected · Tab-focused",
    );
    assert_wcag_2_4_7(
        &counted_tree,
        ExpectedFocus::new("SATA 3", Role::Button),
        &counted_shapes,
        "band_chip_counted · unselected · Tab-focused",
    );
}

/// Red witness: the SAME real Tab-focused `band_chip` frame above, with its painted shapes
/// withheld rather than a fabricated tree — the removed-ring case the sweep actually found,
/// proving `assert_wcag_2_4_7` is not vacuously green against this widget.
#[cfg(feature = "accesskit")]
#[test]
#[should_panic(expected = "WCAG 2.2 SC 2.4.7")]
fn band_chip_without_its_painted_shapes_fails_the_focus_visible_contract() {
    use crate::testing::accessibility::{assert_wcag_2_4_7, ExpectedFocus};
    use egui::accesskit::Role;

    let [(chip_tree, _), _] = tab_through_band_chip_row();
    assert_wcag_2_4_7(
        &chip_tree,
        ExpectedFocus::new("Completed", Role::Button),
        &[],
        "band_chip · shapes withheld (red witness)",
    );
}

/// A text field or search field in a row leaves the next widget after its capsule. Its
/// editor lane ends inside the capsule, and the cursor used to stop there, so a button
/// placed beside a field overlapped the field's right end.
#[test]
fn fields_in_a_row_advance_past_their_capsule() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let gaps = std::cell::RefCell::new(Vec::new());
    let _ = ctx.run(raw_input(600.0, 100.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                let spacing = ui.spacing().item_spacing.x;
                let mut text = "value".to_string();
                let field = crate::components::controls::text_field(
                    ui,
                    &mut text,
                    160.0,
                    crate::components::labels::A11y("Name"),
                    crate::components::labels::Placeholder("Name"),
                );
                gaps.borrow_mut()
                    .push(ui.next_widget_position().x - field.rect.right() - spacing);
                let search = crate::components::controls::search_field(
                    ui,
                    &mut text,
                    160.0,
                    crate::components::labels::A11y("Search"),
                    crate::components::labels::ClearLabel("Clear"),
                    crate::components::labels::Placeholder("Search"),
                );
                gaps.borrow_mut()
                    .push(ui.next_widget_position().x - search.rect.right() - spacing);
            });
        });
    });
    for gap in gaps.borrow().iter() {
        assert!(
            gap.abs() < 0.5,
            "the next widget starts {gap} pt off the capsule's end plus spacing"
        );
    }
}
