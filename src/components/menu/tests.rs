//! The menu bar as data: what a chip is, what a row reports, and that an app
//! hears an id rather than a widget. Headless, one frame at a time.

use super::*;
use crate::design::typography::Token;
use egui::Rect;

fn ctx() -> egui::Context {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    ctx
}

/// Run one frame with the bar in a known band, clicking at `click` when given.
/// `time` advances: egui grows a popup over animated frames, and a clock that
/// never moves leaves the menu the size it was on the frame it opened.
fn frame(
    ctx: &egui::Context,
    menus: &[Menu<'_>],
    click: Option<egui::Pos2>,
    time: f64,
) -> Option<String> {
    let mut events = Vec::new();
    if let Some(pos) = click {
        events.push(egui::Event::PointerMoved(pos));
        events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::default(),
        });
        events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::default(),
        });
    }
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::Vec2::new(600.0, 200.0),
        )),
        time: Some(time),
        events,
        ..Default::default()
    };
    let mut chosen = None;
    let _ = ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let band = Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(400.0, 46.0));
            chosen = bar(ui, band, menus);
        });
    });
    chosen
}

fn file_menu() -> Vec<Menu<'static>> {
    vec![Menu::new(
        "File",
        vec![
            Item::keyed("quit", "Quit", "Ctrl+Q"),
            Item::Separator,
            Item::toggle("wrap", "Word wrap", true),
        ],
    )]
}

#[test]
fn an_empty_roster_or_a_collapsed_band_draws_nothing() {
    let ctx = ctx();
    assert_eq!(frame(&ctx, &[], None, 0.0), None);
    let menus = file_menu();
    let mut chosen = Some("x".to_owned());
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let collapsed = Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(0.0, 46.0));
            chosen = bar(ui, collapsed, &menus);
        });
    });
    assert_eq!(chosen, None, "a band with no width has no room for a chip");
}

#[test]
fn a_chip_opens_and_the_row_that_is_clicked_reports_its_id() {
    let ctx = ctx();
    let menus = file_menu();
    // The chip sits at the band's left edge; two frames, because a menu opens on
    // the first click and its rows only exist while it is open.
    // A menu opens on the chip, and egui grows the popup over animated frames, so
    // the rows only sit still once it has settled. The open menu drops below the
    // 46 pt bar: its first row spans y≈42..58, and the toggle past the separator
    // y≈74..86.
    let mut clock = 0.0;
    let mut tick = || {
        clock += 0.1;
        clock
    };
    let open = |ctx: &egui::Context, clock: &mut dyn FnMut() -> f64| {
        // One warm-up frame first: a widget egui has never laid out cannot be
        // clicked, so a click on the very first frame of a context hits nothing.
        assert_eq!(frame(ctx, &menus, None, clock()), None);
        assert_eq!(
            frame(ctx, &menus, Some(egui::pos2(20.0, 23.0)), clock()),
            None
        );
        for _ in 0..4 {
            assert_eq!(
                frame(ctx, &menus, None, clock()),
                None,
                "settling chooses nothing"
            );
        }
    };
    open(&ctx, &mut tick);
    assert_eq!(
        frame(&ctx, &menus, Some(egui::pos2(60.0, 50.0)), tick()).as_deref(),
        Some("quit")
    );
    open(&ctx, &mut tick);
    assert_eq!(
        frame(&ctx, &menus, Some(egui::pos2(60.0, 80.0)), tick()).as_deref(),
        Some("wrap"),
        "a toggle reports its id like any other row"
    );
}

#[test]
fn items_carry_their_own_shape() {
    let action = Item::action("save", "Save");
    let keyed = Item::keyed("quit", "Quit", "Ctrl+Q");
    let toggle = Item::toggle("wrap", "Word wrap", true);
    for (item, id) in [(&action, "save"), (&keyed, "quit"), (&toggle, "wrap")] {
        let seen = match item {
            Item::Action { id, .. } | Item::Toggle { id, .. } => *id,
            _ => "",
        };
        assert_eq!(seen, id);
    }
    let Item::Action { shortcut, .. } = keyed else {
        panic!("a keyed item is an action")
    };
    assert_eq!(shortcut, Some("Ctrl+Q"));
    let Item::Action { shortcut, .. } = action else {
        panic!("an action is an action")
    };
    assert_eq!(shortcut, None, "an action without a key shows no key");
}

