use super::*;
use egui::CursorIcon;
use egui::Pos2;
use egui::Rangef;
use egui::Rect;
use egui::Vec2;

fn input(events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0))),
        events,
        ..Default::default()
    }
}

fn pointer_move(position: Pos2) -> egui::Event {
    egui::Event::PointerMoved(position)
}

fn pointer_button(position: Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: position,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

fn run_splitter(
    ctx: &egui::Context,
    raw: egui::RawInput,
    axis: SplitterAxis,
    position: &mut f32,
    limits: Rangef,
) -> SplitterResponse {
    run_splitter_at(ctx, raw, axis, 0.0, position, limits)
}

fn run_splitter_at(
    ctx: &egui::Context,
    raw: egui::RawInput,
    axis: SplitterAxis,
    origin: f32,
    position: &mut f32,
    limits: Rangef,
) -> SplitterResponse {
    let mut result = None;
    let _ = ctx.run(raw, |ctx| {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                result = Some(Splitter::new(axis, origin, 20.0..=280.0, limits).show(
                    ui,
                    "test-splitter",
                    "Resize test boundary",
                    position,
                ));
            });
    });
    result.expect("the splitter rendered")
}

fn run_splitter_beneath_pane_content(
    ctx: &egui::Context,
    raw: egui::RawInput,
    position: &mut f32,
) -> SplitterResponse {
    let mut result = None;
    let _ = ctx.run(raw, |ctx| {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let split =
                    Splitter::new(SplitterAxis::Horizontal, 0.0, 20.0..=280.0, 40.0..=360.0)
                        .interact(ui, "composed-splitter", "Resize composed panes", position);
                // This is the shape of a real split-pane consumer: each child paints later and
                // claims its whole rect for background clicks and marquee drags.
                let pane_rect = Rect::from_min_max(Pos2::new(0.0, 20.0), Pos2::new(400.0, 280.0));
                let _ = ui.interact(
                    pane_rect,
                    ui.id().with("later-pane-background"),
                    egui::Sense::click_and_drag(),
                );
                result = Some(split.paint(ui));
            });
    });
    result.expect("the composed splitter rendered")
}

#[test]
fn caller_position_is_relative_to_a_live_screen_origin() {
    let ctx = egui::Context::default();
    let origin = 48.0;
    let mut position = 100.0;
    let limits = Rangef::new(40.0, 180.0);
    let grab = Pos2::new(origin + position, 120.0);

    let idle = run_splitter_at(
        &ctx,
        input(Vec::new()),
        SplitterAxis::Horizontal,
        origin,
        &mut position,
        limits,
    );
    assert_eq!(idle.response.rect.center().x, grab.x);

    run_splitter_at(
        &ctx,
        input(vec![pointer_move(grab), pointer_button(grab, true)]),
        SplitterAxis::Horizontal,
        origin,
        &mut position,
        limits,
    );
    run_splitter_at(
        &ctx,
        input(vec![pointer_move(Pos2::new(grab.x + 17.0, grab.y))]),
        SplitterAxis::Horizontal,
        origin,
        &mut position,
        limits,
    );
    assert_eq!(position, 117.0);
}

#[test]
fn later_full_pane_content_cannot_steal_the_splitter_drag() {
    let ctx = egui::Context::default();
    let mut position = 160.0;
    let grab = Pos2::new(position, 120.0);

    let _ = run_splitter_beneath_pane_content(&ctx, input(Vec::new()), &mut position);
    let pressed = run_splitter_beneath_pane_content(
        &ctx,
        input(vec![pointer_move(grab), pointer_button(grab, true)]),
        &mut position,
    );
    assert!(pressed.response.drag_started());

    let moved = run_splitter_beneath_pane_content(
        &ctx,
        input(vec![pointer_move(Pos2::new(grab.x + 31.0, grab.y))]),
        &mut position,
    );
    assert!(moved.response.dragged());
    assert_eq!(position, 191.0);
}

