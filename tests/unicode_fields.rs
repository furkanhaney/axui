#![cfg(feature = "egui")]
use axui::components::labels::{A11y, ClearLabel, Placeholder};
use egui::{Event, Key, Modifiers};

#[derive(Clone, Copy, Debug)]
enum Field {
    Text,
    Search,
    Mono,
    Password,
    Title,
}
const FIELDS: [Field; 5] = [
    Field::Text,
    Field::Search,
    Field::Mono,
    Field::Password,
    Field::Title,
];
impl Field {
    /// What undo leaves of `now`: a password field keeps no copy of `before`.
    fn undone<'a>(self, now: &'a str, before: &'a str) -> &'a str {
        match self {
            Field::Password => now,
            _ => before,
        }
    }
}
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
    field: Field,
    response: Option<egui::Response>,
    next: Option<egui::Id>,
}
impl Harness {
    fn new(field: Field, text: &str) -> Self {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        Self {
            ctx,
            text: text.into(),
            field,
            response: None,
            next: None,
        }
    }
    fn frame(&mut self, events: Vec<Event>, focus: bool) -> egui::FullOutput {
        self.ctx.run(
            egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(640., 480.),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let name = A11y("Value");
                    let hint = Placeholder("Enter a value");
                    let response = match self.field {
                        Field::Text => {
                            axui::components::text_field(ui, &mut self.text, 240., name, hint)
                        }
                        Field::Search => axui::components::search_field(
                            ui,
                            &mut self.text,
                            240.,
                            name,
                            ClearLabel("Clear value"),
                            hint,
                        ),
                        Field::Mono => {
                            axui::components::monospace_field(ui, &mut self.text, 240., name, hint)
                        }
                        Field::Title => {
                            let (rect, _) =
                                ui.allocate_exact_size(egui::vec2(240., 30.), egui::Sense::hover());
                            axui::components::title_field_at(
                                ui,
                                rect,
                                &mut self.text,
                                axui::design::typography::Token::CardTitle,
                                name,
                            )
                        }
                        Field::Password => {
                            axui::components::password_field(ui, &mut self.text, 240., name, hint)
                        }
                    };
                    if focus {
                        response.request_focus();
                    }
                    self.response = Some(response);
                    self.next = Some(ui.button("Next").id);
                });
            },
        )
    }
}
#[test]
fn every_shared_single_line_field_deletes_one_grapheme() {
    for field in FIELDS {
        for cluster in ["e\u{301}", "🇹🇷", "👩🏽‍💻", "क्ष"] {
            let mut h = Harness::new(field, &format!("prefix{cluster}"));
            h.frame(vec![], true);
            h.frame(
                vec![
                    key(Key::End, Modifiers::COMMAND),
                    key(Key::Backspace, Modifiers::NONE),
                ],
                false,
            );
            assert_eq!(h.text, "prefix", "{field:?}: {cluster}");
            h.frame(vec![key(Key::Z, Modifiers::COMMAND)], false);
            let before = format!("prefix{cluster}");
            assert_eq!(h.text, field.undone("prefix", &before));
        }
    }
}
#[test]
fn enter_submits_without_consuming_the_hosts_enter_event() {
    for field in FIELDS {
        let mut h = Harness::new(field, "العربية e\u{301}");
        h.frame(vec![], true);
        h.frame(vec![key(Key::Enter, Modifiers::NONE)], false);
        assert!(h.response.as_ref().unwrap().lost_focus(), "{field:?}");
        assert!(
            h.ctx.input(|i| i.key_pressed(Key::Enter)),
            "host submit must still see Enter"
        );
        assert_eq!(h.text, "العربية e\u{301}");
    }
}
#[test]
fn password_copy_and_cut_do_not_publish_the_secret() {
    let mut h = Harness::new(Field::Password, "secret👩🏽‍💻");
    h.frame(vec![], true);
    let out = h.frame(
        vec![key(Key::A, Modifiers::COMMAND), Event::Copy, Event::Cut],
        false,
    );
    assert!(!out
        .platform_output
        .commands
        .iter()
        .any(|c| matches!(c, egui::OutputCommand::CopyText(_))));
    assert!(h.text.is_empty());
}

#[test]
fn single_line_paste_and_ime_preserve_spelling_and_undo() {
    for field in FIELDS {
        let mut h = Harness::new(field, "old");
        h.frame(vec![], true);
        h.frame(
            vec![
                key(Key::A, Modifiers::COMMAND),
                Event::Paste("e\u{301}\r\nעברית\u{2028}العربية".into()),
            ],
            false,
        );
        assert_eq!(h.text, "e\u{301}  עברית العربية");
        h.frame(
            vec![
                key(Key::A, Modifiers::COMMAND),
                Event::Ime(egui::ImeEvent::Enabled),
                Event::Ime(egui::ImeEvent::Preedit("日本".into())),
            ],
            false,
        );
        assert_eq!(h.text, "e\u{301}  עברית العربية");
        h.frame(
            vec![
                Event::Ime(egui::ImeEvent::Commit("日本語".into())),
                Event::Ime(egui::ImeEvent::Disabled),
            ],
            false,
        );
        assert_eq!(h.text, "日本語");
        h.frame(vec![key(Key::Z, Modifiers::COMMAND)], false);
        assert_eq!(h.text, field.undone("日本語", "e\u{301}  עברית العربية"));
    }
}

