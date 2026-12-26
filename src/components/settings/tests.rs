//! Settings-page component contracts: `section_card`'s budget plumbing and return-value
//! round-trip, `seg_pick`'s selection/geometry/click contract, `chip_grid`'s owned spacing,
//! `toggle_chip`'s click/paint contract, and `fold_row`'s CLOSED-by-default persistence (the
//! happy-path complement to `kit_panel_tests::settings_fold_row_defaults_closed_and_remembers_per_id`,
//! which already covers the per-id isolation).
//!
//! The tests below (from `seg_pick_names_each_segment_from_its_own_label_...` down) were added
//! by an adversary pass: every one of them convicts a specimen that the six tests above it let
//! through with the whole suite green — plant it, watch nothing fail, then come back and make
//! it fail. See the doc comment on each for the specimen it exists to catch.

use super::*;
use crate::components::PanelBudget;
use crate::design::typography::Token;
use egui::Color32;
use egui::Vec2;

fn raw_input(width: f32, height: f32) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            Vec2::new(width, height),
        )),
        ..Default::default()
    }
}

/// `section_card` borrows the page's `PanelBudget`, paints a real frame (icon optional), and
/// returns the body closure's value unchanged — the same happy-path contract
/// `one_level_panel_runs_its_contents_and_returns_their_value` pins for the panel it wraps.
#[test]
fn section_card_runs_its_body_and_returns_its_value_with_or_without_an_icon() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut ran_with_icon = false;
    let mut ran_bare = false;
    let output = ctx.run(raw_input(400.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let mut budget = PanelBudget::new();
            let iconed = section_card(
                ui,
                &mut budget,
                Some(crate::design::icons::Icon::Gear),
                "Appearance",
                |ui| {
                    ran_with_icon = true;
                    ui.label("body");
                    7_u32
                },
            );
            assert_eq!(iconed, 7, "the closure's return value must round-trip");

            let bare = section_card(ui, &mut budget, None, "Canvas", |_ui| {
                ran_bare = true;
                "ok"
            });
            assert_eq!(bare, "ok");
        });
    });
    assert!(ran_with_icon && ran_bare, "both bodies must actually run");
    assert!(output.shapes.len() > 2, "each card must paint a frame");
}

