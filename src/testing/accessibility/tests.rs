use super::*;
use crate::design::icons::logical;

fn wcag_component_specimen(toggle: bool, level: f64, text: &str) -> TreeUpdate {
    let mut level = level;
    let mut text = text.to_owned();
    tree_of(|ui| {
        crate::components::button_primary(ui, 120.0, "Save");
        crate::components::settings::toggle_chip(ui, "Grid", toggle);
        crate::components::slider(
            ui,
            crate::components::labels::A11y("Volume"),
            &mut level,
            0.0..=100.0,
            "%",
        );
        crate::components::text_field(
            ui,
            &mut text,
            220.0,
            crate::components::labels::A11y("Project name"),
            crate::components::labels::Placeholder("Name"),
        );
        let combo = egui::ComboBox::from_id_salt("theme-contract")
            .selected_text("Dark")
            .show_ui(ui, |ui| {
                ui.label("Dark");
            })
            .response;
        crate::components::a11y_combo(&combo, "Theme");
    })
}

fn wcag_component_expectations<'a>(
    toggle: bool,
    level: f64,
    text: &'a str,
) -> [ExpectedComponent<'a>; 5] {
    [
        ExpectedComponent::button("Save"),
        ExpectedComponent::toggled(
            "Grid",
            Role::CheckBox,
            if toggle {
                Toggled::True
            } else {
                Toggled::False
            },
        ),
        ExpectedComponent::numeric("Volume", Role::Slider, level),
        ExpectedComponent::text("Project name", Role::TextInput, text),
        ExpectedComponent::text("Theme", Role::ComboBox, "Dark"),
    ]
}

#[test]
fn wcag_4_1_2_component_specimen_exposes_exact_name_role_and_value() {
    let tree = wcag_component_specimen(true, 40.0, "Atlas");
    let mut faults = wcag_4_1_2_faults(&tree);
    faults.extend(component_contract_faults(
        &tree,
        &wcag_component_expectations(true, 40.0, "Atlas"),
    ));
    assert!(
        faults.is_empty(),
        "kit component specimen violates WCAG 2.2 SC 4.1.2: {faults:#?}"
    );
}

#[test]
fn wcag_4_1_2_tree_updates_carry_changed_state_and_values() {
    let before = wcag_component_specimen(false, 20.0, "Atlas");
    let after = wcag_component_specimen(true, 80.0, "Rasat");
    let faults = [
        (before, wcag_component_expectations(false, 20.0, "Atlas")),
        (after, wcag_component_expectations(true, 80.0, "Rasat")),
    ]
    .into_iter()
    .flat_map(|(tree, expected)| {
        let mut faults = wcag_4_1_2_faults(&tree);
        faults.extend(component_contract_faults(&tree, &expected));
        faults
    })
    .collect::<Vec<_>>();
    assert!(
        faults.is_empty(),
        "changed component state did not reach the accessibility tree: {faults:#?}"
    );
}

#[test]
fn wcag_4_1_2_advertised_set_value_actions_change_kit_controls() {
    use egui::accesskit::{Action, ActionData, ActionRequest};

    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::design::typography::install_fonts(&ctx);
    let mut level = 20.0_f64;
    let mut quality = 0_usize;
    let mut name = "Atlas".to_owned();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 240.0));
    let settled = {
        let mut run = |events: Vec<egui::Event>| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        crate::components::slider(
                            ui,
                            crate::components::labels::A11y("Volume"),
                            &mut level,
                            0.0..=100.0,
                            "%",
                        );
                        if let Some(next) = crate::components::controls::stepped_slider(
                            ui,
                            "Quality",
                            &[(0.0, "Low"), (1.0, "Medium"), (2.0, "High")],
                            quality,
                        ) {
                            quality = next;
                        }
                        crate::components::text_field(
                            ui,
                            &mut name,
                            220.0,
                            crate::components::labels::A11y("Project name"),
                            crate::components::labels::Placeholder("Name"),
                        );
                    });
                },
            )
        };

        let _ = run(Vec::new());
        let warm = run(Vec::new())
            .platform_output
            .accesskit_update
            .expect("the warm frame produces the component tree");
        let id = |label: &str| {
            warm.nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label))
                .map_or_else(|| panic!("no component named {label:?}"), |(id, _)| *id)
        };
        let volume = id("Volume");
        let quality_control = id("Quality");
        let project_name = id("Project name");

        let _ = run(vec![
            egui::Event::AccessKitActionRequest(ActionRequest {
                target: volume,
                action: Action::SetValue,
                data: Some(ActionData::NumericValue(73.0)),
            }),
            egui::Event::AccessKitActionRequest(ActionRequest {
                target: quality_control,
                action: Action::SetValue,
                data: Some(ActionData::NumericValue(2.0)),
            }),
            egui::Event::AccessKitActionRequest(ActionRequest {
                target: project_name,
                action: Action::SetValue,
                data: Some(ActionData::Value("Rasat".into())),
            }),
        ]);
        run(Vec::new())
            .platform_output
            .accesskit_update
            .expect("the changed frame produces the component tree")
    };

    assert_eq!(level, 73.0, "AccessKit SetValue must move the slider");
    assert_eq!(
        quality, 2,
        "AccessKit SetValue must move the stepped slider"
    );
    assert_eq!(name, "Rasat", "AccessKit SetValue must edit the field");
    assert_wcag_4_1_2(
        &settled,
        &[
            ExpectedComponent::numeric("Volume", Role::Slider, 73.0),
            ExpectedComponent::numeric("Quality", Role::Slider, 2.0),
            ExpectedComponent::text("Project name", Role::TextInput, "Rasat"),
        ],
        "kit programmatic SetValue specimen",
    );
}

#[test]
fn wcag_4_1_2_contract_rejects_a_wrong_role_and_value() {
    let tree = wcag_component_specimen(true, 40.0, "Atlas");
    let faults = component_contract_faults(
        &tree,
        &[
            ExpectedComponent::numeric("Volume", Role::SpinButton, 41.0),
            ExpectedComponent::button("Project name"),
        ],
    );
    assert_eq!(
        faults.len(),
        4,
        "role and value must each fail: {faults:#?}"
    );
    assert!(faults.iter().any(|fault| fault.contains("SpinButton")));
    assert!(faults.iter().any(|fault| fault.contains("41.0")));
    assert!(faults.iter().any(|fault| fault.contains("Project name")));
}

#[test]
#[should_panic(expected = "empty WCAG component contract")]
fn wcag_4_1_2_contract_refuses_a_vacuous_roster() {
    let tree = wcag_component_specimen(true, 40.0, "Atlas");
    let _ = component_contract_faults(&tree, &[]);
}

#[test]
fn wcag_4_1_3_contract_rejects_missing_semantics_and_a_static_message() {
    use egui::accesskit::Live;

    let mut incomplete = Node::new(Role::Status);
    incomplete.set_label("Saved");
    incomplete.add_action(egui::accesskit::Action::Focus);
    let incomplete = synthetic_tree(vec![incomplete]);
    let faults = status_message_faults(&incomplete, &[ExpectedStatusMessage::polite("Saved")]);
    assert!(
        faults.iter().any(|fault| fault.contains("live=None")),
        "{faults:#?}"
    );
    assert!(
        faults.iter().any(|fault| fault.contains("not atomic")),
        "{faults:#?}"
    );
    assert!(
        faults.iter().any(|fault| fault.contains("Focus action")),
        "{faults:#?}"
    );

    let mut complete = Node::new(Role::Status);
    complete.set_label("Saved");
    complete.set_live(Live::Polite);
    complete.set_live_atomic();
    let complete = synthetic_tree(vec![complete]);
    let faults = status_message_update_faults(
        &complete,
        &complete,
        &[ExpectedStatusMessage::polite("Saved")],
        &["Saved"],
    );
    assert!(
        faults
            .iter()
            .any(|fault| fault.contains("proves no update")),
        "{faults:#?}"
    );

    let faults =
        status_message_faults(&complete, &[ExpectedStatusMessage::new("Saved", Live::Off)]);
    assert!(
        faults.iter().any(|fault| fault.contains("Live::Off")),
        "{faults:#?}"
    );

    let status_tree = |messages: &[&str]| {
        let mut nodes = vec![Node::new(Role::Window)];
        for message in messages {
            let mut status = Node::new(Role::Status);
            status.set_label(*message);
            status.set_live(Live::Polite);
            status.set_live_atomic();
            nodes.push(status);
        }
        synthetic_tree(nodes)
    };
    let faults = status_message_update_faults(
        &status_tree(&["Saved"]),
        &status_tree(&["Saved", "Indexed"]),
        &[
            ExpectedStatusMessage::polite("Saved"),
            ExpectedStatusMessage::polite("Indexed"),
        ],
        &["Indexed"],
    );
    assert!(
        faults.is_empty(),
        "a retained status and a new status must be a valid stack update: {faults:#?}"
    );
}

#[test]
#[should_panic(expected = "empty WCAG 4.1.3 status-message roster")]
fn wcag_4_1_3_contract_refuses_a_vacuous_roster() {
    let _ = status_message_faults(&synthetic_tree(Vec::new()), &[]);
}

fn label_in_name_specimen() -> TreeUpdate {
    tree_of(|ui| {
        crate::components::button_primary(ui, 120.0, "Save");
        let response = crate::components::button_secondary(ui, 180.0, "Delete project");
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Delete project permanently")
        });
    })
}

#[test]
fn wcag_2_5_3_visible_labels_are_contained_in_accessible_names() {
    let tree = label_in_name_specimen();
    let faults = label_in_name_faults(
        &tree,
        &[
            ExpectedLabelInName::new("Save", "Save", Role::Button),
            ExpectedLabelInName::new("Delete project", "Delete project permanently", Role::Button),
        ],
    );
    assert!(
        faults.is_empty(),
        "valid label/name pairs failed: {faults:#?}"
    );
}

#[test]
fn wcag_2_5_3_ignores_case_and_ordinary_punctuation_but_preserves_word_order() {
    assert!(crate::components::labels::accessible_name_contains_label(
        "First Name:",
        "Enter FIRST name"
    ));
    assert!(!crate::components::labels::accessible_name_contains_label(
        "Delete project",
        "Project deletion"
    ));
}

#[test]
fn wcag_2_5_3_rejects_a_visible_label_missing_from_the_name() {
    let tree = label_in_name_specimen();
    let faults = label_in_name_faults(
        &tree,
        &[ExpectedLabelInName::new(
            "Remove project",
            "Delete project permanently",
            Role::Button,
        )],
    );
    assert_eq!(faults.len(), 1, "one mismatch must produce one fault");
    assert!(faults[0].contains("Remove project"), "{faults:#?}");
}

#[test]
#[should_panic(expected = "empty WCAG 2.5.3 label-in-name contract")]
fn wcag_2_5_3_refuses_a_vacuous_roster() {
    let tree = label_in_name_specimen();
    let _ = label_in_name_faults(&tree, &[]);
}

