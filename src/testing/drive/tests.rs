use super::{self as drive, Screen};

fn two_buttons(ctx: &egui::Context, second_at: egui::Pos2) {
    egui::CentralPanel::default().show(ctx, |ui| {
        ui.put(
            egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(80.0, 24.0)),
            egui::Button::new("Save"),
        );
        ui.put(
            egui::Rect::from_min_size(second_at, egui::vec2(80.0, 24.0)),
            egui::Button::new("Open"),
        );
    });
}

#[test]
fn tree_names_the_controls_the_surface_painted() {
    let tree = drive::tree(Screen::DESK, |ctx| {
        two_buttons(ctx, egui::pos2(200.0, 10.0));
    });
    let mut names: Vec<String> = drive::named_controls(&tree)
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    names.sort();
    assert_eq!(names, ["Open", "Save"]);
    assert!(drive::overlap_faults(&tree).is_empty());
}

#[test]
fn overlapping_controls_are_named_as_a_pair() {
    let tree = drive::tree(Screen::PHONE, |ctx| {
        two_buttons(ctx, egui::pos2(50.0, 10.0));
    });
    let faults = drive::overlap_faults(&tree);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(
        faults[0].contains("Save") && faults[0].contains("Open"),
        "{faults:?}"
    );
}

#[test]
fn screens_are_the_harness_sizes() {
    let size = |width, height| crate::surface::Rect {
        x: 0.0,
        y: 0.0,
        width,
        height,
    };
    assert_eq!(Screen::DESK.rect(), size(1280.0, 900.0));
    assert_eq!(Screen::PHONE.rect(), size(420.0, 760.0));
    assert_eq!(
        Screen::new(3.0, 4.0).raw_input().screen_rect,
        Some(crate::components::painting::native(
            Screen::new(3.0, 4.0).rect()
        ))
    );
}

// ---------------------------------------------------------------- Session

/// Three named, focusable buttons, nothing else, in paint order — the fixed surface the
/// tab-order, tap and walk tests below all drive. `second` flips when "Second" is actually
/// clicked, the proof `tap_named` needs: the tap landed on the real control, not just its rect.
struct ThreeButtons {
    second: bool,
}

impl ThreeButtons {
    fn new() -> Self {
        Self { second: false }
    }

    fn paint(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            let _ = ui.button("First");
            if ui.button("Second").clicked() {
                self.second = true;
            }
            let _ = ui.button("Third");
        });
    }
}

/// One `TextEdit`, nothing else — isolated so the text test never has to Tab past other
/// focusable controls to reach it.
struct TextField {
    value: String,
}

impl TextField {
    fn new() -> Self {
        Self {
            value: String::new(),
        }
    }

    fn paint(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.text_edit_singleline(&mut self.value);
        });
    }
}

#[test]
fn tab_walks_focus_through_the_buttons_in_paint_order() {
    let mut surface = ThreeButtons::new();
    let mut session = drive::Session::new(Screen::DESK);
    session.settle(|ctx| surface.paint(ctx));
    assert_eq!(session.focused(), None, "nothing has been tabbed to yet");

    for name in ["First", "Second", "Third"] {
        session.key(drive::Key::Tab, drive::Modifiers::NONE, |ctx| {
            surface.paint(ctx);
        });
        assert_eq!(session.focused().as_deref(), Some(name));
    }
}

#[test]
fn tap_named_lands_on_the_real_control() {
    let mut surface = ThreeButtons::new();
    let mut session = drive::Session::new(Screen::DESK);
    session.settle(|ctx| surface.paint(ctx));
    assert!(!surface.second);
    session.tap_named("Second", |ctx| surface.paint(ctx));
    assert!(
        surface.second,
        "the tap must reach the button egui painted, not just its rect"
    );
}

#[test]
fn text_types_into_the_text_edit() {
    let mut field = TextField::new();
    let mut session = drive::Session::new(Screen::DESK);
    session.settle(|ctx| field.paint(ctx));
    session.key(drive::Key::Tab, drive::Modifiers::NONE, |ctx| {
        field.paint(ctx);
    });
    session.text("hi", |ctx| field.paint(ctx));
    assert_eq!(field.value, "hi");
}

#[test]
fn walk_over_three_buttons_reports_every_stop_and_halts_on_a_repeat() {
    let mut surface = ThreeButtons::new();
    let mut session = drive::Session::new(Screen::DESK);
    let triples = drive::walk(
        &mut session,
        drive::Key::Tab,
        drive::Modifiers::NONE,
        80,
        |ctx| surface.paint(ctx),
    );
    // Three new stops, then one more: Tab off the last button clears focus in egui (it does
    // not wrap to the first), landing back on the unfocused root — already `seen` from the
    // walk's own start, so the walk halts there rather than looping forever.
    let to: Vec<&str> = triples.iter().map(|(_, to, _)| to.as_str()).collect();
    assert_eq!(
        to,
        ["First", "Second", "Third", drive::NOTHING_FOCUSED],
        "{triples:?}"
    );
    assert!(
        triples.iter().all(|(_, _, escaped)| *escaped),
        "every step here moves focus to a real, different control: {triples:?}"
    );
}

/// A synthetic, non-egui frame source: `id` and `name` name whichever node is "focused" on
/// this call, with no `egui::Context` or accesskit tree behind it — the shape a stuck-control
/// witness needs, matched to Settings' own `synthetic_focused_node`.
fn synthetic_focused_node(id: u64, name: &str) -> drive::Tree {
    let node_id = egui::accesskit::NodeId(id);
    let mut node = egui::accesskit::Node::new(egui::accesskit::Role::Button);
    node.set_label(name);
    drive::Tree {
        nodes: vec![(node_id, node)],
        tree: None,
        focus: node_id,
    }
}

#[test]
fn walk_frames_over_a_synthetic_source_stops_on_a_stuck_control() {
    let mut presses = 0u32;
    let triples = drive::walk_frames(
        |_events| {
            presses += 1;
            match presses {
                // The two settle frames `walk_frames` sends before its first key press.
                1 | 2 => synthetic_focused_node(0, drive::NOTHING_FOCUSED),
                // First real Tab: unfocused -> Before.
                3 => synthetic_focused_node(1, "Before"),
                // Second real Tab: Before -> Stuck.
                4 => synthetic_focused_node(2, "Stuck"),
                // Every further Tab reports the exact same node: a genuine trap.
                _ => synthetic_focused_node(2, "Stuck"),
            }
        },
        drive::Key::Tab,
        drive::Modifiers::NONE,
        10,
    );
    let to: Vec<&str> = triples.iter().map(|(_, to, _)| to.as_str()).collect();
    assert_eq!(to, ["Before", "Stuck", "Stuck"], "{triples:?}");
    let escaped: Vec<bool> = triples.iter().map(|(_, _, escaped)| *escaped).collect();
    assert_eq!(
        escaped,
        [true, true, false],
        "the walk must actually press Tab from Stuck and observe the id not change: {triples:?}"
    );
}

#[test]
fn frame_output_carries_the_shapes_a_frame_painted() {
    let mut session = drive::Session::new(Screen::DESK);
    let output = session.frame_output(Vec::new(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.label("Hello");
        });
    });
    assert!(!output.shapes.is_empty());
}