#[test]
fn the_text_rows_are_the_ones_every_text_surface_has_had_since_windows_3() {
    let rows = text_editing(true, true);
    let ids: Vec<&str> = rows
        .iter()
        .map(|item| match item {
            Item::Action { id, .. } | Item::Toggle { id, .. } => *id,
            _ => "|",
        })
        .collect();
    assert_eq!(
        ids,
        [
            "kit.text.undo",
            "|",
            "kit.text.cut",
            "kit.text.copy",
            "kit.text.paste",
            "kit.text.delete",
            "|",
            "kit.text.select_all",
        ]
    );
    let enabled = |rows: &[Item<'_>], want: &str| {
        rows.iter().any(|item| match item {
            Item::Action { id, enabled, .. } => *id == want && *enabled,
            _ => false,
        })
    };
    let none = text_editing(false, false);
    for id in ["kit.text.cut", "kit.text.copy", "kit.text.delete"] {
        assert!(enabled(&rows, id), "{id} needs a selection");
        assert!(!enabled(&none, id), "{id} is dead without one");
    }
    assert!(!enabled(&none, "kit.text.paste"), "nothing to paste");
    assert!(
        enabled(&none, "kit.text.select_all") && enabled(&none, "kit.text.undo"),
        "undo and select-all never depend on a selection"
    );
}

#[test]
fn a_tab_row_reports_the_tab_that_was_clicked_and_draws_nothing_when_empty() {
    let ctx = ctx();
    let pages = vec![
        Tab::new("utilities", "Utilities", true),
        Tab::new("tools", "Tools", false),
    ];
    let mut chosen = Some("x".to_owned());
    let mut run = |click: Option<egui::Pos2>, time: f64, pages: &[Tab<'_>]| {
        let mut events = Vec::new();
        if let Some(pos) = click {
            events.push(egui::Event::PointerMoved(pos));
            for pressed in [true, false] {
                events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::default(),
                });
            }
        }
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::Vec2::new(600.0, 200.0),
            )),
            time: Some(time),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let band = Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(400.0, 30.0));
                chosen = tabs(ui, band, pages);
            });
        });
        chosen.clone()
    };
    assert_eq!(run(None, 0.0, &[]), None, "no tabs, nothing to click");
    assert_eq!(
        run(None, 0.1, &pages),
        None,
        "a warm-up frame lays the tabs out"
    );
    // The second tab sits right of the first: past "Utilities" plus its padding.
    let hit = run(Some(egui::pos2(120.0, 15.0)), 0.2, &pages);
    assert_eq!(hit.as_deref(), Some("tools"));
}

// -- `context`: the right-click menu -----------------------------------------------------
//
// `bar`'s dispatch is convicted above. `context` shares the same `Item` match but is an
// entirely separate `response.context_menu` call with its own copy of the `enabled` gate
// and the `Item::Toggle` branch — nothing here follows from `bar` being correct. Before
// these tests, no test in the crate called `context` at all: an id it invents, an
// `enabled` flag it ignores, or a `chosen` it never sets would all have gone unnoticed.

/// Right-click and left-click events for the headless input stream, mirroring `frame`'s
/// click events but on `PointerButton::Secondary` for the open.
fn context_events(pos: egui::Pos2, button: egui::PointerButton) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button,
            pressed: true,
            modifiers: egui::Modifiers::default(),
        },
        egui::Event::PointerButton {
            pos,
            button,
            pressed: false,
            modifiers: egui::Modifiers::default(),
        },
    ]
}

/// One frame with `context` attached to an 80x30 target at the origin, reporting what was
/// chosen.
fn context_run(
    ctx: &egui::Context,
    items: &[Item<'_>],
    events: Vec<egui::Event>,
    time: f64,
) -> Option<String> {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::Vec2::new(600.0, 400.0),
        )),
        time: Some(time),
        events,
        ..Default::default()
    };
    let mut chosen = None;
    let _ = ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let (_rect, response) =
                ui.allocate_exact_size(egui::vec2(80.0, 30.0), egui::Sense::click());
            chosen = context(&response, items);
        });
    });
    chosen
}