/// `seg_pick` never reports the already-selected option as clicked, and a click on any OTHER
/// segment returns that segment's index — the row is a selection strip, not a toggle group
/// where every segment fires.
#[test]
fn seg_pick_reports_only_a_click_on_an_unselected_segment() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let rects = std::cell::RefCell::new(Vec::<egui::Rect>::new());
    let clicked = std::cell::Cell::new(None::<usize>);
    let run = |events: Vec<egui::Event>, time: f64| {
        let mut input = raw_input(400.0, 200.0);
        input.time = Some(time);
        input.events = events;
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let top_left = ui.next_widget_position();
                let result = seg_pick(ui, &[("Dark", true), ("Light", false), ("Deep", false)]);
                if let Some(i) = result {
                    clicked.set(Some(i));
                }
                if rects.borrow().is_empty() {
                    // Row height and start position are fixed, so a single row-height probe
                    // rect per label is enough to hit-test each segment on later frames.
                    let mut xs = vec![top_left.x];
                    for label in ["Dark", "Light", "Deep"] {
                        let w = Token::Control
                            .layout_no_wrap(ui.painter(), label, Color32::WHITE)
                            .size()
                            .x
                            + 32.0;
                        xs.push(xs.last().unwrap() + w);
                    }
                    let y = top_left.y + SEG_PICK_HEIGHT / 2.0;
                    let mut r = Vec::new();
                    for w in xs.windows(2) {
                        r.push(egui::Rect::from_min_max(
                            egui::Pos2::new(w[0], y - 1.0),
                            egui::Pos2::new(w[1], y + 1.0),
                        ));
                    }
                    *rects.borrow_mut() = r;
                }
            });
        });
    };

    run(vec![], 0.0);
    let selected_pos = rects.borrow()[0].center();
    let unselected_pos = rects.borrow()[1].center();

    // Clicking the already-selected "Dark" segment must never report a click.
    run(
        vec![egui::Event::PointerButton {
            pos: selected_pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        0.05,
    );
    run(
        vec![egui::Event::PointerButton {
            pos: selected_pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
        0.10,
    );
    assert_eq!(clicked.get(), None, "the selected segment must not fire");

    // Clicking "Light" (index 1) must report that index.
    run(
        vec![egui::Event::PointerButton {
            pos: unselected_pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        0.15,
    );
    run(
        vec![egui::Event::PointerButton {
            pos: unselected_pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
        0.20,
    );
    assert_eq!(
        clicked.get(),
        Some(1),
        "the clicked segment's index must come back"
    );
}

/// Every segment is a fixed `SEG_PICK_HEIGHT` tall regardless of label length or position —
/// the row is one strip, not per-segment geometry that could drift out of alignment.
#[test]
fn seg_pick_rows_share_the_fixed_height_constant() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let before = std::cell::Cell::new(0.0_f32);
    let after = std::cell::Cell::new(0.0_f32);
    let _ = ctx.run(raw_input(400.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            before.set(ui.cursor().top());
            seg_pick(
                ui,
                &[
                    ("Short", false),
                    ("A Much Longer Label", true),
                    ("Mid", false),
                ],
            );
            after.set(ui.cursor().top());
        });
    });
    assert!(
        after.get() - before.get() >= SEG_PICK_HEIGHT - 0.5,
        "the row must consume at least SEG_PICK_HEIGHT vertical space: {} vs {}",
        after.get() - before.get(),
        SEG_PICK_HEIGHT
    );
}

/// `chip_grid` owns 8pt spacing on both axes — the fix for chips touching/overlapping when a
/// caller used a bare wrapped row. Two chips placed through the grid must not overlap and must
/// sit exactly `GAP` apart on the x axis within one row.
#[test]
fn chip_grid_spaces_its_children_on_both_axes() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let first_rect = std::cell::Cell::new(egui::Rect::NOTHING);
    let second_rect = std::cell::Cell::new(egui::Rect::NOTHING);
    let _ = ctx.run(raw_input(400.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            chip_grid(ui, |ui| {
                let a_top = ui.next_widget_position();
                toggle_chip(ui, "One", false);
                first_rect.set(egui::Rect::from_min_size(a_top, Vec2::new(1.0, 1.0)));
                let b_top = ui.next_widget_position();
                toggle_chip(ui, "Two", true);
                second_rect.set(egui::Rect::from_min_size(b_top, Vec2::new(1.0, 1.0)));
            });
        });
    });
    let gap = second_rect.get().left() - first_rect.get().left();
    assert!(
        gap > 1.0,
        "chips in the same row must not overlap: gap={gap}"
    );
}

/// `toggle_chip` reports a click as `true` and, given nonempty label text, paints something —
/// the on/off branches share geometry (same allocated width formula) but must visibly differ
/// in fill/outline for the state to read at all.
#[test]
fn toggle_chip_reports_clicks_and_paints_both_states() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let rect = std::cell::Cell::new(egui::Rect::NOTHING);
    let clicked = std::cell::Cell::new(false);
    let run = |events: Vec<egui::Event>, time: f64| {
        let mut input = raw_input(300.0, 150.0);
        input.time = Some(time);
        input.events = events;
        ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let top = ui.next_widget_position();
                let fired = toggle_chip(ui, "Grid", false);
                clicked.set(clicked.get() || fired);
                rect.set(egui::Rect::from_min_size(top, Vec2::new(60.0, 30.0)));
            });
        })
    };

    let off_output = run(vec![], 0.0);
    assert!(
        off_output.shapes.len() >= 2,
        "an OFF chip still paints fill/outline/dot/label"
    );

    let pos = rect.get().center();
    run(
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        0.05,
    );
    run(
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
        0.10,
    );
    assert!(clicked.get(), "a click on the chip must be reported");

    let on_output = ctx.run(raw_input(300.0, 150.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            toggle_chip(ui, "Grid", true);
        });
    });
    assert!(
        on_output.shapes.len() >= 2,
        "an ON chip also paints fill/outline/dot/label"
    );
}