#[test]
fn wcag_2_5_3_dual_label_kit_apis_reject_mismatches_at_the_owner() {
    type Draw = Box<dyn Fn(&mut egui::Ui)>;
    let cases: Vec<(&str, Draw)> = vec![
        (
            "toolbar action",
            Box::new(|ui| {
                crate::components::toolbar_action(
                    ui,
                    crate::design::icons::Icon::Copy,
                    "Export",
                    crate::components::labels::A11y("Choose format"),
                    crate::components::labels::Tooltip("Export"),
                    crate::components::ToolbarActionKind::Neutral,
                );
            }),
        ),
        (
            "minimum-width toolbar action",
            Box::new(|ui| {
                crate::components::toolbar_action_min_width(
                    ui,
                    crate::design::icons::Icon::Copy,
                    "Export",
                    crate::components::labels::A11y("Choose format"),
                    crate::components::labels::Tooltip("Export"),
                    crate::components::ToolbarActionKind::Neutral,
                    120.0,
                );
            }),
        ),
        (
            "toolbar toggle",
            Box::new(|ui| {
                crate::components::toolbar_toggle(
                    ui,
                    crate::design::icons::Icon::Grid,
                    "Grid",
                    crate::components::labels::A11y("Change layout"),
                    crate::components::labels::Tooltip("Grid"),
                    false,
                );
            }),
        ),
        (
            "named chip",
            Box::new(|ui| {
                crate::components::chip_named(
                    ui,
                    "Export",
                    crate::components::labels::A11y("Choose format"),
                    crate::components::ChipKind::Neutral,
                );
            }),
        ),
        (
            "named band chip",
            Box::new(|ui| {
                crate::components::band_chip_named(
                    ui,
                    "Completed",
                    crate::components::labels::A11y("Show finished tasks"),
                    false,
                );
            }),
        ),
        (
            "split primary action",
            Box::new(|ui| {
                crate::components::controls::toolbar_split_action(
                    ui,
                    crate::components::controls::ToolbarSplitSegment {
                        icon: crate::design::icons::Icon::SortAsc,
                        accessible_label: "Choose sort key",
                        tooltip: "Choose sort key",
                    },
                    "Name",
                    crate::components::controls::ToolbarSplitSegment {
                        icon: crate::design::icons::Icon::ArrowDown,
                        accessible_label: "Sort direction",
                        tooltip: "Sort direction",
                    },
                    100.0,
                );
            }),
        ),
    ];

    for (case, draw) in cases {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = tree_of(|ui| draw(ui));
        }));
        assert!(
            result.is_err(),
            "{case} accepted a visible label absent from its accessible name"
        );
    }
}

#[test]
fn wcag_2_5_8_target_size_specimen_is_green() {
    let tree = synthetic_tree(vec![
        target_node("Save", Role::Button, 0.0, 0.0, 24.0, 24.0),
        target_node("Tiny spaced", Role::Button, 40.0, 0.0, 16.0, 16.0),
        target_node("Inline link", Role::Button, 80.0, 0.0, 8.0, 8.0),
        target_node("Platform date", Role::Button, 100.0, 0.0, 8.0, 8.0),
        target_node("Map pin", Role::Button, 120.0, 0.0, 8.0, 8.0),
        target_node("Quick save", Role::Button, 140.0, 0.0, 8.0, 8.0),
        target_node("Save from menu", Role::Button, 160.0, 0.0, 24.0, 24.0),
    ]);
    let expected = [
        ExpectedTarget::required("Save", Role::Button),
        ExpectedTarget::spacing("Tiny spaced", Role::Button),
        ExpectedTarget::inline("Inline link", Role::Button),
        ExpectedTarget::user_agent_control("Platform date", Role::Button),
        ExpectedTarget::essential("Map pin", Role::Button, "map location is the data"),
        ExpectedTarget::equivalent("Quick save", Role::Button, "Save from menu"),
        ExpectedTarget::required("Save from menu", Role::Button),
    ];
    let faults = target_size_faults(&tree, &expected);
    assert!(faults.is_empty(), "{faults:#?}");
    assert_wcag_2_5_8(&tree, &expected, "kit target-size specimen");
}

#[test]
fn wcag_2_5_8_reads_actual_rendered_kit_bounds() {
    let tree = tree_of(|ui| {
        crate::components::button_secondary(ui, 80.0, "Save");
    });
    let expected = [ExpectedTarget::required("Save", Role::Button)];
    let faults = target_size_faults(&tree, &expected);
    assert!(faults.is_empty(), "{faults:#?}");
    assert_wcag_2_5_8(&tree, &expected, "rendered kit button");
}

#[test]
fn wcag_2_5_8_rejects_an_undersized_required_target() {
    let tree = synthetic_tree(vec![target_node(
        "Too small",
        Role::Button,
        0.0,
        0.0,
        23.9,
        24.0,
    )]);
    let faults = target_size_faults(
        &tree,
        &[ExpectedTarget::required("Too small", Role::Button)],
    );
    assert_eq!(faults.len(), 1, "{faults:#?}");
    assert!(faults[0].contains("23.9") && faults[0].contains("24x24"));
}

#[test]
fn wcag_2_5_8_spacing_circle_rejects_a_close_neighbor() {
    let tree = synthetic_tree(vec![
        target_node("Small one", Role::Button, 0.0, 0.0, 8.0, 8.0),
        target_node("Small two", Role::Button, 20.0, 0.0, 8.0, 8.0),
    ]);
    let faults = target_size_faults(
        &tree,
        &[
            ExpectedTarget::spacing("Small one", Role::Button),
            ExpectedTarget::spacing("Small two", Role::Button),
        ],
    );
    assert_eq!(faults.len(), 1, "{faults:#?}");
    assert!(faults[0].contains("Small one") && faults[0].contains("Small two"));
}

#[test]
fn wcag_2_5_8_equivalent_exception_requires_a_large_alternative() {
    let tree = synthetic_tree(vec![
        target_node("Small save", Role::Button, 0.0, 0.0, 8.0, 8.0),
        target_node("Large save", Role::Button, 40.0, 0.0, 8.0, 24.0),
    ]);
    let faults = target_size_faults(
        &tree,
        &[
            ExpectedTarget::equivalent("Small save", Role::Button, "Large save"),
            ExpectedTarget::required("Large save", Role::Button),
        ],
    );
    assert_eq!(
        faults.len(),
        2,
        "both the alternative and its own size are wrong: {faults:#?}"
    );
    assert!(faults.iter().any(|fault| fault.contains("equivalent")));
    assert!(faults.iter().any(|fault| fault.contains("Large save")));
}

#[test]
fn wcag_2_5_8_roster_rejects_missing_and_extra_targets() {
    let tree = synthetic_tree(vec![
        target_node("Save", Role::Button, 0.0, 0.0, 24.0, 24.0),
        target_node("Delete", Role::Button, 40.0, 0.0, 24.0, 24.0),
    ]);
    let faults = target_size_faults(&tree, &[ExpectedTarget::required("Save", Role::Button)]);
    assert_eq!(faults.len(), 1, "{faults:#?}");
    assert!(faults[0].contains("Delete"));
}

#[test]
#[should_panic(expected = "empty WCAG 2.5.8 target roster")]
fn wcag_2_5_8_refuses_a_vacuous_roster() {
    let tree = synthetic_tree(vec![target_node(
        "Save",
        Role::Button,
        0.0,
        0.0,
        24.0,
        24.0,
    )]);
    let _ = target_size_faults(&tree, &[]);
}

