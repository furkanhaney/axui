use super::*;
use crate::components::labels::A11y;
use crate::components::labels::Id;
use crate::components::labels::Placeholder;

fn frame(ctx: &egui::Context, events: Vec<egui::Event>, mut show: impl FnMut(&mut egui::Ui)) {
    let _ = ctx.run(
        egui::RawInput {
            events,
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| show(ui));
        },
    );
}

#[test]
fn displaying_imported_values_does_not_repair_them() {
    let ctx = crate::testing::drive::context();
    let mut number = -2.0;
    let mut choice = 99;
    let mut rgba = [193, 71, 29, 0];
    for _ in 0..3 {
        frame(&ctx, vec![], |ui| {
            assert!(!number_field(&mut number, A11y("Width"))
                .range(0.1..=10.0)
                .show(ui)
                .changed());
            assert!(!choice_field(
                ui,
                Id("choice"),
                &mut choice,
                A11y("Identity"),
                Placeholder("Missing identity"),
                [(1, "One"), (2, "Two")]
            )
            .changed());
            assert!(
                !crate::components::color::color_field(ui, &mut rgba, A11y("Body colour"))
                    .changed()
            );
        });
    }
    assert_eq!(number, -2.0);
    assert_eq!(choice, 99);
    assert_eq!(rgba, [193, 71, 29, 0]);
}

#[test]
fn opening_transparent_colour_preserves_hidden_channels() {
    let ctx = crate::testing::drive::context();
    let mut rgba = [193, 71, 29, 0];
    let mut center = egui::Pos2::ZERO;
    frame(&ctx, vec![], |ui| {
        center = crate::components::color::color_field(ui, &mut rgba, A11y("Body colour"))
            .rect
            .center();
    });
    frame(
        &ctx,
        vec![
            egui::Event::PointerMoved(center),
            egui::Event::PointerButton {
                pos: center,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: center,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
        |ui| {
            assert!(
                !crate::components::color::color_field(ui, &mut rgba, A11y("Body colour"))
                    .changed()
            );
        },
    );
    frame(&ctx, vec![], |ui| {
        assert!(
            !crate::components::color::color_field(ui, &mut rgba, A11y("Body colour")).changed()
        );
    });
    assert_eq!(rgba, [193, 71, 29, 0]);
}

#[test]
fn numeric_text_rejects_nonfinite_and_clamps_valid_edits() {
    let ctx = crate::testing::drive::context();
    let mut value = 2.0;
    let mut id = egui::Id::NULL;
    let mut changed = false;
    let mut show = |ui: &mut egui::Ui| {
        let response = number_field(&mut value, A11y("Width"))
            .range(0.1..=10.0)
            .show(ui);
        id = response.id;
        changed = response.changed();
    };
    frame(&ctx, vec![], &mut show);
    ctx.memory_mut(|memory| memory.request_focus(id));
    frame(&ctx, vec![], |ui| {
        number_field(&mut value, A11y("Width"))
            .range(0.1..=10.0)
            .show(ui);
    });
    for text in ["NaN", "inf", "-inf"] {
        frame(
            &ctx,
            vec![
                egui::Event::Key {
                    key: egui::Key::A,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::COMMAND,
                },
                egui::Event::Text(text.to_owned()),
            ],
            |ui| {
                changed = number_field(&mut value, A11y("Width"))
                    .range(0.1..=10.0)
                    .show(ui)
                    .changed();
            },
        );
        assert_eq!(value, 2.0);
        assert!(!changed);
    }
    frame(
        &ctx,
        vec![
            egui::Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            },
            egui::Event::Text("30".to_owned()),
        ],
        |ui| {
            changed = number_field(&mut value, A11y("Width"))
                .range(0.1..=10.0)
                .show(ui)
                .changed();
        },
    );
    assert_eq!(value, 10.0);
    assert!(changed);
}

#[cfg(feature = "accesskit")]
#[test]
fn numeric_accessibility_actions_obey_same_domain_contract() {
    let ctx = crate::testing::drive::context();
    ctx.enable_accesskit();
    let mut value = 2.0;
    let mut id = egui::Id::NULL;
    frame(&ctx, vec![], |ui| {
        id = number_field(&mut value, A11y("Width"))
            .unit("m")
            .range(0.1..=10.0)
            .show(ui)
            .id;
    });
    for (requested, expected) in [
        (f64::NAN, 2.0),
        (f64::INFINITY, 2.0),
        (30.0, 10.0),
        (-1.0, 0.1),
    ] {
        frame(
            &ctx,
            vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::SetValue,
                    target: egui::accesskit::NodeId(id.value()),
                    data: Some(egui::accesskit::ActionData::NumericValue(requested)),
                },
            )],
            |ui| {
                number_field(&mut value, A11y("Width"))
                    .unit("m")
                    .range(0.1..=10.0)
                    .show(ui);
            },
        );
        assert_eq!(value, expected);
    }
}

