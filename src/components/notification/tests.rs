use super::*;
use egui::Context;
use egui::Id;
use egui::Rect;
use egui::Vec2;
use std::time::Duration;

fn frame(
    ctx: &Context,
    size: Vec2,
    events: Vec<egui::Event>,
    toasts: &[Toast<'_>],
) -> (egui::FullOutput, Response, bool) {
    let mut response = Response::default();
    let mut outside = false;
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                outside = ui.button("Underlying page action").clicked();
            });
            response = show(
                ctx,
                Id::new("feedback"),
                ctx.content_rect(),
                Corner::BottomRight,
                Labels {
                    dismiss: crate::components::labels::Secondary("Dismiss"),
                    error: "Error",
                },
                toasts,
            );
        },
    );
    (output, response, outside)
}
fn text_rect(output: &egui::FullOutput, text: &str) -> Option<Rect> {
    output.shapes.iter().find_map(|shape| {
        if let egui::Shape::Text(text_shape) = &shape.shape {
            if text_shape.galley.text() == text {
                let rect = Rect::from_min_size(text_shape.pos, text_shape.galley.size());
                if shape.clip_rect.contains(rect.center()) {
                    return Some(rect);
                }
            }
        }
        None
    })
}

#[cfg(feature = "accesskit")]
fn status_frame(
    ctx: &Context,
    message: Option<(&str, bool)>,
    request_focus: bool,
) -> egui::accesskit::TreeUpdate {
    let mut field = String::new();
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(640.0, 480.0),
            )),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.push_id("status-focus-field", |ui| {
                    let response = ui.text_edit_singleline(&mut field);
                    if request_focus {
                        response.request_focus();
                    }
                });
            });
            let toast = message.map(|(message, error)| Toast {
                id: Id::new("changing-status"),
                message,
                error,
                remaining: None,
            });
            show(
                ctx,
                Id::new("status-notification"),
                ctx.content_rect(),
                Corner::TopRight,
                Labels {
                    dismiss: crate::components::labels::Secondary("Dismiss"),
                    error: "Error",
                },
                toast.as_slice(),
            );
        },
    );
    output
        .platform_output
        .accesskit_update
        .expect("accessibility tree")
}

#[cfg(feature = "accesskit")]
fn status_id(tree: &egui::accesskit::TreeUpdate, text: &str) -> egui::accesskit::NodeId {
    tree.nodes
        .iter()
        .find(|(_, node)| {
            node.role() == egui::accesskit::Role::Status && node.label() == Some(text)
        })
        .map_or_else(|| panic!("no status message {text:?}"), |(id, _)| *id)
}

fn pointer(pos: egui::Pos2, pressed: bool) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        },
    ]
}
#[test]
fn dismiss_targets_one_toast_and_outside_page_remains_interactive() {
    let ctx = Context::default();
    crate::design::typography::install_fonts(&ctx);
    let toasts = [
        Toast {
            id: Id::new("first"),
            message: "First message",
            error: false,
            remaining: None,
        },
        Toast {
            id: Id::new("second"),
            message: "Second message",
            error: true,
            remaining: None,
        },
    ];
    let size = Vec2::new(640.0, 480.0);
    frame(&ctx, size, vec![], &toasts);
    for _ in 0..3 {
        frame(&ctx, size, vec![], &toasts);
    }
    let (out, _, _) = frame(&ctx, size, vec![], &toasts);
    let dismiss = text_rect(&out, "Dismiss")
        .expect("visible named dismiss control")
        .center();
    frame(&ctx, size, pointer(dismiss, true), &toasts);
    let (_, result, _) = frame(&ctx, size, pointer(dismiss, false), &toasts);
    assert_eq!(result.dismissed, vec![Id::new("first")]);
    let (out, _, _) = frame(&ctx, size, vec![], &toasts);
    let outside = text_rect(&out, "Underlying page action").unwrap().center();
    frame(&ctx, size, pointer(outside, true), &toasts);
    let (_, result, clicked) = frame(&ctx, size, pointer(outside, false), &toasts);
    assert!(clicked);
    assert!(result.dismissed.is_empty());
}
#[test]
fn narrow_long_stack_is_bounded_and_scrollable() {
    let ctx = Context::default();
    crate::design::typography::install_fonts(&ctx);
    let toasts:Vec<_>=(0..8).map(|id|Toast{id:Id::new(id),message:"A long feedback message that must wrap within a narrow pane without hiding the dismissal action.",error:false,remaining:None}).collect();
    let size = Vec2::new(220.0, 260.0);
    frame(&ctx, size, vec![], &toasts);
    let (out, response, _) = frame(&ctx, size, vec![], &toasts);
    let rect = response.rect.unwrap();
    assert!(
        Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect),
        "{rect:?}"
    );
    assert!(text_rect(&out, "Dismiss").is_some());
    let mut events = vec![egui::Event::PointerMoved(rect.center())];
    events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: Vec2::new(0.0, -2000.0),
        modifiers: egui::Modifiers::NONE,
    });
    frame(&ctx, size, events, &toasts);
    for _ in 0..8 {
        frame(&ctx, size, vec![], &toasts);
    }
    let (out, _, _) = frame(&ctx, size, vec![], &toasts);
    let dismiss = text_rect(&out, "Dismiss")
        .expect("scrolled dismissal reachable")
        .center();
    frame(&ctx, size, pointer(dismiss, true), &toasts);
    let (_, response, _) = frame(&ctx, size, pointer(dismiss, false), &toasts);
    assert!(!response.dismissed.is_empty());
    assert_ne!(
        response.dismissed[0],
        Id::new(0),
        "wheel must reach later notifications"
    );
}
#[test]
fn expired_toasts_disappear_and_live_deadline_requests_repaint() {
    let ctx = Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut toasts = [Toast {
        id: Id::new("ttl"),
        message: "Temporary",
        error: false,
        remaining: Some(Duration::from_secs(2)),
    }];
    let size = Vec2::new(640.0, 480.0);
    frame(&ctx, size, vec![], &toasts);
    let (output, response, _) = frame(&ctx, size, vec![], &toasts);
    assert!(response.rect.is_some());
    assert!(
        output.viewport_output[&egui::ViewportId::ROOT].repaint_delay <= Duration::from_secs(2)
    );
    toasts[0].remaining = Some(Duration::ZERO);
    let (output, response, _) = frame(&ctx, size, vec![], &toasts);
    assert!(response.rect.is_none());
    assert!(text_rect(&output, "Temporary").is_none());
}