/// The Kit's keyboard specimen deliberately drives ordinary key events, not only AccessKit
/// action requests. The latter prove a screen reader can request a value; these prove a person
/// who only has a keyboard can activate, adjust, edit, and then leave the shared controls.
#[test]
fn wcag_2_1_keyboard_specimen_drives_operations_and_leaves_focus() {
    fn run(
        ctx: &egui::Context,
        screen: egui::Rect,
        events: Vec<egui::Event>,
        saved: &mut bool,
        volume: &mut i32,
        project: &mut String,
    ) -> [egui::Id; 4] {
        let mut ids = [egui::Id::NULL; 4];
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let save = crate::components::button_primary(ui, 120.0, "Save");
                    ids[0] = save.id;
                    *saved |= save.clicked();
                    let slider = crate::components::slider(
                        ui,
                        crate::components::labels::A11y("Volume"),
                        volume,
                        0..=100,
                        "%",
                    );
                    ids[1] = slider.id;
                    let project_field = crate::components::text_field(
                        ui,
                        project,
                        220.0,
                        crate::components::labels::A11y("Project name"),
                        crate::components::labels::Placeholder("Name"),
                    );
                    ids[2] = project_field.id;
                    ids[3] = crate::components::button_secondary(ui, 120.0, "Next").id;
                });
            },
        );
        ids
    }

    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 280.0));
    let mut saved = false;
    let mut volume = 20_i32;
    let mut project = String::new();

    // First frame assigns stable widget IDs; the next makes each requested focus current.
    let [save_id, volume_id, project_id, next_id] = run(
        &ctx,
        screen,
        Vec::new(),
        &mut saved,
        &mut volume,
        &mut project,
    );
    ctx.memory_mut(|memory| memory.request_focus(save_id));
    let _ = run(
        &ctx,
        screen,
        Vec::new(),
        &mut saved,
        &mut volume,
        &mut project,
    );
    let _ = run(
        &ctx,
        screen,
        vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: Some(egui::Key::Enter),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        &mut saved,
        &mut volume,
        &mut project,
    );

    ctx.memory_mut(|memory| memory.request_focus(volume_id));
    let _ = run(
        &ctx,
        screen,
        Vec::new(),
        &mut saved,
        &mut volume,
        &mut project,
    );
    let _ = run(
        &ctx,
        screen,
        vec![egui::Event::Key {
            key: egui::Key::ArrowRight,
            physical_key: Some(egui::Key::ArrowRight),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        &mut saved,
        &mut volume,
        &mut project,
    );

    ctx.memory_mut(|memory| memory.request_focus(project_id));
    let _ = run(
        &ctx,
        screen,
        Vec::new(),
        &mut saved,
        &mut volume,
        &mut project,
    );
    let _ = run(
        &ctx,
        screen,
        vec![egui::Event::Text("Atlas".into())],
        &mut saved,
        &mut volume,
        &mut project,
    );
    let _ = run(
        &ctx,
        screen,
        vec![egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: Some(egui::Key::Tab),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        &mut saved,
        &mut volume,
        &mut project,
    );
    let escaped = ctx.memory(egui::Memory::focused) == Some(next_id);

    // Keep these direct assertions as well as the reusable roster below. The roster produces
    // consumer-grade diagnostics; these make the event-driven specimen itself non-hollow.
    assert!(saved, "Enter must activate the focused Save button");
    assert_eq!(
        volume, 21,
        "ArrowRight must increment the focused custom slider"
    );
    assert_eq!(
        project, "Atlas",
        "keyboard text must reach the focused field"
    );
    assert!(escaped, "Tab must move focus from Project name to Next");
    assert_wcag_2_1_1(
        &[
            KeyboardOperation::new("Save", "activate", saved),
            KeyboardOperation::new("Volume", "increment", volume == 21),
            KeyboardOperation::new("Project name", "enter text", project == "Atlas"),
        ],
        "kit keyboard specimen",
    );
    assert_wcag_2_1_2(
        &[KeyboardExit::new("Project name", "Next", escaped)],
        "kit keyboard specimen",
    );
}

#[test]
fn wcag_2_1_contracts_reject_failed_operations_and_exits() {
    let keyboard = keyboard_operation_faults(&[KeyboardOperation::new("Save", "activate", false)]);
    assert_eq!(keyboard.len(), 1, "a failed operation must be reported");
    assert!(keyboard[0].contains("Save"), "{keyboard:#?}");
    let trap = keyboard_exit_faults(&[KeyboardExit::new("Project name", "Next", false)]);
    assert_eq!(trap.len(), 1, "a focus trap must be reported");
    assert!(trap[0].contains("Project name"), "{trap:#?}");
}

#[test]
#[should_panic(expected = "empty WCAG 2.1.1 keyboard-operation roster")]
fn wcag_2_1_1_refuses_a_vacuous_roster() {
    let _ = keyboard_operation_faults(&[]);
}

#[test]
#[should_panic(expected = "empty WCAG 2.1.2 keyboard-exit roster")]
fn wcag_2_1_2_refuses_a_vacuous_roster() {
    let _ = keyboard_exit_faults(&[]);
}

/// SC 2.4.3 needs the whole route, not merely the one escape proven for SC 2.1.2 above. This
/// frame deliberately interleaves a command, a value, a text entry, and a next action so an
/// accidental reorder changes both what a person reaches and what they can do next.
#[test]
fn wcag_2_4_3_focus_order_specimen_drives_tab_and_shift_tab_to_exact_accesskit_nodes() {
    fn run(
        ctx: &egui::Context,
        screen: egui::Rect,
        events: Vec<egui::Event>,
    ) -> ([egui::Id; 4], TreeUpdate) {
        let mut ids = [egui::Id::NULL; 4];
        let mut volume = 20_i32;
        let mut project = String::new();
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ids[0] = crate::components::button_primary(ui, 120.0, "Save").id;
                    ids[1] = crate::components::slider(
                        ui,
                        crate::components::labels::A11y("Volume"),
                        &mut volume,
                        0..=100,
                        "%",
                    )
                    .id;
                    ids[2] = crate::components::text_field(
                        ui,
                        &mut project,
                        220.0,
                        crate::components::labels::A11y("Project name"),
                        crate::components::labels::Placeholder("Name"),
                    )
                    .id;
                    ids[3] = crate::components::button_secondary(ui, 120.0, "Next").id;
                });
            },
        );
        let tree = output
            .platform_output
            .accesskit_update
            .expect("every focused specimen frame produces an AccessKit tree");
        (ids, tree)
    }

    let key = |key, modifiers| egui::Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers,
    };
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::design::typography::install_fonts(&ctx);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 280.0));

    // Let the real controls register their focus interest before placing focus on the first
    // stop. Every later state below is reached only through an ordinary Tab or Shift+Tab event.
    let (ids, _) = run(&ctx, screen, Vec::new());
    ctx.memory_mut(|memory| memory.request_focus(ids[0]));
    let (_, save) = run(&ctx, screen, Vec::new());
    let (_, volume) = run(
        &ctx,
        screen,
        vec![key(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    let (_, project_name) = run(
        &ctx,
        screen,
        vec![key(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    let (_, next) = run(
        &ctx,
        screen,
        vec![key(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    let _ = run(
        &ctx,
        screen,
        vec![key(egui::Key::Tab, egui::Modifiers::SHIFT)],
    );
    // egui intentionally applies Previous on the following frame so the destination receives
    // `gained_focus`; capture that settled post-event state rather than confusing its transient
    // source frame with the keyboard route.
    let (_, project_name_back) = run(&ctx, screen, Vec::new());
    let _ = run(
        &ctx,
        screen,
        vec![key(egui::Key::Tab, egui::Modifiers::SHIFT)],
    );
    let (_, volume_back) = run(&ctx, screen, Vec::new());
    let _ = run(
        &ctx,
        screen,
        vec![key(egui::Key::Tab, egui::Modifiers::SHIFT)],
    );
    let (_, save_back) = run(&ctx, screen, Vec::new());

    let forward = vec![save, volume, project_name, next];
    let backward = vec![
        // The first reverse observation is the destination after a real Shift+Tab from Next.
        project_name_back,
        volume_back,
        save_back,
    ];
    let forward_expected = [
        ExpectedFocusOrder::new("Save", Role::Button, "save action before its settings"),
        ExpectedFocusOrder::new("Volume", Role::Slider, "adjust the saved project's volume"),
        ExpectedFocusOrder::new(
            "Project name",
            Role::TextInput,
            "enter the project's identifying text",
        ),
        ExpectedFocusOrder::new("Next", Role::Button, "continue after the project fields"),
    ];
    let backward_expected = [
        ExpectedFocusOrder::new(
            "Project name",
            Role::TextInput,
            "return from continuation to the preceding text field",
        ),
        ExpectedFocusOrder::new("Volume", Role::Slider, "return to the preceding setting"),
        ExpectedFocusOrder::new("Save", Role::Button, "return to the preceding action"),
    ];

    // This exact ID join prevents a label-compatible but different accessible node from
    // satisfying the trace. The reusable contract below independently checks name, role,
    // nonempty meaning, ordering, and tree-focus membership.
    for (tree, id) in forward.iter().zip(ids) {
        assert_eq!(
            tree.focus,
            egui::accesskit::NodeId(id.value()),
            "the focused AccessKit node must be this rendered Kit response"
        );
    }
    for (tree, id) in backward.iter().zip(ids[..3].iter().rev()) {
        let focused_name = tree
            .nodes
            .iter()
            .find(|(node_id, _)| *node_id == tree.focus)
            .and_then(|(_, node)| node.label())
            .unwrap_or("<unnamed>");
        assert_eq!(
            tree.focus,
            egui::accesskit::NodeId(id.value()),
            "Shift+Tab must land on the exact preceding rendered Kit response; it reached {focused_name:?}"
        );
    }
    assert_wcag_2_4_3(
        &forward,
        &forward_expected,
        "kit focus-order specimen · Tab",
    );
    assert_wcag_2_4_3(
        &backward,
        &backward_expected,
        "kit focus-order specimen · Shift+Tab",
    );

    // Red before green: every frame is real and every node exists, but the intended ordering is
    // deliberately wrong. SC 2.1.2 would still accept this route because focus leaves each stop.
    let reordered = [
        forward_expected[0],
        forward_expected[2],
        forward_expected[1],
        forward_expected[3],
    ];
    let faults = focus_order_faults(&forward, &reordered);
    assert_eq!(
        faults.len(),
        2,
        "the two reordered stops must be red: {faults:#?}"
    );
    assert!(faults
        .iter()
        .all(|fault| fault.contains("focused component")));

    let shortened = focus_order_faults(&forward[..3], &forward_expected);
    assert_eq!(
        shortened.len(),
        1,
        "a deleted trace stop must be red: {shortened:#?}"
    );
    assert!(shortened[0].contains("3 captured focus states"));

    let no_intent = [ExpectedFocusOrder::new("Save", Role::Button, "")];
    let no_intent_faults = focus_order_faults(&forward[..1], &no_intent);
    assert_eq!(
        no_intent_faults.len(),
        1,
        "an unexplained route stop is red"
    );
    assert!(no_intent_faults[0].contains("no declared meaning"));

    let empty = std::panic::catch_unwind(|| focus_order_faults(&forward, &[]));
    assert!(empty.is_err(), "an empty focus-order roster must stay red");
}

struct FocusedRender {
    tree: TreeUpdate,
    shapes: Vec<egui::epaint::ClippedShape>,
    screen: egui::Rect,
    obscurer: Option<egui::Rect>,
}

/// Drive one real Kit frame into a named keyboard-focus state, then capture the subsequent
/// settled frame's AccessKit tree and paint output. `cover` is a deliberately author-painted
/// overlay, used below for the required red-before-green 2.4.11 witness.
fn focused_component_render(expected: ExpectedFocus<'_>, cover: bool) -> FocusedRender {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::design::typography::install_fonts(&ctx);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(760.0, 520.0));
    let focused_rect = std::cell::Cell::new(egui::Rect::NOTHING);
    let draw = |ctx: &egui::Context, request_focus: bool| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let focus = |response: &egui::Response, name: &str| {
                        if expected.name == name {
                            focused_rect.set(response.rect);
                            if request_focus {
                                response.request_focus();
                            }
                        }
                    };
                    let save = crate::components::button_primary(ui, 120.0, "Save");
                    focus(&save, "Save");
                    let cancel = crate::components::button_secondary(ui, 120.0, "Cancel");
                    focus(&cancel, "Cancel");
                    let export = crate::components::toolbar_action(
                        ui,
                        crate::design::icons::Icon::Copy,
                        "Export",
                        crate::components::labels::A11y("Export dataset"),
                        crate::components::labels::Tooltip("Export dataset"),
                        crate::components::ToolbarActionKind::Neutral,
                    );
                    focus(&export, "Export dataset");
                    let mut volume = 40.0;
                    let volume = crate::components::slider(
                        ui,
                        crate::components::labels::A11y("Volume"),
                        &mut volume,
                        0.0..=100.0,
                        "%",
                    );
                    focus(&volume, "Volume");
                    let mut name = "Atlas".to_owned();
                    let name = crate::components::text_field(
                        ui,
                        &mut name,
                        240.0,
                        crate::components::labels::A11y("Project name"),
                        crate::components::labels::Placeholder("Name"),
                    );
                    focus(&name, "Project name");
                    if cover && focused_rect.get().is_finite() {
                        ui.painter().rect_filled(
                            focused_rect.get(),
                            0.0,
                            crate::design::palette::current().bg,
                        );
                    }
                });
            },
        )
    };

    let _ = draw(&ctx, false);
    let _ = draw(&ctx, true);
    let output = draw(&ctx, false);
    FocusedRender {
        tree: output
            .platform_output
            .accesskit_update
            .expect("a settled focused frame produces an AccessKit tree"),
        shapes: output.shapes,
        screen,
        obscurer: cover.then(|| focused_rect.get()),
    }
}

#[test]
fn wcag_2_4_focus_specimen_drives_focus_and_paints_a_shared_visible_indicator() {
    let expectations = [
        ExpectedFocus::new("Save", Role::Button),
        ExpectedFocus::new("Cancel", Role::Button),
        ExpectedFocus::new("Export dataset", Role::Button),
        ExpectedFocus::new("Volume", Role::Slider),
        ExpectedFocus::new("Project name", Role::TextInput),
    ];
    for expected in expectations {
        let render = focused_component_render(expected, false);
        assert_wcag_2_4_7(&render.tree, expected, &render.shapes, "kit focus specimen");
        assert_wcag_2_4_11(
            &render.tree,
            expected,
            logical(render.screen),
            &[],
            "kit focus specimen",
        );
    }
}

#[test]
fn wcag_2_4_focus_contract_rejects_missing_indicator_and_an_author_overlay() {
    let expected = ExpectedFocus::new("Save", Role::Button);
    let clear = focused_component_render(expected, false);
    let no_indicator = focus_visible_faults(&clear.tree, expected, &[]);
    assert_eq!(no_indicator.len(), 1, "a focused node without paint is red");
    assert!(
        no_indicator[0].contains("focus indicator"),
        "{no_indicator:#?}"
    );

    let covered = focused_component_render(expected, true);
    let obscurer = covered
        .obscurer
        .expect("the red specimen paints an overlay");
    assert!(
        covered.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Rect(shape)
                if shape.rect == obscurer && shape.fill == crate::design::palette::current().bg
        )),
        "the red 2.4.11 witness must be an actual post-control paint, not invented geometry"
    );
    let obscured = focus_not_obscured_faults(
        &covered.tree,
        expected,
        logical(covered.screen),
        &[logical(obscurer)],
    );
    assert_eq!(obscured.len(), 1, "a full author overlay is red");
    assert!(obscured[0].contains("entirely covered"), "{obscured:#?}");

    let partial = egui::Rect::from_min_max(obscurer.min, obscurer.center());
    assert!(
        focus_not_obscured_faults(
            &clear.tree,
            expected,
            logical(clear.screen),
            &[logical(partial)]
        )
        .is_empty(),
        "SC 2.4.11 minimum permits a meaningful visible fragment; enhanced is a separate criterion"
    );
}

/// The kit's own controls, swept by the gate the kit publishes. This is the test that keeps
/// the NEXT control honest: a hand-painted click target added without its `a11y_*` call
/// lands here as a role and a rect, before it reaches any of the sixteen apps.
#[test]
fn every_kit_control_names_itself() {
    let tree = tree_of(|ui| {
        crate::components::button_primary(ui, 120.0, "Import");
        crate::components::button_secondary(ui, 120.0, "Cancel");
        crate::components::toolbar_menu_item(
            ui,
            crate::design::icons::Icon::Gear,
            "Settings",
            false,
        );
        crate::components::settings::toggle_chip(ui, "Smooth edges", true);
        crate::components::settings::seg_pick(ui, &[("Task", true), ("Project", false)]);
        crate::components::choice_pill(
            ui,
            "Recent",
            false,
            crate::design::geometry::PillGeometry::fully_round(26.0, 12.0),
        );
        crate::components::color::swatch(ui, [0x40, 0x80, 0xc0, 0xff], 18.0, false, "Cobalt");
        crate::components::color::none_swatch(ui, 18.0, false, "No colour");
        let mut volume = 40_i32;
        crate::components::slider(
            ui,
            crate::components::labels::A11y("Volume"),
            &mut volume,
            0..=100,
            "%",
        );
    });
    // A sweep over an EMPTY tree passes, and would go on passing after someone deleted the
    // gallery: count what was actually swept before believing the silence.
    let interactive = tree
        .nodes
        .iter()
        .filter(|(_, node)| is_interactive(node))
        .count();
    assert!(
        interactive >= 9,
        "the gallery must present every control it lists — only {interactive} interactive \
         nodes reached the tree"
    );
    assert_every_control_named(&tree, "the kit's own gallery");
}

/// The gate must FAIL on an unnamed control, or it proves nothing. egui's bare `Button`
/// carries its own text, so the nameless case is the hand-painted one the kit exists to
/// prevent: a click target allocated with no `a11y_*` call at all.
#[test]
fn the_sweep_catches_a_control_that_says_nothing() {
    let tree = tree_of(|ui| {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(80.0, 24.0), egui::Sense::click());
        ui.painter()
            .rect_filled(rect, 4.0, egui::Color32::DARK_GRAY);
        // The omission under test: a click target that never names itself. Without the
        // `widget_info` below, egui reports a Button with no label.
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, ""));
    });
    let unnamed = unnamed_controls(&tree);
    assert_eq!(
        unnamed.len(),
        1,
        "one anonymous click target must be reported, got {unnamed:#?}"
    );
    assert!(unnamed[0].starts_with("Button"), "{unnamed:#?}");
}