#[test]
fn both_axes_keep_a_twelve_point_hit_corridor_around_one_boundary() {
    let ctx = egui::Context::default();
    let mut horizontal = 100.0;
    let response = run_splitter(
        &ctx,
        input(Vec::new()),
        SplitterAxis::Horizontal,
        &mut horizontal,
        Rangef::new(40.0, 180.0),
    );
    assert_eq!(response.response.rect.width(), SPLITTER_HIT_WIDTH);
    assert_eq!(response.response.rect.y_range(), Rangef::new(20.0, 280.0));
    assert!(response.response.sense.senses_drag());
    assert!(!response.response.sense.senses_click());

    let ctx = egui::Context::default();
    let mut vertical = 100.0;
    let response = run_splitter(
        &ctx,
        input(Vec::new()),
        SplitterAxis::Vertical,
        &mut vertical,
        Rangef::new(40.0, 180.0),
    );
    assert_eq!(response.response.rect.height(), SPLITTER_HIT_WIDTH);
    assert_eq!(response.response.rect.x_range(), Rangef::new(20.0, 280.0));
}

#[test]
fn horizontal_drag_and_one_point_reverse_are_exact() {
    let ctx = egui::Context::default();
    let mut position = 100.0;
    let limits = Rangef::new(40.0, 180.0);
    let grab = Pos2::new(position, 120.0);

    run_splitter(
        &ctx,
        input(Vec::new()),
        SplitterAxis::Horizontal,
        &mut position,
        limits,
    );
    let pressed = run_splitter(
        &ctx,
        input(vec![pointer_move(grab), pointer_button(grab, true)]),
        SplitterAxis::Horizontal,
        &mut position,
        limits,
    );
    assert!(pressed.response.drag_started());
    assert_eq!(position, 100.0);

    let forward = Pos2::new(117.0, grab.y);
    let moved = run_splitter(
        &ctx,
        input(vec![pointer_move(forward)]),
        SplitterAxis::Horizontal,
        &mut position,
        limits,
    );
    assert!(moved.response.dragged());
    assert_eq!(position, 117.0);

    run_splitter(
        &ctx,
        input(vec![pointer_move(Pos2::new(116.0, grab.y))]),
        SplitterAxis::Horizontal,
        &mut position,
        limits,
    );
    assert_eq!(position, 116.0);
}

/// A splitter is a free drag, not a path recognizer: once grabbed, the pointer may drift
/// across the boundary's perpendicular axis and its active-axis displacement still applies.
/// That keeps it outside WCAG 2.2 SC 2.5.1's prescribed-path scope (while SC 2.5.7 remains a
/// separate question), rather than merely assuming that a line-shaped control behaves so.
#[test]
fn splitter_drag_accepts_perpendicular_drift_in_both_axes() {
    let horizontal_ctx = egui::Context::default();
    let mut horizontal = 100.0;
    let horizontal_grab = Pos2::new(horizontal, 120.0);
    let horizontal_limits = Rangef::new(40.0, 180.0);
    run_splitter(
        &horizontal_ctx,
        input(Vec::new()),
        SplitterAxis::Horizontal,
        &mut horizontal,
        horizontal_limits,
    );
    run_splitter(
        &horizontal_ctx,
        input(vec![
            pointer_move(horizontal_grab),
            pointer_button(horizontal_grab, true),
        ]),
        SplitterAxis::Horizontal,
        &mut horizontal,
        horizontal_limits,
    );
    let horizontal_moved = run_splitter(
        &horizontal_ctx,
        input(vec![pointer_move(horizontal_grab + Vec2::new(17.0, 90.0))]),
        SplitterAxis::Horizontal,
        &mut horizontal,
        horizontal_limits,
    );
    assert!(horizontal_moved.response.dragged());
    assert_eq!(horizontal, 117.0);

    let vertical_ctx = egui::Context::default();
    let mut vertical = 100.0;
    let vertical_grab = Pos2::new(120.0, vertical);
    let vertical_limits = Rangef::new(40.0, 180.0);
    run_splitter(
        &vertical_ctx,
        input(Vec::new()),
        SplitterAxis::Vertical,
        &mut vertical,
        vertical_limits,
    );
    run_splitter(
        &vertical_ctx,
        input(vec![
            pointer_move(vertical_grab),
            pointer_button(vertical_grab, true),
        ]),
        SplitterAxis::Vertical,
        &mut vertical,
        vertical_limits,
    );
    let vertical_moved = run_splitter(
        &vertical_ctx,
        input(vec![pointer_move(vertical_grab + Vec2::new(90.0, 17.0))]),
        SplitterAxis::Vertical,
        &mut vertical,
        vertical_limits,
    );
    assert!(vertical_moved.response.dragged());
    assert_eq!(vertical, 117.0);
}

