//! WCAG 2.2 SC 2.1.2 No Keyboard Trap — the kit's MODAL surfaces.
//!
//! The sixth ratchet's specimen (`a11y_tests.rs`) proves the Tab exit from an ordinary
//! focused Kit control. Its own "what this does not claim" section says so explicitly:
//! it "does not certify … modal focus containment." A sheet, a `panel::modal`, and a
//! close-guard card are each a component that DOES contain focus — they paint over the
//! rest of the page and are the one place in the kit where a person could plausibly get
//! stuck. This module drives each of them with real egui key events and proves the exit
//! this ledger promised is still owed.
//!
//! Three surfaces, because a grep for `Order::Foreground`/`egui::Window::new` across the
//! kit finds exactly three focus-containing overlays that are not the shared nonmodal
//! notification stack (already SC 4.1.3's territory, not this one):
//!
//! - [`crate::components::sheet::show`] — the hand-rolled sheet every app uses for "something modal
//!   over the page." Its own doc comment requires Esc to close it; that is this module's
//!   exit route.
//! - [`crate::components::panel::modal`] — the shared `egui::Window`-based dialog layer (Studio's
//!   eight consumers). `escape_dismisses` defaults to `true`; that is this module's exit
//!   route for the default configuration. The `false` configuration is an application
//!   choice to own the key itself (Studio's Preferences, capturing a shortcut) and is out
//!   of this module's reach on purpose — it is application-owned focus handling, not a
//!   kit contract.
//! - [`crate::app::close_guard::CloseGuard`]'s armed card — unlike the other two, it has NO
//!   Escape route at all (`close_guard.rs` has no `Key::Escape` read anywhere). Its only
//!   documented exit is reaching one of its chips and activating it, so this module
//!   proves that route explicitly: Tab and Shift+Tab actually move focus between its
//!   chips, and Enter on the focused Cancel chip disarms the card. That asymmetry with
//!   the other two surfaces is real and is written up in `docs/wcag.md`.
//!
//! Each surface contributes one [`KeyboardExit`] entry to a combined roster, asserted
//! together with [`assert_wcag_2_1_2`] exactly as the sixth ratchet's own specimen does.
//! The final test withholds the exit key from a real driven frame — not a fabricated
//! `escaped: false` — to keep the red witness honest: the same driving code, minus the
//! one key that is the whole claim.

use super::*;

fn modal_screen() -> egui::Rect {
    egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 500.0))
}

fn key_event(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// Drive [`crate::components::sheet::show`] with a focused body text field, then send Escape (or
/// withhold it, for the red witness) and report whether the sheet actually closed.
///
/// The sheet's own `esc` check reads `ctx.input(|i| i.key_pressed(Key::Escape))` — a
/// context-wide read, not one gated on the sheet owning focus — so this also proves the
/// sheet's exit is not accidentally scoped to a control the sheet itself painted.
fn sheet_exit_observed(send_escape: bool) -> bool {
    fn frame(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        open: &mut bool,
        name: &mut String,
    ) -> (crate::components::sheet::SheetResponse, egui::Id) {
        let mut field_id = egui::Id::NULL;
        let mut resp = crate::components::sheet::SheetResponse::default();
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(modal_screen()),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |_| {});
                resp = crate::components::sheet::show(
                    ctx,
                    "wcag-2-1-2-sheet",
                    "Rename project",
                    open,
                    |ui| {
                        field_id = crate::components::text_field(
                            ui,
                            name,
                            220.0,
                            crate::components::labels::A11y("Name"),
                            crate::components::labels::Placeholder("Name"),
                        )
                        .id;
                        crate::components::button_primary(ui, 100.0, "Done");
                    },
                );
            },
        );
        (resp, field_id)
    }

    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut open = true;
    let mut name = String::new();

    // First frame registers the field's stable id; the second settles a requested focus.
    let (_, field_id) = frame(&ctx, Vec::new(), &mut open, &mut name);
    ctx.memory_mut(|memory| memory.request_focus(field_id));
    frame(&ctx, Vec::new(), &mut open, &mut name);

    let events = if send_escape {
        vec![key_event(egui::Key::Escape, egui::Modifiers::NONE)]
    } else {
        // Withhold the exit key: ordinary text keeps the sheet's focused control busy
        // exactly the way a real keystroke would, so this is not merely an empty frame.
        vec![egui::Event::Text("x".into())]
    };
    let (resp, _) = frame(&ctx, events, &mut open, &mut name);
    resp.closed && !open
}