#[test]
fn whitespace_is_not_a_name_and_presentation_is_not_a_control() {
    let tree = tree_of(|ui| {
        let (_, response) = ui.allocate_exact_size(egui::vec2(60.0, 20.0), egui::Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "   "));
        ui.label("A heading, which nobody operates");
    });
    let unnamed = unnamed_controls(&tree);
    assert_eq!(
        unnamed.len(),
        1,
        "the blank-labelled button, and only it: {unnamed:#?}"
    );
}

/// A page whose parent switch governs two rows, drawn the way an app draws it: the
/// children live inside `add_enabled_ui(on, …)`, which is the whole fix under test.
fn gated_page(on: bool, gate_children: bool) -> TreeUpdate {
    tree_of(move |ui| {
        let (_, response) = ui.allocate_exact_size(egui::vec2(120.0, 24.0), egui::Sense::click());
        crate::components::a11y_switch(&response, "Night Light", on);
        ui.add_enabled_ui(!gate_children || on, |ui| {
            crate::components::button_secondary(ui, 120.0, "Schedule");
            crate::components::settings::toggle_chip(ui, "Warmth", false);
        });
    })
}

#[test]
fn a_live_parent_with_live_children_is_what_gating_looks_like() {
    let tree = gated_page(true, true);
    let faults = gating_faults(&tree, "Night Light", &["Schedule", "Warmth"]);
    assert!(
        faults.is_empty(),
        "a live page has nothing to report: {faults:#?}"
    );
    assert_gated(&tree, "Night Light", &["Schedule", "Warmth"]);
}

#[test]
fn a_switch_that_is_off_over_live_children_is_the_bug() {
    let tree = gated_page(false, false);
    let faults = gating_faults(&tree, "Night Light", &["Schedule", "Warmth"]);
    assert_eq!(faults.len(), 2, "both rows are still operable: {faults:#?}");
    assert!(
        faults[0].contains("\"Schedule\"") && faults[0].contains("live"),
        "the message must name the offending child: {faults:#?}"
    );
}

#[test]
fn a_switch_that_is_off_over_disabled_children_passes() {
    let tree = gated_page(false, true);
    let faults = gating_faults(&tree, "Night Light", &["Schedule", "Warmth"]);
    assert!(
        faults.is_empty(),
        "an off switch over rows `add_enabled_ui` has greyed out is the fixed page: {faults:#?}"
    );
    assert_gated(&tree, "Night Light", &["Schedule", "Warmth"]);
}

/// The other direction, which a one-sided sweep would pass: the parent is ON and the rows
/// are greyed out anyway, so the switch does nothing a person can see.
#[test]
fn a_live_parent_over_disabled_children_is_the_same_bug_mirrored() {
    let tree = tree_of(|ui| {
        let (_, response) = ui.allocate_exact_size(egui::vec2(120.0, 24.0), egui::Sense::click());
        crate::components::a11y_switch(&response, "Night Light", true);
        ui.add_enabled_ui(false, |ui| {
            crate::components::button_secondary(ui, 120.0, "Schedule");
        });
    });
    let faults = gating_faults(&tree, "Night Light", &["Schedule"]);
    assert_eq!(faults.len(), 1, "{faults:#?}");
    assert!(faults[0].contains("disabled"), "{faults:#?}");
}

#[test]
#[should_panic(expected = "no control named")]
fn a_parent_that_is_not_on_the_screen_fails_rather_than_verifies_nothing() {
    let tree = gated_page(true, true);
    assert_gated(&tree, "Sunset", &["Schedule"]);
}

#[test]
#[should_panic(expected = "carries no on/off state")]
fn a_plain_button_cannot_gate_anything() {
    let tree = tree_of(|ui| {
        crate::components::button_secondary(ui, 120.0, "Night Light");
        crate::components::button_secondary(ui, 120.0, "Schedule");
    });
    assert_gated(&tree, "Night Light", &["Schedule"]);
}

#[test]
#[should_panic(expected = "this frame has")]
fn a_renamed_child_fails_rather_than_verifies_nothing() {
    let tree = gated_page(true, true);
    assert_gated(&tree, "Night Light", &["Sunset"]);
}

/// The family's phone frame. Every one of the eleven hand-rolled sweeps this replaces used
/// exactly these numbers; the kit's own tests use them so the messages read the way an
/// app's failure will.
const PHONE: egui::Vec2 = egui::vec2(420.0, 760.0);

fn phone_screen() -> egui::Rect {
    egui::Rect::from_min_size(egui::Pos2::ZERO, PHONE)
}

#[test]
fn edge_arithmetic_and_half_point_slack_are_exact() {
    let screen = egui::Rect::from_min_max(egui::pos2(10.0, 20.0), egui::pos2(110.0, 120.0));
    let all_edges = egui::Rect::from_min_max(egui::pos2(8.0, 15.0), egui::pos2(115.0, 125.0));
    assert_eq!(
        edge_spills(all_edges, screen),
        vec![("left", 2.0), ("top", 5.0), ("right", 5.0), ("bottom", 5.0)]
    );

    let exact_slack = egui::Rect::from_min_max(egui::pos2(9.5, 20.0), egui::pos2(110.0, 120.0));
    assert!(edge_spills(exact_slack, screen).is_empty());
    let past_slack = egui::Rect::from_min_max(egui::pos2(9.49, 20.0), egui::pos2(110.0, 120.0));
    assert_eq!(edge_spills(past_slack, screen).len(), 1);

    assert!(!overlaps_meaningfully(egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(FIT_SLACK, 4.0),
    )));
    assert!(!overlaps_meaningfully(egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(4.0, FIT_SLACK),
    )));
    assert!(overlaps_meaningfully(egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(FIT_SLACK + 0.01, FIT_SLACK + 0.01),
    )));
}

