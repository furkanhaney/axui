use super::*;
use egui::pos2;
use egui::vec2;
use egui::Id;
use egui::Rect;
use egui::Sense;

fn assert_controls_follow_shrunken_content(horizontal: bool, auto_shrink: bool) {
    let ctx = egui::Context::default();
    ctx.style_mut(|style| {
        style.animation_time = 0.0;
        style.spacing.scroll.floating = false;
        style.spacing.scroll.bar_width = BAR_WIDTH;
        style.spacing.scroll.bar_inner_margin = 0.0;
        style.spacing.scroll.bar_outer_margin = 0.0;
    });
    let mut viewport = Rect::NOTHING;
    let mut shapes = Vec::new();
    for frame in 0..3 {
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 600.0))),
                time: Some(f64::from(frame) / 60.0),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let area = if horizontal {
                        ScrollArea::horizontal()
                    } else {
                        ScrollArea::vertical()
                    };
                    viewport = area
                        .auto_shrink([auto_shrink, auto_shrink])
                        .show(ui, |ui| {
                            ui.allocate_exact_size(
                                if horizontal {
                                    vec2(1800.0, 160.0)
                                } else {
                                    vec2(320.0, 1800.0)
                                },
                                Sense::hover(),
                            );
                        })
                        .inner_rect;
                });
            },
        );
        shapes = output.shapes;
    }
    let controls: Vec<_> = shapes
        .iter()
        .filter_map(|shape| {
            if let egui::Shape::Rect(rect) = &shape.shape {
                let size = rect.rect.size();
                if rect.stroke.width == 1.0 && size.x <= BAR_WIDTH && size.y <= BAR_WIDTH {
                    return Some(rect.rect);
                }
            }
            None
        })
        .collect();
    assert_eq!(
        controls.len(),
        4,
        "four persistent rail controls: {controls:?}"
    );
    for rect in controls {
        let (actual, expected) = if horizontal {
            (
                rect.top(),
                if auto_shrink {
                    viewport.top() + 160.0 + 1.0
                } else {
                    viewport.bottom() + 1.0
                },
            )
        } else {
            (
                rect.left(),
                if auto_shrink {
                    viewport.left() + 320.0 + 1.0
                } else {
                    viewport.right() + 1.0
                },
            )
        };
        assert!(
            (actual - expected).abs() < 0.1,
            "control at {actual}, scrollbar starts at {expected}; viewport {viewport:?}"
        );
    }
}

#[test]
fn vertical_controls_follow_auto_shrunken_width() {
    assert_controls_follow_shrunken_content(false, true);
}

#[test]
fn horizontal_controls_follow_auto_shrunken_height() {
    assert_controls_follow_shrunken_content(true, true);
}

#[test]
fn controls_follow_full_size_viewports_when_shrink_disabled() {
    assert_controls_follow_shrunken_content(false, false);
    assert_controls_follow_shrunken_content(true, false);
}

#[test]
fn full_width_rows_keep_controls_on_the_clipped_rail() {
    let ctx = egui::Context::default();
    ctx.style_mut(|style| {
        style.animation_time = 0.0;
        style.spacing.scroll.floating = false;
        style.spacing.scroll.bar_width = BAR_WIDTH;
        style.spacing.scroll.bar_inner_margin = 0.0;
        style.spacing.scroll.bar_outer_margin = 0.0;
    });
    let mut frame_shapes = Vec::new();
    let mut edge = 0.0;
    let mut offset = 0.0;
    for frame in 0..6 {
        frame_shapes = ctx
            .run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(420.0, 600.0))),
                    time: Some(f64::from(frame) / 60.0),
                    events: if frame >= 3 {
                        let pos = pos2(edge - 10.0, 582.0);
                        let mut events = vec![egui::Event::PointerMoved(pos)];
                        if frame >= 4 {
                            events.push(egui::Event::PointerButton {
                                pos,
                                button: egui::PointerButton::Primary,
                                pressed: frame == 4,
                                modifiers: egui::Modifiers::NONE,
                            });
                        }
                        events
                    } else {
                        Vec::new()
                    },
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let width = ui.available_width();
                        edge = ui.clip_rect().right();
                        offset = ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for _ in 0..15 {
                                    ui.allocate_exact_size(vec2(width, 80.0), Sense::click());
                                }
                            })
                            .state
                            .offset
                            .y;
                    });
                },
            )
            .shapes;
    }
    let controls: Vec<_> = frame_shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Rect(rect)
                if rect.stroke.width == 1.0 && rect.rect.height() == BAR_WIDTH =>
            {
                Some(rect.rect)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        controls.len(),
        4,
        "full-width rows must not hide rail controls"
    );
    assert!(controls
        .iter()
        .all(|rect| (rect.right() - edge).abs() < 0.1));
    assert!(
        offset > 500.0,
        "jump-to-bottom must work above full-width row hits"
    );
}