/// Drive [`crate::components::panel::modal`] with a focused body text field, then send Escape (or
/// withhold it) and report whether the layer reported `dismissed`.
///
/// `panel::modal`'s own tests fade an `egui::Area`/`egui::Window` in over the style's
/// animation time and are not interactable while it does; this settles twenty frames
/// first for the same reason, before the field the real exit is driven from ever gets
/// focus requested on it.
fn panel_modal_exit_observed(send_escape: bool) -> bool {
    fn frame(ctx: &egui::Context, events: Vec<egui::Event>, note: &mut String) -> (bool, egui::Id) {
        let mut field_id = egui::Id::NULL;
        let mut dismissed = false;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(modal_screen()),
                events,
                ..Default::default()
            },
            |ctx| {
                let layer =
                    crate::components::panel::modal("wcag-2-1-2-modal", 320.0).show(ctx, |ui| {
                        field_id = crate::components::text_field(
                            ui,
                            note,
                            220.0,
                            crate::components::labels::A11y("Note"),
                            crate::components::labels::Placeholder("Note"),
                        )
                        .id;
                    });
                dismissed = layer.dismissed;
            },
        );
        (dismissed, field_id)
    }

    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut note = String::new();

    let mut field_id = egui::Id::NULL;
    for _ in 0..20 {
        let (_, id) = frame(&ctx, Vec::new(), &mut note);
        field_id = id;
    }
    ctx.memory_mut(|memory| memory.request_focus(field_id));
    frame(&ctx, Vec::new(), &mut note);

    let events = if send_escape {
        vec![key_event(egui::Key::Escape, egui::Modifiers::NONE)]
    } else {
        vec![egui::Event::Text("x".into())]
    };
    let (dismissed, _) = frame(&ctx, events, &mut note);
    dismissed
}

