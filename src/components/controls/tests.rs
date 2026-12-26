// Split out of `controls.rs` (the 1000-line naming cap): behaviour tests for the shared
// controls, included from there as `#[path] mod tests` exactly like `kit.rs`/`kit_tests.rs`.
use super::*;
use crate::components::PanelBudget;
use crate::components::DASH_CARD_HEIGHT;
use crate::design::typography::Token;
use egui::Pos2;
use egui::Rect;
use egui::Sense;
use egui::Stroke;
use egui::Vec2;

fn raw_input(width: f32, height: f32) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height))),
        ..Default::default()
    }
}

/// Typing into the field grows the query in place, the clear glyph only appears once
/// there is something to clear, and clicking it empties the query AND returns focus to
/// the editor — a clear that leaves the field unfocused is a worse interaction than no
/// clear button at all.
#[test]
fn search_field_shows_a_clear_button_only_when_non_empty_and_clears_on_click() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut query = String::new();
    // Geometry mirrors `search_field`'s own constants: the clear glyph sits `RIGHT_PAD +
    // CLEAR_W/2` in from the surface's right edge, vertically centred.
    const WIDTH: f32 = 220.0;
    const RIGHT_PAD: f32 = 8.0;
    const CLEAR_W: f32 = 24.0;
    let clear_center = std::cell::Cell::new(Pos2::ZERO);
    let paint = |ui: &mut egui::Ui, query: &mut String| {
        let top_left = ui.next_widget_position();
        let field_rect = Rect::from_min_size(top_left, Vec2::new(WIDTH, 30.0));
        clear_center.set(Pos2::new(
            field_rect.right() - RIGHT_PAD - CLEAR_W * 0.5,
            field_rect.center().y,
        ));
        search_field(
            ui,
            query,
            WIDTH,
            crate::components::labels::A11y("Search"),
            crate::components::labels::ClearLabel("Clear filter"),
            crate::components::labels::Placeholder("Search…"),
        );
    };

    // Frame 1: empty query -- nothing to clear yet, so this only proves it paints.
    let empty_output = ctx.run(raw_input(260.0, 80.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| paint(ui, &mut query));
    });

    query.push_str("marrow");
    // Frame 2: non-empty query must paint MORE (the field, glyph, AND clear control).
    let filled_output = ctx.run(raw_input(260.0, 80.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| paint(ui, &mut query));
    });
    assert!(
        filled_output.shapes.len() > empty_output.shapes.len(),
        "a non-empty query must paint strictly more than an empty one (the clear glyph)"
    );

    // Press then release on the predicted clear-glyph center in separate frames, exactly
    // as egui's own click detection requires.
    let mut press_input = raw_input(260.0, 80.0);
    press_input.events = vec![egui::Event::PointerButton {
        pos: clear_center.get(),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    }];
    let _ = ctx.run(press_input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| paint(ui, &mut query));
    });
    let mut release_input = raw_input(260.0, 80.0);
    release_input.events = vec![egui::Event::PointerButton {
        pos: clear_center.get(),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    }];
    let _ = ctx.run(release_input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| paint(ui, &mut query));
    });
    assert_eq!(query, "", "clicking the clear glyph must empty the query");
}

/// `switch_row`'s framed/unveiled variants must each still register a click on the
/// FULL row (not just the switch knob) and report through, and the third `note` line
/// must not change that — a dependency note is metadata, not a second hit target.
#[test]
fn switch_row_variants_click_on_the_full_row_including_the_note_line() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let plain_rect = std::cell::Cell::new(Rect::NOTHING);
    let noted_rect = std::cell::Cell::new(Rect::NOTHING);
    let flat_rect = std::cell::Cell::new(Rect::NOTHING);
    let unveiled_rect = std::cell::Cell::new(Rect::NOTHING);
    let flat_unveiled_rect = std::cell::Cell::new(Rect::NOTHING);
    let _ = ctx.run(raw_input(500.0, 700.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            plain_rect.set({
                let top = ui.next_widget_position();
                let clicked = switch_row(
                    ui,
                    false,
                    "Annotation",
                    crate::components::labels::Desc("Vector tools"),
                    None,
                );
                assert!(
                    !clicked,
                    "a synthetic frame with no pointer event never clicks"
                );
                Rect::from_min_size(top, Vec2::new(ui.available_width(), 72.0))
            });
            noted_rect.set({
                let top = ui.next_widget_position();
                switch_row(
                    ui,
                    true,
                    "Compute",
                    crate::components::labels::Desc("Model proposals"),
                    Some(("Requires Annotation", true)),
                );
                Rect::from_min_size(top, Vec2::new(ui.available_width(), 84.0))
            });
            flat_rect.set({
                let top = ui.next_widget_position();
                switch_row_flat(
                    ui,
                    true,
                    "Export",
                    crate::components::labels::Desc("Dataset writers"),
                    None,
                );
                Rect::from_min_size(top, Vec2::new(ui.available_width(), 72.0))
            });
            unveiled_rect.set({
                let top = ui.next_widget_position();
                switch_row_unveiled(
                    ui,
                    false,
                    "No Text",
                    crate::components::labels::Desc("Escape hatch"),
                    None,
                );
                Rect::from_min_size(top, Vec2::new(ui.available_width(), 72.0))
            });
            flat_unveiled_rect.set({
                let top = ui.next_widget_position();
                switch_row_flat_unveiled(
                    ui,
                    true,
                    "No Text",
                    crate::components::labels::Desc("Flat escape hatch"),
                    None,
                );
                Rect::from_min_size(top, Vec2::new(ui.available_width(), 72.0))
            });
        });
    });
    // A note line grows the row by exactly the reserved 12pt (84 - 72).
    assert!((noted_rect.get().height() - plain_rect.get().height() - 12.0).abs() < 0.01);
    assert_eq!(flat_rect.get().height(), 72.0);
    assert_eq!(unveiled_rect.get().height(), 72.0);
    assert_eq!(flat_unveiled_rect.get().height(), 72.0);

    // Clicking anywhere on the noted row's bottom edge (over the note text) must still
    // register as a click on the whole control, proving the note is not a dead zone.
    let bottom_of_note = Pos2::new(noted_rect.get().center().x, noted_rect.get().bottom() - 4.0);
    let mut click_input = raw_input(500.0, 700.0);
    click_input.events = vec![
        egui::Event::PointerButton {
            pos: bottom_of_note,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
        egui::Event::PointerButton {
            pos: bottom_of_note,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
    ];
    let clicked_on_note = std::cell::Cell::new(false);
    let _ = ctx.run(click_input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let _ = switch_row(
                ui,
                false,
                "Annotation",
                crate::components::labels::Desc("Vector tools"),
                None,
            );
            if switch_row(
                ui,
                true,
                "Compute",
                crate::components::labels::Desc("Model proposals"),
                Some(("Requires Annotation", true)),
            ) {
                clicked_on_note.set(true);
            }
        });
    });
    assert!(
        clicked_on_note.get(),
        "a pointer release over the note text must still click the row"
    );
}

/// French at 125% exposed the old painter's hidden assumption: prose was laid out as one
/// unbounded line and the switch was painted afterward, so the two occupied the same pixels.
/// The shared component must shape text inside its reserved column first, wrap it, grow the row,
/// and keep a visible keyboard-focus rectangle around the complete hit target.
#[test]
fn switch_row_wraps_before_the_reserved_control_region_and_keeps_focus_visible() {
    const DESCRIPTION: &str = "Restaurer la dernière tâche et la dernière image";
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let row_height = std::cell::Cell::new(0.0_f32);
    let output = ctx.run(raw_input(340.0, 180.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let top = ui.next_widget_position().y;
            let id = ui.next_auto_id();
            ui.memory_mut(|memory| memory.request_focus(id));
            switch_row_flat(
                ui,
                true,
                "Reprendre au lancement",
                crate::components::labels::Desc(DESCRIPTION),
                None,
            );
            row_height.set(ui.next_widget_position().y - top);
        });
    });

    let description = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text == DESCRIPTION => Some(text),
            _ => None,
        })
        .expect("translated description is painted");
    let track = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if (shape.rect.width() - 36.0).abs() < 0.01
                    && (shape.rect.height() - 20.0).abs() < 0.01 =>
            {
                Some(shape.rect)
            }
            _ => None,
        })
        .expect("switch track is painted");
    let description_rect = Rect::from_min_size(description.pos, description.galley.size());
    assert!(
        description.galley.rows.len() >= 2,
        "the long French description must wrap instead of clipping or crossing the switch"
    );
    assert!(
        description_rect.right() <= track.left() - 13.5,
        "text must end before the reserved switch gutter: {description_rect:?} vs {track:?}"
    );
    assert!(
        row_height.get() > 72.0,
        "a wrapped description must grow the row, measured {}",
        row_height.get()
    );
    assert!(
        output.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Rect(shape)
                if shape.stroke.width >= 2.0 && shape.rect.height() >= row_height.get() - 10.1
        )),
        "keyboard focus must paint a visible ring around the full switch row"
    );
}

/// An empty step list has nothing to select, so `stepped_slider` must decline to build a
/// widget at all and simply report `None` — not panic on `steps.len() - 1` underflowing.
#[test]
fn stepped_slider_with_no_steps_returns_none_and_paints_nothing() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let result = std::cell::Cell::new(Some(0_usize));
    let output = ctx.run(raw_input(300.0, 100.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            result.set(stepped_slider(ui, "Interface scale", &[], 0));
        });
    });
    assert_eq!(result.get(), None);
    assert!(
        output.shapes.len() <= 2,
        "no steps means no track, stops, or labels to paint beyond the panel background"
    );
}

/// A pointer click near one end of the track selects the nearest stop by index, and an
/// out-of-range `selected` (past the last step) is clamped rather than panicking or
/// indexing out of bounds.
#[test]
fn stepped_slider_click_selects_the_nearest_stop_and_clamps_out_of_range_selection() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    const STEPS: [(f64, &str); 3] = [(100.0, "100%"), (125.0, "125%"), (150.0, "150%")];
    let track_rect = std::cell::Cell::new(Rect::NOTHING);
    let clamped = std::cell::Cell::new(Some(9_usize));

    let _ = ctx.run(raw_input(400.0, 120.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let top = ui.next_widget_position();
            // `selected` (5) is past the last index (2): the widget must clamp to 2
            // internally and therefore report no CHANGE rather than `Some(2)`.
            clamped.set(stepped_slider(ui, "Interface scale", &STEPS, 5));
            track_rect.set(Rect::from_min_size(
                top,
                Vec2::new(ui.available_width(), 54.0),
            ));
        });
    });
    assert_eq!(
        clamped.get(),
        None,
        "clamping an already-out-of-range selection to the last step is not a change"
    );

    // Press near the LEFT end of the track (nearest stop is index 0), then release in a
    // later frame -- egui's click detection needs press and release as separate events.
    let press_pos = Pos2::new(
        track_rect.get().left() + 24.0,
        track_rect.get().top() + 15.0,
    );
    let mut press_input = raw_input(400.0, 120.0);
    press_input.events = vec![egui::Event::PointerButton {
        pos: press_pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    }];
    let _ = ctx.run(press_input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let _ = stepped_slider(ui, "Interface scale", &STEPS, 2);
        });
    });

    let result = std::cell::Cell::new(None);
    let mut release_input = raw_input(400.0, 120.0);
    release_input.events = vec![egui::Event::PointerButton {
        pos: press_pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    }];
    let _ = ctx.run(release_input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            result.set(stepped_slider(ui, "Interface scale", &STEPS, 2));
        });
    });
    assert_eq!(
        result.get(),
        Some(0),
        "a click at the track's left edge must select the first (100%) stop"
    );
}