#[cfg(feature = "accesskit")]
#[test]
fn editors_expose_named_roles_and_current_values() {
    let mut width = 1.5;
    let mut selected = 2;
    let mut rgba = [200, 100, 50, 128];
    let tree = crate::testing::accessibility::tree_of(|ui| {
        number_field(&mut width, A11y("Width"))
            .unit("m")
            .range(0.1..=10.0)
            .show(ui);
        choice_field(
            ui,
            Id("identity"),
            &mut selected,
            A11y("Identity"),
            Placeholder("Missing"),
            [(1, "One"), (2, "Two")],
        );
        crate::components::color::color_field(ui, &mut rgba, A11y("Body colour"));
    });
    crate::testing::accessibility::assert_every_control_named(&tree, "shared editors");
    let node = |name| {
        &tree
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some(name))
            .unwrap()
            .1
    };
    assert_eq!(node("Width (m)").role(), egui::accesskit::Role::SpinButton);
    assert_eq!(node("Width (m)").numeric_value(), Some(1.5));
    assert_eq!(node("Width (m)").min_numeric_value(), Some(0.1));
    assert_eq!(node("Identity").role(), egui::accesskit::Role::ComboBox);
    assert_eq!(node("Identity").value(), Some("Two"));
    assert_eq!(node("Body colour").value(), Some("#C8643280"));
}

#[cfg(feature = "accesskit")]
#[test]
fn nonfinite_accessibility_input_cannot_cast_to_an_integer() {
    let ctx = crate::testing::drive::context();
    ctx.enable_accesskit();
    let mut value = 1920_u32;
    let mut id = egui::Id::NULL;
    frame(&ctx, vec![], |ui| {
        id = number_field(&mut value, A11y("Image width"))
            .range(1.0..=20000.0)
            .show(ui)
            .id;
    });
    for requested in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        frame(
            &ctx,
            vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::SetValue,
                    target: egui::accesskit::NodeId(id.value()),
                    data: Some(egui::accesskit::ActionData::NumericValue(requested)),
                },
            )],
            |ui| {
                assert!(!number_field(&mut value, A11y("Image width"))
                    .range(1.0..=20000.0)
                    .show(ui)
                    .changed());
            },
        );
        assert_eq!(value, 1920);
    }
}

#[test]
fn a_large_choice_filter_hides_nonmatches_without_changing_selection() {
    let ctx = crate::testing::drive::context();
    let names: Vec<_> = (0..20).map(|i| format!("Option {i}")).collect();
    let mut choice = 7;
    let mut combo = egui::Id::NULL;
    let mut filter = egui::Id::NULL;
    frame(&ctx, vec![], |ui| {
        filter = ui.make_persistent_id(("large", "choice-filter"));
        combo = choice_field(
            ui,
            Id("large"),
            &mut choice,
            A11y("Look"),
            Placeholder("Missing"),
            names.iter().enumerate().map(|(i, n)| (i, n.as_str())),
        )
        .id;
    });
    for query in ["Option 19", "no such option"] {
        egui::Popup::open_id(&ctx, combo.with("popup"));
        ctx.data_mut(|data| data.insert_temp(filter, query.to_owned()));
        let mut text = Vec::new();
        for _ in 0..3 {
            let out = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    assert!(!choice_field(
                        ui,
                        Id("large"),
                        &mut choice,
                        A11y("Look"),
                        Placeholder("Missing"),
                        names.iter().enumerate().map(|(i, n)| (i, n.as_str()))
                    )
                    .changed());
                });
            });
            text = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::epaint::Shape::Text(t) => Some(t.galley.text().to_owned()),
                    _ => None,
                })
                .collect();
        }
        assert_eq!(choice, 7);
        assert!(!text.iter().any(|t| t == "Option 18"), "{text:?}");
        let expected = if query == "Option 19" {
            "Option 19"
        } else {
            "No matching choices"
        };
        assert!(text.iter().any(|t| t == expected), "{text:?}");
    }
}

#[test]
fn clicking_the_filter_keeps_a_large_choice_popup_open() {
    let ctx = crate::testing::drive::context();
    let names: Vec<_> = (0..20).map(|i| format!("Option {i}")).collect();
    let mut choice = 7;
    let mut rect = egui::Rect::NOTHING;
    let mut combo = egui::Id::NULL;
    let mut show = |ui: &mut egui::Ui| {
        let response = choice_field(
            ui,
            Id("large"),
            &mut choice,
            A11y("Look"),
            Placeholder("Missing"),
            names.iter().enumerate().map(|(i, n)| (i, n.as_str())),
        );
        rect = response.rect;
        combo = response.id;
    };
    frame(&ctx, vec![], &mut show);
    // Open the same popup the pointer would open, then let it settle its bounds.
    egui::Popup::open_id(&ctx, combo.with("popup"));
    for _ in 0..3 {
        frame(&ctx, vec![], |ui| {
            choice_field(
                ui,
                Id("large"),
                &mut choice,
                A11y("Look"),
                Placeholder("Missing"),
                names.iter().enumerate().map(|(i, n)| (i, n.as_str())),
            );
        });
    }
    let pos = rect.left_bottom() + egui::vec2(70., 22.);
    for pressed in [true, false] {
        frame(
            &ctx,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            |ui| {
                choice_field(
                    ui,
                    Id("large"),
                    &mut choice,
                    A11y("Look"),
                    Placeholder("Missing"),
                    names.iter().enumerate().map(|(i, n)| (i, n.as_str())),
                );
            },
        );
    }
    assert!(egui::Popup::is_id_open(&ctx, combo.with("popup")));
    assert_eq!(choice, 7);
}