/// Drive an armed [`crate::app::close_guard::CloseGuard`] card with Tab, Shift+Tab, and Enter,
/// and report whether the card actually disarmed.
///
/// `close_guard.rs` reads no `Key::Escape` anywhere, so unlike the other two surfaces its
/// only exit is reaching a chip and activating it. Two chips are declared (`"Discard"`
/// then `"Cancel"`, the family's own `process_prompt` order). The card's own backing
/// `egui::Area` registers an unlabelled `Sense::click()` "bring to front" stop of its own
/// ahead of either chip (`Area::begin` — "interact right away to prevent frame-delay"), so
/// the real Tab order this specimen must drive is three stops, not two: the area, then
/// Discard, then Cancel. That extra unlabelled stop is a real finding, written up in
/// `docs/wcag.md` rather than silently absorbed into this helper's assertions.
fn close_guard_exit_observed(send_enter: bool) -> bool {
    fn frame(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        guard: &mut crate::app::close_guard::CloseGuard,
        prompt: &crate::app::close_guard::ClosePrompt<'_>,
    ) -> (
        Option<crate::app::close_guard::CloseChoice>,
        Option<egui::Id>,
    ) {
        let mut choice = None;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(modal_screen()),
                events,
                ..Default::default()
            },
            |ctx| {
                choice = guard.show(ctx, prompt);
            },
        );
        (choice, ctx.memory(egui::Memory::focused))
    }

    use crate::app::close_guard::{CloseChoice, CloseGuard, ClosePrompt};

    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let prompt = ClosePrompt::new("A process is still running")
        .choice(CloseChoice::Discard, "Discard")
        .choice(CloseChoice::Cancel, "Cancel")
        .primary(CloseChoice::Cancel);
    let mut guard = CloseGuard::new();
    guard.arm();

    let tab = || vec![key_event(egui::Key::Tab, egui::Modifiers::NONE)];
    let shift_tab = || vec![key_event(egui::Key::Tab, egui::Modifiers::SHIFT)];

    // Settle the card's own widgets into the frame before reading focus off them, then
    // walk Tab past the area's own stop (unnamed, but real) to Discard, then to Cancel.
    frame(&ctx, Vec::new(), &mut guard, &prompt);
    let (_, area_stop) = frame(&ctx, tab(), &mut guard, &prompt);
    let (_, discard_stop) = frame(&ctx, tab(), &mut guard, &prompt);
    let (_, cancel_stop) = frame(&ctx, tab(), &mut guard, &prompt);
    assert!(area_stop.is_some(), "Tab must focus the area's own stop");
    assert!(
        discard_stop.is_some() && discard_stop != area_stop,
        "a second Tab must reach the Discard chip, not leave focus stationary"
    );
    assert!(
        cancel_stop.is_some() && cancel_stop != discard_stop,
        "a third Tab must reach the Cancel chip, not leave focus stationary"
    );

    // Shift+Tab from Cancel: egui applies a `Previous` destination on the FOLLOWING frame
    // so it receives `gained_focus` (`memory/mod.rs`'s `Focus::interested_in_focus`,
    // `Previous` arm stores `id_next_frame` rather than focusing immediately) — the same
    // settle the sixth ratchet's own Shift+Tab route documents.
    frame(&ctx, shift_tab(), &mut guard, &prompt);
    let (_, back_to_discard) = frame(&ctx, Vec::new(), &mut guard, &prompt);
    assert_eq!(
        back_to_discard, discard_stop,
        "Shift+Tab must return focus to the exact Discard chip Tab left"
    );

    // Forward once more, back onto Cancel, before deciding the card.
    let (_, back_to_cancel) = frame(&ctx, tab(), &mut guard, &prompt);
    assert_eq!(
        back_to_cancel, cancel_stop,
        "Tab must reach the exact Cancel chip Shift+Tab left"
    );

    let events = if send_enter {
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)]
    } else {
        Vec::new()
    };
    let (choice, _) = frame(&ctx, events, &mut guard, &prompt);
    if send_enter {
        assert_eq!(
            choice,
            Some(CloseChoice::Cancel),
            "Enter on the focused Cancel chip must resolve the card as Cancel"
        );
    }
    !guard.armed()
}

/// The exact roster this ratchet certifies: one exit per kit-owned modal surface. A
/// surface added to the kit without a line here is a surface this module does not cover —
/// see the module doc comment and `docs/wcag.md` for what that means.
#[test]
fn wcag_2_1_2_modal_exit_roster_covers_every_kit_modal_surface() {
    let sheet_escaped = sheet_exit_observed(true);
    let modal_escaped = panel_modal_exit_observed(true);
    let close_guard_escaped = close_guard_exit_observed(true);

    assert!(sheet_escaped, "the sheet must close on Escape");
    assert!(modal_escaped, "panel::modal must dismiss on Escape");
    assert!(
        close_guard_escaped,
        "the close-guard card must disarm when Cancel is reached by Tab and activated"
    );

    assert_wcag_2_1_2(
        &[
            KeyboardExit::new("Sheet body field", "closed (Esc)", sheet_escaped),
            KeyboardExit::new("panel::modal body field", "dismissed (Esc)", modal_escaped),
            KeyboardExit::new(
                "Close-guard Cancel chip",
                "disarmed (Tab, Shift+Tab, Enter)",
                close_guard_escaped,
            ),
        ],
        "kit modal specimen · sheet + panel::modal + close guard",
    );
}

/// The red witness: the same three driving routines, with the one exit key each
/// withheld. Every surface must then report NO observed exit, and feeding that honest
/// `escaped: false` roster to [`assert_wcag_2_1_2`] must panic — the exact failure mode a
/// real trap would produce.
#[test]
#[should_panic(expected = "WCAG 2.2 SC 2.1.2 No Keyboard Trap component contract failed")]
fn wcag_2_1_2_modal_roster_refuses_an_unobserved_exit() {
    let sheet_escaped = sheet_exit_observed(false);
    let modal_escaped = panel_modal_exit_observed(false);
    let close_guard_escaped = close_guard_exit_observed(false);

    assert!(!sheet_escaped, "the witness must withhold the sheet's Esc");
    assert!(!modal_escaped, "the witness must withhold the modal's Esc");
    assert!(
        !close_guard_escaped,
        "the witness must withhold the close guard's Enter"
    );

    assert_wcag_2_1_2(
        &[
            KeyboardExit::new("Sheet body field", "closed (Esc)", sheet_escaped),
            KeyboardExit::new("panel::modal body field", "dismissed (Esc)", modal_escaped),
            KeyboardExit::new(
                "Close-guard Cancel chip",
                "disarmed (Tab, Shift+Tab, Enter)",
                close_guard_escaped,
            ),
        ],
        "kit modal specimen · red witness · exit key withheld",
    );
}