/// Right-click at `rc_pos` to open the context menu, let it settle over animated frames
/// (`context_menu` opens `at_pointer_fixed` and grows the same way `bar`'s popup does), then
/// click at `click_pos` and report what was chosen. `time` strictly increases across calls.
fn context_click(
    ctx: &egui::Context,
    items: &[Item<'_>],
    rc_pos: egui::Pos2,
    click_pos: egui::Pos2,
    time: &mut f64,
) -> Option<String> {
    let mut tick = || {
        *time += 0.1;
        *time
    };
    // A widget egui has never laid out cannot be right-clicked (same rule `bar`'s own test
    // documents), so the target needs one quiet frame to exist before the open.
    let _ = context_run(ctx, items, vec![], tick());
    let _ = context_run(
        ctx,
        items,
        context_events(rc_pos, egui::PointerButton::Secondary),
        tick(),
    );
    for _ in 0..6 {
        let _ = context_run(ctx, items, vec![], tick());
    }
    context_run(
        ctx,
        items,
        context_events(click_pos, egui::PointerButton::Primary),
        tick(),
    )
}

#[test]
fn context_reports_the_action_and_the_toggle_that_was_clicked() {
    // A counterfeit that drops `chosen = Some((*id).to_owned())` from either arm still
    // compiles, still opens the menu, and returns `None` forever — this test is the only
    // thing in the crate that would notice.
    let ctx = ctx();
    let items = vec![
        Item::action("go", "Go"),
        Item::Separator,
        Item::toggle("wrap", "Word wrap", true),
    ];
    let rc_pos = egui::pos2(50.0, 25.0);
    let mut t = 0.0;
    assert_eq!(
        context_click(&ctx, &items, rc_pos, egui::pos2(58.0, 45.0), &mut t).as_deref(),
        Some("go"),
        "the action row reports its id"
    );
    assert_eq!(
        context_click(&ctx, &items, rc_pos, egui::pos2(58.0, 69.0), &mut t).as_deref(),
        Some("wrap"),
        "the toggle row reports its id like any other row"
    );
}

#[test]
fn context_leaves_a_disabled_action_unclickable() {
    // A counterfeit that ignores `enabled` (`ui.add_enabled(true, button)`) still greys the
    // row's label — it just answers a click on it anyway. The visual is right; the gate is
    // gone. Only a click at the disabled row's own position tells the two apart.
    let ctx = ctx();
    let items = vec![
        Item::Action {
            id: "off",
            label: "Off",
            shortcut: None,
            enabled: false,
        },
        Item::action("on", "On"),
    ];
    let rc_pos = egui::pos2(50.0, 25.0);
    let mut t = 0.0;
    assert_eq!(
        context_click(&ctx, &items, rc_pos, egui::pos2(58.0, 39.0), &mut t),
        None,
        "a disabled row answers no click"
    );
    assert_eq!(
        context_click(&ctx, &items, rc_pos, egui::pos2(58.0, 63.0), &mut t).as_deref(),
        Some("on"),
        "its enabled neighbour still does"
    );
}

/// Two settled frames of `context`, open on `rc_pos`, as the accessibility tree it produced
/// — the same two-frames-because-egui-reads-the-last-one rule `a11y::tree_of` documents.
#[cfg(feature = "accesskit")]
fn context_tree(
    ctx: &egui::Context,
    items: &[Item<'_>],
    rc_pos: egui::Pos2,
) -> egui::accesskit::TreeUpdate {
    ctx.enable_accesskit();
    let mut t = 0.0;
    let mut tick = || {
        t += 0.1;
        t
    };
    let run = |ctx: &egui::Context, events: Vec<egui::Event>, time: f64| {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::Vec2::new(600.0, 400.0),
            )),
            time: Some(time),
            events,
            ..Default::default()
        };
        ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let (_rect, response) =
                    ui.allocate_exact_size(egui::vec2(80.0, 30.0), egui::Sense::click());
                let _ = context(&response, items);
            });
        })
    };
    // Same warm-up rule as `context_click`: the target must be laid out once before a
    // right-click on its rect can land.
    let _ = run(ctx, vec![], tick());
    let _ = run(
        ctx,
        context_events(rc_pos, egui::PointerButton::Secondary),
        tick(),
    );
    let mut last = None;
    for _ in 0..2 {
        last = Some(run(ctx, vec![], tick()));
    }
    last.unwrap()
        .platform_output
        .accesskit_update
        .expect("egui produced no accessibility tree — is the `accesskit` feature on?")
}