#[cfg(feature = "accesskit")]
#[test]
fn notification_status_updates_are_polite_atomic_and_do_not_take_focus() {
    let ctx = Context::default();
    ctx.enable_accesskit();
    crate::design::typography::install_fonts(&ctx);

    let before = status_frame(&ctx, None, true);
    let saved = status_frame(&ctx, Some(("Saved", false)), false);
    crate::testing::accessibility::assert_wcag_4_1_3(
        &before,
        &saved,
        &[crate::testing::accessibility::ExpectedStatusMessage::polite("Saved")],
        &["Saved"],
        "Kit notification · save completed",
    );
    assert_eq!(saved.focus, before.focus, "the status update moved focus");

    let failed = status_frame(&ctx, Some(("Disk full", true)), false);
    crate::testing::accessibility::assert_wcag_4_1_3(
        &saved,
        &failed,
        &[crate::testing::accessibility::ExpectedStatusMessage::polite("Error: Disk full")],
        &["Error: Disk full"],
        "Kit notification · save failed",
    );
    assert_eq!(failed.focus, saved.focus, "the error status moved focus");
    assert_eq!(
        status_id(&saved, "Saved"),
        status_id(&failed, "Error: Disk full"),
        "one toast updates one stable live-region node rather than replacing focus"
    );
}

#[cfg(feature = "accesskit")]
#[test]
fn dismiss_is_a_named_accessible_button_without_stealing_focus() {
    let ctx = Context::default();
    ctx.enable_accesskit();
    crate::design::typography::install_fonts(&ctx);
    let toasts = [Toast {
        id: Id::new("accessible"),
        message: "Completed",
        error: true,
        remaining: None,
    }];
    let mut text = String::new();
    let mut focus = None;
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(640.0, 480.0),
            )),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let field = ui.text_edit_singleline(&mut text);
                field.request_focus();
                focus = Some(field.id);
            });
            show(
                ctx,
                Id::new("notification"),
                ctx.content_rect(),
                Corner::TopRight,
                Labels {
                    dismiss: crate::components::labels::Secondary("Kapat"),
                    error: "Hata",
                },
                &toasts,
            );
        },
    );
    let update = output
        .platform_output
        .accesskit_update
        .expect("accessibility tree");
    assert!(update
        .nodes
        .iter()
        .any(|(_, node)| node.label() == Some("Kapat")
            && node.role() == egui::accesskit::Role::Button));
    assert!(update
        .nodes
        .iter()
        .any(|(_, node)| node.value() == Some("Hata")));
    assert_eq!(ctx.memory(egui::Memory::focused), focus);
}

#[test]
fn a_short_toast_sizes_to_its_content_and_keeps_dismiss_near_the_message() {
    let ctx = Context::default();
    crate::design::typography::install_fonts(&ctx);
    let toasts = [Toast {
        id: Id::new("short"),
        message: "Saved",
        error: false,
        remaining: None,
    }];
    let size = Vec2::new(1100.0, 900.0);
    for _ in 0..4 {
        frame(&ctx, size, vec![], &toasts);
    }
    let (out, response, _) = frame(&ctx, size, vec![], &toasts);
    let rect = response.rect.expect("visible toast");
    let message = text_rect(&out, "Saved").expect("visible message");
    let dismiss = text_rect(&out, "Dismiss").expect("visible dismissal");
    assert!(
        rect.height() < 120.0,
        "short feedback filled its page: {rect:?}"
    );
    assert!(
        dismiss.top() >= message.bottom() && dismiss.top() - message.bottom() < 24.0,
        "dismissal must follow its message: {message:?}, {dismiss:?}"
    );
    frame(&ctx, size, pointer(dismiss.center(), true), &toasts);
    let (_, response, _) = frame(&ctx, size, pointer(dismiss.center(), false), &toasts);
    assert_eq!(response.dismissed, vec![Id::new("short")]);
}