/// The existence census the programme's evidence ladder requires alongside a universal
/// sweep: something that would go red if a focus-containing overlay were ADDED without a
/// roster entry, not only if one were deleted. Without this, the three tests above are
/// only as complete as the grep that found their surfaces by hand.
///
/// "Focus-containing overlay" is operationalized as exactly two source-level constructs,
/// found by plain substring search over the crate's own `src/*.rs` — this crate's `src/`
/// is flat at the top level (`src/typography/` is a submodule tree of its own kind, not an
/// overlay), and `_tests.rs` files are fixtures, never surfaces, so both are out of scope:
///
/// - `egui::Window::new(` — a real egui window, which is how [`crate::components::panel::modal`] is
///   built, and counts unconditionally.
/// - `egui::Area::new(` whose OWN construction (the source between it and the next
///   `egui::Area::new(`/`egui::Window::new(` call, or end of file) also contains
///   `.order(egui::Order::Foreground)` — how [`crate::components::sheet::show`] (two such calls: the
///   backdrop and the sheet itself — one surface, "helper duplicates" of each other) and
///   [`crate::app::close_guard::close_guard_card`] are built.
///
/// Two real, honestly-found matches exist beside the roster's three and are excluded here
/// by their own id literal, not by file, so a genuinely new site in the same file still
/// trips this census: `shell.rs`'s `"shell-scopes"` and `"shell-hits"` are dropdown popups
/// anchored beside the control that opened them (`ui.id().with(...)`, an id relative to the
/// calling `Ui`) rather than one dedicated, caller-independent surface identity the way the
/// roster's three are (`"kit-sheet"`, `self.id`'s own `"atlas-modal-dialog"`, the fixed
/// `CARD_ID` constant). Neither dims or blocks the rest of the page, and each closes on
/// ordinary loss of interaction elsewhere — the same non-modal relationship
/// `sheet_tests.rs::a_combo_popup_can_select_over_the_sheet_and_outside_its_bounds` already
/// established for a `ComboBox` popup floating OVER an open sheet without being contained
/// by it. Excluding them is a documented judgment call, not a blind pattern; a THIRD
/// `shell.rs` dropdown, under a different id, is not on this list and must fail here until
/// someone makes and writes down the same judgment for it.
#[test]
fn wcag_2_1_2_modal_census_matches_the_roster_exactly() {
    const EXPECTED: &[&str] = &[
        "app/close_guard/mod.rs",
        "components/panel.rs",
        "components/sheet/mod.rs",
    ];
    // Native resize strips are pointer-only frame edges, not focus-containing
    // overlays: Sense::drag has no keyboard focus and they never trap a page.
    const KNOWN_NON_MODAL: &[&str] = &["shell-scopes", "shell-hits", "kit-window-resize"];

    struct Site {
        file: String,
        snippet: String,
    }

    let src_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    fn collect_sources(dir: &std::path::Path, files: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("source directory must be readable") {
            let path = entry.expect("source entry must be readable").path();
            if path.is_dir() {
                if path.file_name().is_some_and(|name| name == "tests") {
                    continue;
                }
                collect_sources(&path, files);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                files.push(path);
            }
        }
    }
    let mut files = Vec::new();
    collect_sources(&src_dir, &mut files);
    files.sort();

    let mut sites: Vec<Site> = Vec::new();
    for path in files {
        let file_name = path
            .file_name()
            .expect("source file has a name")
            .to_string_lossy();
        if file_name == "tests.rs" || file_name.ends_with("_tests.rs") {
            continue; // fixtures, not surfaces
        }
        let name = path
            .strip_prefix(&src_dir)
            .expect("source stays under src")
            .to_string_lossy()
            .replace('\\', "/");
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("reading {name} for the modal census: {error}"));

        // Every construction site, tagged and ordered, so each Area/Window's own chain of
        // builder calls stops at the NEXT site rather than swallowing unrelated code below
        // it — sheet's two Areas and panel's Area-then-Window both depend on this boundary.
        let mut starts: Vec<usize> = text
            .match_indices("egui::Area::new(")
            .chain(text.match_indices("egui::Window::new("))
            .map(|(index, _)| index)
            .collect();
        starts.sort_unstable();
        starts.dedup();

        for (position, &start) in starts.iter().enumerate() {
            let end = starts.get(position + 1).copied().unwrap_or(text.len());
            let chain = &text[start..end];
            let is_window = chain.starts_with("egui::Window::new(");
            let is_modal_area = !is_window && chain.contains(".order(egui::Order::Foreground)");
            if !is_window && !is_modal_area {
                continue;
            }
            // The mark dropdown leaves the page enabled, has no focus trap
            // or blocking backdrop, and closes on Escape or an outside click.
            // See escape_dismisses_the_nonmodal_mark_panel_without_closing_the_app.
            if name == "app/runtime/mod.rs"
                && chain.starts_with(r#"egui::Area::new(egui::Id::new("kit-mark-panel"))"#)
            {
                continue;
            }
            // `Context::floating` leaves the page enabled, draws no backdrop and takes
            // no focus: Tab walks through it like any part of the page. See
            // tab_walks_through_a_floating_part in tests/surface_contract.rs.
            if name == "app/hosted/desktop.rs"
                && chain.starts_with("egui::Area::new(egui::Id::new(id))")
            {
                continue;
            }
            if KNOWN_NON_MODAL.iter().any(|needle| chain.contains(needle)) {
                continue;
            }
            let snippet = chain.lines().next().unwrap_or("").trim().to_string();
            sites.push(Site {
                file: name.clone(),
                snippet,
            });
        }
    }

    let found: std::collections::BTreeSet<&str> =
        sites.iter().map(|site| site.file.as_str()).collect();

    let extras: Vec<String> = sites
        .iter()
        .filter(|site| !EXPECTED.contains(&site.file.as_str()))
        .map(|site| format!("{}: {}", site.file, site.snippet))
        .collect();
    assert!(
        extras.is_empty(),
        "the census found a focus-containing overlay construct the roster does not cover: \
         {extras:#?} — give it a KeyboardExit roster entry above, or, if it genuinely is not \
         modal, name and justify its exclusion the way shell.rs's dropdowns are excluded in \
         this test's own doc comment, before this may go green again"
    );

    for file in EXPECTED {
        assert!(
            found.contains(file),
            "{file} no longer constructs the overlay this ratchet's roster names for it — has \
             the surface moved, been renamed, or been deleted? update the roster and this \
             census together, in the same commit"
        );
    }

    assert_eq!(
        found.len(),
        EXPECTED.len(),
        "the census must equal exactly the three rostered surfaces, no more and no fewer: \
         found {found:#?}"
    );
}