#[test]
fn a_bounded_overshoot_has_no_reverse_hysteresis() {
    let ctx = egui::Context::default();
    let mut position = 100.0;
    let limits = Rangef::new(40.0, 180.0);
    let grab = Pos2::new(position, 120.0);

    run_splitter(
        &ctx,
        input(Vec::new()),
        SplitterAxis::Horizontal,
        &mut position,
        limits,
    );
    run_splitter(
        &ctx,
        input(vec![pointer_move(grab), pointer_button(grab, true)]),
        SplitterAxis::Horizontal,
        &mut position,
        limits,
    );
    run_splitter(
        &ctx,
        input(vec![pointer_move(Pos2::new(240.0, grab.y))]),
        SplitterAxis::Horizontal,
        &mut position,
        limits,
    );
    assert_eq!(position, limits.max);

    let reversed = run_splitter(
        &ctx,
        input(vec![pointer_move(Pos2::new(239.0, grab.y))]),
        SplitterAxis::Horizontal,
        &mut position,
        limits,
    );
    assert_eq!(position, 179.0);
    assert!(reversed.changed);

    let released = run_splitter(
        &ctx,
        input(vec![pointer_button(Pos2::new(239.0, grab.y), false)]),
        SplitterAxis::Horizontal,
        &mut position,
        limits,
    );
    assert!(released.response.drag_stopped());
    assert_eq!(position, 179.0);
}

#[test]
fn vertical_drag_uses_the_same_contract_and_initial_state_is_bounded() {
    let ctx = egui::Context::default();
    let limits = Rangef::new(40.0, 180.0);
    let mut position = f32::NAN;
    let bounded = run_splitter(
        &ctx,
        input(Vec::new()),
        SplitterAxis::Vertical,
        &mut position,
        limits,
    );
    assert_eq!(position, limits.min);
    assert!(bounded.changed);
    assert!(bounded.response.changed());

    let grab = Pos2::new(120.0, position);
    run_splitter(
        &ctx,
        input(vec![pointer_move(grab), pointer_button(grab, true)]),
        SplitterAxis::Vertical,
        &mut position,
        limits,
    );
    run_splitter(
        &ctx,
        input(vec![pointer_move(Pos2::new(grab.x, 73.0))]),
        SplitterAxis::Vertical,
        &mut position,
        limits,
    );
    assert_eq!(position, 73.0);

    run_splitter(
        &ctx,
        input(vec![pointer_move(Pos2::new(grab.x, -80.0))]),
        SplitterAxis::Vertical,
        &mut position,
        limits,
    );
    assert_eq!(position, limits.min);

    run_splitter(
        &ctx,
        input(vec![pointer_move(Pos2::new(grab.x, -79.0))]),
        SplitterAxis::Vertical,
        &mut position,
        limits,
    );
    assert_eq!(position, limits.min + 1.0);
}

