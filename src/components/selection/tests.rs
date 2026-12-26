//! The selection law, exercised per command, plus the marquee's set arithmetic.

use super::*;
use egui::Pos2;
use egui::Rect;
use egui::Vec2;

fn order() -> Vec<u32> {
    vec![10, 20, 30, 40, 50]
}

fn selection(ids: &[u32]) -> Selection<u32> {
    Selection {
        selected: ids.iter().copied().collect(),
        anchor: ids.first().copied(),
        focused: ids.last().copied(),
    }
}

#[test]
fn replace_selects_exactly_one_and_moves_anchor_and_focus() {
    let next = selection(&[10, 20]).transitioned(SelectionCommand::Replace(30), &order());
    assert_eq!(next.selected.iter().copied().collect::<Vec<_>>(), [30]);
    assert_eq!(next.anchor, Some(30));
    assert_eq!(next.focused, Some(30));
}

#[test]
fn toggle_flips_membership_and_keeps_the_rest() {
    let base = selection(&[10, 20]);
    let off = base.transitioned(SelectionCommand::Toggle(20), &order());
    assert!(!off.selected.contains(&20) && off.selected.contains(&10));
    let on = off.transitioned(SelectionCommand::Toggle(30), &order());
    assert!(on.selected.contains(&30) && on.selected.contains(&10));
    assert_eq!(on.focused, Some(30));
}

#[test]
fn toggle_re_anchors_at_the_touched_item_selected_or_not() {
    let base = selection(&[10, 20]);
    let on = base.transitioned(SelectionCommand::Toggle(40), &order());
    assert_eq!(on.anchor, Some(40), "ctrl+click that selects re-anchors");
    let off = base.transitioned(SelectionCommand::Toggle(20), &order());
    assert_eq!(
        off.anchor,
        Some(20),
        "ctrl+click that deselects re-anchors too"
    );
}

#[test]
fn retained_prunes_dead_ids_and_keeps_live_anchor_and_focus() {
    let base = selection(&[10, 20, 30]);
    let survivors = [10, 30];
    let next = base.retained(|id| survivors.contains(id));
    assert_eq!(next.selected.iter().copied().collect::<Vec<_>>(), [10, 30]);
    assert_eq!(next.anchor, Some(10), "a live anchor stands");
    let orphaned = base.retained(|id| *id == 20);
    assert_eq!(orphaned.anchor, None, "a deleted anchor clears");
    assert_eq!(orphaned.focused, None, "a deleted focus clears");
    assert_eq!(orphaned.selected.iter().copied().collect::<Vec<_>>(), [20]);
}

#[test]
fn extend_to_ranges_over_visible_order_from_the_anchor() {
    let base = selection(&[20]);
    let next = base.transitioned(
        SelectionCommand::ExtendTo {
            target: 40,
            additive: false,
        },
        &order(),
    );
    assert_eq!(
        next.selected.iter().copied().collect::<Vec<_>>(),
        [20, 30, 40]
    );
    assert_eq!(next.anchor, Some(20), "the anchor is stable across extends");
    assert_eq!(next.focused, Some(40));
}

#[test]
fn extend_to_additive_keeps_a_discontiguous_selection() {
    let mut base = selection(&[20]);
    base.selected.insert(50);
    let next = base.transitioned(
        SelectionCommand::ExtendTo {
            target: 30,
            additive: true,
        },
        &order(),
    );
    assert!(next.selected.contains(&50), "additive keeps the outlier");
    assert!(next.selected.contains(&20) && next.selected.contains(&30));
}

#[test]
fn extend_to_an_id_missing_from_the_order_degrades_to_replace() {
    let next = selection(&[20]).transitioned(
        SelectionCommand::ExtendTo {
            target: 99,
            additive: false,
        },
        &order(),
    );
    assert_eq!(next.selected.iter().copied().collect::<Vec<_>>(), [99]);
    assert_eq!(next.anchor, Some(99));
}

#[test]
fn select_all_takes_the_visible_order_and_frames_anchor_and_focus() {
    let next = Selection::default().transitioned(SelectionCommand::SelectAll, &order());
    assert_eq!(next.selected.len(), 5);
    assert_eq!(next.anchor, Some(10));
    assert_eq!(next.focused, Some(50));
}

#[test]
fn context_target_preserves_a_multiselection_it_is_part_of() {
    let base = selection(&[10, 20, 30]);
    let kept = base.transitioned(SelectionCommand::ContextTarget(20), &order());
    assert_eq!(kept.selected.len(), 3, "right-click inside keeps all");
    let replaced = base.transitioned(SelectionCommand::ContextTarget(50), &order());
    assert_eq!(
        replaced.selected.iter().copied().collect::<Vec<_>>(),
        [50],
        "right-click outside becomes the selection"
    );
}

