//! What of `accessibility` is drawn with egui, for apps written to egui itself.
use super::*;
use crate::components::painting::native;

/// Faults against WCAG 2.2 SC 2.4.7 Focus Visible that are observable in a focused render.
///
/// AccessKit tells the assertion which node owns keyboard focus; it does not tell it whether a
/// person can see that state. The second half therefore reads the emitted egui shapes. A Kit
/// focus indicator is a two-point accent rectangle overlapping the focused component, distinct
/// from ordinary one-point borders and selected-state chrome. This is deliberately a rendered
/// shape witness, not a source scan for `has_focus()`.
#[must_use]
pub fn focus_visible_faults(
    tree: &TreeUpdate,
    expected: ExpectedFocus<'_>,
    shapes: &[egui::epaint::ClippedShape],
) -> Vec<String> {
    let node = match focused_node(tree, expected) {
        Ok(node) => node,
        Err(fault) => return vec![fault],
    };
    let focus_rect = native(rect_of(node).expect("focused_node checked bounds"));
    let has_indicator = shapes.iter().any(|clipped| {
        let egui::Shape::Rect(shape) = &clipped.shape else {
            return false;
        };
        shape.stroke.width >= 2.0 - f32::EPSILON
            && shape.stroke.color == crate::design::palette::current().accent
            && shape.rect.intersects(focus_rect)
            && shape.rect.contains(focus_rect.center())
    });
    if has_indicator {
        Vec::new()
    } else {
        vec![format!(
            "focused component {:?} at {focus_rect:?} has no two-point accent focus indicator in the rendered output",
            expected.name
        )]
    }
}

/// Assert the Kit focus-visible condition for one deliberately focused rendered state.
///
/// The caller must drive focus before collecting `tree` and `shapes`; this assertion does not
/// treat hover, selection, or a merely focusable node as keyboard focus. Test every component in
/// a surface's roster separately—one frame cannot have two focused controls.
pub fn assert_wcag_2_4_7(
    tree: &TreeUpdate,
    expected: ExpectedFocus<'_>,
    shapes: &[egui::epaint::ClippedShape],
    where_: &str,
) {
    let faults = focus_visible_faults(tree, expected, shapes);
    assert!(
        faults.is_empty(),
        "{where_}: WCAG 2.2 SC 2.4.7 Focus Visible contract failed: {faults:#?}"
    );
}

/// One frame of `contents` with accessibility switched on, as the tree it produced.
///
/// Two frames, deliberately: egui builds the accessibility tree from the LAST frame's
/// widgets, so a single frame reports an empty tree and the sweep passes vacuously — the
/// failure mode this helper exists to remove.
///
/// # Panics
/// If egui produced no accessibility tree at all, which means the feature is compiled out
/// and every sweep built on it would silently pass.
#[must_use]
pub fn tree_of(mut contents: impl FnMut(&mut egui::Ui)) -> TreeUpdate {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    // Kit controls lay their text out in the kit's own families; a bare context has none of
    // them bound and the first control panics inside epaint rather than reporting a name.
    crate::design::typography::install_fonts(&ctx);
    let input = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1200.0, 900.0),
        )),
        ..Default::default()
    };
    let mut tree = None;
    for _ in 0..2 {
        let output = ctx.run(input(), |ctx| {
            egui::CentralPanel::default().show(ctx, &mut contents);
        });
        tree = output.platform_output.accesskit_update;
    }
    tree.expect("egui produced no accessibility tree — is the `accesskit` feature on?")
}