#[cfg(feature = "accesskit")]
#[test]
fn context_toggle_reports_its_displayed_state_through_accesskit() {
    // A counterfeit that shows `!*on` (a hand rather than the eye: reads fine, checks the
    // box the caller said was clear and clears the one they said was set) never fails a
    // dispatch test — clicking the row still reports its id either way. A screen reader, or
    // any test that asks the tree rather than the return value, is the only witness.
    use egui::accesskit::{Role, Toggled};
    let find_toggled = |tree: &egui::accesskit::TreeUpdate, label: &str| {
        tree.nodes
            .iter()
            .find(|(_, node)| node.role() == Role::MenuItemCheckBox && node.label() == Some(label))
            .and_then(|(_, node)| node.toggled())
    };
    let ctx_on = ctx();
    let on_tree = context_tree(
        &ctx_on,
        &[Item::toggle("wrap", "Word wrap", true)],
        egui::pos2(50.0, 25.0),
    );
    assert_eq!(
        find_toggled(&on_tree, "Word wrap"),
        Some(Toggled::True),
        "a toggle that is on must announce itself as on"
    );
    let ctx_off = ctx();
    let off_tree = context_tree(
        &ctx_off,
        &[Item::toggle("wrap", "Word wrap", false)],
        egui::pos2(50.0, 25.0),
    );
    assert_eq!(
        find_toggled(&off_tree, "Word wrap"),
        Some(Toggled::False),
        "a toggle that is off must announce itself as off"
    );
}