#[test]
fn set_to_replaces_wholesale_and_frames_anchor_and_focus() {
    let next = selection(&[10]).transitioned(SelectionCommand::SetTo(vec![20, 30]), &order());
    assert_eq!(next.selected.iter().copied().collect::<Vec<_>>(), [20, 30]);
    assert_eq!(next.anchor, Some(20));
    assert_eq!(next.focused, Some(30));
    let emptied = next.transitioned(SelectionCommand::SetTo(Vec::new()), &order());
    assert!(emptied.selected.is_empty(), "an empty set-to deselects");
    assert_eq!(
        emptied.anchor,
        Some(20),
        "an empty rectangle leaves anchor/focus standing"
    );
}

#[test]
fn moved_focus_walks_clamps_and_extends() {
    let base = selection(&[20]);
    let down = base.moved_focus(&order(), 1, false);
    assert_eq!(down.focused, Some(30));
    assert_eq!(down.selected.iter().copied().collect::<Vec<_>>(), [30]);
    let clamped = base.moved_focus(&order(), 100, false);
    assert_eq!(clamped.focused, Some(50));
    let extended = base.moved_focus(&order(), 2, true);
    assert_eq!(
        extended.selected.iter().copied().collect::<Vec<_>>(),
        [20, 30, 40],
        "shift+arrows grow a range from the anchor"
    );
    let empty: Vec<u32> = Vec::new();
    assert_eq!(base.moved_focus(&empty, 1, false), base);
}

#[test]
fn marquee_target_is_base_union_hits_in_visible_order() {
    let mut marquee = Marquee::begin(egui::pos2(0.0, 0.0), [50].into_iter().collect());
    marquee.begin_frame();
    // Simulate paint-time hits arriving out of presentation order.
    marquee.hits.extend([30, 10]);
    assert_eq!(
        marquee.target(order()),
        [10, 30, 50],
        "presentation order, base included"
    );
    marquee.begin_frame();
    assert_eq!(
        marquee.target(order()),
        [50],
        "a fresh frame drops rows the rectangle left; base stands"
    );
}

#[test]
fn autoscroll_is_zero_inside_ramps_with_overshoot_and_caps() {
    let viewport = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(200.0, 100.0));
    assert_eq!(
        autoscroll_velocity(egui::pos2(50.0, 50.0), viewport),
        egui::Vec2::ZERO,
        "inside the viewport nothing scrolls"
    );
    let below = autoscroll_velocity(egui::pos2(50.0, 110.0), viewport);
    assert_eq!(below.x, 0.0);
    assert_eq!(below.y, 10.0 * 12.0, "ten points past the edge, ramped");
    let above_left = autoscroll_velocity(egui::pos2(-20.0, -5.0), viewport);
    assert!(
        above_left.x < 0.0 && above_left.y < 0.0,
        "sign follows the edge"
    );
    let flung = autoscroll_velocity(egui::pos2(50.0, 5000.0), viewport);
    assert_eq!(
        flung.y,
        48.0 * 12.0,
        "overshoot caps so a fling stays steerable"
    );
}

#[test]
fn shift_origin_keeps_the_rectangle_pinned_to_scrolled_content() {
    let mut marquee: Marquee<u32> = Marquee::begin(egui::pos2(10.0, 40.0), BTreeSet::default());
    // Content moved 25 points up under the pointer (scrolling down).
    marquee.shift_origin(egui::vec2(0.0, -25.0));
    let rect = marquee.rect_to(egui::pos2(10.0, 60.0));
    assert_eq!(rect.min, egui::pos2(10.0, 15.0));
    assert_eq!(rect.max, egui::pos2(10.0, 60.0));
}

#[test]
fn marquee_rect_spans_press_to_pointer_in_any_direction() {
    let marquee: Marquee<u32> = Marquee::begin(egui::pos2(100.0, 80.0), BTreeSet::default());
    let rect = marquee.rect_to(egui::pos2(40.0, 200.0));
    assert_eq!(rect.min, egui::pos2(40.0, 80.0));
    assert_eq!(rect.max, egui::pos2(100.0, 200.0));
}

#[test]
fn clear_resets_the_whole_selection_including_anchor_and_focus() {
    let base = selection(&[10, 20, 30]);
    let cleared = base.transitioned(SelectionCommand::Clear, &order());
    assert_eq!(
        cleared,
        Selection::default(),
        "Clear must drop anchor and focus along with the selected set, not just empty it"
    );
}

#[test]
fn focus_only_moves_focus_without_touching_the_selected_set_or_anchor() {
    let base = selection(&[10, 20]);
    let next = base.transitioned(SelectionCommand::FocusOnly(40), &order());
    assert_eq!(next.focused, Some(40));
    assert_eq!(
        next.selected, base.selected,
        "FocusOnly must not add, remove or replace what's selected"
    );
    assert_eq!(
        next.anchor, base.anchor,
        "FocusOnly must not move the anchor"
    );
}