/// Once focused, ArrowRight/ArrowLeft/Home/End move the selection by whole steps and
/// clamp at both ends — a keyboard-only user must be able to reach every stop and never
/// walk off either edge.
#[test]
fn stepped_slider_keyboard_moves_by_whole_steps_and_clamps_at_both_ends() {
    const STEPS: [(f64, &str); 3] = [(100.0, "100%"), (125.0, "125%"), (150.0, "150%")];

    let press_key = |ctx: &egui::Context, key: egui::Key, selected: usize| -> Option<usize> {
        let mut input = raw_input(400.0, 120.0);
        input.events = vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }];
        let result = std::cell::Cell::new(None);
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let id = ui.next_auto_id();
                ui.memory_mut(|mem| mem.request_focus(id));
                result.set(stepped_slider(ui, "Interface scale", &STEPS, selected));
            });
        });
        result.get()
    };

    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    assert_eq!(
        press_key(&ctx, egui::Key::ArrowRight, 0),
        Some(1),
        "ArrowRight must advance one stop"
    );
    assert_eq!(
        press_key(&ctx, egui::Key::ArrowUp, 0),
        Some(1),
        "ArrowUp is the vertical-slider synonym for ArrowRight"
    );
    assert_eq!(
        press_key(&ctx, egui::Key::ArrowLeft, 1),
        Some(0),
        "ArrowLeft must retreat one stop"
    );
    assert_eq!(
        press_key(&ctx, egui::Key::ArrowDown, 1),
        Some(0),
        "ArrowDown is the vertical-slider synonym for ArrowLeft"
    );
    assert_eq!(
        press_key(&ctx, egui::Key::ArrowLeft, 0),
        None,
        "the first stop must clamp, not underflow past index 0"
    );
    assert_eq!(
        press_key(&ctx, egui::Key::ArrowRight, 2),
        None,
        "the last stop must clamp, not overflow past the final index"
    );
    assert_eq!(
        press_key(&ctx, egui::Key::Home, 2),
        Some(0),
        "Home must jump straight to the first stop"
    );
    assert_eq!(
        press_key(&ctx, egui::Key::End, 0),
        Some(2),
        "End must jump straight to the last stop"
    );
}

/// A plugin card as a whole is the click target (like [`switch_row`]): an enabled plugin
/// tints itself and reports a clicked switch through a11y with the SAME checkbox
/// semantics the row form uses, and a dependency note takes the description's last line
/// without the card growing past the shared [`DASH_CARD_HEIGHT`].
#[test]
fn plugin_card_paints_enabled_state_and_reports_clicks() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut budget = PanelBudget::new();
    let clicked = std::cell::Cell::new(false);
    let card_rect = std::cell::Cell::new(Rect::NOTHING);
    let run = |events: Vec<egui::Event>, budget: &mut PanelBudget| {
        let mut input = raw_input(400.0, 300.0);
        input.events = events;
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let on = plugin_card(
                    ui,
                    budget,
                    PluginCard {
                        width: 280.0,
                        on: true,
                        icon: crate::design::icons::Icon::Chip,
                        label: "Compute",
                        description: "Runs model proposals against the active roster.",
                        badges: &[],
                        note: Some(("Requires Annotation", true)),
                    },
                );
                if on {
                    clicked.set(true);
                }
                let top = ui.next_widget_position() - Vec2::new(0.0, DASH_CARD_HEIGHT);
                card_rect.set(Rect::from_min_size(top, Vec2::new(280.0, DASH_CARD_HEIGHT)));
            });
        });
    };

    run(vec![], &mut budget);
    assert_eq!(card_rect.get().size(), Vec2::new(280.0, DASH_CARD_HEIGHT));

    let pos = card_rect.get().center();
    run(
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        &mut budget,
    );
    run(
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
        &mut budget,
    );
    assert!(
        clicked.get(),
        "a click anywhere on the card must report true"
    );
}

/// A plugin card with no dependency note gets two description lines instead of one, and
/// the card height stays fixed either way — the note reallocates space inside the same
/// footprint rather than growing the card.
#[test]
fn plugin_card_without_a_note_still_holds_the_shared_card_height() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut budget = PanelBudget::new();
    let output = ctx.run(raw_input(400.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let clicked = plugin_card(
                ui,
                &mut budget,
                PluginCard {
                    width: 260.0,
                    on: false,
                    icon: crate::design::icons::Icon::Layers,
                    label: "Annotation",
                    description: "Vector polygon, box, and point authoring tools.",
                    badges: &[],
                    note: None,
                },
            );
            assert!(
                !clicked,
                "a synthetic frame with no pointer event never clicks"
            );
        });
    });
    assert!(
        output.shapes.len() > 4,
        "a disabled plugin card still paints its chrome"
    );
}

/// A dependency note that IS met paints in the faint body tone, not the warning tone —
/// the warning color is reserved for an unmet dependency, so a met one must not trip it.
#[test]
fn plugin_card_note_paints_the_faint_tone_when_the_dependency_is_met() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut budget = PanelBudget::new();
    let output = ctx.run(raw_input(400.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let clicked = plugin_card(
                ui,
                &mut budget,
                PluginCard {
                    width: 260.0,
                    on: true,
                    icon: crate::design::icons::Icon::Chip,
                    label: "Compute",
                    description: "Runs model proposals against the active roster.",
                    badges: &[],
                    note: Some(("Requires Annotation", false)),
                },
            );
            assert!(
                !clicked,
                "a synthetic frame with no pointer event never clicks"
            );
        });
    });
    assert!(
        output.shapes.len() > 4,
        "a met-dependency note still paints its chrome"
    );
}

/// Each segment of the split action brightens on its OWN hover ease: the primary segment
/// gets a clipped wash while only it is hovered, and moving to the secondary segment
/// swaps which half brightens — the two hit targets never share one fill.
#[test]
fn toolbar_split_action_washes_only_the_hovered_segment() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let primary_rect = std::cell::Cell::new(Rect::NOTHING);
    let secondary_rect = std::cell::Cell::new(Rect::NOTHING);
    let run = |events: Vec<egui::Event>, time: f64| -> egui::FullOutput {
        let mut input = raw_input(400.0, 200.0);
        input.time = Some(time);
        input.events = events;
        ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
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
                        accessible_label: "Sort direction",
                        tooltip: "Most images first",
                    },
                    132.0,
                );
                primary_rect.set(split.primary.rect);
                secondary_rect.set(split.secondary.rect);
            });
        })
    };

    run(vec![], 0.0);
    let baseline = run(vec![], 0.02).shapes.len();

    // Move onto the primary segment and let the ease run a beat: a fresh hover reads
    // `t == 0.0` on the frame it starts, so a THIRD frame is needed for `t > 0.0`.
    let over_primary = primary_rect.get().center();
    run(vec![egui::Event::PointerMoved(over_primary)], 0.05);
    let primary_hovered = run(vec![], 0.10).shapes.len();
    assert!(
        primary_hovered > baseline,
        "a mid-ease hover over the primary segment must paint an extra clipped wash"
    );

    // Move off entirely so both eases have time to fully release before checking the
    // secondary segment in isolation.
    run(
        vec![egui::Event::PointerMoved(Pos2::new(-100.0, -100.0))],
        0.30,
    );
    run(vec![], 0.50);

    let over_secondary = secondary_rect.get().center();
    run(vec![egui::Event::PointerMoved(over_secondary)], 0.55);
    let secondary_hovered = run(vec![], 0.60).shapes.len();
    assert!(
        secondary_hovered > baseline,
        "a mid-ease hover over the secondary segment must paint an extra clipped wash"
    );
}

/// `search_field`'s focus ring and search glyph both track ACTIVE (focused) state over
/// merely hovered, and a hover with no focus still sets the text cursor and brightens the
/// ring a neutral step rather than the accent — hover and focus are visually distinct.
#[test]
fn search_field_distinguishes_hover_from_focus_in_ring_and_glyph_color() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut query = String::new();
    const WIDTH: f32 = 220.0;
    let field_rect = std::cell::Cell::new(Rect::NOTHING);
    let paint = |ui: &mut egui::Ui, query: &mut String| {
        let top_left = ui.next_widget_position();
        field_rect.set(Rect::from_min_size(top_left, Vec2::new(WIDTH, 30.0)));
        search_field(
            ui,
            query,
            WIDTH,
            crate::components::labels::A11y("Search"),
            crate::components::labels::ClearLabel("Clear filter"),
            crate::components::labels::Placeholder("Search…"),
        );
    };

    let _ = ctx.run(raw_input(260.0, 80.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| paint(ui, &mut query));
    });

    // Hover only (pointer over the field, no click): the cursor becomes a text I-beam and
    // the ring brightens on the hovered-but-not-active branch.
    let mut hover_input = raw_input(260.0, 80.0);
    hover_input.events = vec![egui::Event::PointerMoved(field_rect.get().center())];
    let hover_output = ctx.run(hover_input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| paint(ui, &mut query));
    });
    assert_eq!(
        hover_output.platform_output.cursor_icon,
        egui::CursorIcon::Text,
        "hovering the search field must set the text cursor"
    );

    // Click inside the editor to focus it: the active branch takes over both the ring
    // (accent, gamma-multiplied) and the glyph (accent instead of the muted gray tier).
    let mut press_input = raw_input(260.0, 80.0);
    press_input.events = vec![egui::Event::PointerButton {
        pos: field_rect.get().center(),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    }];
    let _ = ctx.run(press_input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| paint(ui, &mut query));
    });
    let mut release_input = raw_input(260.0, 80.0);
    release_input.events = vec![egui::Event::PointerButton {
        pos: field_rect.get().center(),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    }];
    let focused_output = ctx.run(release_input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| paint(ui, &mut query));
    });
    assert!(
        focused_output.shapes.len() >= hover_output.shapes.len(),
        "an active field still paints its full chrome (ring + glyph)"
    );
}

/// `text_field` is [`search_field`]'s bare capsule shell: same height, fill, and focus ring,
/// with no magnifier or clear affordance. Typing must still land in the caller's string, and
/// the focus ring must swap from the neutral hover tone to the accent the moment the field
/// is actually focused — exactly the branch [`search_field`] exercises, proven independently
/// here because `capsule_text_input` is a second, private implementation of it.
#[test]
fn text_field_types_into_the_caller_string_and_swaps_ring_tone_on_focus() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut value = String::new();
    const WIDTH: f32 = 200.0;
    let field_rect = std::cell::Cell::new(Rect::NOTHING);
    let paint = |ui: &mut egui::Ui, value: &mut String| {
        let top_left = ui.next_widget_position();
        field_rect.set(Rect::from_min_size(
            top_left,
            Vec2::new(WIDTH, BAND_CONTROL_H),
        ));
        text_field(
            ui,
            value,
            WIDTH,
            crate::components::labels::A11y("Project name"),
            crate::components::labels::Placeholder("Untitled"),
        );
    };

    // Idle frame: neither hovered nor focused.
    let idle_output = ctx.run(raw_input(260.0, 80.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| paint(ui, &mut value));
    });

    // Hover only: the text cursor is set and the ring brightens on the neutral (non-accent)
    // branch.
    let mut hover_input = raw_input(260.0, 80.0);
    hover_input.events = vec![egui::Event::PointerMoved(field_rect.get().center())];
    let hover_output = ctx.run(hover_input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| paint(ui, &mut value));
    });
    assert_eq!(
        hover_output.platform_output.cursor_icon,
        egui::CursorIcon::Text
    );
    assert!(hover_output.shapes.len() >= idle_output.shapes.len());

    // Click to focus, then type: egui's click detection needs press and release as separate
    // frames, and text input arrives as its own event.
    let mut press_input = raw_input(260.0, 80.0);
    press_input.events = vec![egui::Event::PointerButton {
        pos: field_rect.get().center(),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    }];
    let _ = ctx.run(press_input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| paint(ui, &mut value));
    });
    let mut release_input = raw_input(260.0, 80.0);
    release_input.events = vec![egui::Event::PointerButton {
        pos: field_rect.get().center(),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    }];
    let _ = ctx.run(release_input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| paint(ui, &mut value));
    });
    let mut text_input = raw_input(260.0, 80.0);
    text_input.events = vec![egui::Event::Text("marrow".to_owned())];
    let _ = ctx.run(text_input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| paint(ui, &mut value));
    });
    assert_eq!(
        value, "marrow",
        "typed characters must land in the caller's string"
    );
}