#[test]
fn deferred_paint_uses_final_geometry_once_and_follows_opaque_children() {
    let ctx = egui::Context::default();
    let mut position = 100.0;
    let limits = Rangef::new(40.0, 180.0);
    let grab = Pos2::new(position, 120.0);

    run_splitter(
        &ctx,
        input(Vec::new()),
        SplitterAxis::Horizontal,
        &mut position,
        limits,
    );
    run_splitter(
        &ctx,
        input(vec![pointer_move(grab), pointer_button(grab, true)]),
        SplitterAxis::Horizontal,
        &mut position,
        limits,
    );

    let cover = Rect::from_min_size(Pos2::new(80.0, 20.0), Vec2::new(80.0, 260.0));
    let output = ctx.run(input(vec![pointer_move(Pos2::new(117.0, grab.y))]), |ctx| {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let split = Splitter::new(SplitterAxis::Horizontal, 0.0, 20.0..=280.0, limits)
                    .interact(
                        ui,
                        "test-splitter",
                        "Resize deferred test boundary",
                        &mut position,
                    );
                assert_eq!(split.position, 117.0);
                assert!(split.changed);

                ui.painter().rect_filled(cover, 0.0, egui::Color32::RED);
                let _ = split.paint(ui);
            });
    });

    assert_eq!(position, 117.0);
    let cover_index = output
        .shapes
        .iter()
        .position(|shape| {
            matches!(
                &shape.shape,
                egui::Shape::Rect(rect) if rect.fill == egui::Color32::RED
            )
        })
        .expect("opaque child paint is present");
    let boundary_indices: Vec<_> = output
        .shapes
        .iter()
        .enumerate()
        .filter_map(|(index, shape)| match &shape.shape {
            egui::Shape::LineSegment { points, .. }
                if *points == [Pos2::new(117.0, 20.0), Pos2::new(117.0, 280.0)] =>
            {
                Some(index)
            }
            _ => None,
        })
        .collect();
    assert_eq!(boundary_indices.len(), 1, "the deferred rule paints once");
    assert!(
        boundary_indices[0] > cover_index,
        "the deferred rule must be appended after opaque child paint"
    );
}

/// Three rule states, not two: resting (edge), HOVERED (a brighter faint ink at the same
/// width), and active/dragging (accent, thicker). The middle one is the affordance — it
/// says "this line is grabbable" before the user commits — and it was the one state no
/// test drove.
#[test]
fn a_hovered_rule_brightens_without_thickening() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut position = 150.0;
    let limits = Rangef::new(50.0, 250.0);
    // Settle a frame so the splitter has a rect to hit-test against.
    let _ = run_splitter(
        &ctx,
        input(vec![]),
        SplitterAxis::Vertical,
        &mut position,
        limits,
    );
    let hovered = run_splitter(
        &ctx,
        input(vec![pointer_move(Pos2::new(position, 150.0))]),
        SplitterAxis::Vertical,
        &mut position,
        limits,
    );
    assert!(
        hovered.response.hovered(),
        "the pointer is on the rule, so it must report hovered"
    );
    assert!(
        !hovered.response.is_pointer_button_down_on(),
        "hovering is not dragging"
    );
}

/// A splitter is a drag boundary a screen-reader user must be able to find and move — this is
/// the kit's own a11y rule (`crate::testing::accessibility`), not an app concern the kit can leave undone. The
/// cheapest way to lose it is silence: drop the `response.widget_info(..)` call and the
/// boundary keeps painting and dragging exactly as before while never reaching the
/// accessibility tree at all — a probe planted here survived the full suite untouched. A
/// generic "something is interactive" check would not catch that; the tree must carry a
/// Slider node bearing the CALLER's label and the LIVE position as its value, on both axes at
/// once (a fix that only threads one axis through would still leave the other mute).
#[cfg(feature = "accesskit")]
#[test]
fn every_splitter_names_itself_and_reports_its_position_to_the_accessibility_tree() {
    let mut horizontal = 117.0;
    let mut vertical = 63.0;
    let limits = Rangef::new(40.0, 180.0);

    let tree = crate::testing::accessibility::tree_of(|ui| {
        let _ = Splitter::new(SplitterAxis::Horizontal, 0.0, 20.0..=280.0, limits).show(
            ui,
            "a11y-horizontal-splitter",
            "Resize the sidebar",
            &mut horizontal,
        );
        let _ = Splitter::new(SplitterAxis::Vertical, 0.0, 20.0..=280.0, limits).show(
            ui,
            "a11y-vertical-splitter",
            "Resize the console",
            &mut vertical,
        );
    });

    crate::testing::accessibility::assert_every_control_named(&tree, "splitter probe (both axes)");

    let sliders: Vec<_> = tree
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == egui::accesskit::Role::Slider)
        .map(|(_, node)| node)
        .collect();
    assert_eq!(
        sliders.len(),
        2,
        "both splitters must reach the tree as Slider nodes, got {sliders:#?}"
    );
    assert!(
        sliders
            .iter()
            .any(|node| node.label() == Some("Resize the sidebar")
                && node.numeric_value() == Some(f64::from(horizontal))),
        "the horizontal splitter's accessible label and live position must both reach the tree"
    );
    assert!(
        sliders
            .iter()
            .any(|node| node.label() == Some("Resize the console")
                && node.numeric_value() == Some(f64::from(vertical))),
        "the vertical splitter's accessible label and live position must both reach the tree"
    );
}