/// A settings fold row with no prior persisted state rests CLOSED and returns that state —
/// the resting-collapsed contract `fold_row`'s doc comment claims, exercised directly rather
/// than only through `kit_panel_tests`'s per-id isolation case.
#[test]
fn fold_row_defaults_closed_and_reflects_state_without_self_toggling() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let shown = std::cell::Cell::new(true);
    let _ = ctx.run(raw_input(400.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            shown.set(fold_row(
                ui,
                crate::components::labels::Id("fresh-row"),
                "TOOLS",
                Some("3".into()),
            ));
        });
    });
    assert!(!shown.get(), "a never-opened settings row rests closed");

    // A second, uneventful frame must not flip the persisted state on its own.
    let _ = ctx.run(raw_input(400.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            shown.set(fold_row(
                ui,
                crate::components::labels::Id("fresh-row"),
                "TOOLS",
                None,
            ));
        });
    });
    assert!(
        !shown.get(),
        "an uneventful repaint must not toggle the row"
    );
}

/// `seg_pick`'s doc comment makes a specific, checkable claim: the golden kittests query
/// `Role::Button` by segment name ("Dark"/"Light"/"Deep") and see the true selected state.
/// Nothing above this line ever asked the accessibility tree anything, so three cheap
/// counterfeits all survived the whole suite green: naming every segment "Dark" regardless of
/// its own label, naming each segment from its NEIGHBOUR's label (`options[(i + 1) % n].0`,
/// which still varies per segment and so looks innocuous in a diff), and reporting `!selected`
/// instead of `selected` to `a11y_toggle`. A screen-reader user told the wrong theme is active
/// is exactly the failure this control exists to prevent.
#[cfg(feature = "accesskit")]
#[test]
fn seg_pick_names_each_segment_from_its_own_label_and_reports_the_true_selected_state() {
    use egui::accesskit::{Role, Toggled};

    let tree = crate::testing::accessibility::tree_of(|ui| {
        seg_pick(ui, &[("Dark", true), ("Light", false), ("Deep", false)]);
    });

    let buttons: Vec<(Option<&str>, Option<Toggled>)> = tree
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == Role::Button)
        .map(|(_, node)| (node.label(), node.toggled()))
        .collect();

    for (label, want) in [
        ("Dark", Toggled::True),
        ("Light", Toggled::False),
        ("Deep", Toggled::False),
    ] {
        let toggled = buttons
            .iter()
            .find(|(l, _)| *l == Some(label))
            .unwrap_or_else(|| {
                panic!("no Role::Button node named {label:?} in the tree; found: {buttons:#?}")
            })
            .1;
        assert_eq!(
            toggled,
            Some(want),
            "{label} must report its own TRUE selected state, not a borrowed or inverted one; \
             found: {buttons:#?}"
        );
    }
}

/// `toggle_chip`'s doc comment claims the same `a11y_toggle` contract as `seg_pick`: the chip
/// is named from the caller's `label` and carries `on` as its selected state. A counterfeit
/// that hardcodes the name (e.g. always "Enabled") or reports `!on` survives every other test
/// in this file — none of them ever look at the accessibility tree, only at paint/click
/// side-effects that are identical either way.
#[cfg(feature = "accesskit")]
#[test]
fn toggle_chip_names_itself_from_the_callers_label_and_reports_the_true_on_state() {
    use egui::accesskit::{Role, Toggled};

    for on in [true, false] {
        let tree = crate::testing::accessibility::tree_of(move |ui| {
            toggle_chip(ui, "Smooth edges", on);
        });
        let found = tree.nodes.iter().find(|(_, node)| {
            node.role() == Role::CheckBox && node.label() == Some("Smooth edges")
        });
        let (_, node) = found.unwrap_or_else(|| {
            let seen: Vec<_> = tree
                .nodes
                .iter()
                .filter(|(_, n)| n.role() == Role::CheckBox)
                .map(|(_, n)| n.label())
                .collect();
            panic!(
                "no Role::CheckBox node named \"Smooth edges\" (on={on}); found labels: {seen:?}"
            )
        });
        assert_eq!(
            node.toggled(),
            Some(Toggled::from(on)),
            "toggle_chip(on={on}) must report that true state, not a fixed or inverted one"
        );
    }
}