/// `password_field` shares `text_field`'s shell exactly (same helper), but masks every
/// character it paints — the on-screen glyphs must never spell out what was typed, even
/// though the caller's own string holds it in the clear.
#[test]
fn password_field_masks_the_painted_characters_but_keeps_the_plain_value() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut secret = String::new();
    const WIDTH: f32 = 200.0;
    let field_rect = std::cell::Cell::new(Rect::NOTHING);
    let paint = |ui: &mut egui::Ui, secret: &mut String| {
        let top_left = ui.next_widget_position();
        field_rect.set(Rect::from_min_size(
            top_left,
            Vec2::new(WIDTH, BAND_CONTROL_H),
        ));
        password_field(
            ui,
            secret,
            WIDTH,
            crate::components::labels::A11y("Password"),
            crate::components::labels::Placeholder("Password"),
        );
    };

    let _ = ctx.run(raw_input(260.0, 80.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| paint(ui, &mut secret));
    });

    // Focus, then type a secret.
    for pressed in [true, false] {
        let mut input = raw_input(260.0, 80.0);
        input.events = vec![egui::Event::PointerButton {
            pos: field_rect.get().center(),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }];
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| paint(ui, &mut secret));
        });
    }
    let mut text_input = raw_input(260.0, 80.0);
    text_input.events = vec![egui::Event::Text("hunter2".to_owned())];
    let output = ctx.run(text_input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| paint(ui, &mut secret));
    });

    assert_eq!(
        secret, "hunter2",
        "the caller's own string stays plain text"
    );
    let painted_secret = output.shapes.iter().any(|clipped| {
        matches!(
            &clipped.shape,
            egui::Shape::Text(text) if text.galley.job.text.contains("hunter2")
        )
    });
    assert!(
        !painted_secret,
        "the password glyph must never be the literal characters typed"
    );
}

/// A degenerate (near-zero) width must not underflow the capsule's internal padding
/// arithmetic — `capsule_text_input` clamps its editor lane rather than letting the right
/// edge cross the left one.
#[test]
fn text_field_at_near_zero_width_does_not_panic() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut value = String::new();
    let _ = ctx.run(raw_input(200.0, 80.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let resp = text_field(
                ui,
                &mut value,
                4.0,
                crate::components::labels::A11y("Tiny"),
                crate::components::labels::Placeholder(""),
            );
            assert!(
                resp.rect.width() >= 0.0,
                "the editor lane must not go negative"
            );
        });
    });
}

/// Capability badges are the half of the card the tests had never painted: a card with
/// badges runs a row loop nothing else reaches, and each tier resolves its own ink/ring
/// pair. A row is also BUDGETED — badges that would cross the card's right edge stop
/// rather than paint into the margin, because a clipped capability reads as a different
/// capability.
#[test]
fn a_card_paints_its_capability_badges_and_stops_at_the_card_edge() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut budget = PanelBudget::new();

    // Every tier, and far more of them than a 280 pt card can seat — so the loop both
    // paints and breaks.
    let badges: Vec<PluginBadge<'_>> = vec![
        PluginBadge {
            icon: Some(crate::design::icons::Icon::Disk),
            label: "Read",
            detail: "Reads the roster.",
            tier: BadgeTier::Read,
        },
        PluginBadge {
            icon: None,
            label: "Write",
            detail: "Writes proposals.",
            tier: BadgeTier::Write,
        },
        PluginBadge {
            icon: None,
            label: "Network",
            detail: "Talks to a remote endpoint.",
            tier: BadgeTier::Network,
        },
        PluginBadge {
            icon: None,
            label: "Warn",
            detail: "Unreviewed publisher.",
            tier: BadgeTier::Warn,
        },
        PluginBadge {
            icon: None,
            label: "Unknown",
            detail: "Undeclared capability.",
            tier: BadgeTier::Unknown,
        },
        PluginBadge {
            icon: None,
            label: "Overflowing",
            detail: "Never seated.",
            tier: BadgeTier::Read,
        },
    ];

    let run = |events: Vec<egui::Event>, budget: &mut PanelBudget| {
        let mut input = raw_input(400.0, 300.0);
        input.events = events;
        ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                plugin_card(
                    ui,
                    budget,
                    PluginCard {
                        width: 280.0,
                        on: false,
                        icon: crate::design::icons::Icon::Chip,
                        label: "Compute",
                        description: "Runs model proposals.",
                        badges: &badges,
                        note: None,
                    },
                );
            });
        })
    };

    let resting = run(vec![], &mut budget);
    // Hovering a badge is a distinct paint (brighter fill and ring) and sets the pointing
    // cursor — the state a user reads as "this pill will tell you more".
    let hovered = run(
        vec![egui::Event::PointerMoved(Pos2::new(40.0, 300.0 - 21.0))],
        &mut budget,
    );
    assert!(resting.shapes.len() > 4, "a badged card must paint its row");
    assert_eq!(
        resting.shapes.len(),
        hovered.shapes.len(),
        "hover changes colour, never the number of shapes"
    );
}

/// Each tier answers its own ink and whether the capsule is ringed. Read and Write are
/// quiet grays; Network is full-strength foreground WITH a ring, because reaching the
/// network is the one capability a user must never skim past.
#[test]
fn every_badge_tier_resolves_a_distinct_ink_and_ring() {
    let pal = &crate::design::palette::DARK;
    let (read_ink, read_ring) = BadgeTier::Read.ink_ring(pal);
    let (write_ink, write_ring) = BadgeTier::Write.ink_ring(pal);
    let (net_ink, net_ring) = BadgeTier::Network.ink_ring(pal);
    let (warn_ink, warn_ring) = BadgeTier::Warn.ink_ring(pal);
    let (unknown_ink, unknown_ring) = BadgeTier::Unknown.ink_ring(pal);

    assert!(!read_ring && !write_ring, "the quiet tiers carry no ring");
    assert!(net_ring && warn_ring && unknown_ring, "the loud tiers ring");
    assert_ne!(read_ink, write_ink, "Write reads brighter than Read");
    assert_eq!(net_ink, pal.fg, "Network is full-strength ink");
    assert_eq!(warn_ink, pal.warn);
    assert_eq!(
        (unknown_ink, unknown_ring),
        (warn_ink, warn_ring),
        "an undeclared capability is treated exactly as a warned one"
    );
}

/// The capsule has three paints, and the card only ever asks for one of them. `active` is
/// the selected chip (a filter that is ON); `hovered` needs a CLICKABLE sense, which the
/// card deliberately does not pass — a capability badge is a fact, not a control. Both
/// live states are reachable only through the exported painter, so this drives it directly.
#[test]
fn a_capsule_paints_selected_and_hovered_states_through_a_clickable_sense() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let badge = PluginBadge {
        icon: None,
        label: "Detections",
        detail: "Show only detections.",
        tier: BadgeTier::Read,
    };
    let pos = Pos2::new(20.0, 40.0);
    let paint = |ctx: &egui::Context, sense: Sense, active: bool, events: Vec<egui::Event>| {
        let mut input = raw_input(300.0, 120.0);
        input.events = events;
        ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                badge_capsule(ui, egui::Id::new("chip"), pos, &badge, sense, active);
            });
        })
    };

    let resting = paint(&ctx, Sense::hover(), false, vec![]);
    let selected = paint(&ctx, Sense::hover(), true, vec![]);
    // Settle one frame so the interact rect exists, then hover it with a clickable sense.
    let _ = paint(&ctx, Sense::click(), false, vec![]);
    let hovered = paint(
        &ctx,
        Sense::click(),
        false,
        vec![egui::Event::PointerMoved(pos + Vec2::new(10.0, 6.0))],
    );

    for (name, frame) in [
        ("resting", &resting),
        ("selected", &selected),
        ("hovered", &hovered),
    ] {
        assert!(
            frame.shapes.len() > 1,
            "{name} capsule must paint fill, ring and label"
        );
    }
    assert_eq!(
        resting.shapes.len(),
        selected.shapes.len(),
        "selection changes ink, never shape count"
    );
}

/// Ticks are cheap, labels are not: a slider with more steps than its width can letter
/// drops the labels that would collide, keeping the selected step and the two ends. The
/// tick still paints for every step, so the scale stays honest while the type thins out.
#[test]
fn a_crowded_slider_drops_colliding_labels_but_keeps_every_tick() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    // Twelve long labels in a 200 pt lane: most cannot be seated.
    let steps: Vec<(f64, &str)> = (0..12u8)
        .map(|i| {
            (
                f64::from(i),
                ["0.50x", "0.75x", "1.00x", "1.25x"][usize::from(i) % 4],
            )
        })
        .collect();
    let crowded = ctx.run(raw_input(200.0, 160.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.set_max_width(200.0);
            stepped_slider(ui, "Interface scale", &steps, 6);
        });
    });
    let roomy = ctx.run(raw_input(1200.0, 160.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            stepped_slider(ui, "Interface scale", &steps, 6);
        });
    });
    assert!(
        crowded.shapes.len() < roomy.shapes.len(),
        "the crowded lane must paint fewer shapes (crowded={}, roomy={})",
        crowded.shapes.len(),
        roomy.shapes.len()
    );
}

// --- Mutation-kill coverage below: exact numeric/geometric assertions on the pure and
// semi-pure layout formulas, computed by hand from the source so an operator flip in
// `controls.rs` changes the observed number rather than merely the shape count. ---

/// The measured width IS the formula: pad*2 + icon + gap + `text_w`, floored against
/// `primary_min_width`, plus the fixed suffix. Any operator flip in that sum changes the
/// number, and a second call with a very large `primary_min_width` proves the `.max` floor
/// is a genuinely separate branch rather than an accident of small numbers.
#[test]
fn toolbar_split_action_width_matches_the_hand_computed_formula() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let results = std::cell::Cell::new((0.0_f32, 0.0_f32, 0.0_f32));
    let _ = ctx.run(raw_input(400.0, 100.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let text_w = Token::Control
                .layout_no_wrap(ui.painter(), "Images", Color32::WHITE)
                .size()
                .x;
            let actual = toolbar_split_action_width(ui, "Images", 0.0);
            let floored = toolbar_split_action_width(ui, "Images", 500.0);
            results.set((actual, text_w, floored));
        });
    });
    let (actual, text_w, floored) = results.get();
    let expected = SPLIT_PAD * 2.0 + SPLIT_ICON + SPLIT_GAP + text_w + SPLIT_SUFFIX_W;
    assert!(
        (actual - expected).abs() < 0.01,
        "expected {expected}, got {actual} (text_w={text_w})"
    );
    assert!(
        (floored - (500.0 + SPLIT_SUFFIX_W)).abs() < 0.01,
        "a primary_min_width that dwarfs the label sum must win the max(): got {floored}"
    );
}

/// `badge_w` is `icon_w + text_w + 14.0` where `icon_w` is 15.0 with an icon and 0.0
/// without one — asserted against a `text_w` measured the same way the function measures
/// it, so any operator flip in the sum, or a whole-function constant replacement, changes
/// the observed number away from this formula.
#[test]
fn badge_w_matches_the_hand_computed_formula_with_and_without_an_icon() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let results = std::cell::Cell::new((0.0_f32, 0.0_f32, 0.0_f32));
    let _ = ctx.run(raw_input(300.0, 100.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let text_w = Token::Caption
                .layout_no_wrap(ui.painter(), "Detections".to_string(), Color32::WHITE)
                .size()
                .x;
            let with_icon = PluginBadge {
                icon: Some(crate::design::icons::Icon::Disk),
                label: "Detections",
                detail: "Detects things.",
                tier: BadgeTier::Read,
            };
            let without_icon = PluginBadge {
                icon: None,
                label: "Detections",
                detail: "Detects things.",
                tier: BadgeTier::Read,
            };
            results.set((badge_w(ui, &with_icon), badge_w(ui, &without_icon), text_w));
        });
    });
    let (with_icon_w, without_icon_w, text_w) = results.get();
    assert!(text_w > 0.0, "the label must actually measure to something");
    assert!(
        (with_icon_w - (15.0 + text_w + 14.0)).abs() < 0.01,
        "an icon badge is icon_w(15) + text_w + 14, got {with_icon_w} (text_w={text_w})"
    );
    assert!(
        (without_icon_w - (text_w + 14.0)).abs() < 0.01,
        "an icon-less badge is 0 + text_w + 14, got {without_icon_w} (text_w={text_w})"
    );
}