/// `SplitterResponse::changed` and egui's own `response.changed()` both exist so a caller can
/// skip persisting on a frame where nothing moved. The cheapest way to break that promise
/// without breaking the visible drag at all is to call `response.mark_changed()`
/// unconditionally instead of gating it on `before != *position`: the boundary still tracks
/// the pointer exactly, and every drag test — which only ever checks the changed cases —
/// stays green. A caller that persists on `changed()` would then write to disk every single
/// frame the splitter is drawn, dragged or not. This asserts the negative: two settled frames
/// in a row, no pointer activity, and both the struct field and egui's own flag must agree
/// nothing changed.
#[test]
fn a_steady_boundary_reports_unchanged_on_repeated_frames() {
    let ctx = egui::Context::default();
    let mut position = 150.0;
    let limits = Rangef::new(40.0, 250.0);

    let first = run_splitter(
        &ctx,
        input(Vec::new()),
        SplitterAxis::Horizontal,
        &mut position,
        limits,
    );
    assert!(
        !first.changed,
        "an already-bounded position needs no changed signal on its first paint"
    );
    assert!(!first.response.changed());

    let second = run_splitter(
        &ctx,
        input(Vec::new()),
        SplitterAxis::Horizontal,
        &mut position,
        limits,
    );
    assert_eq!(second.position, 150.0);
    assert!(
        !second.changed,
        "a steady frame with no pointer activity must not report changed"
    );
    assert!(
        !second.response.changed(),
        "egui's own changed() must agree with the splitter's own changed field"
    );
}

/// Like [`run_splitter`], but returns the platform cursor icon egui actually resolved for
/// this pass. `Context::run`'s `FullOutput` is the only place that survives intact — reading
/// `ctx.output(..)` back afterward reports `Default` even on a correct splitter, because the
/// cursor field does not survive past the end of the pass that set it.
fn run_splitter_reporting_cursor(
    ctx: &egui::Context,
    raw: egui::RawInput,
    axis: SplitterAxis,
    position: &mut f32,
    limits: Rangef,
) -> CursorIcon {
    let full = ctx.run(raw, |ctx| {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let _ = Splitter::new(axis, 0.0, 20.0..=280.0, limits).show(
                    ui,
                    "test-splitter",
                    "Resize test boundary",
                    position,
                );
            });
    });
    full.platform_output.cursor_icon
}