#[test]
fn word_delete_is_one_undo_and_tab_leaves_the_field() {
    for field in FIELDS {
        let mut h = Harness::new(field, "one e\u{301}cole");
        h.frame(vec![], true);
        h.frame(
            vec![
                key(Key::End, Modifiers::COMMAND),
                key(Key::Backspace, Modifiers::CTRL),
            ],
            false,
        );
        assert_eq!(h.text, "one ", "{field:?}");
        h.frame(vec![key(Key::Z, Modifiers::COMMAND)], false);
        assert_eq!(h.text, field.undone("one ", "one e\u{301}cole"));
        h.frame(vec![key(Key::Tab, Modifiers::NONE)], false);
        h.frame(vec![], false);
        assert!(!h.response.as_ref().unwrap().has_focus());
        if matches!(field, Field::Search) {
            // The search capsule's clear button is the next accessible control.
            h.frame(vec![key(Key::Tab, Modifiers::NONE)], false);
            h.frame(vec![], false);
        }
        assert_eq!(h.ctx.memory(egui::Memory::focused), h.next, "{field:?}");
    }
}

#[test]
fn search_clear_reports_a_change_and_keeps_keyboard_focus() {
    let mut h = Harness::new(Field::Search, "query");
    h.frame(vec![], true);
    let rect = h.response.as_ref().unwrap().rect;
    let pos = egui::pos2(rect.right() - 20.0, rect.center().y);
    for pressed in [true, false] {
        h.frame(
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
            false,
        );
    }
    assert!(h.text.is_empty());
    assert!(h.response.as_ref().unwrap().changed());
    assert!(h.response.as_ref().unwrap().has_focus());
}

#[cfg(feature = "accesskit")]
#[test]
fn password_accessibility_exposes_bullets_and_maps_selection_to_graphemes() {
    use egui::accesskit::{Action, ActionData, ActionRequest, Role, TextPosition, TextSelection};
    let mut h = Harness::new(Field::Password, "e\u{301}👩🏽‍💻🇹🇷");
    h.ctx.enable_accesskit();
    let out = h.frame(vec![], true);
    let tree = out.platform_output.accesskit_update.unwrap();
    assert!(!tree.nodes.iter().any(|(_, n)| n
        .value()
        .is_some_and(|s| s.contains("e\u{301}") || s.contains("👩"))));
    let (id, node) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.role() == Role::PasswordInput)
        .unwrap();
    assert_eq!(node.value(), Some("•••"));
    let child = node.text_selection().unwrap().focus.node;
    let content = tree.nodes.iter().find(|(id, _)| *id == child).unwrap();
    assert_eq!(content.1.value(), Some("•••"));
    assert_eq!(content.1.character_lengths(), &[3, 3, 3]);
    let selection = Event::AccessKitActionRequest(ActionRequest {
        action: Action::SetTextSelection,
        target: *id,
        data: Some(ActionData::SetTextSelection(TextSelection {
            anchor: TextPosition {
                node: child,
                character_index: 0,
            },
            focus: TextPosition {
                node: child,
                character_index: 1,
            },
        })),
    });
    h.frame(vec![selection, Event::Text("X".into())], false);
    assert_eq!(h.text, "X👩🏽‍💻🇹🇷");
}

#[cfg(feature = "accesskit")]
#[test]
fn accessibility_set_value_obeys_the_single_line_input_policy() {
    use egui::accesskit::{Action, ActionData, ActionRequest, Role};
    for field in FIELDS {
        let mut h = Harness::new(field, "old");
        h.ctx.enable_accesskit();
        let out = h.frame(vec![], true);
        let tree = out.platform_output.accesskit_update.unwrap();
        let (id, _) = tree
            .nodes
            .iter()
            .find(|(_, n)| matches!(n.role(), Role::TextInput | Role::PasswordInput))
            .unwrap();
        h.frame(
            vec![Event::AccessKitActionRequest(ActionRequest {
                action: Action::SetValue,
                target: *id,
                data: Some(ActionData::Value("e\u{301}\n新".into())),
            })],
            false,
        );
        assert_eq!(h.text, "e\u{301} 新");
        h.frame(vec![key(Key::Z, Modifiers::COMMAND)], false);
        assert_eq!(h.text, field.undone("e\u{301} 新", "old"));
    }
}

#[test]
fn existing_single_line_values_are_not_rewritten_for_display_or_copy() {
    for field in [Field::Text, Field::Search, Field::Mono] {
        let original = "a\r\ne\u{301}\u{2028}עברית";
        let mut h = Harness::new(field, original);
        h.frame(vec![], true);
        let out = h.frame(vec![key(Key::A, Modifiers::COMMAND), Event::Copy], false);
        assert_eq!(h.text, original);
        assert!(out
            .platform_output
            .commands
            .iter()
            .any(|c| matches!(c, egui::OutputCommand::CopyText(s) if s == original)));
    }
}