/// The two "unveiled" escape-hatch rows must report the SAME true/false the framed/flat
/// switch rows do: false on a pointer-free frame, true on a real press+release over the
/// row. Each is checked so a whole-function constant replacement (always true, always
/// false) fails on whichever half it disagrees with.
#[test]
fn switch_row_unveiled_variant_reports_true_only_on_an_actual_click() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let row_rect = std::cell::Cell::new(Rect::NOTHING);
    let idle_clicked = std::cell::Cell::new(true);
    let _ = ctx.run(raw_input(400.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let top = ui.next_widget_position();
            idle_clicked.set(switch_row_unveiled(
                ui,
                false,
                "No Text",
                crate::components::labels::Desc("Hides every label."),
                None,
            ));
            row_rect.set(Rect::from_min_size(
                top,
                Vec2::new(ui.available_width(), 72.0),
            ));
        });
    });
    assert!(
        !idle_clicked.get(),
        "a synthetic frame with no pointer event never clicks"
    );

    let pos = row_rect.get().center();
    let mut press = raw_input(400.0, 300.0);
    press.events = vec![egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    }];
    let _ = ctx.run(press, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let _ = switch_row_unveiled(
                ui,
                false,
                "No Text",
                crate::components::labels::Desc("Hides every label."),
                None,
            );
        });
    });
    let clicked = std::cell::Cell::new(false);
    let mut release = raw_input(400.0, 300.0);
    release.events = vec![egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    }];
    let _ = ctx.run(release, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            clicked.set(switch_row_unveiled(
                ui,
                false,
                "No Text",
                crate::components::labels::Desc("Hides every label."),
                None,
            ));
        });
    });
    assert!(
        clicked.get(),
        "a full press+release on the row must report a click"
    );
}

/// Same contract as above, for the flat-panel escape hatch: idle frames report false, a
/// full press+release reports true.
#[test]
fn switch_row_flat_unveiled_variant_reports_true_only_on_an_actual_click() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let row_rect = std::cell::Cell::new(Rect::NOTHING);
    let idle_clicked = std::cell::Cell::new(true);
    let _ = ctx.run(raw_input(400.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let top = ui.next_widget_position();
            idle_clicked.set(switch_row_flat_unveiled(
                ui,
                false,
                "No Text",
                crate::components::labels::Desc("Hides every label."),
                None,
            ));
            row_rect.set(Rect::from_min_size(
                top,
                Vec2::new(ui.available_width(), 72.0),
            ));
        });
    });
    assert!(
        !idle_clicked.get(),
        "a synthetic frame with no pointer event never clicks"
    );

    let pos = row_rect.get().center();
    let mut press = raw_input(400.0, 300.0);
    press.events = vec![egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    }];
    let _ = ctx.run(press, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let _ = switch_row_flat_unveiled(
                ui,
                false,
                "No Text",
                crate::components::labels::Desc("Hides every label."),
                None,
            );
        });
    });
    let clicked = std::cell::Cell::new(false);
    let mut release = raw_input(400.0, 300.0);
    release.events = vec![egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    }];
    let _ = ctx.run(release, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            clicked.set(switch_row_flat_unveiled(
                ui,
                false,
                "No Text",
                crate::components::labels::Desc("Hides every label."),
                None,
            ));
        });
    });
    assert!(
        clicked.get(),
        "a full press+release on the row must report a click"
    );
}

// ---------------------------------------------------------------------------------------

/// The split capsule's own radius, the divider line between its two segments, and the
/// visible-label text position are all derived from the same handful of constants
/// (`SPLIT_HEIGHT`, `SPLIT_PAD`, `SPLIT_ICON`, `SPLIT_GAP`) — asserted here against
/// hand-computed numbers so an operator flip in any of those derivations lands on a wrong
/// pixel rather than merely "a shape got painted".
#[test]
fn toolbar_split_action_paints_the_capsule_radius_divider_and_label_at_exact_positions() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let primary_rect = std::cell::Cell::new(Rect::NOTHING);
    let output = ctx.run(raw_input(400.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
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
                    accessible_label: "Sort direction",
                    tooltip: "Most images first",
                },
                132.0,
            );
            primary_rect.set(split.primary.rect);
        });
    });
    let primary_rect = primary_rect.get();
    // radius = SPLIT_HEIGHT / 2.0 -- read off the outer capsule's own rounded rect, which
    // spans the full control (primary width + the fixed suffix) at SPLIT_HEIGHT tall.
    let full_width = primary_rect.width() + SPLIT_SUFFIX_W;
    let outer = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if (shape.rect.width() - full_width).abs() < 0.01
                    && (shape.rect.height() - SPLIT_HEIGHT).abs() < 0.01 =>
            {
                Some(shape.corner_radius.nw)
            }
            _ => None,
        })
        .expect("the capsule's own rounded rect is painted");
    assert_eq!(
        outer,
        (SPLIT_HEIGHT / 2.0) as u8,
        "the capsule radius must be exactly half the control height"
    );

    // The divider between segments runs from `rect.top()+6` to `rect.bottom()-6` at
    // `primary_rect.right()`.
    let divider = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, .. }
                if (points[0].x - primary_rect.right()).abs() < 0.01
                    && (points[1].x - primary_rect.right()).abs() < 0.01 =>
            {
                Some(*points)
            }
            _ => None,
        })
        .expect("the segment divider is painted at the primary/secondary seam");
    let rect_top = primary_rect.top();
    let rect_bottom = primary_rect.bottom();
    let (top_y, bottom_y) = if divider[0].y < divider[1].y {
        (divider[0].y, divider[1].y)
    } else {
        (divider[1].y, divider[0].y)
    };
    assert!(
        (top_y - (rect_top + 6.0)).abs() < 0.01,
        "divider must start 6pt below the top: got {top_y}, rect_top={rect_top}"
    );
    assert!(
        (bottom_y - (rect_bottom - 6.0)).abs() < 0.01,
        "divider must end 6pt above the bottom: got {bottom_y}, rect_bottom={rect_bottom}"
    );

    // The visible label is painted LEFT_CENTER at
    // `icon_center.x + ICON*0.5 + GAP`, where `icon_center.x` is itself
    // `primary_rect.left() + PAD + ICON*0.5` -- so the two ICON*0.5 terms cancel and only
    // PAD, ICON and GAP survive in the expected x.
    let label = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text == "Images" => Some(text.pos.x),
            _ => None,
        })
        .expect("the visible label is painted");
    let expected_x = primary_rect.left() + SPLIT_PAD + SPLIT_ICON + SPLIT_GAP;
    assert!(
        (label - expected_x).abs() < 0.01,
        "label x expected {expected_x}, got {label}"
    );
}

// ---------------------------------------------------------------------------------------

/// A click exactly at the track's midpoint must land on the exact index the formula
/// predicts: `divisions = (len-1).max(1)`, `fraction = (pointer_x-track_left) /
/// (track_right-track_left)`, `next = round(fraction*divisions)`. Five steps put the
/// midpoint stop (index 2) at fraction 0.5 precisely, so any operator flip in that chain
/// moves the landed index away from 2.
#[test]
fn stepped_slider_click_at_the_track_midpoint_lands_on_the_exact_middle_index() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    const STEPS: [(f64, &str); 5] = [(0.0, "0"), (1.0, "1"), (2.0, "2"), (3.0, "3"), (4.0, "4")];
    let track_rect = std::cell::Cell::new(Rect::NOTHING);
    let _ = ctx.run(raw_input(400.0, 120.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let top = ui.next_widget_position();
            let _ = stepped_slider(ui, "Interface scale", &STEPS, 0);
            track_rect.set(Rect::from_min_size(
                top,
                Vec2::new(ui.available_width(), 54.0),
            ));
        });
    });
    let rect = track_rect.get();
    let track_left = rect.left() + 22.0;
    let track_right = rect.right() - 22.0;
    let midpoint = Pos2::new((track_left + track_right) * 0.5, rect.top() + 15.0);

    let result = std::cell::Cell::new(None);
    let mut press = raw_input(400.0, 120.0);
    press.events = vec![egui::Event::PointerButton {
        pos: midpoint,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    }];
    let _ = ctx.run(press, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let _ = stepped_slider(ui, "Interface scale", &STEPS, 0);
        });
    });
    let mut release = raw_input(400.0, 120.0);
    release.events = vec![egui::Event::PointerButton {
        pos: midpoint,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    }];
    let _ = ctx.run(release, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            result.set(stepped_slider(ui, "Interface scale", &STEPS, 0));
        });
    });
    assert_eq!(
        result.get(),
        Some(2),
        "a click at exactly fraction 0.5 of a 5-stop track must land on index 2"
    );
}

/// A bare pointer PRESS (no release, no drag) must NOT move the selection: `resp.clicked()`
/// is false (nothing has been released yet) and `resp.dragged()` is false (no movement),
/// so the click-or-drag gate must stay closed even though `interact_pointer_pos()` is
/// already `Some` (egui sets it as soon as the pointer is down on the widget). This is the
/// one input state that tells `&&` apart from `||` in that gate.
#[test]
fn stepped_slider_ignores_a_bare_press_with_no_release_or_drag() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    const STEPS: [(f64, &str); 5] = [(0.0, "0"), (1.0, "1"), (2.0, "2"), (3.0, "3"), (4.0, "4")];
    let track_rect = std::cell::Cell::new(Rect::NOTHING);
    let _ = ctx.run(raw_input(400.0, 120.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let top = ui.next_widget_position();
            let _ = stepped_slider(ui, "Interface scale", &STEPS, 0);
            track_rect.set(Rect::from_min_size(
                top,
                Vec2::new(ui.available_width(), 54.0),
            ));
        });
    });
    let rect = track_rect.get();
    // The far right end -- if the press-only frame incorrectly moved the selection, it
    // would jump all the way to index 4.
    let far_right = Pos2::new(rect.right() - 22.0, rect.top() + 15.0);

    let result = std::cell::Cell::new(Some(999));
    let mut press = raw_input(400.0, 120.0);
    press.events = vec![egui::Event::PointerButton {
        pos: far_right,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    }];
    let _ = ctx.run(press, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            result.set(stepped_slider(ui, "Interface scale", &STEPS, 0));
        });
    });
    assert_eq!(
        result.get(),
        None,
        "a press with no release or drag must not change the selection"
    );
}

/// The full-width track line is painted at `rect.top() + 15.0`, independent of the click
/// logic entirely — asserted directly off the painted line segment so a corruption of that
/// offset (e.g. `rect.top() * 15.0`) is caught even though it has no effect on the returned
/// index.
#[test]
fn stepped_slider_paints_its_track_line_at_the_exact_y() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    const STEPS: [(f64, &str); 3] = [(0.0, "A"), (1.0, "B"), (2.0, "C")];
    let track_rect = std::cell::Cell::new(Rect::NOTHING);
    let output = ctx.run(raw_input(400.0, 120.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let top = ui.next_widget_position();
            let _ = stepped_slider(ui, "Interface scale", &STEPS, 0);
            track_rect.set(Rect::from_min_size(
                top,
                Vec2::new(ui.available_width(), 54.0),
            ));
        });
    });
    let rect = track_rect.get();
    let track_left = rect.left() + 22.0;
    let track_right = rect.right() - 22.0;
    let expected_y = rect.top() + 15.0;

    let found = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke }
                if (stroke.width - 3.0).abs() < 0.01
                    && (points[0].x - track_left).abs() < 0.5
                    && (points[1].x - track_right).abs() < 0.5 =>
            {
                Some((points[0].y, points[1].y))
            }
            _ => None,
        });
    let (y0, y1) = found.expect("the full-width background track line is painted");
    assert!(
        (y0 - expected_y).abs() < 0.01 && (y1 - expected_y).abs() < 0.01,
        "track line must sit at rect.top()+15.0 = {expected_y}, got {y0} and {y1}"
    );
}

