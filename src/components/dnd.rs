//! Drag sources whose wrapper senses clicks as well as drags.
//!
//! egui's own `Ui::dnd_drag_source` registers a drag-ONLY wrapper on top of its
//! content, which makes every click on that content unreachable — fatal for any
//! draggable thing that also selects, activates, or opens a menu (a file row, a
//! tab, a card). This helper is the shared remedy, extracted from Rasat Files
//! where both the entry rows and the workspace tabs hit the bug.
//!
//! The drop side is [`drop_zone`]: egui's own `Ui::dnd_drop_zone` repaints the
//! caller's frame with its stock widget greys, so a kit well turned into a grey
//! box the moment it became a drop target. For a single control that only
//! needs the payload (a tab strip), egui's `Response::dnd_release_payload` is
//! still fine as-is.

/// Like `Ui::dnd_drag_source`, but the wrapper widget senses clicks as well as drags.
///
/// `Ui::dnd_drag_source` registers its own `Sense::drag()`-only interact *after* — and so on
/// top of, in hit-test terms — the caller's content, at the identical rect. A draggable row's
/// content senses clicks too (so a plain click can select it), and when a click-sensing widget
/// and a drag-only widget occupy the same rect, egui's hit test keeps only the top hit and
/// drops the other one entirely: see `hit_test::hit_test_on_close`'s `(Some(hit_click),
/// Some(hit_drag))` arm — "The top things senses only drags, so we ignore the click-widget."
/// That is a spatial hit-test policy, not a timing artifact of headless simulation: it discards
/// single/secondary/double clicks on a real pointer exactly as it does in a combined
/// move+press+release test frame, because `PointerEvent::Pressed` seeds
/// `potential_click_id` straight from that same per-frame hit test
/// (`interaction.rs::calc_interaction`), before either widget's response exists.
///
/// Sensing `Sense::click_and_drag()` on the wrapper instead keeps click-sensing on the widget
/// egui actually keeps on top, and lets egui's ordinary `is_decidedly_dragging` motion check
/// tell a zero-motion click apart from a real drag — so both keep working.
pub fn drag_source<Payload, R>(
    ui: &mut egui::Ui,
    id: egui::Id,
    payload: Payload,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R>
where
    Payload: std::any::Any + Send + Sync,
{
    if ui.ctx().is_being_dragged(id) {
        egui::DragAndDrop::set_payload(ui.ctx(), payload);

        let layer_id = egui::LayerId::new(egui::Order::Tooltip, id);
        let egui::InnerResponse { inner, response } =
            ui.scope_builder(egui::UiBuilder::new().layer_id(layer_id), add_contents);

        if let Some(pointer_pos) = ui.ctx().pointer_interact_pos() {
            let delta = pointer_pos - response.rect.center();
            ui.ctx().transform_layer_shapes(
                layer_id,
                egui::emath::TSTransform::from_translation(delta),
            );
        }

        egui::InnerResponse::new(inner, response)
    } else {
        let egui::InnerResponse { inner, response } = ui.scope(add_contents);

        let dnd_response = ui
            .interact(response.rect, id, egui::Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::Grab);

        egui::InnerResponse::new(inner, dnd_response | response)
    }
}

/// A drop target drawn in the caller's kit frame (a well, a panel). While a payload
/// of type `Payload` is being dragged anywhere, the frame's edge turns accent so the
/// target is findable; while it hovers this zone, the ground warms to the accent too.
/// Returns the contents' response and the payload if it was dropped here this frame.
///
/// Unlike egui's `Ui::dnd_drop_zone`, the frame's own fill and stroke stay the kit's
/// at rest; only the accent states are added.
pub fn drop_zone<Payload, R>(
    ui: &mut egui::Ui,
    frame: egui::Frame,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> (egui::InnerResponse<R>, Option<std::sync::Arc<Payload>>)
where
    Payload: std::any::Any + Send + Sync,
{
    let dragging = egui::DragAndDrop::has_payload_of_type::<Payload>(ui.ctx());
    let mut prepared = frame.begin(ui);
    let inner = add_contents(&mut prepared.content_ui);
    let response = prepared.allocate_space(ui);
    if dragging {
        let accent = crate::design::palette::accent();
        let over = response.contains_pointer();
        prepared.frame.stroke = egui::Stroke::new(prepared.frame.stroke.width.max(1.0), accent);
        if over {
            prepared.frame.fill = crate::components::lerp_color(
                prepared.frame.fill,
                crate::design::palette::current().accent_soft,
                0.6,
            );
        }
    }
    prepared.paint(ui);
    let dropped = response.dnd_release_payload::<Payload>();
    (egui::InnerResponse::new(inner, response), dropped)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame at a fixed screen size, with the events a caller hands egui.
    fn frame(events: Vec<egui::Event>, ctx: &egui::Context) -> (bool, bool) {
        let clicked = std::cell::Cell::new(false);
        let dragged = std::cell::Cell::new(false);
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::Vec2::new(200.0, 120.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let row = drag_source(ui, egui::Id::new("row"), 7u32, |ui| {
                        ui.label("a draggable row that also selects");
                    });
                    clicked.set(row.response.clicked());
                    dragged.set(row.response.dragged());
                });
            },
        );
        (clicked.get(), dragged.get())
    }

    fn press(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// The entire reason this module exists, and it had no test and 0.00% coverage.
    ///
    /// egui's own `Ui::dnd_drag_source` registers a `Sense::drag()`-ONLY wrapper on top of the
    /// caller's content at the identical rect, and egui's hit test keeps only the top hit —
    /// so every click on a draggable row is discarded. Fatal for a file row, a tab or a card
    /// that must also select, activate or open a menu. The fix is one token: the wrapper here
    /// senses `click_and_drag()`.
    ///
    /// Change that token back to `Sense::drag()` and this crate's whole suite stays green
    /// (measured 2026-09-14) while every draggable row in Files silently stops selecting —
    /// the exact upstream bug, reintroduced, with nothing to say so.
    #[test]
    fn a_click_on_a_drag_source_is_still_a_click() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let at = egui::Pos2::new(60.0, 20.0);

        // Settle, so the row's rect exists before the pointer arrives.
        let _ = frame(vec![], &ctx);
        let _ = frame(vec![egui::Event::PointerMoved(at)], &ctx);
        let (_, _) = frame(vec![press(at, true)], &ctx);
        let (clicked, dragged) = frame(vec![press(at, false)], &ctx);

        assert!(
            clicked,
            "a press and release with no motion over a drag source must report a CLICK — \
             this is the upstream defect the module exists to remedy"
        );
        assert!(
            !dragged,
            "a zero-motion click must not be reported as a drag"
        );
    }

    /// The other half of the same token: keeping clicks must not cost drags. A press followed
    /// by real motion is a drag, and egui's own `is_decidedly_dragging` motion check is what
    /// tells the two apart — so a wrapper that sensed only clicks would pass the test above
    /// and break every drag in the fleet.
    /// The other half of the same token: keeping clicks must not cost drags. A press followed
    /// by real motion past egui's own `is_decidedly_dragging` threshold must start the drag
    /// AND hand the caller's payload to `DragAndDrop` — that is what makes the row droppable
    /// anywhere else in the app.
    ///
    /// Measured rather than assumed, which mattered: the first draft of this test asserted
    /// `response.dragged()`, and it is false forever. Once the drag starts, `drag_source`
    /// takes its OTHER branch and returns the content's own response from a tooltip-layer
    /// scope, not the `click_and_drag` interact. The observable contract is the payload and
    /// `is_being_dragged`, not the response flag — and the threshold is real: +5px is not yet
    /// a drag, +20px is.
    #[test]
    fn motion_past_the_threshold_starts_the_drag_and_sets_the_payload() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let id = egui::Id::new("row");
        let start = egui::Pos2::new(60.0, 20.0);

        let _ = frame(vec![], &ctx);
        let _ = frame(vec![egui::Event::PointerMoved(start)], &ctx);
        let _ = frame(vec![press(start, true)], &ctx);
        assert!(
            !ctx.is_being_dragged(id),
            "a press alone is not yet a drag — that is what keeps a click a click"
        );

        let _ = frame(
            vec![egui::Event::PointerMoved(
                start + egui::Vec2::new(40.0, 0.0),
            )],
            &ctx,
        );
        assert!(
            ctx.is_being_dragged(id),
            "a press followed by real motion must start the drag"
        );
        assert_eq!(
            egui::DragAndDrop::payload::<u32>(&ctx).map(|payload| *payload),
            Some(7),
            "the caller's payload must reach DragAndDrop, or nothing can receive the drop"
        );
    }

    /// A drag that ends over a `drop_zone` hands it the payload, once.
    #[test]
    fn a_drop_over_the_zone_delivers_the_payload() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let got = std::cell::Cell::new(None);
        let run = |events: Vec<egui::Event>| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::Vec2::new(400.0, 300.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        drag_source(ui, egui::Id::new("row"), 7u32, |ui| {
                            ui.label("drag me");
                        });
                        ui.add_space(60.0);
                        let (_, dropped) = drop_zone::<u32, ()>(
                            ui,
                            crate::components::panel::editor_well(),
                            |ui| {
                                ui.set_min_size(egui::Vec2::new(200.0, 80.0));
                            },
                        );
                        if let Some(payload) = dropped {
                            got.set(Some(*payload));
                        }
                    });
                },
            );
        };
        let start = egui::Pos2::new(30.0, 15.0);
        let target = egui::Pos2::new(60.0, 140.0);
        run(vec![]);
        run(vec![egui::Event::PointerMoved(start)]);
        run(vec![press(start, true)]);
        run(vec![egui::Event::PointerMoved(
            start + egui::Vec2::new(0.0, 40.0),
        )]);
        run(vec![egui::Event::PointerMoved(target)]);
        run(vec![egui::Event::PointerMoved(target)]);
        assert_eq!(got.get(), None, "nothing lands before the release");
        run(vec![press(target, false)]);
        assert_eq!(got.get(), Some(7));
    }
}