#[cfg(feature = "accesskit")]
#[test]
fn bar_toggle_reports_its_displayed_state_through_accesskit() {
    // `bar` owns a second, independent copy of the `Item::Toggle` arm — the same `!*on`
    // counterfeit above lands here too, unconvicted by anything that only checks which id a
    // click reports.
    use egui::accesskit::{Role, Toggled};
    let read_tree = |on: bool| -> egui::accesskit::TreeUpdate {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        ctx.enable_accesskit();
        let menus = vec![Menu::new(
            "File",
            vec![Item::toggle("wrap", "Word wrap", on)],
        )];
        let run = |events: Vec<egui::Event>, time: f64| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::Vec2::new(600.0, 200.0),
                )),
                time: Some(time),
                events,
                ..Default::default()
            };
            ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let band = Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(400.0, 46.0));
                    let _ = bar(ui, band, &menus);
                });
            })
        };
        let _ = run(vec![], 0.0);
        let _ = run(
            vec![
                egui::Event::PointerMoved(egui::pos2(20.0, 23.0)),
                egui::Event::PointerButton {
                    pos: egui::pos2(20.0, 23.0),
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
                egui::Event::PointerButton {
                    pos: egui::pos2(20.0, 23.0),
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            0.1,
        );
        let mut last = None;
        for i in 0..5 {
            last = Some(run(vec![], 0.2 + 0.1 * f64::from(i)));
        }
        last.unwrap()
            .platform_output
            .accesskit_update
            .expect("egui produced no accessibility tree — is the `accesskit` feature on?")
    };
    let find_toggled = |tree: &egui::accesskit::TreeUpdate| {
        tree.nodes
            .iter()
            .find(|(_, node)| {
                node.role() == Role::MenuItemCheckBox && node.label() == Some("Word wrap")
            })
            .and_then(|(_, node)| node.toggled())
    };
    assert_eq!(
        find_toggled(&read_tree(true)),
        Some(Toggled::True),
        "a toggle that is on must announce itself as on"
    );
    assert_eq!(
        find_toggled(&read_tree(false)),
        Some(Toggled::False),
        "a toggle that is off must announce itself as off"
    );
}

#[test]
fn bar_leaves_a_disabled_action_unclickable() {
    // The same `enabled`-dropping counterfeit as `context`'s, in `bar`'s own copy of the
    // `Item::Action` arm. Two fresh contexts, not one reopened: a click that misses every
    // interactive row (which is what a disabled row's rect is) can dismiss the popup by
    // itself, so reusing one context across the two clicks would blame the wrong thing for
    // the second miss.
    let menus = vec![Menu::new(
        "File",
        vec![
            Item::Action {
                id: "off",
                label: "Off",
                shortcut: None,
                enabled: false,
            },
            Item::action("on", "On"),
        ],
    )];
    let open_and_click = |click: egui::Pos2| -> Option<String> {
        let ctx = ctx();
        let mut clock = 0.0;
        let mut tick = || {
            clock += 0.1;
            clock
        };
        assert_eq!(frame(&ctx, &menus, None, tick()), None);
        assert_eq!(
            frame(&ctx, &menus, Some(egui::pos2(20.0, 23.0)), tick()),
            None
        );
        for _ in 0..4 {
            let _ = frame(&ctx, &menus, None, tick());
        }
        frame(&ctx, &menus, Some(click), tick())
    };
    assert_eq!(
        open_and_click(egui::pos2(60.0, 50.0)),
        None,
        "the disabled row answers no click"
    );
    assert_eq!(
        open_and_click(egui::pos2(60.0, 74.0)).as_deref(),
        Some("on"),
        "its enabled neighbour still does"
    );
}

#[test]
fn paste_is_gated_on_clipboard_not_on_selection() {
    // The doc comment promises `clipboard` greys Paste when there is nothing to paste. A
    // counterfeit that wires Paste's `enabled` to `selection` instead reads fine — both
    // parameters are booleans, both showed as `true` in the existing all-true/all-false
    // rows test — and is wrong exactly when the two disagree: a selection with an empty
    // clipboard must not still offer to paste it.
    let enabled = |rows: &[Item<'_>], want: &str| {
        rows.iter().any(|item| match item {
            Item::Action { id, enabled, .. } => *id == want && *enabled,
            _ => false,
        })
    };
    let selection_no_clipboard = text_editing(true, false);
    assert!(
        !enabled(&selection_no_clipboard, "kit.text.paste"),
        "a selection is not something to paste; an empty clipboard is"
    );
    let clipboard_no_selection = text_editing(false, true);
    assert!(
        enabled(&clipboard_no_selection, "kit.text.paste"),
        "a full clipboard offers to paste even with nothing selected"
    );
}

#[test]
fn menu_bar_width_sums_each_chips_padded_label() {
    // Nothing in the crate called `width` before this test — a counterfeit that returns a
    // constant, or that sums the wrong thing, still lets every caller lay out a menu bar
    // that happens to look fine until the label text or the chip count changes. Expectations
    // come from the same measurement `width` itself uses (`Token::Control.layout_no_wrap`)
    // plus the published `CHIP_PAD` constant — never a literal read off today's output.
    let ctx = ctx();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let label_width = |label: &str| {
                Token::Control
                    .layout_no_wrap(
                        ui.painter(),
                        label,
                        crate::design::palette::current().fg_dim,
                    )
                    .size()
                    .x
                    + 2.0 * CHIP_PAD.x
            };
            assert_eq!(width(ui, &[]), 0.0, "no menus claim no room");
            let file = vec![Menu::new("File", vec![])];
            assert_eq!(
                width(ui, &file),
                label_width("File"),
                "one chip's width is its label plus its own padding on both sides"
            );
            let file_and_view = vec![Menu::new("File", vec![]), Menu::new("View", vec![])];
            assert_eq!(
                width(ui, &file_and_view),
                label_width("File") + label_width("View") + 4.0,
                "two chips sum, they do not share or overwrite one another's width"
            );
        });
    });
}

/// `width` says how wide three chips WANT to be; `width_in` says how much they will
/// actually take, which is the question the title bar has to ask — it lays `leading` and
/// the page tabs out after the menus, and laying them out after a width that was never
/// drawn puts them in the middle of nothing.
#[test]
fn width_in_reports_the_room_the_chips_will_actually_take() {
    let ctx = ctx();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let menus = vec![
                Menu::new("File", vec![]),
                Menu::new("View", vec![]),
                Menu::new("Help", vec![]),
            ];
            let natural = width(ui, &menus);
            assert_eq!(
                width_in(ui, natural, &menus),
                natural,
                "a band exactly wide enough wears all three chips"
            );
            assert_eq!(
                width_in(ui, natural - 1.0, &menus),
                COMPACT_W,
                "one point short is short: the three become one"
            );
            assert_eq!(
                width_in(ui, COMPACT_W, &menus),
                COMPACT_W,
                "the compact chip fits its own width exactly"
            );
            assert_eq!(
                width_in(ui, COMPACT_W - 1.0, &menus),
                0.0,
                "too narrow for even that and nothing is drawn — a bar over the window \
                 controls is worse than no bar"
            );
            assert_eq!(width_in(ui, 1000.0, &[]), 0.0, "no menus claim no room");
        });
    });
}