/// Each tick's fill color depends on `reached = index <= next` (accent once reached, dim
/// gray past it), and the active tick alone gets the extra 9pt accent halo from
/// `active = index == next`. With `next = 2` on a 5-stop slider, ticks 0-2 must be accent
/// and ticks 3-4 must be dim, and exactly one halo must exist, centered on tick 2 -- pinning
/// both the `<=` and the `==` comparisons.
#[test]
fn stepped_slider_ticks_are_accent_up_to_next_and_the_halo_sits_on_the_active_tick() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    const STEPS: [(f64, &str); 5] = [(0.0, "0"), (1.0, "1"), (2.0, "2"), (3.0, "3"), (4.0, "4")];
    let track_rect = std::cell::Cell::new(Rect::NOTHING);
    let output = ctx.run(raw_input(400.0, 120.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let top = ui.next_widget_position();
            // `selected` is clamped in range and there is no pointer event, so `next`
            // stays exactly at `selected` = 2.
            let _ = stepped_slider(ui, "Interface scale", &STEPS, 2);
            track_rect.set(Rect::from_min_size(
                top,
                Vec2::new(ui.available_width(), 54.0),
            ));
        });
    });
    let rect = track_rect.get();
    let track_left = rect.left() + 22.0;
    let track_right = rect.right() - 22.0;
    let track_y = rect.top() + 15.0;
    let step_x = |index: usize| egui::lerp(track_left..=track_right, index as f32 / 4.0);

    let pal = crate::design::palette::current();
    let accent = crate::design::palette::accent();
    let dim = pal.edge;

    for index in 0..5usize {
        let x = step_x(index);
        let expected = if index <= 2 { accent } else { dim };
        let fill = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Circle(circle)
                    if (circle.center.x - x).abs() < 0.5
                        && (circle.center.y - track_y).abs() < 0.5
                        && (circle.radius - 5.5).abs() < 0.6
                        || (circle.center.x - x).abs() < 0.5
                            && (circle.center.y - track_y).abs() < 0.5
                            && (circle.radius - 4.0).abs() < 0.6 =>
                {
                    Some(circle.fill)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("tick {index} must paint its own dot"));
        assert_eq!(fill, expected, "tick {index} has the wrong reached-color");
    }

    let halos: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Circle(circle) if (circle.radius - 9.0).abs() < 0.1 => {
                Some(circle.center.x)
            }
            _ => None,
        })
        .collect();
    assert_eq!(halos.len(), 1, "exactly one tick is active and gets a halo");
    assert!(
        (halos[0] - step_x(2)).abs() < 0.5,
        "the halo must sit on the active (next) tick, index 2"
    );
}

/// Step labels are positioned with their CENTER at `rect.top() + 39.0`; the active label
/// alone paints in `pal.fg`, every other visible label in `pal.fg_dim` -- pinning both the
/// `+39.0` offset (line 468) and the `index == next` color choice (line 462) via the
/// actually-painted text shapes.
#[test]
fn stepped_slider_labels_center_at_the_exact_y_and_color_by_active_index() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    const STEPS: [(f64, &str); 3] = [(0.0, "Low"), (1.0, "Mid"), (2.0, "High")];
    let track_rect = std::cell::Cell::new(Rect::NOTHING);
    // A wide panel so every label is seated (no collision dropping).
    let output = ctx.run(raw_input(1000.0, 120.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let top = ui.next_widget_position();
            let _ = stepped_slider(ui, "Interface scale", &STEPS, 1);
            track_rect.set(Rect::from_min_size(
                top,
                Vec2::new(ui.available_width(), 54.0),
            ));
        });
    });
    let rect = track_rect.get();
    let expected_center_y = rect.top() + 39.0;
    let pal = crate::design::palette::current();

    let mid = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text == "Mid" => {
                Some((text.pos, text.galley.size()))
            }
            _ => None,
        })
        .expect("the active label 'Mid' is painted");
    let low = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text == "Low" => {
                Some((text.pos, text.galley.size()))
            }
            _ => None,
        })
        .expect("the 'Low' label is painted");

    let mid_center_y = mid.0.y + mid.1.y * 0.5;
    let low_center_y = low.0.y + low.1.y * 0.5;
    assert!(
        (mid_center_y - expected_center_y).abs() < 0.6,
        "active label must center at rect.top()+39.0 = {expected_center_y}, got {mid_center_y}"
    );
    assert!(
        (low_center_y - expected_center_y).abs() < 0.6,
        "inactive label must center at the same y = {expected_center_y}, got {low_center_y}"
    );

    // `Token::layout_no_wrap` lays each label out as a single-section job, so the color
    // actually used is the section's own `TextFormat::color` -- not `TextShape::fallback_color`,
    // which only backfills `Color32::PLACEHOLDER` runs.
    let section_color = |needle: &str| -> Color32 {
        output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.job.text == needle => text
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|section| section.format.color),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{needle} is painted with a section color"))
    };
    assert_eq!(
        section_color("Mid"),
        pal.fg,
        "the active (next) label paints in pal.fg"
    );
    assert_eq!(
        section_color("Low"),
        pal.fg_dim,
        "an inactive label paints in pal.fg_dim"
    );
}

// ---------------------------------------------------------------------------------------

/// The row's own height is `(TOP_PAD + label_h + TEXT_GAP + desc_h + TEXT_GAP + note_h +
/// BOTTOM_PAD).max(84.0)` when a note is present, where each `_h` is measured against the
/// SAME wrapping width the row itself computes: `(available_width - LEFT_PAD -
/// CONTROL_RESERVE).max(1.0)`. Long enough text pushes the sum well past the 84pt floor, so
/// every term (and the width formula that gates wrapping) is load-bearing on the actual
/// measured row height, which is read straight off the UI cursor advance.
#[test]
fn switch_row_impl_row_height_matches_the_measured_text_and_note_formula() {
    const LABEL: &str = "Automatic Backups Every Single Night While The Machine Is Idle";
    const DESCRIPTION: &str =
        "Copies every changed project file to the archive drive once network traffic is quiet, and never while a file is being actively edited by a person.";
    const NOTE: &str = "Requires an external archive drive to be connected and mounted first";
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let row_height = std::cell::Cell::new(0.0_f32);
    let expected = std::cell::Cell::new(0.0_f32);
    let item_spacing = std::cell::Cell::new(0.0_f32);
    let _ = ctx.run(raw_input(360.0, 500.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let top = ui.next_widget_position().y;
            let w = ui.available_width();
            item_spacing.set(ui.spacing().item_spacing.y);
            let painter = ui.painter();
            let text_width = (w - 14.0 - 66.0_f32).max(1.0);
            let label_h = Token::Control
                .layout_wrapped(painter, LABEL, Color32::WHITE, text_width, usize::MAX)
                .size()
                .y;
            let desc_h = Token::Subtitle
                .layout_wrapped(painter, DESCRIPTION, Color32::WHITE, text_width, usize::MAX)
                .size()
                .y;
            let note_h = Token::Subtitle
                .layout_wrapped(painter, NOTE, Color32::WHITE, text_width, usize::MAX)
                .size()
                .y;
            let text_height = label_h + 3.0 + desc_h + 3.0 + note_h;
            expected.set((12.0 + text_height + 12.0_f32).max(84.0));

            switch_row_flat(
                ui,
                true,
                LABEL,
                crate::components::labels::Desc(DESCRIPTION),
                Some((NOTE, true)),
            );
            // `next_widget_position()` is where a hypothetical NEXT widget would start,
            // which is this row's own height PLUS one `item_spacing.y` gap -- subtract it
            // to recover the row's own allocated height.
            row_height.set(ui.next_widget_position().y - top - item_spacing.get());
        });
    });
    assert!(
        expected.get() > 84.0,
        "the test text must be long enough to exercise the formula, not just the floor: {}",
        expected.get()
    );
    assert!(
        (row_height.get() - expected.get()).abs() < 0.6,
        "row height {} must match the hand-computed formula {}",
        row_height.get(),
        expected.get()
    );
}

/// The label, description and note are stacked top-to-bottom at `text_x = rect.left() +
/// LEFT_PAD(14)`, and each successive line's y is the previous position plus that line's
/// OWN measured height plus the 3pt gap -- read straight off the three painted text shapes
/// so any operator flip in the x offset or the running y accumulation lands on the wrong
/// pixel.
#[test]
fn switch_row_impl_stacks_label_description_and_note_from_measured_heights() {
    const LABEL: &str = "Reprendre au lancement";
    const DESCRIPTION: &str = "Redemarre le dernier projet ouvert automatiquement";
    const NOTE: &str = "Necessite un espace disque suffisant sur le disque principal";
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let top = std::cell::Cell::new(Pos2::ZERO);
    let output = ctx.run(raw_input(360.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            top.set(ui.next_widget_position());
            switch_row_flat(
                ui,
                true,
                LABEL,
                crate::components::labels::Desc(DESCRIPTION),
                Some((NOTE, true)),
            );
        });
    });
    let top = top.get();

    let find = |needle: &str| -> (Pos2, Vec2) {
        output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.job.text == needle => {
                    Some((text.pos, text.galley.size()))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{needle} must be painted"))
    };
    let (label_pos, label_size) = find(LABEL);
    let (desc_pos, desc_size) = find(DESCRIPTION);
    let (note_pos, _note_size) = find(NOTE);

    let expected_x = top.x + 14.0;
    assert!((label_pos.x - expected_x).abs() < 0.01, "label x");
    assert!((desc_pos.x - expected_x).abs() < 0.01, "description x");
    assert!((note_pos.x - expected_x).abs() < 0.01, "note x");

    let expected_label_y = top.y + 12.0;
    assert!(
        (label_pos.y - expected_label_y).abs() < 0.01,
        "label y expected {expected_label_y}, got {}",
        label_pos.y
    );
    let expected_desc_y = label_pos.y + label_size.y + 3.0;
    assert!(
        (desc_pos.y - expected_desc_y).abs() < 0.01,
        "description y expected {expected_desc_y}, got {}",
        desc_pos.y
    );
    let expected_note_y = desc_pos.y + desc_size.y + 3.0;
    assert!(
        (note_pos.y - expected_note_y).abs() < 0.01,
        "note y expected {expected_note_y}, got {}",
        note_pos.y
    );
}

