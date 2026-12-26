use super::*;
use crate::design::typography::Token;
use egui::Pos2;
use egui::Rect;
use egui::Sense;
use egui::Vec2;

fn input(time: f64, events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 400.0))),
        time: Some(time),
        events,
        ..Default::default()
    }
}

fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

#[test]
fn code_field_keeps_multiline_tab_selection_and_undo_inside_its_width() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut source = String::new();
    let mut time = 0.0;
    let mut frame = |events, focus| {
        time += 1.0;
        let _ = ctx.run(input(time, events), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let left = ui.next_widget_position().x;
                let response = code_field(
                    ui,
                    &mut source,
                    300.0,
                    4,
                    crate::components::labels::A11y("Python source"),
                );
                assert!(response.rect.right() <= left + 300.0 + 1.0);
                if focus {
                    response.request_focus();
                }
            });
        });
        source.clone()
    };
    frame(Vec::new(), true);
    assert_eq!(
        frame(vec![egui::Event::Text("first\nsecond".into())], false),
        "first\nsecond"
    );
    let tabbed = frame(vec![key(egui::Key::Tab, egui::Modifiers::NONE)], false);
    assert_eq!(tabbed, "first\nsecond\t");
    frame(Vec::new(), false);
    frame(vec![key(egui::Key::A, egui::Modifiers::COMMAND)], false);
    assert_eq!(
        frame(vec![egui::Event::Text("replacement".into())], false),
        "replacement"
    );
    frame(Vec::new(), false);
    assert_eq!(
        frame(vec![key(egui::Key::Z, egui::Modifiers::COMMAND)], false),
        tabbed
    );
}

#[test]
fn title_edit_preserves_the_reserved_layout_and_reports_focus_loss() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut title = String::new();
    let mut lost_focus = false;
    for (time, events) in [
        (0.0, vec![]),
        (1.0, vec![egui::Event::Text("Named card".into())]),
        (2.0, vec![key(egui::Key::Tab, egui::Modifiers::NONE)]),
    ] {
        let _ = ctx.run(input(time, events), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(200.0, 32.0), Sense::hover());
                let cursor = ui.next_widget_position();
                let response = title_field_at(
                    ui,
                    rect,
                    &mut title,
                    Token::CardTitle,
                    crate::components::labels::A11y("Card name"),
                );
                assert_eq!(
                    ui.next_widget_position(),
                    cursor,
                    "the existing card owns this space"
                );
                if time == 0.0 {
                    response.request_focus();
                }
                lost_focus |= response.lost_focus();
                let _ = ui.button("Next control");
            });
        });
    }
    assert_eq!(title, "Named card");
    assert!(
        lost_focus,
        "the host can persist when title editing finishes"
    );
}

#[test]
fn prose_accepts_newlines_but_tab_leaves_the_field() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut text = String::new();
    let mut lost_focus = false;
    for (time, events) in [
        (0.0, vec![]),
        (1.0, vec![egui::Event::Text("First paragraph".into())]),
        (2.0, vec![key(egui::Key::Enter, egui::Modifiers::NONE)]),
        (3.0, vec![egui::Event::Text("Second paragraph".into())]),
        (4.0, vec![key(egui::Key::Tab, egui::Modifiers::NONE)]),
    ] {
        let _ = ctx.run(input(time, events), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let left = ui.next_widget_position().x;
                let response = prose_field(
                    ui,
                    &mut text,
                    300.0,
                    1,
                    crate::components::labels::A11y("Description"),
                    crate::components::labels::Placeholder("Describe this scene"),
                );
                assert!(response.rect.right() <= left + 301.0);
                if time == 0.0 {
                    response.request_focus();
                }
                lost_focus |= response.lost_focus();
                let _ = ui.button("Next");
            });
        });
    }
    assert_eq!(text, "First paragraph\nSecond paragraph");
    assert!(lost_focus, "Tab must finish the host's description edit");
}

#[test]
fn monospace_value_is_single_line_and_enter_finishes_editing() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut text = String::new();
    let mut lost_focus = false;
    for (time, events) in [
        (0.0, vec![]),
        (1.0, vec![egui::Event::Text("learning_rate".into())]),
        (2.0, vec![key(egui::Key::Enter, egui::Modifiers::NONE)]),
    ] {
        let _ = ctx.run(input(time, events), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let response = monospace_field(
                    ui,
                    &mut text,
                    200.0,
                    crate::components::labels::A11y("Parameter"),
                    crate::components::labels::Placeholder("Name"),
                );
                assert_eq!(response.rect.width(), 200.0);
                if time == 0.0 {
                    response.request_focus();
                }
                lost_focus |= response.lost_focus();
            });
        });
    }
    assert_eq!(text, "learning_rate");
    assert!(lost_focus, "Enter must retain single-line edit semantics");
}