/// The compact chip has to be a MENU, not a decoration: an overflow that collapses three
/// menus and then opens nothing has hidden the app's commands rather than fitted them.
/// Clicking it must put the three back, as submenu buttons inside its popup.
#[cfg(feature = "accesskit")]
#[test]
fn the_compact_chip_opens_the_menus_it_collapsed() {
    use egui::accesskit::Role;
    let ctx = ctx();
    ctx.enable_accesskit();
    let band = Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(COMPACT_W, 46.0));
    let chip = band.center();
    let mut tree = None;
    for frame in 0..4 {
        // the click lands on frame 1; the frames after it are the popup growing
        let events = if frame == 1 {
            vec![
                egui::Event::PointerMoved(chip),
                egui::Event::PointerButton {
                    pos: chip,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
                egui::Event::PointerButton {
                    pos: chip,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::default(),
                },
            ]
        } else {
            vec![egui::Event::PointerMoved(chip)]
        };
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::Vec2::new(600.0, 400.0),
                )),
                time: Some(f64::from(frame) * 0.1),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut menus = file_menu();
                    menus.push(Menu::new(
                        "View",
                        vec![Item::action("kit.view.zoom_in", "Zoom in")],
                    ));
                    menus.push(Menu::new(
                        "Help",
                        vec![Item::action("kit.help.about", "About")],
                    ));
                    let _ = bar(ui, band, &menus);
                });
            },
        );
        tree = output.platform_output.accesskit_update;
    }
    let tree = tree.expect("egui produced no accessibility tree");
    let labels: Vec<&str> = tree
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == Role::Button && !node.is_hidden())
        .filter_map(|(_, node)| node.label())
        .collect();
    assert!(
        labels.contains(&crate::text::strings::word(
            crate::text::strings::Word::More
        )),
        "this band is only as wide as the compact chip, so the bar must be wearing it: \
         {labels:?}"
    );
    for menu in ["File", "View", "Help"] {
        assert!(
            labels.iter().any(|label| label.starts_with(menu)),
            "{menu} must be reachable inside the compact chip (egui writes a submenu \
             button as \"{menu} ⏵\"): {labels:?}"
        );
    }
}

#[cfg(feature = "accesskit")]
#[test]
fn tabs_report_the_selected_state_they_were_given() {
    // A counterfeit that hands `segmented_tab` `!tab.selected` still dispatches the right id
    // on click — `tabs`' return value says nothing about which pill was painted selected.
    // Only the accessibility tree, which is what a screen reader and a label-driven test
    // both actually read, tells a currently-selected tab from its inverse.
    use egui::accesskit::{Role, Toggled};
    let ctx = ctx();
    crate::design::typography::install_fonts(&ctx);
    ctx.enable_accesskit();
    let pages = vec![
        Tab::new("utilities", "Utilities", true),
        Tab::new("tools", "Tools", false),
    ];
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::Vec2::new(600.0, 200.0),
        )),
        ..Default::default()
    };
    let mut out = None;
    for _ in 0..2 {
        out = Some(ctx.run(input.clone(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let band = Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(400.0, 30.0));
                let _ = tabs(ui, band, &pages);
            });
        }));
    }
    let tree = out
        .unwrap()
        .platform_output
        .accesskit_update
        .expect("egui produced no accessibility tree — is the `accesskit` feature on?");
    let find_toggled = |label: &str| {
        tree.nodes
            .iter()
            .find(|(_, node)| node.role() == Role::Button && node.label() == Some(label))
            .and_then(|(_, node)| node.toggled())
    };
    assert_eq!(
        find_toggled("Utilities"),
        Some(Toggled::True),
        "the selected tab must announce itself as selected"
    );
    assert_eq!(
        find_toggled("Tools"),
        Some(Toggled::False),
        "the unselected tab must not"
    );
}

fn keyboard_frame(
    ctx: &egui::Context,
    menus: &[Menu<'_>],
    key: Option<egui::Key>,
    width: f32,
) -> Option<String> {
    let events = key
        .map(|key| {
            vec![
                egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: false,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        })
        .unwrap_or_default();
    let mut chosen = None;
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(600.0, 300.0),
            )),
            events,
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                chosen = bar(
                    ui,
                    Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 46.0)),
                    menus,
                );
            });
        },
    );
    chosen
}