#[test]
fn scroll_thumb_and_track_use_palette_without_restyling_content() {
    crate::design::palette::set_current_theme(2);
    let ctx = egui::Context::default();
    ctx.style_mut(|style| {
        style.animation_time = 0.0;
        style.spacing.scroll.floating = false;
        style.spacing.scroll.bar_width = BAR_WIDTH;
        style.spacing.scroll.bar_inner_margin = 0.0;
        style.spacing.scroll.bar_outer_margin = 0.0;
    });
    let original = ctx.style().visuals.widgets.inactive.bg_fill;
    let mut frame_shapes = Vec::new();
    for frame in 0..3 {
        frame_shapes = ctx
            .run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(420.0, 600.0))),
                    time: Some(f64::from(frame) / 60.0),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                assert_eq!(ui.visuals().widgets.inactive.bg_fill, original);
                                ui.allocate_exact_size(vec2(200.0, 1800.0), Sense::hover());
                            });
                        assert_eq!(ui.visuals().widgets.inactive.bg_fill, original);
                    });
                },
            )
            .shapes;
    }
    let fills: Vec<_> = frame_shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Rect(rect)
                if rect.rect.width() == BAR_WIDTH && rect.rect.height() > BAR_WIDTH =>
            {
                Some(rect.fill)
            }
            _ => None,
        })
        .collect();
    let palette = crate::design::palette::current();
    assert_eq!(fills, vec![palette.panel, palette.fg_faint]);
    crate::design::palette::set_current_theme(0);
}

#[test]
fn end_control_click_survives_moving_rail_on_both_axes() {
    for horizontal in [false, true] {
        let ctx = egui::Context::default();
        let mut offset = 0.0;
        let pointer = pos2(190.0, 190.0);
        for frame in 0..3 {
            let events = match frame {
                1 => vec![
                    egui::Event::PointerMoved(pointer),
                    egui::Event::PointerButton {
                        pos: pointer,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                2 => vec![egui::Event::PointerButton {
                    pos: pointer,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                _ => vec![],
            };
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(300.0, 300.0))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let movement = if frame == 2 { 1.5 } else { 0.0 };
                        let rail = if horizontal {
                            Rect::from_min_max(
                                pos2(20.0, 180.0 - movement),
                                pos2(200.0, 200.0 - movement),
                            )
                        } else {
                            Rect::from_min_max(
                                pos2(180.0 - movement, 20.0),
                                pos2(200.0 - movement, 200.0),
                            )
                        };
                        let area_id = Id::new("moving-scroll-area");
                        if horizontal {
                            horizontal_controls(ui, area_id, rail, &mut offset, 800.0);
                        } else {
                            vertical_controls(ui, area_id, rail, &mut offset, 800.0);
                        }
                    });
                },
            );
        }
        assert_eq!(offset, 800.0, "horizontal={horizontal}");
    }
}

#[cfg(feature = "accesskit")]
#[test]
fn scroll_targets_have_names_and_keyboard_and_accesskit_change_the_real_offset() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let draw = |events| {
        let mut state = None;
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0))),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let out = ScrollArea::vertical().animated(false).show(ui, |ui| {
                        ui.allocate_exact_size(vec2(200.0, 1500.0), Sense::hover());
                    });
                    state = Some((out.id, out.state.offset.y));
                });
            },
        );
        (output, state.unwrap())
    };
    for _ in 0..3 {
        let _ = draw(Vec::new());
    }
    let (output, (id, before)) = draw(Vec::new());
    let tree = output.platform_output.accesskit_update.unwrap();
    let faults = crate::testing::accessibility::wcag_4_1_2_faults(&tree);
    assert!(faults.is_empty(), "scroll accessibility: {faults:#?}");
    let (node_id, node) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some("Vertical scrollbar"))
        .expect("named actual egui scrollbar");
    assert_eq!(node.role(), egui::accesskit::Role::ScrollBar);
    assert!(node.max_numeric_value().unwrap() > 1000.0);
    assert!(node.supports_action(egui::accesskit::Action::SetValue));
    let mut broken = tree.clone();
    let (_, broken_scrollbar) = broken
        .nodes
        .iter_mut()
        .find(|(id, _)| id == node_id)
        .unwrap();
    broken_scrollbar.clear_max_numeric_value();
    broken_scrollbar.remove_action(egui::accesskit::Action::SetValue);
    let faults = crate::testing::accessibility::wcag_4_1_2_faults(&broken);
    assert!(faults.iter().any(|f| f.contains("numeric range")));
    assert!(faults.iter().any(|f| f.contains("SetValue")));

    ctx.memory_mut(|m| m.request_focus(id.with(1_usize)));
    let (_, (_, after)) = draw(vec![egui::Event::Key {
        key: egui::Key::ArrowDown,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]);
    assert!(after > before, "keyboard must move actual content");
    let (_, (_, after)) = draw(vec![egui::Event::AccessKitActionRequest(
        egui::accesskit::ActionRequest {
            target: *node_id,
            action: egui::accesskit::Action::SetValue,
            data: Some(egui::accesskit::ActionData::NumericValue(700.0)),
        },
    )]);
    assert_eq!(after, 700.0, "assistive action must move actual content");
}