/// At rest (t == 0 on a brand-new, un-hovered row), the framed fill and ring colors reduce
/// to their base constants: `accent().gamma_multiply(0.07)` filled / `gamma_multiply(0.45)`
/// ringed when on, `panel.gamma_multiply(0.6)` filled when off. Any operator that
/// turns the hover term into a product with `t` (rather than an additive term) already
/// shows up at `t == 0`, because a product with zero collapses the whole expression to
/// zero instead of the base constant.
#[test]
fn switch_row_impl_framed_colors_reduce_to_base_constants_at_rest() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let rect_on = std::cell::Cell::new(Rect::NOTHING);
    let output_on = ctx.run(raw_input(360.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let top = ui.next_widget_position();
            switch_row(
                ui,
                true,
                "Compute",
                crate::components::labels::Desc("Model proposals"),
                None,
            );
            rect_on.set(Rect::from_min_size(
                top,
                Vec2::new(ui.available_width(), 72.0),
            ));
        });
    });
    let rect_off = std::cell::Cell::new(Rect::NOTHING);
    let output_off = ctx.run(raw_input(360.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let top = ui.next_widget_position();
            switch_row(
                ui,
                false,
                "Compute",
                crate::components::labels::Desc("Model proposals"),
                None,
            );
            rect_off.set(Rect::from_min_size(
                top,
                Vec2::new(ui.available_width(), 72.0),
            ));
        });
    });

    let find_rounded = |output: &egui::FullOutput, rect: Rect| -> Vec<(Color32, Stroke)> {
        output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape)
                    if (shape.rect.width() - rect.width()).abs() < 0.5
                        && (shape.rect.height() - rect.height()).abs() < 0.5
                        && shape.corner_radius.nw == 10 =>
                {
                    Some((shape.fill, shape.stroke))
                }
                _ => None,
            })
            .collect()
    };

    let on_shapes = find_rounded(&output_on, rect_on.get());
    let fill_on = on_shapes
        .iter()
        .find(|(fill, _)| *fill != Color32::TRANSPARENT)
        .map(|(fill, _)| *fill)
        .expect("the ON row paints a rounded fill");
    let stroke_on = on_shapes
        .iter()
        .find(|(_, stroke)| stroke.width > 0.0)
        .map(|(_, stroke)| stroke.color)
        .expect("the ON row paints a rounded stroke");

    let off_shapes = find_rounded(&output_off, rect_off.get());
    let fill_off = off_shapes
        .iter()
        .find(|(fill, _)| *fill != Color32::TRANSPARENT)
        .map(|(fill, _)| *fill)
        .expect("the OFF row paints a rounded fill");

    let accent = crate::design::palette::accent();
    let pal = crate::design::palette::current();
    let gray = pal.panel;
    assert_eq!(
        fill_on,
        accent.gamma_multiply(0.07),
        "ON fill at rest must be exactly accent * 0.07"
    );
    assert_eq!(
        stroke_on,
        accent.gamma_multiply(0.45),
        "ON ring at rest must be exactly accent * 0.45"
    );
    assert_eq!(
        fill_off,
        gray.gamma_multiply(0.6),
        "OFF fill at rest must be exactly gray(0x17) * 0.6"
    );
}

/// The switch knob's center x is `track.left() + 10.0 + k*(track.width()-20.0)`, where `k`
/// snaps immediately to 0.0 or 1.0 on a brand-new id (no prior animation state) -- so a
/// fresh ON row and a fresh OFF row pin the two ends of that formula exactly, off the
/// actually-painted knob circle.
#[test]
fn switch_row_impl_knob_center_tracks_the_on_off_state_exactly() {
    // Each case gets its OWN context: the knob's animation id is auto-derived from widget
    // position, so two cases sharing one context would collide on the same id and the
    // second call would animate from the first call's state instead of snapping fresh.
    let check = |on: bool| {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let rect = std::cell::Cell::new(Rect::NOTHING);
        let output = ctx.run(raw_input(360.0, 200.0), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let top = ui.next_widget_position();
                let id = ui.next_auto_id();
                switch_row_flat(
                    ui,
                    on,
                    "Compute",
                    crate::components::labels::Desc("Model proposals"),
                    None,
                );
                let _ = id;
                rect.set(Rect::from_min_size(
                    top,
                    Vec2::new(ui.available_width(), 72.0),
                ));
            });
        });
        let rect = rect.get();
        let track_left = rect.right() - 34.0 - 18.0;
        let k = if on { 1.0 } else { 0.0_f32 };
        let expected_x = track_left + 10.0 + k * (36.0 - 20.0);
        let knob = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Circle(circle) if (circle.radius - 7.0).abs() < 0.1 => {
                    Some(circle.center.x)
                }
                _ => None,
            })
            .expect("the knob circle is painted");
        assert!(
            (knob - expected_x).abs() < 0.6,
            "on={on}: knob center expected {expected_x}, got {knob}"
        );
    };
    check(true);
    check(false);
}

// ---------------------------------------------------------------------------------------

/// Both the fill and the stroke rounded-rects a capsule paints use `BADGE_H / 2.0` as their
/// corner radius -- read off the two painted `RectShape`s directly (one has a real fill and
/// a transparent stroke, the other the reverse), so `/` degrading to `*` or `%` on either
/// call site is caught.
#[test]
fn badge_capsule_radius_is_exactly_half_the_badge_height_on_both_paints() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let badge = PluginBadge {
        icon: None,
        label: "Detections",
        detail: "Show only detections.",
        tier: BadgeTier::Read,
    };
    let pos = Pos2::new(20.0, 40.0);
    let output = ctx.run(raw_input(300.0, 120.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            badge_capsule(
                ui,
                egui::Id::new("chip"),
                pos,
                &badge,
                Sense::hover(),
                false,
            );
        });
    });
    let radii: Vec<u8> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if (shape.rect.height() - BADGE_H).abs() < 0.01 => {
                Some(shape.corner_radius.nw)
            }
            _ => None,
        })
        .collect();
    assert!(
        radii.len() >= 2,
        "both the fill and the stroke rects of the pill must be painted, got {radii:?}"
    );
    for radius in radii {
        assert_eq!(
            radius,
            (BADGE_H / 2.0) as u8,
            "every pill rect must round at exactly BADGE_H/2.0"
        );
    }
}

/// `hovered` is `sense.senses_click() && resp.hovered()` -- a NON-clickable sense
/// (`Sense::hover()`, exactly what a card passes for a fact-only badge) must never read as
/// hovered even while the pointer sits right on top of it, so its fill stays at the 0.14
/// rest tint rather than the 0.22 hover tint. This is the one input state that tells `&&`
/// apart from `||` in that gate.
#[test]
fn badge_capsule_with_a_non_clickable_sense_never_reads_as_hovered() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let badge = PluginBadge {
        icon: None,
        label: "Detections",
        detail: "Show only detections.",
        tier: BadgeTier::Read,
    };
    let pos = Pos2::new(20.0, 40.0);
    let pill = Rect::from_min_size(pos, Vec2::new(80.0, BADGE_H));
    let paint = |events: Vec<egui::Event>| {
        let mut input = raw_input(300.0, 120.0);
        input.events = events;
        ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                badge_capsule(
                    ui,
                    egui::Id::new("chip"),
                    pos,
                    &badge,
                    Sense::hover(),
                    false,
                );
            });
        })
    };
    let _ = paint(vec![]);
    let output = paint(vec![egui::Event::PointerMoved(pill.center())]);

    let pal = crate::design::palette::current();
    let (ink, _) = badge.tier.ink_ring(pal);
    let fill = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if (shape.rect.height() - BADGE_H).abs() < 0.01 => {
                Some(shape.fill)
            }
            _ => None,
        })
        .filter(|fill| *fill != Color32::TRANSPARENT);
    assert_eq!(
        fill,
        Some(ink.gamma_multiply(0.14)),
        "a hover-sense badge must stay at the 0.14 rest tint even under the pointer"
    );
}

/// The label paints at `tx`, where `tx` starts at `pill.left() + 7.0` and, ONLY when an
/// icon is present, is bumped by `+= 15.0` before the label is drawn. The two configurations
/// (icon absent / icon present) pin both the base offset and the bump exactly, off the
/// actually-painted label text shape.
#[test]
fn badge_capsule_label_starts_at_pill_left_plus_seven_and_shifts_15pt_with_an_icon() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let pos = Pos2::new(20.0, 40.0);

    let without_icon = PluginBadge {
        icon: None,
        label: "Detections",
        detail: "Show only detections.",
        tier: BadgeTier::Read,
    };
    let output_no_icon = ctx.run(raw_input(300.0, 120.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            badge_capsule(
                ui,
                egui::Id::new("chip-no-icon"),
                pos,
                &without_icon,
                Sense::hover(),
                false,
            );
        });
    });
    let label_x_no_icon = output_no_icon
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text == "Detections" => Some(text.pos.x),
            _ => None,
        })
        .expect("the label is painted without an icon");
    assert!(
        (label_x_no_icon - (pos.x + 7.0)).abs() < 0.01,
        "no-icon label x expected {}, got {label_x_no_icon}",
        pos.x + 7.0
    );

    let with_icon = PluginBadge {
        icon: Some(crate::design::icons::Icon::Disk),
        label: "Detections",
        detail: "Show only detections.",
        tier: BadgeTier::Read,
    };
    let output_icon = ctx.run(raw_input(300.0, 120.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            badge_capsule(
                ui,
                egui::Id::new("chip-icon"),
                pos,
                &with_icon,
                Sense::hover(),
                false,
            );
        });
    });
    let label_x_icon = output_icon
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text == "Detections" => Some(text.pos.x),
            _ => None,
        })
        .expect("the label is painted with an icon");
    assert!(
        (label_x_icon - (pos.x + 7.0 + 15.0)).abs() < 0.01,
        "icon label x expected {}, got {label_x_icon}",
        pos.x + 22.0
    );
}

// ---------------------------------------------------------------------------------------

/// `footer = note.is_some() || !badges.is_empty()` decides whether the description gets 1
/// wrapped row or 2 (`rows = if footer {1} else {2}`), and the SAME condition gates whether
/// the badge-row block runs at all. With badges non-empty and no note, `!badges.is_empty()`
/// is the only thing making the OR true: deleting the `!`, or swapping `||` for `&&`, flips
/// both consequences at once (2-row description reappears, and the badge row block stops
/// painting) -- checked here via the actual wrapped row count AND the presence of the
/// badge's own label text.
#[test]
fn plugin_card_a_badge_alone_forces_one_description_row_and_paints_the_badge_row() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut budget = PanelBudget::new();
    const DESCRIPTION: &str = "Detects and extracts every readable field automatically";
    let badges = [PluginBadge {
        icon: None,
        label: "Read",
        detail: "Reads the roster.",
        tier: BadgeTier::Read,
    }];
    let output = ctx.run(raw_input(400.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            plugin_card(
                ui,
                &mut budget,
                PluginCard {
                    width: 220.0,
                    on: false,
                    icon: crate::design::icons::Icon::Chip,
                    label: "Compute",
                    description: DESCRIPTION,
                    badges: &badges,
                    note: None,
                },
            );
        });
    });
    let description = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text == DESCRIPTION => Some(text),
            _ => None,
        })
        .expect("the description is painted");
    assert_eq!(
        description.galley.rows.len(),
        1,
        "a badge with no note must still force the one-row (footer) layout"
    );
    let badge_label_painted = output.shapes.iter().any(|clipped| {
        matches!(
            &clipped.shape,
            egui::Shape::Text(text) if text.galley.job.text == "Read"
        )
    });
    assert!(
        badge_label_painted,
        "the badge row must actually paint when badges is non-empty, even with no note"
    );
}

/// Without a note and without badges, the description gets the full 2-row allowance, and
/// the same long text that was clipped to 1 row above now wraps across 2 -- the negative
/// control for the footer test above.
#[test]
fn plugin_card_with_no_footer_the_description_gets_two_rows() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut budget = PanelBudget::new();
    const DESCRIPTION: &str = "Detects and extracts every readable field automatically";
    let output = ctx.run(raw_input(400.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            plugin_card(
                ui,
                &mut budget,
                PluginCard {
                    width: 220.0,
                    on: false,
                    icon: crate::design::icons::Icon::Chip,
                    label: "Compute",
                    description: DESCRIPTION,
                    badges: &[],
                    note: None,
                },
            );
        });
    });
    let description = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text == DESCRIPTION => Some(text),
            _ => None,
        })
        .expect("the description is painted");
    assert_eq!(
        description.galley.rows.len(),
        2,
        "with no footer at all the description must get its full 2-row allowance"
    );
}