#[test]
fn f10_opens_real_menu_and_enter_dispatches_once() {
    let ctx = ctx();
    let menus = file_menu();
    keyboard_frame(&ctx, &menus, None, 400.0);
    assert_eq!(
        keyboard_frame(&ctx, &menus, Some(egui::Key::F10), 400.0),
        None
    );
    assert!(
        egui::Popup::is_any_open(&ctx),
        "F10 must open the actual egui menu"
    );
    assert_eq!(
        keyboard_frame(&ctx, &menus, Some(egui::Key::Enter), 400.0).as_deref(),
        Some("quit")
    );
    assert_eq!(keyboard_frame(&ctx, &menus, None, 400.0), None);
    assert!(!egui::Popup::is_any_open(&ctx));
}

#[test]
fn keyboard_skips_disabled_rows_and_separators_and_switches_peers() {
    let ctx = ctx();
    let menus = vec![
        Menu::new(
            "File",
            vec![
                Item::Action {
                    id: "disabled",
                    label: "Disabled",
                    shortcut: None,
                    enabled: false,
                },
                Item::Separator,
                Item::action("first", "First"),
                Item::Separator,
                Item::toggle("last", "Last", false),
            ],
        ),
        Menu::new("Help", vec![Item::action("help", "Help")]),
    ];
    keyboard_frame(&ctx, &menus, Some(egui::Key::F10), 400.0);
    keyboard_frame(&ctx, &menus, Some(egui::Key::ArrowUp), 400.0);
    assert_eq!(
        keyboard_frame(&ctx, &menus, Some(egui::Key::Enter), 400.0).as_deref(),
        Some("last")
    );
    keyboard_frame(&ctx, &menus, Some(egui::Key::F10), 400.0);
    keyboard_frame(&ctx, &menus, Some(egui::Key::ArrowRight), 400.0);
    assert_eq!(
        keyboard_frame(&ctx, &menus, Some(egui::Key::Enter), 400.0).as_deref(),
        Some("help")
    );
    keyboard_frame(&ctx, &menus, Some(egui::Key::F10), 400.0);
    keyboard_frame(&ctx, &menus, Some(egui::Key::ArrowLeft), 400.0);
    keyboard_frame(&ctx, &menus, Some(egui::Key::ArrowRight), 400.0);
    keyboard_frame(&ctx, &menus, Some(egui::Key::ArrowDown), 400.0);
    keyboard_frame(&ctx, &menus, Some(egui::Key::ArrowDown), 400.0);
    assert_eq!(
        keyboard_frame(&ctx, &menus, Some(egui::Key::Enter), 400.0).as_deref(),
        Some("first")
    );
}

#[test]
fn compact_keyboard_enters_actual_submenu_and_left_returns_to_root() {
    let ctx = ctx();
    let menus = vec![
        Menu::new("File", vec![Item::action("file", "File action")]),
        Menu::new("Help", vec![Item::action("help", "Help action")]),
    ];
    keyboard_frame(&ctx, &menus, None, 50.0);
    keyboard_frame(&ctx, &menus, Some(egui::Key::F10), 50.0);
    assert!(egui::Popup::is_any_open(&ctx));
    keyboard_frame(&ctx, &menus, Some(egui::Key::ArrowDown), 50.0);
    assert_eq!(
        keyboard_frame(&ctx, &menus, Some(egui::Key::Enter), 50.0),
        None
    );
    let focused = ctx
        .memory(egui::Memory::focused)
        .expect("submenu row focus");
    assert!(
        ctx.read_response(focused).is_some(),
        "focus belongs to a rendered row"
    );
    keyboard_frame(&ctx, &menus, Some(egui::Key::ArrowLeft), 50.0);
    keyboard_frame(&ctx, &menus, Some(egui::Key::ArrowUp), 50.0);
    keyboard_frame(&ctx, &menus, Some(egui::Key::ArrowRight), 50.0);
    assert_eq!(
        keyboard_frame(&ctx, &menus, Some(egui::Key::Enter), 50.0).as_deref(),
        Some("file")
    );
}