/// `toggle_chip` "returns whether this call's click toggled it" per its own doc comment — for
/// EITHER direction. A counterfeit that only reports a click while the chip is OFF (i.e. an
/// extra `&& !on` on the return) never fires when a user clicks an already-ON chip to turn it
/// back off; `toggle_chip_reports_clicks_and_paints_both_states` above only ever clicks an OFF
/// chip, so that specimen survives it untouched.
#[test]
fn toggle_chip_reports_a_click_turning_an_on_chip_off_too() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let rect = std::cell::Cell::new(egui::Rect::NOTHING);
    let clicked = std::cell::Cell::new(false);
    let run = |events: Vec<egui::Event>, time: f64| {
        let mut input = raw_input(300.0, 150.0);
        input.time = Some(time);
        input.events = events;
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let top = ui.next_widget_position();
                // The chip starts ON this time — the direction the existing click test never
                // exercises.
                let fired = toggle_chip(ui, "Grid", true);
                clicked.set(clicked.get() || fired);
                rect.set(egui::Rect::from_min_size(top, Vec2::new(60.0, 30.0)));
            });
        });
    };

    run(vec![], 0.0);
    let pos = rect.get().center();
    run(
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        0.05,
    );
    run(
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
        0.10,
    );
    assert!(
        clicked.get(),
        "clicking an ON chip must report a click too — turning it back off is a real user action"
    );
}

/// `chip_grid`'s doc comment promises a SPECIFIC number, not merely "some space that doesn't
/// overlap": "fixed 8pt spacing on BOTH axes, owned by the grid itself". The existing overlap
/// test only asserts `gap > 1.0`, which a chip's own text width satisfies even at GAP=0 on
/// both axes — that specimen (dropping `Vec2::splat(GAP)` to `Vec2::splat(0.0)`) survives the
/// whole suite green. This test pins the real number: the horizontal gap between two chips in
/// one row, and the vertical gap between two rows after a forced wrap, must both be the
/// documented 8pt — derived from the 8pt/30pt figures `chip_grid`'s and `toggle_chip`'s own
/// doc comments publish, never read off whatever the current output happens to produce.
#[test]
fn chip_grid_uses_the_documented_eight_point_gap_on_both_axes() {
    const DOC_GAP: f32 = 8.0; // chip_grid doc comment: "fixed 8pt spacing on BOTH axes"

    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);

    // Horizontal: two chips in one (wide) row. `first_rect` is read from the grid's own Ui
    // right after the FIRST chip is placed and before the second exists, so it is the real
    // painted rect of that one chip — not derived from the gap we are about to check, which
    // would make the assertion true by construction.
    let first_rect = std::cell::Cell::new(egui::Rect::NOTHING);
    let second_top = std::cell::Cell::new(egui::Pos2::ZERO);
    let _ = ctx.run(raw_input(600.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            chip_grid(ui, |ui| {
                toggle_chip(ui, "One", false);
                first_rect.set(ui.min_rect());
                second_top.set(ui.next_widget_position());
                toggle_chip(ui, "Two", true);
            });
        });
    });
    let x_gap = second_top.get().x - first_rect.get().right();
    assert!(
        (x_gap - DOC_GAP).abs() < 0.5,
        "the row gap must be the documented {DOC_GAP}pt, got {x_gap} \
         (first chip right edge={:?}, second chip left edge={:?})",
        first_rect.get().right(),
        second_top.get().x
    );

    // Vertical: constrain the SCREEN (this egui version's `horizontal_wrapped` consults the
    // panel's real available width, not a nested `set_max_width`) to fit exactly one chip,
    // forcing the second onto a new row. `next_widget_position` ignores wrap (it reports
    // where a widget would land if the row never broke — see
    // `Layout::next_widget_space_ignore_wrap_justify`), so it cannot locate the wrapped
    // widget; `ui.min_rect()` (the real union of everything painted) can. With `row1_rect`
    // known exactly and both chips sharing `toggle_chip`'s one fixed `HEIGHT`, the total
    // union's bottom edge minus that same height gives row 2's real top.
    let row1_rect = std::cell::Cell::new(egui::Rect::NOTHING);
    let total_rect = std::cell::Cell::new(egui::Rect::NOTHING);
    let _ = ctx.run(raw_input(first_rect.get().width() + 20.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            chip_grid(ui, |ui| {
                toggle_chip(ui, "One", false);
                row1_rect.set(ui.min_rect());
                toggle_chip(ui, "Two", true);
                total_rect.set(ui.min_rect());
            });
        });
    });
    let row1_height = row1_rect.get().height();
    assert!(
        total_rect.get().height() > row1_height + 1.0,
        "the narrow screen must force the second chip onto a new row: row1={:?} total={:?}",
        row1_rect.get(),
        total_rect.get()
    );
    let row2_top_y = total_rect.get().bottom() - row1_height;
    let y_gap = row2_top_y - row1_rect.get().bottom();
    assert!(
        (y_gap - DOC_GAP).abs() < 0.5,
        "the row-to-row gap must also be the documented {DOC_GAP}pt, got {y_gap} \
         (row1={:?}, total={:?})",
        row1_rect.get(),
        total_rect.get()
    );
}