/// WCAG 2.2 SC 4.1.2 Name, Role, Value — the hole this ratchet's own addendum named above and
/// left open: `wcag_4_1_2_faults` walked only [`INTERACTIVE`] roles, so the three modal
/// surfaces' own bring-to-front pre-interact stops (`egui::Area`/`egui::Window`'s own
/// registration, ahead of the body — the addendum's "one unannounced stop") were invisible to
/// it. `is_focus_reachable` closes that: any node with the `Focus` action, or that currently
/// owns `tree.focus`, now needs a name and a role other than `Role::Unknown`.
///
/// The differential is the point: the OLD, [`INTERACTIVE`]-only sweep ([`unnamed_controls`])
/// reports this exact frame clean — every real control (the card's chips) is named — while the
/// broader [`wcag_4_1_2_faults`] convicts the pre-interact stop underneath them. Real driven
/// frame, no fabricated tree.
#[test]
fn wcag_4_1_2_faults_catches_the_close_guard_pre_interact_stop_unnamed_controls_misses() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::design::typography::install_fonts(&ctx);
    let prompt = crate::app::close_guard::ClosePrompt::new("Save changes to untitled?")
        .choice(crate::app::close_guard::CloseChoice::Save, "Save")
        .choice(crate::app::close_guard::CloseChoice::Discard, "Discard")
        .choice(crate::app::close_guard::CloseChoice::Cancel, "Cancel")
        .primary(crate::app::close_guard::CloseChoice::Save);
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(modal_screen()),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |_| {});
            let _ = crate::app::close_guard::close_guard_card(ctx, &prompt);
        },
    );
    let tree = output
        .platform_output
        .accesskit_update
        .expect("a real close-guard frame produces an AccessKit tree");

    assert!(
        crate::testing::accessibility::unnamed_controls(&tree).is_empty(),
        "every real control (the card's chips) is named; the OLD INTERACTIVE-only sweep must \
         report this frame clean, or this differential proves nothing"
    );

    let faults = crate::testing::accessibility::wcag_4_1_2_faults(&tree);
    assert_eq!(
        faults.len(),
        2,
        "the card's own backing Area registers exactly one unnamed, Role::Unknown \
         pre-interact stop — one fault for the missing name, one for the missing role: \
         {faults:#?}"
    );
    assert!(
        faults.iter().any(|f| f.contains("no accessible name")),
        "{faults:#?}"
    );
    assert!(
        faults.iter().any(|f| f.contains("Role::Unknown")),
        "{faults:#?}"
    );
}