/// One frame of `contents` at phone size, as the tree it produced. `tree_of` runs at
/// 1200×900 — a fit sweep has to be run at the size it is judging, or every control is
/// comfortably inside a screen the app will never be drawn on.
fn phone_tree(mut contents: impl FnMut(&mut egui::Ui)) -> TreeUpdate {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::design::typography::install_fonts(&ctx);
    let input = || egui::RawInput {
        screen_rect: Some(phone_screen()),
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

/// A column of kit controls laid out the way an app lays one out: each under the last,
/// inside the margins. Rows touch at the edges, which is the case a naive
/// `Rect::intersects` calls an overlap — so this frame is also the test of [`FIT_SLACK`].
#[test]
fn a_column_that_fits_the_phone_reports_nothing() {
    let tree = phone_tree(|ui| {
        for label in ["Open", "Save", "Export", "Close"] {
            crate::components::button_secondary(ui, 380.0, label);
        }
        crate::components::settings::toggle_chip(ui, "Smooth edges", true);
    });
    let faults = fits_screen_faults(&tree, logical(phone_screen()));
    assert!(
        faults.is_empty(),
        "a column of five controls inside a 420x760 screen has nothing to report: {faults:#?}"
    );
    assert_fits_screen(
        &tree,
        logical(phone_screen()),
        "the kit's own column at 420x760",
    );
}

/// The gate must FAIL on a control past the edge, or it proves nothing — and the message
/// must name the control, because "something is off the screen" sends the reader back
/// through the whole surface. A button wider than the phone is the shape of the real bug:
/// a desk-width control drawn on a phone.
#[test]
fn a_control_pushed_off_the_edge_fails_and_says_which_one() {
    let tree = phone_tree(|ui| {
        crate::components::button_secondary(ui, 300.0, "Open");
        // Laid out from x≈8: 700pt of button runs ~290pt past the right margin. Nothing
        // scrolls sideways on a phone, so the tail of it cannot be tapped at all.
        crate::components::button_secondary(ui, 700.0, "Export as PNG");
    });
    let faults = fits_screen_faults(&tree, logical(phone_screen()));
    assert_eq!(
        faults.len(),
        1,
        "exactly the oversized control is the fault: {faults:#?}"
    );
    assert!(
        faults[0].contains("\"Export as PNG\"") && faults[0].contains("past the right"),
        "the message must name the offending control and the edge it crossed: {faults:#?}"
    );
    let panic = std::panic::catch_unwind(|| {
        assert_fits_screen(&tree, logical(phone_screen()), "Paint · phone 420x760");
    })
    .expect_err("a control off the screen must fail the assertion, not pass it");
    let message = panic
        .downcast_ref::<String>()
        .expect("the assertion's own message");
    assert!(
        // The faults are `{:#?}`-formatted inside the message, so their quotes arrive
        // escaped — match the name itself, not the debug spelling of it.
        message.contains("Paint · phone 420x760") && message.contains("Export as PNG"),
        "the assertion must carry both WHERE and WHICH: {message}"
    );
}

/// Two controls in the same pixels: a tap that cannot be aimed. Drawn the way it happens —
/// a second control placed by hand over the first, which is what a fixed offset does when
/// the surface narrows under it.
#[test]
fn two_controls_in_the_same_pixels_fail_and_name_both() {
    let tree = phone_tree(|ui| {
        let anchor = ui.cursor().min;
        crate::components::button_secondary(ui, 200.0, "Undo");
        let mut over = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(egui::Rect::from_min_size(
                    anchor + egui::vec2(40.0, 4.0),
                    egui::vec2(200.0, 40.0),
                ))
                .layout(egui::Layout::left_to_right(egui::Align::Min)),
        );
        crate::components::button_secondary(&mut over, 150.0, "Redo");
    });
    let faults = fits_screen_faults(&tree, logical(phone_screen()));
    assert_eq!(faults.len(), 1, "one collision, one fault: {faults:#?}");
    assert!(
        faults[0].contains("\"Redo\"") && faults[0].contains("\"Undo\""),
        "an overlap is a fault about BOTH controls, and the message must name them: {faults:#?}"
    );
}

/// A control that reaches the tree with no name at all is reported by the fit sweep rather
/// than skipped: there is nothing to call it in a geometry message, and a control that is
/// both nameless and off the edge would otherwise be reported as neither.
#[test]
fn the_fit_sweep_reports_a_nameless_control_rather_than_stepping_over_it() {
    let tree = phone_tree(|ui| {
        crate::components::button_secondary(ui, 200.0, "Open");
        let (rect, response) = ui.allocate_exact_size(egui::vec2(80.0, 24.0), egui::Sense::click());
        ui.painter()
            .rect_filled(rect, 4.0, egui::Color32::DARK_GRAY);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, ""));
    });
    let faults = fits_screen_faults(&tree, logical(phone_screen()));
    assert_eq!(faults.len(), 1, "{faults:#?}");
    assert!(
        faults[0].contains("Button") && faults[0].contains("no accessible name"),
        "{faults:#?}"
    );
}

/// The vacuous pass, refused. A frame with nothing operable in it fits any screen, and
/// would go on fitting after the surface it swept stopped being drawn.
#[test]
#[should_panic(expected = "no operable control at all")]
fn an_empty_frame_is_a_broken_rig_not_a_surface_that_fits() {
    let tree = phone_tree(|ui| {
        ui.label("A heading, which nobody operates");
    });
    assert_fits_screen(&tree, logical(phone_screen()), "an empty page");
}

/// The About page's own row, reduced: a fixed label column and a value beside it. `ui.horizontal`
/// gives every item after the first an unbounded width (egui's `Layout::initial_cursor` sets
/// `cursor.max.x = INFINITY`), so a long value never wraps and never clips — it runs.
fn fact_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.label(value);
    });
}

/// The real string's shape: a hardware line off a desk, read on a phone frame.
const LONG_VALUE: &str = "AMD Ryzen 9 5900XT 16-Core Processor with 32 threads and 60 GiB of RAM";

#[test]
fn a_page_whose_text_fits_reports_nothing() {
    let tree = phone_tree(|ui| {
        crate::components::button_secondary(ui, 200.0, "Copy");
        fact_row(ui, "Processor", "Ryzen 9");
        ui.label("About this machine");
    });
    let faults = text_fits_screen_faults(&tree, logical(phone_screen()));
    assert!(
        faults.is_empty(),
        "three short strings inside a 420x760 screen have nothing to report: {faults:#?}"
    );
    assert_text_fits_screen(
        &tree,
        logical(phone_screen()),
        "the kit's own facts at 420x760",
    );
}

/// The gate must FAIL on a label past the edge, and the message must carry the WORDS — a
/// fault that said only "text is off the screen" sends the reader back through every row of
/// a page whose every control already passed.
#[test]
fn a_label_wider_than_the_phone_fails_and_the_message_carries_its_text() {
    let tree = phone_tree(|ui| {
        crate::components::button_secondary(ui, 200.0, "Copy");
        fact_row(ui, "Hardware", LONG_VALUE);
    });
    // egui hangs a `TextRun` child under every text node, same string, same rect. Assert the
    // duplicate is really in this tree before trusting the count below to prove it is
    // deduplicated: a dedup test over a flat tree proves nothing.
    let runs = tree
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == Role::TextRun && text_of(node) == Some(LONG_VALUE))
        .count();
    assert_eq!(runs, 1, "the tree must carry the run this sweep steps over");

    let faults = text_fits_screen_faults(&tree, logical(phone_screen()));
    assert_eq!(
        faults.len(),
        1,
        "one overflowing value is ONE fault, not one per text run: {faults:#?}"
    );
    assert!(
        faults[0].contains(LONG_VALUE) && faults[0].contains("past the right"),
        "the message must quote the label and name the edge it crossed: {faults:#?}"
    );
    // The rect itself, in egui's own spelling, so the row can be found without re-running
    // the page: `[[75.6 52.0] - [550.3 68.0]]`.
    assert!(
        faults[0].contains("[[75.6 52.0] - "),
        "the message must carry the rect the text occupies: {faults:#?}"
    );

    let panic = std::panic::catch_unwind(|| {
        assert_text_fits_screen(&tree, logical(phone_screen()), "About · phone 420x760");
    })
    .expect_err("text off the screen must fail the assertion, not pass it");
    let message = panic
        .downcast_ref::<String>()
        .expect("the assertion's own message");
    assert!(
        message.contains("About · phone 420x760") && message.contains(LONG_VALUE),
        "the assertion must carry both WHERE and WHICH: {message}"
    );
}

/// The blind spot itself, as a test. The same frame, both sweeps: the control sweep passes
/// it — every operable control is named, inside the screen and owns its pixels — while the
/// page is visibly broken. This is the September 2026 Settings defect in eleven lines; if
/// this test ever starts failing on its first half, the two witnesses have merged and one
/// of them is redundant.
#[test]
fn the_control_sweep_walks_past_the_clipped_label_the_text_sweep_catches() {
    let tree = phone_tree(|ui| {
        crate::components::button_secondary(ui, 200.0, "Copy");
        fact_row(ui, "Hardware", LONG_VALUE);
    });
    let controls = fits_screen_faults(&tree, logical(phone_screen()));
    assert!(
        controls.is_empty(),
        "the control sweep has nothing to say about a page whose every CONTROL fits — that \
         silence is the blind spot, not health: {controls:#?}"
    );
    assert_every_control_named(&tree, "About · phone 420x760");

    let text = text_fits_screen_faults(&tree, logical(phone_screen()));
    assert_eq!(
        text.len(),
        1,
        "and the text sweep must be the one that speaks: {text:#?}"
    );
}

/// A control's caption is text too: the text sweep walks every role, so a consumer that
/// calls only this one still hears about a button whose words leave the screen.
#[test]
fn a_button_whose_caption_leaves_the_screen_is_text_as_well_as_a_control() {
    let tree = phone_tree(|ui| {
        crate::components::button_secondary(ui, 700.0, "Export as PNG");
    });
    let faults = text_fits_screen_faults(&tree, logical(phone_screen()));
    assert_eq!(faults.len(), 1, "{faults:#?}");
    assert!(faults[0].contains("Export as PNG"), "{faults:#?}");
}

/// The vacuous pass, refused — the same rule the control sweep runs on. A frame with nothing
/// to read fits any screen, and goes on fitting after the page stops being drawn.
#[test]
#[should_panic(expected = "no text at all")]
fn a_frame_with_nothing_to_read_is_a_broken_rig_not_a_page_that_fits() {
    let tree = phone_tree(|ui| {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(80.0, 24.0), egui::Sense::click());
        ui.painter()
            .rect_filled(rect, 4.0, egui::Color32::DARK_GRAY);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, ""));
    });
    assert_text_fits_screen(
        &tree,
        logical(phone_screen()),
        "a page with nothing to read",
    );
}

/// A fault message quotes a label whole and a DOCUMENT cut: a multiline editor's value is
/// the whole buffer, and a message carrying one is a message nobody reads.
#[test]
fn a_document_is_quoted_cut_and_says_so_while_a_label_arrives_whole() {
    assert_eq!(quote("Hardware"), "\"Hardware\"");
    let document = "word ".repeat(200);
    let quoted = quote(&document);
    assert!(
        quoted.contains(&format!("cut at {QUOTE}")) && quoted.len() < document.len(),
        "{quoted}"
    );
    let unicode_boundary = format!("{}é-tail", "a".repeat(79));
    let quoted = quote(&unicode_boundary);
    assert!(
        quoted.starts_with(&format!("\"{}…", "a".repeat(79))),
        "{quoted}"
    );
}

#[test]
fn tree_of_really_runs_at_its_declared_desk_size() {
    let mut width = 0.0;
    let _ = tree_of(|ui| width = ui.available_width());
    assert!(
        (1100.0..1200.0).contains(&width),
        "the fixed 1200pt frame should leave panel margins, got {width}"
    );
}

fn synthetic_tree(nodes: Vec<Node>) -> TreeUpdate {
    TreeUpdate {
        nodes: nodes
            .into_iter()
            .enumerate()
            .map(|(index, node)| (egui::accesskit::NodeId(index as u64), node))
            .collect(),
        tree: None,
        focus: egui::accesskit::NodeId(0),
    }
}

fn target_node(name: &str, role: Role, x: f32, y: f32, width: f32, height: f32) -> Node {
    let mut node = Node::new(role);
    node.set_label(name);
    node.set_bounds(egui::accesskit::Rect {
        x0: f64::from(x),
        y0: f64::from(y),
        x1: f64::from(x + width),
        y1: f64::from(y + height),
    });
    node
}