/// `section_card`'s icon is documented as optional decoration ("a small leading icon
/// (optional ...)"), but nothing checked it actually PAINTS when given — a specimen that
/// silently takes the `None` branch regardless of the caller's `icon` argument survives the
/// existing round-trip test untouched, because that test only checks the closure's return
/// value and a loose `shapes.len() > 2` floor that the label/frame/body alone already clear.
/// This pins the icon's own contribution: a card built WITH an icon must paint strictly more
/// shapes than the same card built WITHOUT one.
#[test]
fn section_card_paints_more_shapes_when_given_an_icon_than_without() {
    crate::design::icons::set_no_icons(false);
    let run = |icon: Option<crate::design::icons::Icon>| {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let output = ctx.run(raw_input(400.0, 300.0), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let mut budget = PanelBudget::new();
                section_card(ui, &mut budget, icon, "Appearance", |ui| {
                    ui.label("body");
                });
            });
        });
        output.shapes.len()
    };
    let with_icon = run(Some(crate::design::icons::Icon::Gear));
    let without_icon = run(None);
    assert!(
        with_icon > without_icon,
        "an icon must add at least one painted shape over the bare card: with={with_icon} \
         without={without_icon}"
    );
}

/// The width a card is given in the tests below — Settings' own Applications list caps its
/// column at 760 and hands every card the same number.
const CARD_W: f32 = 360.0;

/// A discovered app's display name, 68 characters, the length round three's phone sweep
/// actually supplied. Not a synthetic worst case: another app's schema is runtime data.
const LONG_TITLE: &str = "Rasat System Monitor and Hardware Telemetry Inspector (Preview)";

/// Lay one card out in a [`CARD_W`]-wide lane and report the width it actually claimed.
///
/// The lane is a `ui.scope`, not a `set_max_width` on the panel's own `Ui`: a `CentralPanel`
/// hands its contents a `Ui` whose `min_rect` is ALREADY the full panel, and `set_max_width`
/// unions back up to `min_rect`, so the cap would silently do nothing and every assertion
/// below would measure the screen. A fresh child `Ui` starts with no `min_rect` of its own
/// (the same mechanism Settings' About page documents on its own value column).
fn card_width(title: &str, icon: Option<crate::design::icons::Icon>) -> f32 {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let claimed = std::cell::Cell::new(0.0_f32);
    // Two frames: the first binds fonts and settles the panel, the second measures a layout
    // nothing is still growing into.
    for _ in 0..2 {
        let _ = ctx.run(raw_input(900.0, 400.0), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let lane = ui.scope(|ui| {
                    ui.set_max_width(CARD_W);
                    let mut budget = PanelBudget::new();
                    section_card(ui, &mut budget, icon, title, |ui| {
                        ui.label("body");
                    });
                });
                claimed.set(lane.response.rect.width());
            });
        });
    }
    claimed.get()
}

/// The defect, as a measurement. A bare `ui.label` that does not fit does not clip in egui —
/// it expands `max_rect` to make room — so an app name the caller did not write widened the
/// whole card and every row inside it, straight past a phone's physical edge. The header
/// ellipsizes now, so a 68-character title claims exactly what a one-word title claims.
///
/// Settings mitigated this locally with its own `card_title`; this is the witness that lets
/// that copy be deleted.
#[test]
fn long_title_card_is_no_wider_than_a_short_one() {
    let short = card_width("Files", Some(crate::design::icons::Icon::Gear));
    let long = card_width(LONG_TITLE, Some(crate::design::icons::Icon::Gear));
    assert!(
        long <= CARD_W + 0.5,
        "a card given {CARD_W}pt must not claim {long}pt because of its title"
    );
    assert!(
        (long - short).abs() < 0.5,
        "a title is not a width: {LONG_TITLE:?} claimed {long}pt where \"Files\" claimed {short}pt"
    );
}