#[test]
fn moved_focus_with_no_current_focus_starts_from_the_end_the_arrow_points_at() {
    // No `focused` id at all — the very first arrow-key press on a listing.
    let untouched: Selection<u32> = Selection::default();
    let backward = untouched.moved_focus(&order(), -1, false);
    assert_eq!(
        backward.focused,
        Some(50),
        "with nothing focused yet, arrow-up must start from the LAST visible entry"
    );
    let forward = untouched.moved_focus(&order(), 1, false);
    assert_eq!(
        forward.focused,
        Some(10),
        "with nothing focused yet, arrow-down must start from the FIRST visible entry"
    );
    let stationary = untouched.moved_focus(&order(), 0, false);
    assert_eq!(
        stationary.focused,
        Some(10),
        "zero delta follows the non-negative starting edge"
    );
}

#[test]
fn autoscroll_uses_distance_from_a_nonzero_viewport_edge() {
    let viewport = Rect::from_min_max(egui::pos2(100.0, 200.0), egui::pos2(300.0, 400.0));
    assert_eq!(
        autoscroll_velocity(egui::pos2(90.0, 410.0), viewport),
        egui::vec2(-120.0, 120.0)
    );
    assert_eq!(
        autoscroll_velocity(viewport.min, viewport),
        Vec2::ZERO,
        "the edge itself is inside"
    );
    assert_eq!(autoscroll_velocity(viewport.max, viewport), Vec2::ZERO);
}

/// Builds a live `egui::Ui` sized `width` x `height`, feeds it an optional pointer
/// position for the frame, runs `body` against it, and hands back both `body`'s return
/// value and every shape the frame painted — so a marquee test can assert on behaviour
/// (what `hit_test`/`rect` computed) and on what actually reached the painter.
fn with_ui<R>(
    width: f32,
    height: f32,
    pointer: Option<Pos2>,
    mut body: impl FnMut(&mut egui::Ui) -> R,
) -> (R, Vec<egui::epaint::ClippedShape>) {
    let ctx = egui::Context::default();
    let mut input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height))),
        ..Default::default()
    };
    if let Some(pos) = pointer {
        input.events.push(egui::Event::PointerMoved(pos));
    }
    let mut result = None;
    let output = ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            result = Some(body(ui));
        });
    });
    (result.expect("the panel body must run"), output.shapes)
}

#[test]
fn marquee_rect_is_none_without_a_pointer_position() {
    let marquee: Marquee<u32> = Marquee::begin(egui::pos2(10.0, 10.0), BTreeSet::default());
    let (rect, _) = with_ui(300.0, 200.0, None, |ui| marquee.rect(ui));
    assert_eq!(
        rect, None,
        "with no pointer position there is no live rectangle to test against or paint"
    );
}

#[test]
fn marquee_rect_tracks_the_live_pointer_through_the_ui() {
    let origin = egui::pos2(70.0, 90.0);
    let pointer = egui::pos2(10.0, 150.0);
    let marquee: Marquee<u32> = Marquee::begin(origin, BTreeSet::default());
    let (rect, _) = with_ui(300.0, 200.0, Some(pointer), |ui| marquee.rect(ui));
    assert_eq!(
        rect,
        Some(marquee.rect_to(pointer)),
        "rect(ui) must read the frame's live pointer and span from the press origin"
    );
}

#[test]
fn hit_test_records_widgets_the_rectangle_intersects_and_skips_the_rest() {
    let pointer = egui::pos2(120.0, 100.0);
    let mut marquee: Marquee<u32> = Marquee::begin(egui::pos2(20.0, 20.0), BTreeSet::default());
    // Marquee rect this frame: (20,20)-(120,100).
    let inside = Rect::from_min_max(egui::pos2(40.0, 40.0), egui::pos2(60.0, 60.0));
    let overlapping_the_corner =
        Rect::from_min_max(egui::pos2(100.0, 80.0), egui::pos2(160.0, 140.0));
    let disjoint = Rect::from_min_max(egui::pos2(200.0, 200.0), egui::pos2(240.0, 240.0));
    with_ui(300.0, 200.0, Some(pointer), |ui| {
        marquee.begin_frame();
        marquee.hit_test(ui, inside, 1u32);
        marquee.hit_test(ui, overlapping_the_corner, 2u32);
        marquee.hit_test(ui, disjoint, 3u32);
    });
    assert_eq!(
        marquee.hits,
        [1, 2],
        "only widgets the rectangle actually intersects are covered"
    );
}