#[test]
fn rosters_ignore_hidden_and_non_operable_nodes() {
    let mut visible = Node::new(Role::Button);
    visible.set_label("Visible");
    let mut hidden = Node::new(Role::Button);
    hidden.set_label("Hidden");
    hidden.set_hidden();
    let mut prose = Node::new(Role::Label);
    prose.set_label("Prose");
    let tree = synthetic_tree(vec![visible, hidden, prose]);

    assert_eq!(control_names(&tree), vec!["Visible"]);
    assert_eq!(
        missing_text(&tree, &["Visible", "Prose"]),
        Vec::<String>::new()
    );
    assert_eq!(missing_text(&tree, &["Hidden"]).len(), 1);
}

// --- the reach of the text sweep: painted text, and the declaring path -----------------
//
// `assert_text_fits_screen` above walks the TREE, and the tree is a record of widgets that
// registered themselves. Fifteen apps adopted that sweep in one round and two of the first
// five passed it vacuously — the launcher's tile labels, clock and search field are painted,
// its whole surface yields nine `Role::Button` nodes; the store's card names go through
// `Token::CardTitle` and raw galleys. The instrument was sound and its reach was a fraction
// of "every app now checks its text". These are the witnesses that the hole is CLOSED, which
// is a different claim from "the new function runs": each one runs the same frame down both
// paths and asserts that only the declaring one is visible to the sweep.

/// A long string painted by a kit token, the shape of the real ones: a store card's name, a
/// launcher tile's label — data an app reads rather than authors, and does not control the
/// length of.
const PAINTED_LINE: &str = "Atlas Studio · Labeler, Scene Builder and Partition Workbench";

/// The frame under test, drawn one of two ways, returning the rect the painted line took.
///
/// The button is the ANCHOR, and it is not decoration: without one tree-visible string the
/// sweep refuses the frame as a broken rig, and the refusal would hide the very thing being
/// measured. A real surface always has a control or two that DO register — which is exactly
/// why the vacuous pass reads as health instead of as an empty tree.
fn painted_line_page(ui: &mut egui::Ui, declared: bool) -> egui::Rect {
    crate::components::button_secondary(ui, 200.0, "Install");
    let (row, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), egui::Sense::hover());
    let token = crate::design::typography::Token::CardTitle;
    let pos = egui::pos2(row.left(), row.center().y);
    let anchor = egui::Align2::LEFT_CENTER;
    let ink = egui::Color32::WHITE;
    if declared {
        token.paint_declared(ui.painter(), pos, anchor, PAINTED_LINE, ink)
    } else {
        token.paint(ui.painter(), pos, anchor, PAINTED_LINE, ink)
    }
}

/// **The contrast, and the whole point of the change.** One frame, one string too wide for
/// the phone, painted two ways. Through `Token::paint` the sweep has NOTHING to say and the
/// assertion passes — that is the vacuous pass two apps reported as a clean bill. Through
/// `Token::paint_declared` the same frame fails, and the message carries the words.
///
/// If the first half of this test ever starts failing, `Token::paint` has begun declaring
/// and the opt-in rule in `typography::declare_painted_text` no longer describes the kit.
#[test]
fn the_text_sweep_cannot_see_a_painted_line_until_it_is_declared() {
    let painted = phone_tree(|ui| {
        painted_line_page(ui, false);
    });
    let before = text_fits_screen_faults(&painted, logical(phone_screen()));
    assert!(
        before.is_empty(),
        "a string painted through `Token::paint` reaches no tree node, so the sweep must be \
         silent about it — that silence is the blind spot this change closes, not health: \
         {before:#?}"
    );
    // The vacuous pass, in one line: the gate the family adopted, run over a visibly broken
    // frame, green.
    assert_text_fits_screen(&painted, logical(phone_screen()), "painted · phone 420x760");

    let declared = phone_tree(|ui| {
        painted_line_page(ui, true);
    });
    let after = text_fits_screen_faults(&declared, logical(phone_screen()));
    assert_eq!(
        after.len(),
        1,
        "the declaring path must put exactly one text node past the edge into the tree: \
         {after:#?}"
    );
    assert!(
        after[0].contains(PAINTED_LINE),
        "and the fault must carry the WORDS, or it sends the reader back through the surface: \
         {after:#?}"
    );
}

/// The same contrast at the assertion, because a consumer calls the assertion and not the
/// fault list: the message names WHERE and WHICH.
#[test]
#[should_panic(expected = "Labeler, Scene Builder")]
fn the_assertion_the_painted_line_passed_fails_once_the_line_declares_itself() {
    let tree = phone_tree(|ui| {
        painted_line_page(ui, true);
    });
    assert_text_fits_screen(
        &tree,
        logical(phone_screen()),
        "Store ▸ card · phone 420x760",
    );
}

/// Declaring changes only the tree: the independent core paints identical
/// mesh geometry and texture bytes with or without the accessibility declaration.
#[test]
fn declaring_a_painted_line_changes_no_pixel_of_it() {
    let mut outputs = Vec::new();
    let mut rects = Vec::new();
    for declared in [false, true] {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut rect = egui::Rect::NOTHING;
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            let pos = egui::pos2(10.0, 30.0);
            rect = if declared {
                crate::design::typography::Token::CardTitle.paint_declared(
                    &painter,
                    pos,
                    egui::Align2::LEFT_TOP,
                    PAINTED_LINE,
                    egui::Color32::WHITE,
                )
            } else {
                crate::text::controls::paint_token(
                    &painter,
                    pos,
                    egui::Align2::LEFT_TOP,
                    PAINTED_LINE.into(),
                    crate::design::typography::Token::CardTitle,
                    egui::Color32::WHITE,
                    1.0,
                )
            };
        });
        outputs.push(output);
        rects.push(rect);
    }
    assert_eq!(rects[0], rects[1]);
    assert_eq!(outputs[0].shapes, outputs[1].shapes);
    let pixels = |output: &egui::FullOutput| {
        output
            .textures_delta
            .set
            .iter()
            .map(|(id, delta)| (*id, delta.image.clone()))
            .collect::<Vec<_>>()
    };
    assert!(
        pixels(&outputs[0]) == pixels(&outputs[1]),
        "declaration must not change raster bytes"
    );
    assert!(
        outputs[1]
            .shapes
            .iter()
            .any(|s| matches!(&s.shape, egui::Shape::Mesh(mesh)
        if !mesh.vertices.is_empty())),
        "core text must actually paint"
    );
    assert!(pixels(&outputs[1]).iter().any(|(_, image)| match image {
        egui::ImageData::Color(image) => image.pixels.iter().any(|p| p.a() != 0),
    }));
}

/// A declared painted line is TEXT, not a control. The two sweeps stay distinct — the
/// control sweep still has nothing to say about the frame, which is correct, because nothing
/// operable was added — and the node egui builds for it is the node it builds for a plain
/// `ui.label`: `Role::Label` with the string in `value()`. That equivalence is what lets
/// every present and future tree-based instrument read declared painted text without
/// knowing the function exists.
#[test]
fn a_declared_painted_line_is_a_label_in_the_tree_not_a_control() {
    let tree = phone_tree(|ui| {
        painted_line_page(ui, true);
    });
    let controls = fits_screen_faults(&tree, logical(phone_screen()));
    assert!(
        controls.is_empty(),
        "declaring text must not add anything a person operates: {controls:#?}"
    );
    assert_every_control_named(&tree, "Store ▸ card · phone 420x760");

    let node = tree
        .nodes
        .iter()
        .map(|(_, node)| node)
        .find(|node| node.value() == Some(PAINTED_LINE) && node.role() == Role::Label)
        .expect("the declared line must reach the tree as a Label carrying its value");
    assert!(
        node.label().is_none(),
        "egui puts a Label's string in value()"
    );
    let rect = rect_of(node).expect("and must carry the bounds the sweep judges");
    assert!(
        rect.right() > phone_screen().right() && rect.height() > 0.0,
        "the declared bounds are the TEXT's own, not the clip's — a line amputated by a clip \
         rect must still say where it wanted to be: {rect:?}"
    );
}

/// The scaled path needs its own declaring sibling because the SIZE is what the sweep is
/// judging. The same string fits at scale 1 and does not at scale 4, and only the declared
/// rect can tell the two apart.
#[test]
fn a_scaled_painted_value_is_judged_at_the_size_it_was_drawn() {
    let dial = |scale: f32| {
        phone_tree(move |ui| {
            crate::components::button_secondary(ui, 200.0, "Reset");
            let (row, _) = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 60.0), egui::Sense::hover());
            crate::design::typography::Token::Body.paint_scaled_declared(
                ui.painter(),
                egui::pos2(row.left(), row.center().y),
                egui::Align2::LEFT_CENTER,
                "1920 x 1080 @ 144 Hz",
                egui::Color32::WHITE,
                scale,
            );
        })
    };
    let small = text_fits_screen_faults(&dial(1.0), logical(phone_screen()));
    assert!(
        small.is_empty(),
        "the value fits the phone at its own size: {small:#?}"
    );
    let large = text_fits_screen_faults(&dial(4.0), logical(phone_screen()));
    assert_eq!(
        large.len(),
        1,
        "and must not at four times it — a dial's own value is the string most likely to \
         leave its container: {large:#?}"
    );
    assert!(large[0].contains("1920 x 1080"), "{large:#?}");
}

/// Whitespace declares nothing. This is the veil's case (`typography::set_no_text` replaces
/// words with same-length whitespace), asserted without arming the process-global switch.
///
/// The assertion is on the NODE, not on the sweep's silence, and the difference is the
/// difference between a witness and a hollow one: `text_of` already filters a whitespace
/// value, so `text_fits_screen_faults` stays quiet whether the node exists or not — this
/// test was written that way first and passed with the guard deleted. A node the tree
/// carries and every sweep filters is still a node a screen reader announces as silence.
#[test]
fn a_line_with_nothing_to_read_declares_nothing() {
    const BLANK: egui::Rect = egui::Rect {
        min: egui::Pos2 { x: 0.0, y: 600.0 },
        max: egui::Pos2 { x: 900.0, y: 620.0 },
    };
    let tree = phone_tree(|ui| {
        crate::components::button_secondary(ui, 200.0, "Install");
        crate::design::typography::declare_painted_text(ui.painter(), BLANK, "        ");
    });
    let at_blank: Vec<&Node> = tree
        .nodes
        .iter()
        .map(|(_, node)| node)
        .filter(|node| rect_of(node) == Some(BLANK))
        .collect();
    assert!(
        at_blank.is_empty(),
        "a veiled line has no words to read, so nothing should have been declared for it — \
         got {:#?}",
        at_blank
            .iter()
            .map(|node| (node.role(), node.value()))
            .collect::<Vec<_>>()
    );
    // And the rig is real: the SAME rect with words in it does reach the tree, so the
    // absence above is the guard working rather than the declaration never happening.
    let spoken = phone_tree(|ui| {
        crate::components::button_secondary(ui, 200.0, "Install");
        crate::design::typography::declare_painted_text(ui.painter(), BLANK, "Smooth edges");
    });
    assert!(
        spoken
            .nodes
            .iter()
            .any(|(_, node)| rect_of(node) == Some(BLANK)),
        "the same call with words in it must land a node, or this test proves nothing"
    );
}