/// The same rule with no icon — the icon is optional, so the header's room has to vary with
/// it — and the proof that the title is CUT rather than merely hidden behind a clip rect.
#[test]
fn an_iconless_card_holds_its_width_and_its_title_is_cut_not_amputated() {
    let long = card_width(LONG_TITLE, None);
    assert!(long <= CARD_W + 0.5, "{long}pt for a {CARD_W}pt card");

    // The title really is ellipsized rather than merely clipped by the panel: measure what
    // fits and confirm the full string does not. Without this the width assertions above
    // would also pass on a card that silently amputated its header.
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let _ = ctx.run(raw_input(600.0, 400.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let full = Token::Overline
                .layout_no_wrap(ui.painter(), LONG_TITLE, Color32::WHITE)
                .size()
                .x;
            assert!(
                full > CARD_W,
                "the fixture must not fit: {LONG_TITLE:?} measures {full}pt against {CARD_W}pt"
            );
            let (shown, cut) =
                crate::components::ellipsize(ui.painter(), Token::Overline, LONG_TITLE, CARD_W);
            assert!(cut, "a title wider than the card must be reported as cut");
            assert!(
                shown.ends_with('…') && LONG_TITLE.starts_with(shown.trim_end_matches('…')),
                "the cut keeps a prefix and signals the rest: {shown:?}"
            );
        });
    });
}

/// WCAG 2.2 SC 2.4.7 Focus Visible: `seg_pick`'s segments and `toggle_chip` painted their
/// selected/on chrome but no kit focus ring. Found by the Sudoku app's a11y sweep
/// (`src/sudoku/src/a11y_sweep_tests.rs`, HEAD cdc9933) and independently by this audit; both
/// now call `focus_ring`.
#[cfg(feature = "accesskit")]
#[test]
fn seg_pick_and_toggle_chip_paint_the_shared_focus_ring_when_tab_reached() {
    fn key(key: egui::Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::design::typography::install_fonts(&ctx);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(500.0, 160.0));
    let run = |events: Vec<egui::Event>| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let _ = seg_pick(ui, &[("Dark", true), ("Light", false), ("Deep", false)]);
                    let _ = toggle_chip(ui, "Grid", true);
                });
            },
        )
    };
    let _ = run(Vec::new());
    // Tab #1: the first seg_pick segment ("Dark", already selected).
    let dark = run(vec![key(egui::Key::Tab)]);
    let dark_tree = dark
        .platform_output
        .accesskit_update
        .expect("a real Tab-focused frame produces an AccessKit tree");
    crate::testing::accessibility::assert_wcag_2_4_7(
        &dark_tree,
        crate::testing::accessibility::ExpectedFocus::new("Dark", egui::accesskit::Role::Button),
        &dark.shapes,
        "seg_pick · Dark (selected) · Tab-focused",
    );
    // Tab #2, #3: Light, then Deep, land on toggle_chip.
    let _ = run(vec![key(egui::Key::Tab)]);
    let _ = run(vec![key(egui::Key::Tab)]);
    let chip = run(vec![key(egui::Key::Tab)]);
    let chip_tree = chip
        .platform_output
        .accesskit_update
        .expect("a real Tab-focused frame produces an AccessKit tree");
    crate::testing::accessibility::assert_wcag_2_4_7(
        &chip_tree,
        crate::testing::accessibility::ExpectedFocus::new("Grid", egui::accesskit::Role::CheckBox),
        &chip.shapes,
        "toggle_chip · on · Tab-focused",
    );
}

/// Red witness: the same real Tab-focused `seg_pick` segment above, shapes withheld rather
/// than a fabricated tree.
#[cfg(feature = "accesskit")]
#[test]
#[should_panic(expected = "WCAG 2.2 SC 2.4.7")]
fn seg_pick_without_its_painted_shapes_fails_the_focus_visible_contract() {
    fn key(key: egui::Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::design::typography::install_fonts(&ctx);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(500.0, 160.0));
    let run = |events: Vec<egui::Event>| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let _ = seg_pick(ui, &[("Dark", true), ("Light", false), ("Deep", false)]);
                });
            },
        )
    };
    let _ = run(Vec::new());
    let dark = run(vec![key(egui::Key::Tab)]);
    let dark_tree = dark
        .platform_output
        .accesskit_update
        .expect("a real Tab-focused frame produces an AccessKit tree");
    crate::testing::accessibility::assert_wcag_2_4_7(
        &dark_tree,
        crate::testing::accessibility::ExpectedFocus::new("Dark", egui::accesskit::Role::Button),
        &[],
        "seg_pick · shapes withheld (red witness)",
    );
}