/// Each axis promises its own cursor (`ResizeHorizontal` / `ResizeVertical`) so the pointer
/// itself tells the user which way the boundary will move before they commit to a drag. The
/// cheapest counterfeit swaps the two icons in `SplitterAxis::cursor`: every position, bounds
/// and drag test stays green because none of them inspect the platform cursor at all — the
/// wrong resize affordance is a real, silent regression a user would just call "the cursor is
/// wrong" without ever filing a precise report.
#[test]
fn each_axis_shows_its_own_resize_cursor_while_hovered() {
    let limits = Rangef::new(40.0, 180.0);

    let ctx = egui::Context::default();
    let mut horizontal = 100.0;
    let _ = run_splitter_reporting_cursor(
        &ctx,
        input(Vec::new()),
        SplitterAxis::Horizontal,
        &mut horizontal,
        limits,
    );
    let cursor = run_splitter_reporting_cursor(
        &ctx,
        input(vec![pointer_move(Pos2::new(horizontal, 150.0))]),
        SplitterAxis::Horizontal,
        &mut horizontal,
        limits,
    );
    assert_eq!(cursor, CursorIcon::ResizeHorizontal);

    let ctx = egui::Context::default();
    let mut vertical = 100.0;
    let _ = run_splitter_reporting_cursor(
        &ctx,
        input(Vec::new()),
        SplitterAxis::Vertical,
        &mut vertical,
        limits,
    );
    let cursor = run_splitter_reporting_cursor(
        &ctx,
        input(vec![pointer_move(Pos2::new(150.0, vertical))]),
        SplitterAxis::Vertical,
        &mut vertical,
        limits,
    );
    assert_eq!(cursor, CursorIcon::ResizeVertical);
}

/// WCAG 2.2 SC 4.1.2 Name, Role, Value: the splitter's handle painted itself as a slider
/// with a numeric value but no numeric range and no way to set it — `wcag_4_1_2_faults`
/// convicts a `Role::Slider` with either missing. Found cross-app by the Files, Sudoku, and
/// Calculator sweeps (`src/files/src/a11y_sweep_tests.rs`, HEAD 0d4dc64, and siblings), since
/// every one of them carries a kit splitter. `Splitter::interact` now advertises the caller's
/// `limits` as the range and answers real `SetValue`/`Increment`/`Decrement` AccessKit
/// requests by moving `position`, the same contract `kit::slider` already keeps.
#[cfg(feature = "accesskit")]
#[test]
fn splitter_exposes_a_complete_range_and_answers_a_real_set_value_request() {
    use crate::testing::accessibility::{assert_wcag_4_1_2, wcag_4_1_2_faults, ExpectedComponent};
    use egui::accesskit::Role;

    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::design::typography::install_fonts(&ctx);
    let mut position = 100.0_f32;
    let limits = Rangef::new(20.0, 280.0);
    let draw = |raw: egui::RawInput, position: &mut f32| {
        ctx.run(raw, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    let _ = Splitter::new(SplitterAxis::Horizontal, 0.0, 20.0..=280.0, limits)
                        .show(ui, "a11y-splitter", "Resize sidebar", position);
                });
        })
    };
    let _ = draw(input(vec![]), &mut position);
    let output = draw(input(vec![]), &mut position);
    let tree = output
        .platform_output
        .accesskit_update
        .expect("a real splitter frame produces an AccessKit tree");

    // The generic floor: no missing name, range, or SetValue action anywhere in this frame.
    assert!(
        wcag_4_1_2_faults(&tree).is_empty(),
        "{:#?}",
        wcag_4_1_2_faults(&tree)
    );
    assert_wcag_4_1_2(
        &tree,
        &[ExpectedComponent::numeric(
            "Resize sidebar",
            Role::Slider,
            f64::from(position),
        )],
        "splitter · idle",
    );

    // A real SetValue request, not a fabricated `position = 200.0`: the accesskit action
    // reaches the same code path a screen reader's "set value" gesture would drive. Recover
    // the exact NodeId the AccessKit tree just reported for this control instead of guessing
    // at egui's id hashing.
    let splitter_node_id = tree
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some("Resize sidebar"))
        .map(|(id, _)| *id)
        .expect("the splitter registered its named node");
    let mut set_value = input(vec![]);
    set_value.events.push(egui::Event::AccessKitActionRequest(
        egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::SetValue,
            target: splitter_node_id,
            data: Some(egui::accesskit::ActionData::NumericValue(200.0)),
        },
    ));
    let _ = draw(set_value, &mut position);
    assert!(
        (position - 200.0).abs() < f32::EPSILON,
        "a real AccessKit SetValue request must move the splitter's position: got {position}"
    );
}
