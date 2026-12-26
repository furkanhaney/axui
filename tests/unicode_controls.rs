#![cfg(feature = "egui")]
use axui::{
    components::labels::{A11y, Placeholder},
    design::typography::Token,
};
use egui::{Event, Key, Modifiers};
fn key(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}
struct Harness {
    ctx: egui::Context,
    text: String,
    time: f64,
}
impl Harness {
    fn new(text: &str) -> Self {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        Self {
            ctx,
            text: text.into(),
            time: 0.0,
        }
    }
    fn frame(&mut self, events: Vec<Event>, focus: bool) -> egui::FullOutput {
        self.time += 0.1;
        let raw = egui::RawInput {
            time: Some(self.time),
            events,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(640., 480.),
            )),
            ..Default::default()
        };
        self.ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                axui::text::controls::label(ui, "العربية · עברית · हिन्दी · 👩🏽‍💻", Token::Body);
                let response = axui::components::prose_field(
                    ui,
                    &mut self.text,
                    500.,
                    5,
                    A11y("Unicode editor"),
                    Placeholder("Write here"),
                );
                if focus {
                    response.request_focus();
                }
                let _ = ui.button("Next control");
            });
        })
    }
}
#[test]
fn shared_prose_control_deletes_cluster_and_undo_restores_it() {
    let mut h = Harness::new("e\u{301}👩🏽‍💻");
    h.frame(vec![], true);
    h.frame(vec![key(Key::End, Modifiers::COMMAND)], false);
    h.frame(vec![key(Key::Backspace, Modifiers::NONE)], false);
    assert_eq!(h.text, "e\u{301}");
    h.frame(vec![key(Key::Z, Modifiers::COMMAND)], false);
    assert_eq!(h.text, "e\u{301}👩🏽‍💻");
    h.frame(
        vec![key(Key::A, Modifiers::COMMAND), Event::Text("new".into())],
        false,
    );
    assert_eq!(h.text, "new");
}
#[test]
fn mixed_direction_clipboard_preserves_logical_order_and_line_endings() {
    let text = "e\u{301}\r\nالعربية 123 עברית";
    let mut h = Harness::new(text);
    h.frame(vec![], true);
    let out = h.frame(vec![key(Key::A, Modifiers::COMMAND), Event::Copy], false);
    assert!(out
        .platform_output
        .commands
        .iter()
        .any(|c| matches!(c, egui::OutputCommand::CopyText(s) if s == text)));
    h.frame(vec![Event::Cut], false);
    assert_eq!(h.text, "");
    h.frame(vec![Event::Paste(text.into())], false);
    assert_eq!(h.text, text);
}
#[test]
fn host_ime_preedit_is_provisional_and_commit_is_one_undo() {
    let mut h = Harness::new("old");
    h.frame(vec![], true);
    h.frame(vec![key(Key::A, Modifiers::COMMAND)], false);
    let out = h.frame(
        vec![
            Event::Ime(egui::ImeEvent::Enabled),
            Event::Ime(egui::ImeEvent::Preedit("日本".into())),
        ],
        false,
    );
    assert_eq!(h.text, "old");
    assert!(out.platform_output.ime.is_some());
    h.frame(
        vec![
            Event::Ime(egui::ImeEvent::Commit("日本語".into())),
            Event::Ime(egui::ImeEvent::Disabled),
        ],
        false,
    );
    assert_eq!(h.text, "日本語");
    h.frame(vec![key(Key::Z, Modifiers::COMMAND)], false);
    assert_eq!(h.text, "old");
}
#[test]
fn a_new_grapheme_and_backspace_in_one_frame_uses_current_text() {
    let mut h = Harness::new("");
    h.frame(vec![], true);
    h.frame(
        vec![
            Event::Text("🇹🇷".into()),
            key(Key::Backspace, Modifiers::NONE),
        ],
        false,
    );
    assert_eq!(h.text, "");
}

#[cfg(feature = "accesskit")]
#[test]
fn accessibility_exposes_logical_text_and_accepts_selection_and_value() {
    use egui::accesskit::{Action, ActionData, ActionRequest, Role, TextPosition, TextSelection};
    let mut h = Harness::new("aé👩🏽‍💻");
    h.ctx.enable_accesskit();
    let out = h.frame(vec![], true);
    let tree = out.platform_output.accesskit_update.unwrap();
    let (id, node) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::MultilineTextInput)
        .unwrap();
    let id = *id;
    let child = node.text_selection().unwrap().focus.node;
    let content = tree.nodes.iter().find(|(id, _)| *id == child).unwrap();
    assert_eq!(content.1.value(), Some("aé👩🏽‍💻"));
    assert!(node.children().contains(&child));
    let event = Event::AccessKitActionRequest(ActionRequest {
        action: Action::SetTextSelection,
        target: id,
        data: Some(ActionData::SetTextSelection(TextSelection {
            anchor: TextPosition {
                node: child,
                character_index: 1,
            },
            focus: TextPosition {
                node: child,
                character_index: 2,
            },
        })),
    });
    let copied = h.frame(vec![event], false);
    let selection = *copied
        .platform_output
        .accesskit_update
        .unwrap()
        .nodes
        .into_iter()
        .find(|(node_id, _)| *node_id == id)
        .unwrap()
        .1
        .text_selection()
        .unwrap();
    assert_eq!(selection.anchor.character_index, 1);
    assert_eq!(selection.focus.character_index, 2);
    let copied = h.frame(vec![Event::Copy], false);
    assert!(copied
        .platform_output
        .commands
        .iter()
        .any(|c| matches!(c, egui::OutputCommand::CopyText(s) if s == "é")));
    h.frame(
        vec![Event::AccessKitActionRequest(ActionRequest {
            action: Action::SetValue,
            target: id,
            data: Some(ActionData::Value("العربية".into())),
        })],
        false,
    );
    assert_eq!(h.text, "العربية");
}