/// The sheet's enclosing Areas are non-operable containers: their hover sense keeps
/// pointer blocking while the explicit named Dismiss and Close controls own activation.
/// This repays its former four pre-interact faults without changing the detector.
/// `panel::modal` still owes three faults: its scrim's unnamed/unknown Area stop and
/// its empty-titled Window's missing name. That separate baseline remains unchanged.
#[test]
fn wcag_4_1_2_sheet_has_no_container_faults_and_modal_keeps_its_baseline() {
    // Both sheet Areas remain pointer blockers but no longer add keyboard stops.
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::design::typography::install_fonts(&ctx);
    let mut open = true;
    let draw = |ctx: &egui::Context, open: &mut bool| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(modal_screen()),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |_| {});
                let _ = crate::components::sheet::show(ctx, "baseline", "A sheet", open, |ui| {
                    ui.label("body");
                });
            },
        )
    };
    let _ = draw(&ctx, &mut open);
    let output = draw(&ctx, &mut open);
    let tree = output
        .platform_output
        .accesskit_update
        .expect("a real sheet frame produces an AccessKit tree");
    let faults = crate::testing::accessibility::wcag_4_1_2_faults(&tree);
    assert_eq!(
        faults.len(),
        0,
        "sheet containers must not add unnamed or unknown operable stops: {faults:#?}"
    );

    crate::testing::accessibility::assert_wcag_4_1_2(
        &tree,
        &[
            crate::testing::accessibility::ExpectedComponent::button("Dismiss"),
            crate::testing::accessibility::ExpectedComponent::button("Close"),
        ],
        "sheet · explicit dismissal controls",
    );

    // `panel::modal`: scrim Area + dialog Window, the same shape.
    let ctx2 = egui::Context::default();
    ctx2.enable_accesskit();
    crate::design::typography::install_fonts(&ctx2);
    let draw_modal = |ctx: &egui::Context| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(modal_screen()),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |_| {});
                let _ = crate::components::panel::modal(egui::Id::new("baseline-modal"), 240.0)
                    .show(ctx, |ui| {
                        ui.label("body");
                    });
            },
        )
    };
    let _ = draw_modal(&ctx2);
    let output2 = draw_modal(&ctx2);
    let tree2 = output2
        .platform_output
        .accesskit_update
        .expect("a real panel::modal frame produces an AccessKit tree");
    let faults2 = crate::testing::accessibility::wcag_4_1_2_faults(&tree2);
    assert_eq!(
        faults2.len(),
        3,
        "KNOWN_FAULTY_4_1_2 · panel::modal: the scrim Area's Role::Unknown pre-interact stop \
         (two faults) plus the empty-titled dialog Window's own missing name (one fault, its \
         role is Role::Window, not Role::Unknown): {faults2:#?}"
    );
}