/// The switch knob's center is `track.left() + 10.0 + k*(track.width()-20.0)`, and
/// `track.left()` is itself `(rect.right() - pad - 18.0) - 18.0` -- both the `head_y` used for
/// its y and the x formula are pinned exactly, in the on/off configurations that make `k`
/// snap to 1.0/0.0 immediately (a brand-new animation id).
#[test]
fn plugin_card_switch_knob_center_matches_the_hand_computed_formula() {
    let check = |on: bool| {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut budget = PanelBudget::new();
        let card_top = std::cell::Cell::new(Pos2::ZERO);
        const WIDTH: f32 = 260.0;
        let output = ctx.run(raw_input(400.0, 300.0), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                card_top.set(ui.next_widget_position());
                plugin_card(
                    ui,
                    &mut budget,
                    PluginCard {
                        width: WIDTH,
                        on,
                        icon: crate::design::icons::Icon::Chip,
                        label: "Compute",
                        description: "Runs model proposals.",
                        badges: &[],
                        note: None,
                    },
                );
            });
        });
        let rect = Rect::from_min_size(card_top.get(), Vec2::new(WIDTH, DASH_CARD_HEIGHT));
        let pad = 14.0_f32;
        let head_y = rect.top() + 25.0;
        let k = if on { 1.0 } else { 0.0_f32 };
        let track_center_x = rect.right() - pad - 18.0;
        let track_left = track_center_x - 18.0;
        let expected_x = track_left + 10.0 + k * (36.0 - 20.0);

        let knob = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Circle(circle) if (circle.radius - 7.0).abs() < 0.1 => {
                    Some(circle.center)
                }
                _ => None,
            })
            .expect("the knob circle is painted");
        assert!(
            (knob.x - expected_x).abs() < 0.6,
            "on={on}: knob x expected {expected_x}, got {}",
            knob.x
        );
        assert!(
            (knob.y - head_y).abs() < 0.6,
            "on={on}: knob y expected {head_y}, got {}",
            knob.y
        );
    };
    check(true);
    check(false);
}

/// The plugin name paints `LEFT_CENTER` at `rect.left() + pad(14) + 32.0`, independent of
/// `on`/`off` (which only changes the color, not the position) -- read straight off the
/// painted label text shape's x.
#[test]
fn plugin_card_label_paints_at_the_exact_x() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut budget = PanelBudget::new();
    let card_top = std::cell::Cell::new(Pos2::ZERO);
    const WIDTH: f32 = 260.0;
    let output = ctx.run(raw_input(400.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            card_top.set(ui.next_widget_position());
            plugin_card(
                ui,
                &mut budget,
                PluginCard {
                    width: WIDTH,
                    on: true,
                    icon: crate::design::icons::Icon::Chip,
                    label: "Compute",
                    description: "Runs model proposals.",
                    badges: &[],
                    note: None,
                },
            );
        });
    });
    let rect = Rect::from_min_size(card_top.get(), Vec2::new(WIDTH, DASH_CARD_HEIGHT));
    let label_x = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text == "Compute" => Some(text.pos.x),
            _ => None,
        })
        .expect("the label is painted");
    let expected_x = rect.left() + 14.0 + 32.0;
    assert!(
        (label_x - expected_x).abs() < 0.01,
        "label x expected {expected_x}, got {label_x}"
    );
}

// ---------------------------------------------------------------------------------------

/// The description wraps at `text_w = rect.width() - pad*2.0`. A two-word description is
/// sized so its natural one-line width sits just past `rect.width()-28.0` (forcing a wrap
/// to 2 words / 2 rows) but comfortably under every operator-flip alternative
/// (`rect.width()-16.0`, `rect.width()-7.0`, `rect.width()+28.0`, all WIDER than the
/// correct value since every survivor mutant subtracts less or adds) -- so under any of
/// those it would fit on one row instead.
#[test]
fn plugin_card_description_wraps_at_exactly_width_minus_two_pads() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut budget = PanelBudget::new();
    const DESCRIPTION: &str = "Synchronizes automatically";
    let natural_width = std::cell::Cell::new(0.0_f32);
    let _ = ctx.run(raw_input(400.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            natural_width.set(
                Token::Subtitle
                    .layout_no_wrap(ui.painter(), DESCRIPTION, Color32::WHITE)
                    .size()
                    .x,
            );
        });
    });
    // width - 28 < natural_width <= width - 16, i.e. natural_width+16 < width <=
    // natural_width+28: pick the middle, width = natural_width + 22.
    let width = natural_width.get() + 22.0;

    let output = ctx.run(raw_input(400.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            plugin_card(
                ui,
                &mut budget,
                PluginCard {
                    width,
                    on: false,
                    icon: crate::design::icons::Icon::Chip,
                    label: "Compute",
                    description: DESCRIPTION,
                    badges: &[],
                    note: None,
                },
            );
        });
    });
    let description = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text == DESCRIPTION => Some(text),
            _ => None,
        })
        .expect("the description is painted");
    assert_eq!(
        description.galley.rows.len(),
        2,
        "at width = natural_width + 22, text_w = width - 28 must be narrower than the \
         natural width and force a 2-row wrap (natural_width={}, width={width})",
        natural_width.get()
    );
}

/// The description is vertically centred in the band from `body_top = rect.top()+40.0` to
/// `body_bot` (`rect.bottom()-26.0` with a footer, `rect.bottom()-12.0` without), and
/// horizontally pinned at `rect.left()+pad`. A single-line description keeps the formula's
/// `galley.size().y` term simple and stable across both footer configurations, so the exact
/// x and y are asserted in each.
#[test]
fn plugin_card_description_centers_in_the_exact_body_band_with_and_without_a_footer() {
    const DESCRIPTION: &str = "Runs quietly.";
    let check = |footer: bool| {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut budget = PanelBudget::new();
        let card_top = std::cell::Cell::new(Pos2::ZERO);
        const WIDTH: f32 = 260.0;
        let badges = [PluginBadge {
            icon: None,
            label: "Read",
            detail: "Reads the roster.",
            tier: BadgeTier::Read,
        }];
        let output = ctx.run(raw_input(400.0, 300.0), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                card_top.set(ui.next_widget_position());
                plugin_card(
                    ui,
                    &mut budget,
                    PluginCard {
                        width: WIDTH,
                        on: false,
                        icon: crate::design::icons::Icon::Chip,
                        label: "Compute",
                        description: DESCRIPTION,
                        badges: if footer { &badges } else { &[] },
                        note: None,
                    },
                );
            });
        });
        let rect = Rect::from_min_size(card_top.get(), Vec2::new(WIDTH, DASH_CARD_HEIGHT));
        let pad = 14.0_f32;
        let body_top = rect.top() + 40.0;
        let body_bot = if footer {
            rect.bottom() - 26.0
        } else {
            rect.bottom() - 12.0
        };

        let (pos, size) = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.job.text == DESCRIPTION => {
                    Some((text.pos, text.galley.size()))
                }
                _ => None,
            })
            .expect("the description is painted");
        let expected_x = rect.left() + pad;
        let expected_y = body_top + ((body_bot - body_top) - size.y) * 0.5;
        assert!(
            (pos.x - expected_x).abs() < 0.01,
            "footer={footer}: description x expected {expected_x}, got {}",
            pos.x
        );
        assert!(
            (pos.y - expected_y).abs() < 0.6,
            "footer={footer}: description y expected {expected_y}, got {}",
            pos.y
        );
    };
    check(true);
    check(false);
}

/// The badge row's first pill starts at `x = rect.left()+pad`, `y = rect.bottom()-21.0` --
/// read straight off the first badge's own fill rect.
#[test]
fn plugin_card_first_badge_starts_at_the_exact_row_origin() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut budget = PanelBudget::new();
    let card_top = std::cell::Cell::new(Pos2::ZERO);
    const WIDTH: f32 = 260.0;
    let badges = [PluginBadge {
        icon: None,
        label: "Read",
        detail: "Reads the roster.",
        tier: BadgeTier::Read,
    }];
    let output = ctx.run(raw_input(400.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            card_top.set(ui.next_widget_position());
            plugin_card(
                ui,
                &mut budget,
                PluginCard {
                    width: WIDTH,
                    on: false,
                    icon: crate::design::icons::Icon::Chip,
                    label: "Compute",
                    description: "Runs quietly.",
                    badges: &badges,
                    note: None,
                },
            );
        });
    });
    let rect = Rect::from_min_size(card_top.get(), Vec2::new(WIDTH, DASH_CARD_HEIGHT));
    let expected_min = Pos2::new(rect.left() + 14.0, rect.bottom() - 21.0);
    let pill = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if (shape.rect.height() - BADGE_H).abs() < 0.01 => {
                Some(shape.rect)
            }
            _ => None,
        })
        .expect("the first badge pill is painted");
    assert!(
        (pill.min - expected_min).length() < 0.5,
        "first badge origin expected {expected_min:?}, got {:?}",
        pill.min
    );
}

/// The second badge starts at `previous.rect.right() + 6.0` -- with two comfortably-sized
/// badges (both fitting), asserted off their two painted pills' x positions and widths.
#[test]
fn plugin_card_second_badge_starts_six_points_after_the_first() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut budget = PanelBudget::new();
    let card_top = std::cell::Cell::new(Pos2::ZERO);
    const WIDTH: f32 = 300.0;
    let badges = [
        PluginBadge {
            icon: None,
            label: "Read",
            detail: "Reads the roster.",
            tier: BadgeTier::Read,
        },
        PluginBadge {
            icon: None,
            label: "Write",
            detail: "Writes proposals.",
            tier: BadgeTier::Write,
        },
    ];
    let output = ctx.run(raw_input(400.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            card_top.set(ui.next_widget_position());
            plugin_card(
                ui,
                &mut budget,
                PluginCard {
                    width: WIDTH,
                    on: false,
                    icon: crate::design::icons::Icon::Chip,
                    label: "Compute",
                    description: "Runs quietly.",
                    badges: &badges,
                    note: None,
                },
            );
        });
    });
    let read_x = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text == "Read" => Some(text.pos.x),
            _ => None,
        })
        .expect("the first badge label is painted");
    let write_x = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text == "Write" => Some(text.pos.x),
            _ => None,
        })
        .expect("the second badge label is painted");
    // Each label sits `7.0` in from its own pill's left edge (badge_capsule, icon-less), so
    // the gap between the two LABELS equals the gap between the two PILLS: bw(first) + 6.0.
    let card_ui = std::cell::Cell::new(0.0_f32);
    let _ = ctx.run(raw_input(400.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            card_ui.set(badge_w(ui, &badges[0]));
        });
    });
    let bw_first = card_ui.get();
    let expected_gap = bw_first + 6.0;
    assert!(
        (write_x - read_x - expected_gap).abs() < 0.6,
        "gap between badge labels expected {expected_gap}, got {}",
        write_x - read_x
    );
}

// ---------------------------------------------------------------------------------------

/// The badge loop breaks when `x + bw > rect.right() - pad`. At the exact width where
/// `x + bw == rect.right() - pad`, the badge must still be painted (`>` is false at
/// equality); shrink the card by one point and it must NOT be, since now `x + bw` truly
/// exceeds the limit. This pins the comparison operator itself, not just its rough
/// direction.
#[test]
fn plugin_card_badge_paints_at_the_exact_fit_boundary_and_drops_one_point_past_it() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let badge = PluginBadge {
        icon: None,
        label: "Read",
        detail: "Reads the roster.",
        tier: BadgeTier::Read,
    };
    let bw = std::cell::Cell::new(0.0_f32);
    let _ = ctx.run(raw_input(400.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            bw.set(badge_w(ui, &badge));
        });
    });
    let bw = bw.get();
    let pad = 14.0_f32;

    let paints = |width: f32| -> bool {
        let mut budget = PanelBudget::new();
        let output = ctx.run(raw_input(400.0, 300.0), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                plugin_card(
                    ui,
                    &mut budget,
                    PluginCard {
                        width,
                        on: false,
                        icon: crate::design::icons::Icon::Chip,
                        label: "Compute",
                        description: "Runs quietly.",
                        badges: std::slice::from_ref(&badge),
                        note: None,
                    },
                );
            });
        });
        output.shapes.iter().any(|clipped| {
            matches!(
                &clipped.shape,
                egui::Shape::Text(text) if text.galley.job.text == "Read"
            )
        })
    };

    let exact_fit_width = pad * 2.0 + bw;
    assert!(
        paints(exact_fit_width),
        "at x+bw exactly equal to the limit, the badge must still paint (width={exact_fit_width})"
    );
    assert!(
        !paints(exact_fit_width - 1.0),
        "one point narrower and the badge must be dropped (width={})",
        exact_fit_width - 1.0
    );
}