/// `kit::label_value_row` is BUILT, not painted, and this is the test that keeps it so. Both
/// columns reach the tree as `Role::Label` in reading order, so the text sweep walks them
/// without the row declaring anything — which is why the row is the right answer wherever a
/// two-column fact is chrome, and why the declaring path above is only for the text that
/// genuinely cannot be a widget.
#[test]
fn both_columns_of_the_kit_row_reach_the_tree_as_text() {
    let tree = phone_tree(|ui| {
        crate::components::button_secondary(ui, 200.0, "Copy");
        crate::components::label_value_row(ui, "Processor", "Ryzen 9 5900XT");
    });
    for word in ["Processor", "Ryzen 9 5900XT"] {
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| is_text_bearing(node) && text_of(node) == Some(word)),
            "the row's own {word:?} column must be a text node the sweep can walk"
        );
    }
    assert_text_fits_screen(
        &tree,
        logical(phone_screen()),
        "the kit's own fact row at 420x760",
    );
}

// ---------------------------------------------------------------------------------------
// Existence and identity — the witnesses the adversarial deleter walked past
// ---------------------------------------------------------------------------------------
//
// Every test above this line asks a question ABOUT the controls in a frame. The 2026-09-19
// deleter run showed that a suite made only of those questions cannot notice the controls
// leaving: it took 39% of the notepad and 49% of Melody with `cargo test` green, because
// the tests called the methods directly and nothing witnessed that anything still called
// them. These tests fail when a thing is GONE.
//
// The discipline each one is written to: if the product code it protects were deleted,
// does this go red, or does it pass with nothing to check?

/// The notepad's toolbar as `src/text` draws one, and the frame every roster test below
/// varies. `keep` is the roster the app promises; dropping a name from it is the deletion
/// the deleter made in the real app and no test noticed.
fn notepad_toolbar(ui: &mut egui::Ui, keep: &[&str]) {
    for label in keep {
        crate::components::button_secondary(ui, 110.0, label);
    }
    ui.label("untitled.txt");
}

/// The whole toolbar, the whole roster: the shape a passing gate is supposed to have.
#[test]
fn a_toolbar_that_is_all_there_satisfies_its_roster() {
    let tree = tree_of(|ui| notepad_toolbar(ui, &["Open", "Save", "Find", "Close"]));
    let missing = missing_controls(&tree, &["Open", "Save", "Find", "Close"]);
    assert!(
        missing.is_empty(),
        "a toolbar with every button on it owes nothing: {missing:#?}"
    );
    assert_controls_present(&tree, &["Open", "Save", "Find", "Close"], "Text ▸ toolbar");
}

/// The deletion, in miniature. The notepad lost open, save, find and close in the real run
/// and every gate stayed green; here one of them goes and the sweep names it.
#[test]
fn the_deleted_button_is_what_the_roster_sweep_is_for() {
    let tree = tree_of(|ui| notepad_toolbar(ui, &["Open", "Find", "Close"]));

    // The for-all sweeps are silent about it, which is the finding, not an oversight: every
    // control that IS there is named, sits on the screen and owns its pixels.
    assert!(
        unnamed_controls(&tree).is_empty(),
        "the surviving controls are all named — that is exactly why nothing caught this"
    );

    let missing = missing_controls(&tree, &["Open", "Save", "Find", "Close"]);
    assert_eq!(
        missing.len(),
        1,
        "one button left, and only it: {missing:#?}"
    );
    assert!(
        missing[0].contains("\"Save\""),
        "the message must name the button that is gone: {missing:#?}"
    );
}

/// The roster sweep's failure must carry the surface's real names, or a reader who wrote
/// `"Save…"` for a button called `"Save"` has to go hunting for a one-character difference.
#[test]
fn the_roster_failure_quotes_back_what_the_surface_does_offer() {
    let tree = tree_of(|ui| notepad_toolbar(ui, &["Open", "Find"]));
    let names = control_names(&tree);
    assert_eq!(
        names,
        vec!["Open".to_owned(), "Find".to_owned()],
        "the census of names is the surface's own, in tree order: {names:#?}"
    );
    let report = std::panic::catch_unwind(|| {
        assert_controls_present(&tree, &["Open", "Save"], "Text ▸ toolbar");
    })
    .expect_err("a roster naming a control that is gone must fail");
    let message = report
        .downcast_ref::<String>()
        .expect("an assert! panics with a String");
    assert!(
        // The missing list is `{:#?}`-formatted into the message, so its own quotes arrive
        // escaped — match the names themselves, not the debug spelling of them.
        message.contains("Open") && message.contains("Save"),
        "the failure must carry both what is missing and what is there: {message}"
    );
}

#[test]
#[should_panic(expected = "an empty roster is satisfied by every frame")]
fn a_roster_of_nothing_is_a_broken_rig_not_a_surface_that_is_all_there() {
    let tree = tree_of(|ui| notepad_toolbar(ui, &["Open"]));
    assert_controls_present(&tree, &[], "Text ▸ toolbar");
}

/// A prefix is not a name. A surface that kept `Save As…` and lost `Save` has lost a
/// button, and a roster that matched loosely would call that healthy.
#[test]
fn a_roster_name_must_match_exactly_rather_than_as_a_prefix() {
    let tree = tree_of(|ui| notepad_toolbar(ui, &["Open", "Save As…"]));
    let missing = missing_controls(&tree, &["Save"]);
    assert_eq!(
        missing.len(),
        1,
        "\"Save As…\" is a different button: {missing:#?}"
    );
}

/// The roster reads the same accessible name a screen reader does, so it fails twice over:
/// once when the control is deleted, and once when the control survives but stops saying
/// what it is. A hand-painted click target with no `a11y_*` call is the second case.
#[test]
fn a_control_that_stopped_naming_itself_stops_satisfying_the_roster() {
    let tree = tree_of(|ui| {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(80.0, 24.0), egui::Sense::click());
        ui.painter()
            .rect_filled(rect, 4.0, egui::Color32::DARK_GRAY);
        // The omission: the button is still drawn and still clickable, and it tells egui
        // nothing about itself.
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, ""));
        crate::components::button_secondary(ui, 110.0, "Open");
    });
    let missing = missing_controls(&tree, &["Open", "Save"]);
    assert_eq!(
        missing.len(),
        1,
        "the anonymous target cannot be the Save button as far as any reader is concerned: \
         {missing:#?}"
    );
    assert!(missing[0].contains("\"Save\""), "{missing:#?}");
}

/// A frame with nothing to press must not read as a frame whose every control is named.
/// This is the vacuous pass the deleter walked through, closed.
#[test]
#[should_panic(expected = "no operable control for a naming sweep")]
fn the_naming_sweep_refuses_a_frame_with_nothing_left_to_name() {
    let tree = tree_of(|ui| {
        ui.label("untitled.txt");
    });
    // The predicate is satisfied — there is no unnamed control, because there is no control.
    assert!(unnamed_controls(&tree).is_empty());
    assert_every_control_named(&tree, "Text ▸ toolbar, emptied");
}

/// And the refusal must not be so eager that one real control fails it: a surface with a
/// single named button is a surface, not a broken rig.
#[test]
fn the_naming_sweep_passes_a_frame_that_has_one_control_to_name() {
    let tree = tree_of(|ui| {
        crate::components::button_secondary(ui, 110.0, "Open");
    });
    assert_eq!(
        census(&tree).controls,
        1,
        "one button is one control, which is the smallest frame the guard must accept"
    );
    assert!(
        unnamed_controls(&tree).is_empty(),
        "and it names itself, so the sweep has something to pass"
    );
    assert_every_control_named(&tree, "Text ▸ toolbar, one button");
}

#[test]
fn the_census_counts_what_a_person_operates_apart_from_what_they_read() {
    let tree = tree_of(|ui| notepad_toolbar(ui, &["Open", "Save", "Find", "Close"]));
    let got = census(&tree);
    assert_eq!(
        got.controls, 4,
        "four buttons, and the label is not one of them: {got:?}"
    );
    assert!(
        got.texts >= 5,
        "four captions and the file name are all text a person reads: {got:?}"
    );
}

/// The shrinkage witness. A roster catches the controls a test author named; the floor
/// catches the ones they did not — Melody's 23 themes becoming 3, in the shape a UI has it.
#[test]
fn a_surface_that_shrank_below_its_floor_fails_and_says_by_how_much() {
    let whole = tree_of(|ui| notepad_toolbar(ui, &["Open", "Save", "Find", "Close"]));
    // Floored on the controls, deliberately slack on the text: the gutted frame below keeps
    // its file name and its one surviving caption, so only ONE population falls and the
    // report has to say which. A single total could not.
    let floor = Census {
        controls: 4,
        texts: 2,
    };
    assert!(
        census_shortfalls(&whole, floor).is_empty(),
        "the whole toolbar clears its own floor"
    );

    let gutted = tree_of(|ui| notepad_toolbar(ui, &["Open"]));
    let faults = census_shortfalls(&gutted, floor);
    assert_eq!(
        faults.len(),
        1,
        "the control population fell and the text population did not: {faults:#?}"
    );
    assert!(
        faults[0].contains("operable controls: this frame produced 1")
            && faults[0].contains("floor of 4"),
        "the message must name the population and carry both numbers, or nobody can tell a \
         regression from a stale floor: {faults:#?}"
    );
}

#[test]
#[should_panic(expected = "shrunk below the floor it declared")]
fn the_floor_assertion_is_the_one_that_goes_red() {
    let gutted = tree_of(|ui| notepad_toolbar(ui, &["Open"]));
    assert_at_least(
        &gutted,
        Census {
            controls: 4,
            texts: 5,
        },
        "Text ▸ toolbar",
    );
}

#[test]
#[should_panic(expected = "a floor of zero controls and zero text is not a floor")]
fn a_floor_of_nothing_is_not_a_floor() {
    let tree = tree_of(|ui| notepad_toolbar(ui, &["Open"]));
    assert_at_least(&tree, Census::default(), "Text ▸ toolbar");
}

/// Melody's deletion, in the shape a tree can see it: the window still lays out, still has
/// something to press, and never paints the song. Every control sweep in this module is
/// happy with that frame.
#[test]
fn a_window_that_stopped_saying_what_it_shows_fails_the_text_roster() {
    let playing = tree_of(|ui| {
        crate::components::button_secondary(ui, 110.0, "Play");
        crate::design::typography::Token::CardTitle.paint_declared(
            ui.painter(),
            ui.next_widget_position(),
            egui::Align2::LEFT_TOP,
            "Doğa İçin Çal — bar 1",
            egui::Color32::WHITE,
        );
    });
    assert_text_present(&playing, &["Doğa İçin Çal", "bar 1"], "Melody ▸ first song");

    let silent = tree_of(|ui| {
        crate::components::button_secondary(ui, 110.0, "Play");
    });
    assert_every_control_named(&silent, "Melody ▸ silent window");
    let desk = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 900.0));
    assert!(
        fits_screen_faults(&silent, logical(desk)).is_empty(),
        "and it fits, and it is named, and it shows no song — that is the whole finding"
    );
    let missing = missing_text(&silent, &["Doğa İçin Çal", "bar 1"]);
    assert_eq!(
        missing.len(),
        2,
        "both halves of what the window promised are gone: {missing:#?}"
    );
}