#[test]
fn hit_test_a_zero_area_click_still_selects_the_widget_under_the_cursor() {
    // No drag at all: origin == pointer, so the marquee rectangle has zero area. The
    // widget under the press must still register — a click that never grows into a
    // rectangle is still "over" whatever sits at that exact point.
    let press = egui::pos2(50.0, 50.0);
    let mut marquee: Marquee<u32> = Marquee::begin(press, BTreeSet::default());
    let widget = Rect::from_min_max(egui::pos2(40.0, 40.0), egui::pos2(60.0, 60.0));
    with_ui(300.0, 200.0, Some(press), |ui| {
        marquee.begin_frame();
        marquee.hit_test(ui, widget, 7u32);
    });
    assert_eq!(
        marquee.hits,
        [7],
        "a zero-area marquee still covers the widget under the pointer"
    );
}

#[test]
fn hit_test_registers_nothing_when_the_pointer_has_no_position() {
    let mut marquee: Marquee<u32> = Marquee::begin(egui::pos2(10.0, 10.0), BTreeSet::default());
    let covers_everything = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(300.0, 200.0));
    with_ui(300.0, 200.0, None, |ui| {
        marquee.begin_frame();
        marquee.hit_test(ui, covers_everything, 9u32);
    });
    assert!(
        marquee.hits.is_empty(),
        "no pointer position means nothing is covered yet, no matter what the widget's rect is"
    );
}

#[test]
fn marquee_paint_draws_the_wash_and_the_edge_at_the_live_rectangle() {
    let origin = egui::pos2(30.0, 40.0);
    let pointer = egui::pos2(120.0, 140.0);
    let marquee: Marquee<u32> = Marquee::begin(origin, BTreeSet::default());
    let clip = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(280.0, 180.0));
    let (_, shapes) = with_ui(300.0, 200.0, Some(pointer), |ui| {
        marquee.paint(ui, clip);
    });
    let expected_rect = marquee.rect_to(pointer);
    let palette = crate::design::palette::current();
    let rects_at_the_marquee: Vec<&egui::epaint::RectShape> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(r) if r.rect == expected_rect => Some(r),
            _ => None,
        })
        .collect();
    let wash = rects_at_the_marquee
        .iter()
        .find(|r| r.fill == palette.accent_soft.gamma_multiply(0.5))
        .expect("paint must fill the live rectangle with the half-strength soft accent");
    assert_eq!(
        wash.stroke.width, 0.0,
        "the wash carries no stroke of its own"
    );
    let edge = rects_at_the_marquee
        .iter()
        .find(|r| r.stroke.color == palette.accent && r.stroke.width == 1.0)
        .expect("paint must stroke the live rectangle's edge with the full accent");
    assert_eq!(
        edge.stroke_kind,
        egui::StrokeKind::Inside,
        "the edge stroke must stay inside the rectangle, matching the doc'd contract"
    );
}

#[test]
fn marquee_paint_clips_to_the_given_rect_not_the_whole_surface() {
    let origin = egui::pos2(0.0, 0.0);
    let pointer = egui::pos2(280.0, 180.0);
    let marquee: Marquee<u32> = Marquee::begin(origin, BTreeSet::default());
    let clip = Rect::from_min_max(egui::pos2(20.0, 20.0), egui::pos2(120.0, 100.0));
    let (_, shapes) = with_ui(300.0, 200.0, Some(pointer), |ui| {
        marquee.paint(ui, clip);
    });
    let expected_rect = marquee.rect_to(pointer);
    let clip_rects: Vec<Rect> = shapes
        .iter()
        .filter(|clipped| matches!(&clipped.shape, egui::Shape::Rect(r) if r.rect == expected_rect))
        .map(|clipped| clipped.clip_rect)
        .collect();
    assert!(!clip_rects.is_empty(), "the marquee must actually paint");
    for clip_rect in clip_rects {
        assert_eq!(
            clip_rect, clip,
            "paint must clip to the caller's surface rect, not the whole panel — a marquee \
             dragged past a scroll area's edge must not paint over the rest of the window"
        );
    }
}

#[test]
fn marquee_paint_draws_nothing_without_a_pointer_position() {
    let marquee: Marquee<u32> = Marquee::begin(egui::pos2(10.0, 10.0), BTreeSet::default());
    let clip = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(300.0, 200.0));
    let (_, shapes) = with_ui(300.0, 200.0, None, |ui| {
        marquee.paint(ui, clip);
    });
    let palette = crate::design::palette::current();
    let painted_the_marquee = shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Rect(r)
            if r.fill == palette.accent_soft.gamma_multiply(0.5) || r.stroke.color == palette.accent)
    });
    assert!(
        !painted_the_marquee,
        "with no pointer position, paint must draw nothing at all"
    );
}
