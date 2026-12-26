use super::*;
use crate::components::sidebar::SIDEBAR;
use egui::Pos2;
use egui::Rect;

/// A role with no icons step, like the explorer.
const PLAIN: PaneSpec = PaneSpec {
    role: "plain",
    side: Side::Left,
    default_width: 280.0,
    min_width: 180.0,
    max_width: 520.0,
    icons_width: None,
    open_label: "Show Plain",
    hide_label: "Hide Plain",
};

// ---- the drag, as a state machine ----

#[test]
fn a_labels_drag_follows_the_pointer_within_its_range() {
    let mut drag = PaneDrag::start(&SIDEBAR, PaneMode::Open, 220.0);
    drag.to(260.0);
    assert_eq!((drag.mode, drag.width), (PaneMode::Open, 260.0));
    drag.to(500.0);
    assert_eq!(drag.width, SIDEBAR.max_width);
    drag.to(130.0);
    assert_eq!(
        (drag.mode, drag.width),
        (PaneMode::Open, SIDEBAR.min_width),
        "between the narrowest width and the snap point the edge waits"
    );
    drag.to(100.0);
    assert_eq!(
        (drag.mode, drag.width),
        (PaneMode::Icons, 220.0),
        "a drag that ends in icons was not a resize: the width it started with comes back"
    );
}

#[test]
fn dragging_further_snaps_to_icons_then_hidden_and_back() {
    let mut drag = PaneDrag::start(&SIDEBAR, PaneMode::Open, 220.0);
    drag.to(100.0);
    assert_eq!(drag.mode, PaneMode::Icons);
    assert_eq!(drag.panel_width(), SIDEBAR.icons_width.unwrap());
    drag.to(10.0);
    assert_eq!(drag.mode, PaneMode::Hidden);
    assert_eq!(drag.panel_width(), HIDDEN_WIDTH);
    drag.to(60.0);
    assert_eq!(drag.mode, PaneMode::Icons);
    assert_eq!(drag.width, 220.0, "the shared width is untouched by snaps");
}

#[test]
fn leaving_icons_opens_labels_at_the_shared_width_and_holds_until_the_pointer_reaches_it() {
    let mut drag = PaneDrag::start(&SIDEBAR, PaneMode::Icons, 240.0);
    drag.to(150.0);
    assert_eq!((drag.mode, drag.width), (PaneMode::Open, 240.0));
    drag.to(200.0);
    assert_eq!(
        drag.width, 240.0,
        "short of the edge, the shared width holds"
    );
    drag.to(250.0);
    assert_eq!(drag.width, 250.0, "once reached, the edge follows again");
}

#[test]
fn the_snap_points_leave_a_gap_so_the_edge_does_not_flicker() {
    let mut drag = PaneDrag::start(&SIDEBAR, PaneMode::Open, 220.0);
    drag.to(115.0);
    assert_eq!(drag.mode, PaneMode::Icons);
    for x in [118.0, 125.0, 135.0, 122.0] {
        drag.to(x);
        assert_eq!(drag.mode, PaneMode::Icons, "at {x}");
    }
    let mut drag = PaneDrag::start(&SIDEBAR, PaneMode::Icons, 220.0);
    for x in [21.0, 30.0, 39.0] {
        drag.to(x);
        assert_eq!(drag.mode, PaneMode::Icons, "at {x}");
    }
}

#[test]
fn a_fast_drag_crosses_two_snap_points_in_one_frame() {
    let mut drag = PaneDrag::start(&SIDEBAR, PaneMode::Open, 220.0);
    drag.to(0.0);
    assert_eq!(drag.mode, PaneMode::Hidden);
    drag.to(300.0);
    assert_eq!((drag.mode, drag.width), (PaneMode::Open, 300.0));
}

// ---- the file ----

#[test]
fn the_layout_round_trips_and_shrugs_off_a_bad_file() {
    let mut layout = PaneLayout::new(&SIDEBAR);
    layout.width = 250.0;
    layout.set_mode("settings", PaneMode::Icons);
    layout.set_mode("lashon", PaneMode::Hidden);
    assert_eq!(PaneLayout::parse(&SIDEBAR, &layout.to_text()), layout);

    let junk = PaneLayout::parse(
        &SIDEBAR,
        "width = 9000\nnonsense\n[mode]\nverify = \"sideways\"\n",
    );
    assert_eq!(junk.width, SIDEBAR.max_width);
    assert_eq!(junk.mode("verify"), PaneMode::Open);
    assert_eq!(
        PaneLayout::parse(&SIDEBAR, "width = NaN").width,
        SIDEBAR.default_width
    );
}

#[test]
fn a_pane_with_no_icons_step_snaps_straight_shut_and_reopens_at_its_width() {
    let mut drag = PaneDrag::start(&PLAIN, PaneMode::Open, 300.0);
    drag.to(200.0);
    assert_eq!((drag.mode, drag.width), (PaneMode::Open, 200.0));
    drag.to(130.0);
    assert_eq!(drag.mode, PaneMode::Hidden, "no icons step in between");
    assert_eq!(drag.width, 300.0, "snapping shut was not a resize");
    drag.to(150.0);
    assert_eq!(drag.mode, PaneMode::Hidden, "the gap holds it shut");
    drag.to(170.0);
    assert_eq!((drag.mode, drag.width), (PaneMode::Open, 300.0));
    assert!(!PLAIN.modes().contains(&PaneMode::Icons));
}

#[test]
fn a_sidebar_file_written_before_panes_still_reads() {
    let old = PaneLayout::parse(&SIDEBAR, "width = 200\n\n[mode]\n\"a\" = \"labels\"\n");
    assert_eq!(old.mode("a"), PaneMode::Open);
    assert_eq!(old.width, 200.0);
}

#[test]
fn a_right_pane_measures_from_the_right_edge() {
    const RIGHT: PaneSpec = PaneSpec {
        side: Side::Right,
        ..PLAIN
    };
    let file = std::env::temp_dir().join(format!(
        "axui-pane-right-{}-{:?}.toml",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_file(&file);
    let ctx = egui::Context::default();
    let mut left = 0.0;
    for i in 0..4 {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 400.0))),
            time: Some(f64::from(i) * 0.05),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            Pane::new(&RIGHT, "r").file(&file).show(ctx, |ui, _| {
                left = ui.max_rect().left();
            });
            egui::CentralPanel::default().show(ctx, |_| {});
        });
    }
    assert_eq!(left, 1000.0 - RIGHT.default_width);
}