/// A value is quoted by the part worth pinning, and a control's own caption counts as text
/// — the same population [`text_fits_screen_faults`] walks.
#[test]
fn the_text_roster_reads_a_value_by_substring_and_a_caption_on_a_control() {
    let tree = tree_of(|ui| {
        crate::components::button_secondary(ui, 110.0, "Copy");
        ui.label("Processor: Ryzen 9 5900XT, 16c/32t");
    });
    assert_text_present(&tree, &["Ryzen", "Copy"], "About ▸ hardware");
    let missing = missing_text(&tree, &["Threadripper"]);
    assert_eq!(missing.len(), 1, "{missing:#?}");
    assert!(missing[0].contains("Threadripper"), "{missing:#?}");
}

#[test]
#[should_panic(expected = "an empty roster is satisfied by every frame")]
fn a_text_roster_of_nothing_is_a_broken_rig_too() {
    let tree = tree_of(|ui| notepad_toolbar(ui, &["Open"]));
    assert_text_present(&tree, &[], "Text ▸ toolbar");
}

/// The kit's own gallery, pinned by NAME rather than by count.
///
/// [`every_kit_control_names_itself`] above counts nine interactive nodes, which is the
/// non-vacuity guard the module had. A count cannot tell one control from another: swap
/// `color_kit::swatch` for a second button and it still reads nine. This asserts identity —
/// every component in the gallery reaches the tree under the name it was given, so a
/// component that is deleted, that stops drawing, or that stops declaring itself lands here
/// as a named absence before it reaches any of the eighteen apps.
#[test]
fn the_kit_gallery_is_pinned_by_name_not_only_by_count() {
    let tree = tree_of(|ui| {
        crate::components::button_primary(ui, 120.0, "Import");
        crate::components::button_secondary(ui, 120.0, "Cancel");
        crate::components::toolbar_menu_item(
            ui,
            crate::design::icons::Icon::Gear,
            "Settings",
            false,
        );
        crate::components::settings::toggle_chip(ui, "Smooth edges", true);
        crate::components::settings::seg_pick(ui, &[("Task", true), ("Project", false)]);
        crate::components::choice_pill(
            ui,
            "Recent",
            false,
            crate::design::geometry::PillGeometry::fully_round(26.0, 12.0),
        );
        crate::components::color::swatch(ui, [0x40, 0x80, 0xc0, 0xff], 18.0, false, "Cobalt");
        crate::components::color::none_swatch(ui, 18.0, false, "No colour");
        let mut volume = 40_i32;
        crate::components::slider(
            ui,
            crate::components::labels::A11y("Volume"),
            &mut volume,
            0..=100,
            "%",
        );
    });
    const GALLERY: [&str; 10] = [
        "Import",
        "Cancel",
        "Settings",
        "Smooth edges",
        "Task",
        "Project",
        "Recent",
        "Cobalt",
        "No colour",
        "Volume",
    ];
    let missing = missing_controls(&tree, &GALLERY);
    assert!(
        missing.is_empty(),
        "every component the gallery draws must reach the tree under the name it was given \
         — a component that is deleted, that stops drawing, or that stops declaring itself \
         lands here before it reaches any of the eighteen apps; present: {:#?}; missing: \
         {missing:#?}",
        control_names(&tree)
    );
    assert_controls_present(&tree, &GALLERY, "the kit's own gallery");
    assert_at_least(
        &tree,
        Census {
            controls: 10,
            texts: 10,
        },
        "the kit's own gallery",
    );
}

/// The finding itself, as one test: an emptied surface satisfies every universally
/// quantified sweep this module publishes, and fails every existence one.
///
/// This is the specimen, kept. If a later change makes a for-all sweep able to notice an
/// empty frame on its own, this test says so by going red on its first half — which is the
/// good outcome, and a reader who sees it should read the first half before editing it.
#[test]
fn an_emptied_surface_clears_every_for_all_sweep_and_fails_every_existence_one() {
    let emptied = tree_of(|ui| {
        ui.label("untitled.txt");
    });

    // For-all, over what exists. Nothing exists, so each is satisfied.
    assert!(
        unnamed_controls(&emptied).is_empty(),
        "no control is unnamed, because no control is there"
    );
    assert_eq!(
        census(&emptied).controls,
        0,
        "and that is what the frame really is"
    );

    // Existence, over what was promised. Each of these is red.
    let missing = missing_controls(&emptied, &["Open", "Save", "Find", "Close"]);
    assert_eq!(missing.len(), 4, "all four buttons are gone: {missing:#?}");
    let shortfalls = census_shortfalls(
        &emptied,
        Census {
            controls: 4,
            texts: 5,
        },
    );
    assert_eq!(
        shortfalls.len(),
        2,
        "both populations fell below the floor: {shortfalls:#?}"
    );
}

#[test]
fn a_blocked_combo_preserves_its_role_name_reason_and_keyboard_focus() {
    let tree = tree_of(|ui| {
        let response = crate::components::button_secondary(ui, 160.0, "Class");
        let available = crate::components::gate_widget(
            ui,
            &response,
            "Class",
            &crate::components::Availability::Blocked(crate::components::Blocked {
                reason: "No classes exist.",
                remediation: Some("Create a class first."),
            }),
            egui::WidgetType::ComboBox,
        );
        assert!(!available);
        assert!(response.enabled() && response.sense.is_focusable());
        response.request_focus();
    });
    let (id, node) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some("Class"))
        .unwrap();
    assert_eq!(node.role(), egui::accesskit::Role::ComboBox);
    assert!(node.is_disabled());
    assert_eq!(
        node.description(),
        Some("No classes exist.\n\nCreate a class first.")
    );
    assert_eq!(
        tree.focus, *id,
        "the blocked combo remains keyboard reachable"
    );
}

#[test]
fn code_and_title_editors_keep_their_named_text_roles() {
    let tree = tree_of(|ui| {
        crate::components::controls::code_field(
            ui,
            &mut "print(1)".to_owned(),
            300.0,
            4,
            crate::components::labels::A11y("Python source"),
        );
        crate::components::controls::prose_field(
            ui,
            &mut String::new(),
            300.0,
            1,
            crate::components::labels::A11y("Description"),
            crate::components::labels::Placeholder("Scene details"),
        );
        crate::components::controls::monospace_field(
            ui,
            &mut String::new(),
            200.0,
            crate::components::labels::A11y("Parameter"),
            crate::components::labels::Placeholder("Name"),
        );
        let (rect, _) = ui.allocate_exact_size(egui::vec2(240.0, 32.0), egui::Sense::hover());
        crate::components::controls::title_field_at(
            ui,
            rect,
            &mut "Study".to_owned(),
            crate::design::typography::Token::SectionTitle,
            crate::components::labels::A11y("Study title"),
        );
    });
    for (label, role) in [
        ("Python source", egui::accesskit::Role::MultilineTextInput),
        ("Study title", egui::accesskit::Role::TextInput),
        ("Description", egui::accesskit::Role::MultilineTextInput),
        ("Parameter", egui::accesskit::Role::TextInput),
    ] {
        let node = tree
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some(label))
            .map(|(_, node)| node)
            .expect("a named editable field");
        assert_eq!(node.role(), role);
        assert!(!node.is_disabled());
    }
}

/// WCAG 2.2 SC 4.1.2's hole-closing predicate, isolated: a second-opinion review of the
/// close-guard/sheet/`panel::modal` census (5e6251b) named a real evidence gap — those three
/// driven frames all happen to hit the ambient "nothing focused" sentinel without exercising
/// `is_focus_reachable`'s bounds-guard branch against a node that DOES have bounds, or a node
/// that supports the Focus action without being the current focus. This drives the predicate
/// directly against three constructed nodes that discriminate exactly those branches.
#[test]
fn is_focus_reachable_excludes_only_the_boundless_ambient_sentinel() {
    use crate::testing::accessibility::is_focus_reachable;

    // The sentinel accesskit itself requires when nothing is focused: IS `tree.focus`, but
    // carries no bounds and advertises no Focus action of its own.
    let sentinel = Node::new(Role::Window);
    let sentinel_id = NodeId(0);
    let sentinel_tree = TreeUpdate {
        nodes: vec![(sentinel_id, sentinel.clone())],
        tree: None,
        focus: sentinel_id,
    };
    assert!(
        !is_focus_reachable(sentinel_id, &sentinel, &sentinel_tree),
        "the boundless, actionless node that merely IS tree.focus must stay excluded — this \
         is the ambient default, not a real Tab stop"
    );

    // A real currently-focused node with on-screen bounds, but — the edge case the sixth
    // ratchet's own prose predicts for an already-focused control — no re-advertised Focus
    // action, since requesting focus on what already holds it is a no-op.
    let mut focused_without_action = Node::new(Role::Unknown);
    focused_without_action.set_bounds(egui::accesskit::Rect {
        x0: 10.0,
        y0: 10.0,
        x1: 50.0,
        y1: 40.0,
    });
    let focused_id = NodeId(1);
    let focused_tree = TreeUpdate {
        nodes: vec![(focused_id, focused_without_action.clone())],
        tree: None,
        focus: focused_id,
    };
    assert!(
        is_focus_reachable(focused_id, &focused_without_action, &focused_tree),
        "a currently-focused node with real on-screen bounds must count even without its own \
         Focus action — the sixth ratchet's whole reason for the `id == tree.focus` half"
    );

    // A real pre-interact stop: advertises the Focus action but is NOT this frame's current
    // focus (the frame focused something else, or nothing).
    let mut pre_stop = Node::new(Role::Unknown);
    pre_stop.set_bounds(egui::accesskit::Rect {
        x0: 0.0,
        y0: 0.0,
        x1: 700.0,
        y1: 500.0,
    });
    pre_stop.add_action(Action::Focus);
    let pre_stop_id = NodeId(2);
    let elsewhere_id = NodeId(3);
    let pre_stop_tree = TreeUpdate {
        nodes: vec![(pre_stop_id, pre_stop.clone())],
        tree: None,
        focus: elsewhere_id,
    };
    assert!(
        is_focus_reachable(pre_stop_id, &pre_stop, &pre_stop_tree),
        "a node that supports the Focus action is a real Tab stop whether or not it currently \
         holds focus — this is the `egui::Area` bring-to-front pre-interact case itself"
    );

    // The negative case none of the three cases above discriminates: real on-screen bounds,
    // but neither the current focus nor an advertised Focus action — an ordinary painted
    // node nobody can Tab to. Bounds alone must never be enough.
    let mut ordinary = Node::new(Role::Label);
    ordinary.set_bounds(egui::accesskit::Rect {
        x0: 5.0,
        y0: 5.0,
        x1: 100.0,
        y1: 20.0,
    });
    let ordinary_id = NodeId(4);
    let ordinary_tree = TreeUpdate {
        nodes: vec![(ordinary_id, ordinary.clone())],
        tree: None,
        focus: elsewhere_id,
    };
    assert!(
        !is_focus_reachable(ordinary_id, &ordinary, &ordinary_tree),
        "real bounds alone must not be enough — a non-focused, non-actionable node stays \
         excluded, or this predicate would flag every painted label in the tree"
    );
}