#[test]
fn disabled_only_menu_and_too_narrow_band_never_dispatch_or_open_phantom() {
    let ctx = ctx();
    let menus = vec![Menu::new(
        "File",
        vec![
            Item::Action {
                id: "disabled",
                label: "Disabled",
                shortcut: None,
                enabled: false,
            },
            Item::Separator,
        ],
    )];
    keyboard_frame(&ctx, &menus, Some(egui::Key::F10), 400.0);
    assert_eq!(
        keyboard_frame(&ctx, &menus, Some(egui::Key::Enter), 400.0),
        None
    );
    keyboard_frame(&ctx, &menus, Some(egui::Key::ArrowDown), 400.0);
    assert_eq!(
        keyboard_frame(&ctx, &menus, Some(egui::Key::Enter), 400.0),
        None
    );
    keyboard_frame(&ctx, &menus, Some(egui::Key::Escape), 400.0);
    keyboard_frame(&ctx, &menus, Some(egui::Key::F10), 10.0);
    assert!(!egui::Popup::is_any_open(&ctx));
}

#[test]
fn escape_restores_real_text_focus_and_navigation_does_not_edit() {
    let ctx = ctx();
    let mut text = String::from("kept");
    let mut editor = None;
    let mut run = |events: Vec<egui::Event>, focus: bool| {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(600.0, 300.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let _ = bar(
                        ui,
                        Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 46.0)),
                        &file_menu(),
                    );
                    ui.add_space(70.0);
                    let response = crate::components::text_field(
                        ui,
                        &mut text,
                        300.0,
                        crate::components::labels::A11y("Document"),
                        crate::components::labels::Placeholder(""),
                    );
                    editor = Some(response.id);
                    if focus {
                        response.request_focus();
                    }
                });
            },
        );
    };
    let key = |key| {
        vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]
    };
    run(Vec::new(), true);
    let old_focus = ctx.memory(egui::Memory::focused);
    run(key(egui::Key::F10), false);
    assert_ne!(ctx.memory(egui::Memory::focused), old_focus);
    run(key(egui::Key::ArrowDown), false);
    run(key(egui::Key::Escape), false);
    assert_eq!(ctx.memory(egui::Memory::focused), old_focus);
    run(vec![egui::Event::Text("!".into())], false);
    assert_eq!(
        text, "!kept",
        "Escape returned typing to the original editor"
    );
    assert!(!egui::Popup::is_any_open(&ctx));
}

#[test]
fn modified_f10_is_not_stolen_from_the_application() {
    for modifiers in [
        egui::Modifiers::SHIFT,
        egui::Modifiers::ALT,
        egui::Modifiers::CTRL,
    ] {
        let ctx = ctx();
        let _ = ctx.run(
            egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::F10,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                }],
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    assert_eq!(
                        bar(
                            ui,
                            Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 46.0)),
                            &file_menu()
                        ),
                        None
                    );
                    assert!(ctx.input(|input| input.events.iter().any(|event| matches!(
                        event,
                        egui::Event::Key {
                            key: egui::Key::F10,
                            pressed: true,
                            ..
                        }
                    ))));
                });
            },
        );
        assert!(!egui::Popup::is_any_open(&ctx));
    }
}

#[test]
fn keyboard_custody_and_escape_are_local_to_the_current_viewport() {
    let ctx = ctx();
    let child = egui::ViewportId::from_hash_of("second-menu-window");
    let drive = |viewport_id, key| {
        let mut input = egui::RawInput {
            viewport_id,
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(600.0, 300.0),
            )),
            ..Default::default()
        };
        input.viewports.insert(
            child,
            egui::ViewportInfo {
                parent: Some(egui::ViewportId::ROOT),
                ..Default::default()
            },
        );
        input.events = [true, false]
            .into_iter()
            .map(|pressed| egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            })
            .collect();
        let mut chosen = None;
        let mut open = false;
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                chosen = bar(
                    ui,
                    Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 46.0)),
                    &file_menu(),
                );
            });
            open = egui::Popup::is_any_open(ctx);
        });
        (chosen, open)
    };
    assert_eq!(drive(egui::ViewportId::ROOT, egui::Key::F10), (None, true));
    assert_eq!(drive(child, egui::Key::F10), (None, true));
    assert_eq!(drive(child, egui::Key::Escape), (None, false));
    assert_eq!(
        drive(egui::ViewportId::ROOT, egui::Key::Enter),
        (Some("quit".into()), false)
    );
}