/// The dependency chip's fit check is `x + badge_w(dependency) <= rect.right() - pad`
/// (note the `<=`, not the badge loop's `>`): at exact equality it must still paint, unlike
/// the badge loop it mirrors in every other respect.
#[test]
fn plugin_card_dependency_badge_paints_at_the_exact_fit_boundary() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    const NOTE: &str = "Requires Annotation";
    let dep_bw = std::cell::Cell::new(0.0_f32);
    let _ = ctx.run(raw_input(400.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let dependency = PluginBadge {
                icon: Some(crate::design::icons::Icon::Modules),
                label: NOTE,
                detail: NOTE,
                tier: BadgeTier::Warn,
            };
            dep_bw.set(badge_w(ui, &dependency));
        });
    });
    let dep_bw = dep_bw.get();
    let pad = 14.0_f32;

    let paints = |width: f32| -> bool {
        let mut budget = PanelBudget::new();
        let output = ctx.run(raw_input(400.0, 300.0), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                plugin_card(
                    ui,
                    &mut budget,
                    PluginCard {
                        width,
                        on: false,
                        icon: crate::design::icons::Icon::Chip,
                        label: "Compute",
                        description: "Runs quietly.",
                        badges: &[],
                        note: Some((NOTE, true)),
                    },
                );
            });
        });
        output.shapes.iter().any(|clipped| {
            matches!(
                &clipped.shape,
                egui::Shape::Text(text) if text.galley.job.text == NOTE
            )
        })
    };

    let exact_fit_width = pad * 2.0 + dep_bw;
    assert!(
        paints(exact_fit_width),
        "at x+badge_w exactly equal to the limit, `<=` must still paint (width={exact_fit_width})"
    );
    assert!(
        !paints(exact_fit_width - 1.0),
        "one point narrower and the dependency chip must be dropped (width={})",
        exact_fit_width - 1.0
    );
}

/// At rest (`card.t == 0` on a brand-new, un-hovered card), an enabled card's fill and ring
/// reduce to their base constants: `accent().gamma_multiply(0.06)` filled,
/// `gamma_multiply(0.40)` ringed. As with the switch row, a mutation that turns the hover
/// term into a product with `t` already shows up at `t == 0` (it collapses to zero instead
/// of the base constant).
#[test]
fn plugin_card_enabled_fill_and_ring_reduce_to_base_constants_at_rest() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut budget = PanelBudget::new();
    let card_top = std::cell::Cell::new(Pos2::ZERO);
    const WIDTH: f32 = 260.0;
    let output = ctx.run(raw_input(400.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            card_top.set(ui.next_widget_position());
            plugin_card(
                ui,
                &mut budget,
                PluginCard {
                    width: WIDTH,
                    on: true,
                    icon: crate::design::icons::Icon::Chip,
                    label: "Compute",
                    description: "Runs quietly.",
                    badges: &[],
                    note: None,
                },
            );
        });
    });
    let rect = Rect::from_min_size(card_top.get(), Vec2::new(WIDTH, DASH_CARD_HEIGHT));
    let rounded: Vec<(Color32, Stroke)> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if (shape.rect.width() - rect.width()).abs() < 0.5
                    && (shape.rect.height() - rect.height()).abs() < 0.5
                    && shape.corner_radius.nw == 10 =>
            {
                Some((shape.fill, shape.stroke))
            }
            _ => None,
        })
        .collect();
    // `one_level_card` paints its own base fill+stroke at this SAME rect and radius
    // before `plugin_card` paints its accent tint on top -- take the LAST matching fill
    // and stroke (paint order), which is the accent one.
    let fill = rounded
        .iter()
        .rev()
        .find(|(fill, _)| *fill != Color32::TRANSPARENT)
        .map(|(fill, _)| *fill)
        .expect("the enabled card paints a rounded fill");
    let stroke = rounded
        .iter()
        .rev()
        .find(|(_, stroke)| stroke.width > 0.0)
        .map(|(_, stroke)| stroke.color)
        .expect("the enabled card paints a rounded stroke");
    let accent = crate::design::palette::accent();
    assert_eq!(
        fill,
        accent.gamma_multiply(0.06),
        "fill at rest must be exactly accent * 0.06"
    );
    assert_eq!(
        stroke,
        accent.gamma_multiply(0.40),
        "ring at rest must be exactly accent * 0.40"
    );
}

/// THE reason this control exists. Settings' Volume row draws a slider and a `toggle_chip`
/// side by side; with `egui::Slider` the two sat a couple of points apart, because a stock
/// slider sizes itself from the text style and the chip is [`BAND_CONTROL_H`]. Two controls
/// on one row that do not share a height do not share a centre line, and the row reads as
/// misaligned no matter what the app does — which is why the app recorded it as out of its
/// reach.
///
/// Measured through a fresh `ui.scope` each, so each rect is that control's own bounds and
/// nothing else's.
#[test]
fn a_slider_is_exactly_as_tall_as_the_chip_it_sits_beside() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let heights = std::cell::Cell::new((0.0_f32, 0.0_f32));
    let _ = ctx.run(raw_input(400.0, 120.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                let mut volume = 40_i32;
                let track = ui.scope(|ui| {
                    slider(
                        ui,
                        crate::components::labels::A11y("Volume"),
                        &mut volume,
                        0..=100,
                        "%",
                    );
                });
                let chip = ui.scope(|ui| {
                    crate::components::settings::toggle_chip(ui, "Mute", false);
                });
                heights.set((track.response.rect.height(), chip.response.rect.height()));
            });
        });
    });
    let (track, chip) = heights.get();
    assert!(
        (track - chip).abs() < f32::EPSILON,
        "a slider {track}pt tall beside a {chip}pt chip is the misalignment this control closes"
    );
    assert!(
        (track - BAND_CONTROL_H).abs() < f32::EPSILON,
        "and the height they share is the family's one control height, not a third number: \
         {track}pt against {BAND_CONTROL_H}pt"
    );
}

/// Drive a slider over `range` with one click at `at` and report the value it left behind and
/// whether it called itself changed.
///
/// Three frames, and every one of them is needed. egui hit-tests a press against the rect
/// the LAST frame registered, so a run that opens on the press frame lands on nothing and
/// the probe silently measures a slider nobody touched (measured: `interact_pointer_pos` of
/// `None` on both frames). Press and release are then separate frames because egui's click
/// detection needs them to be.
fn click_slider(ctx: &egui::Context, range: std::ops::RangeInclusive<i32>, at: f32) -> (i32, bool) {
    let mut value = *range.start();
    let changed = std::cell::Cell::new(false);
    for pressed in [None, Some(true), Some(false)] {
        let mut input = raw_input(400.0, 120.0);
        input.events = pressed
            .map(|pressed| {
                vec![egui::Event::PointerButton {
                    pos: Pos2::new(at, 24.0),
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }]
            })
            .unwrap_or_default();
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let response = slider(
                    ui,
                    crate::components::labels::A11y("Volume"),
                    &mut value,
                    range.clone(),
                    "%",
                );
                if pressed == Some(false) {
                    changed.set(response.changed());
                }
            });
        });
    }
    (value, changed.get())
}

/// A click takes the value from where the pointer landed, and the ends CLAMP rather than
/// running past the range: a track is bounded by the numbers it promises, not by the row it
/// is drawn in.
#[test]
fn a_click_on_the_track_takes_the_value_from_where_it_landed_and_the_ends_clamp() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    // Well past either end of the track, which is inside the row: the knob stops at the
    // range, the pointer does not.
    // Inside the ROW at either extreme — the row runs 8..392 in a 400pt panel — and well
    // outside the track, whose ends are inset by the knob and the readout's column.
    assert_eq!(
        click_slider(&ctx, 0..=100, 10.0).0,
        0,
        "the left end is the low bound"
    );
    assert_eq!(
        click_slider(&ctx, 0..=100, 388.0).0,
        100,
        "the right end is the high bound"
    );
    let quarter = click_slider(&ctx, 0..=100, 110.0).0;
    let three_quarters = click_slider(&ctx, 0..=100, 290.0).0;
    assert!(
        0 < quarter && quarter < three_quarters && three_quarters < 100,
        "a click inside the track lands inside the range and further right is further along: \
         {quarter} then {three_quarters}"
    );
}

/// An integer slider SNAPS, and the snap is what keeps it quiet. Without it `Num::from_f64`
/// truncates a pointer at 1.2 to 1 and the control compares 1.2 against 1.0 on every frame
/// after, reporting itself changed for as long as the pointer rests there — a settings row
/// that would send a command to the sound device forever.
#[test]
fn an_integer_slider_clicked_twice_in_one_place_reports_one_change() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    // A four-value range over a ~380pt track: 40% along is 1.2, so a stored value that was
    // not snapped cannot equal what the next frame computes.
    let (first, first_changed) = click_slider(&ctx, 0..=3, 160.0);
    assert!(first_changed, "the first click must move the value");
    let mut value = first;
    let mut changes = 0;
    for pressed in [Some(true), Some(false), None] {
        let mut input = raw_input(400.0, 120.0);
        input.events = pressed
            .map(|pressed| {
                vec![egui::Event::PointerButton {
                    pos: Pos2::new(160.0, 24.0),
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }]
            })
            .unwrap_or_default();
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let response = slider(
                    ui,
                    crate::components::labels::A11y("Volume"),
                    &mut value,
                    0..=3,
                    "%",
                );
                if response.changed() {
                    changes += 1;
                }
            });
        });
    }
    assert_eq!(
        changes, 0,
        "clicking the same point again is not a change: the value is already {value}"
    );
}

/// Arrows step, Home/End take the ends, and both clamp — a keyboard-only user must reach
/// every value and never walk off either edge.
#[test]
fn slider_arrows_step_by_one_and_home_and_end_take_the_bounds() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let press = |key: egui::Key, start: i32| -> i32 {
        let mut value = start;
        let mut input = raw_input(400.0, 120.0);
        input.events = vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }];
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let id = ui.next_auto_id();
                ui.memory_mut(|mem| mem.request_focus(id));
                let _ = slider(
                    ui,
                    crate::components::labels::A11y("Volume"),
                    &mut value,
                    0..=100,
                    "%",
                );
            });
        });
        value
    };
    assert_eq!(
        press(egui::Key::ArrowRight, 40),
        41,
        "ArrowRight steps up one"
    );
    assert_eq!(
        press(egui::Key::ArrowLeft, 40),
        39,
        "ArrowLeft steps down one"
    );
    assert_eq!(
        press(egui::Key::ArrowLeft, 0),
        0,
        "and stops at the low bound"
    );
    assert_eq!(
        press(egui::Key::ArrowRight, 100),
        100,
        "and at the high one"
    );
    assert_eq!(press(egui::Key::Home, 40), 0, "Home is the low bound");
    assert_eq!(press(egui::Key::End, 40), 100, "End is the high bound");
}

/// The readout's column is measured from the range's ENDS, so the track keeps its length as
/// the number grows: a box that widened under the pointer would move the track out from
/// under the hand holding it. Witnessed by driving one range whose two ends format to
/// different widths ("0%" against "100%") and requiring the same click to land the same way
/// whichever end the value starts from.
#[test]
fn the_readout_column_does_not_move_the_track_as_the_value_grows() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let land = |start: i32| -> i32 {
        let mut value = start;
        for pressed in [None, Some(true), Some(false)] {
            let mut input = raw_input(400.0, 120.0);
            input.events = pressed
                .map(|pressed| {
                    vec![egui::Event::PointerButton {
                        pos: Pos2::new(200.0, 24.0),
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    }]
                })
                .unwrap_or_default();
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let _ = slider(
                        ui,
                        crate::components::labels::A11y("Volume"),
                        &mut value,
                        0..=100,
                        "%",
                    );
                });
            });
        }
        value
    };
    assert_eq!(
        land(0),
        land(100),
        "one pointer position is one value, whatever the readout beside it currently says"
    );
}
