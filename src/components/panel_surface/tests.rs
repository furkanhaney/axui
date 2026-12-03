//! The three laws, pinned. Each test is named for the defect it refuses to let back in.

use super::*;

// One registry per process, and it runs under a shared mutex with tests executing in
// parallel: every id must be unique across the whole file, not just within one test.
// `#[track_caller]` is load-bearing here — without it `Location::caller()` reports the
// call site *inside this function*, i.e. the same line for every call, and the line suffix
// silently stops disambiguating. That was true of this helper until this fix: it happened
// to work only because every existing caller passed a distinct base string, not because the
// line component did anything. Confirmed by direct probe: two `fresh("x")` calls from
// different lines returned identical suffixes before `#[track_caller]` was added, and
// distinct ones after.
#[track_caller]
fn fresh(id: &str) -> String {
    format!("{id}::{}", std::panic::Location::caller().line())
}

#[test]
fn an_undeclared_capability_cannot_be_driven_by_any_caller() {
    let id = fresh("nav");
    declare(
        crate::components::labels::Id(&id),
        "Navigation",
        PanelCaps {
            hide: false,
            ..PanelCaps::layout()
        },
    );
    // A stray keybinding, command palette entry or restored session must not be able to hide
    // a panel that never offered hide — there would be no affordance to bring it back.
    assert!(!apply(&id, PanelVerb::Hide), "hide was not declared");
    assert_eq!(
        state(&id).hidden,
        None,
        "a refused verb leaves the user unspoken"
    );
    assert!(apply(&id, PanelVerb::Collapse), "collapse WAS declared");
    assert_eq!(state(&id).collapsed, Some(true));
}

#[test]
fn hide_is_not_close() {
    let layout = fresh("inspector");
    declare(
        crate::components::labels::Id(&layout),
        "Inspector",
        PanelCaps::layout(),
    );
    assert!(apply(&layout, PanelVerb::Hide));
    assert!(
        !apply(&layout, PanelVerb::Close),
        "a layout panel never terminates"
    );
    assert_eq!(
        (state(&layout).hidden, state(&layout).closed),
        (Some(true), None)
    );

    let doc = fresh("document");
    declare(
        crate::components::labels::Id(&doc),
        "Document",
        PanelCaps::closable(),
    );
    assert!(
        !apply(&doc, PanelVerb::Hide),
        "a closable instance is not hidden away"
    );
    assert!(apply(&doc, PanelVerb::Close));
    assert_eq!((state(&doc).closed, state(&doc).hidden), (Some(true), None));
}

#[test]
fn every_hidden_panel_is_enumerable_so_a_restore_surface_can_exist() {
    let id = fresh("details");
    declare(
        crate::components::labels::Id(&id),
        "Details",
        PanelCaps::layout(),
    );
    assert!(apply(&id, PanelVerb::Hide));
    let listed = hidden();
    let mine = listed
        .iter()
        .find(|h| h.id == id)
        .expect("hidden panel is enumerable");
    assert_eq!(
        mine.title, "Details",
        "the restore surface needs a human name, not an id"
    );
    assert!(apply(&id, PanelVerb::Show));
    assert!(
        hidden().iter().all(|h| h.id != id),
        "showing it removes it from the roster"
    );
}

#[test]
fn a_restored_decision_survives_a_panel_that_has_not_declared_itself_yet() {
    // Durable intent outlives the widget: restore runs at launch, a panel may declare itself
    // many frames later, and dropping the unknown id would silently discard the user's choice.
    let id = fresh("late");
    let mut saved = BTreeMap::new();
    saved.insert(
        id.clone(),
        PanelState {
            hidden: Some(true),
            ..PanelState::default()
        },
    );
    restore(saved);
    assert_eq!(
        state(&id).hidden,
        Some(true),
        "the decision survived the widget's absence"
    );
    declare(
        crate::components::labels::Id(&id),
        "Late Panel",
        PanelCaps::layout(),
    );
    assert_eq!(
        state(&id).hidden,
        Some(true),
        "declaring does not reset a restored decision"
    );
}

#[test]
fn snapshot_round_trips_through_a_hosts_durable_storage() {
    let id = fresh("round");
    declare(
        crate::components::labels::Id(&id),
        "Round",
        PanelCaps::expandable(),
    );
    assert!(apply(&id, PanelVerb::Maximize));
    let saved = snapshot();
    assert_eq!(saved.get(&id).and_then(|s| s.maximized), Some(true));
    restore(saved);
    assert_eq!(state(&id).maximized, Some(true));
}

#[test]
fn a_default_may_change_but_a_decision_may_not_be_overwritten() {
    // The rule that makes "never break silently" checkable: a product is free to prefer a new
    // default, and must lose to a user who has spoken.
    let untouched = fresh("untouched");
    declare(
        crate::components::labels::Id(&untouched),
        "Untouched",
        PanelCaps::layout(),
    );
    let was = PanelDefaults {
        collapsed: false,
        ..PanelDefaults::default()
    };
    let now = PanelDefaults {
        collapsed: true,
        ..PanelDefaults::default()
    };
    assert!(!state(&untouched).user_has_spoken());
    assert!(!state(&untouched).resolve(was).collapsed);
    assert!(
        state(&untouched).resolve(now).collapsed,
        "a default is free to change"
    );

    let decided = fresh("decided");
    declare(
        crate::components::labels::Id(&decided),
        "Decided",
        PanelCaps::layout(),
    );
    assert!(apply(&decided, PanelVerb::Expand));
    assert!(state(&decided).user_has_spoken());
    assert!(
        !state(&decided).resolve(now).collapsed,
        "the decision outranks the new default"
    );
}

#[test]
fn each_state_axis_alone_means_the_user_has_spoken() {
    for state in [
        PanelState {
            hidden: Some(false),
            ..PanelState::default()
        },
        PanelState {
            collapsed: Some(false),
            ..PanelState::default()
        },
        PanelState {
            maximized: Some(false),
            ..PanelState::default()
        },
        PanelState {
            closed: Some(false),
            ..PanelState::default()
        },
    ] {
        assert!(
            state.user_has_spoken(),
            "every explicit axis is a decision, including an explicit false: {state:?}"
        );
    }
    assert!(!PanelState::default().user_has_spoken());
}

/// Restore is the only verb whose arm nothing drove: Maximize had a test, its inverse did
/// not, so the one line that clears `maximized` was never executed. A verb set is a
/// vocabulary — an unexercised arm is a word the host can say and nobody has ever heard.
#[test]
fn restore_clears_maximized_and_an_unknown_panel_refuses_every_verb() {
    let id = fresh("restore");
    declare(
        crate::components::labels::Id(&id),
        "Restore",
        PanelCaps::expandable(),
    );
    assert!(apply(&id, PanelVerb::Maximize));
    assert_eq!(state(&id).maximized, Some(true));
    assert!(apply(&id, PanelVerb::Restore));
    assert_eq!(
        state(&id).maximized,
        Some(false),
        "Restore must SAY not-maximized, not fall back to the default"
    );

    // A panel that never declared anything is not a panel: the registry has no caps row
    // for it, so the lookup fails before the permission check ever runs.
    assert!(
        !apply("panel-that-was-never-declared", PanelVerb::Restore),
        "an undeclared id cannot be driven"
    );
}

/// The authority check was proven for hide (refused), collapse (declared, so allowed) and
/// close (refused for a layout panel) — but nothing isolated the maximize/restore bit with its
/// neighbours left on. `PanelCaps::permits` maps `Maximize | Restore` through `self.maximize`
/// on one line among three others that look just like it; a copy-paste that read the wrong
/// field (say, `self.collapse`, since `expandable()` sets both true) would pass every existing
/// test in this file. This isolates the bit: maximize declared false, hide and collapse left
/// true, so only a per-field check catches it.
#[test]
fn an_undeclared_maximize_capability_refuses_both_maximize_and_restore() {
    let id = fresh("mosaic-unmaximizable");
    declare(
        crate::components::labels::Id(&id),
        "Mosaic",
        PanelCaps {
            maximize: false,
            ..PanelCaps::expandable()
        },
    );
    assert!(
        !apply(&id, PanelVerb::Maximize),
        "maximize was not declared"
    );
    assert_eq!(
        state(&id).maximized,
        None,
        "a refused verb leaves the user unspoken"
    );
    assert!(
        !apply(&id, PanelVerb::Restore),
        "restore shares maximize's bit — refused for the same reason"
    );
    assert_eq!(state(&id).maximized, None);
    // Contrast, in the same spirit as the hide/collapse test above: the capability this panel
    // DOES have still works, proving the refusal is per-bit and not every verb going dark.
    assert!(apply(&id, PanelVerb::Hide), "hide WAS declared");
    assert_eq!(state(&id).hidden, Some(true));
}

/// Law 3 promises a restore surface for every hidden panel — including one restored from
/// durable storage before its widget has run this session (see the "has not declared itself
/// yet" test above). `hidden()` enumerating only ids present in the caps table would satisfy
/// every other test here while quietly making exactly that panel unreachable: a decision with
/// no restore surface, which is the one-way door law 3 exists to forbid.
#[test]
fn a_restored_but_undeclared_hidden_panel_is_still_enumerable() {
    let id = fresh("ghost-restored-before-any-declare");
    let mut saved = BTreeMap::new();
    saved.insert(
        id.clone(),
        PanelState {
            hidden: Some(true),
            ..PanelState::default()
        },
    );
    restore(saved);
    let mine = hidden()
        .into_iter()
        .find(|h| h.id == id)
        .expect("a restored hidden decision is enumerable even before its panel declares");
    assert_eq!(
        mine.title, id,
        "no title was ever registered for it, so the id is the documented fallback"
    );
}

/// `snapshot_round_trips_through_a_hosts_durable_storage` above only ever set and checked
/// `maximized`. `PanelState` has three other fields, and no `PanelCaps` combination grants
/// hide + collapse + maximize + close together, so a copy that silently dropped one field
/// (say, `closed`, the one field the maximize test above never touches either) would pass
/// every test in this file while quietly reverting one axis of every saved layout on next
/// launch. Written directly rather than through `apply` for exactly that reason: the struct
/// must round-trip whole, independent of what any single host's capability set permits.
#[test]
fn snapshot_preserves_every_field_of_panel_state_not_just_the_one_a_caller_checked() {
    let id = fresh("full-round-trip-all-four-fields");
    let original = PanelState {
        hidden: Some(true),
        collapsed: Some(false),
        maximized: Some(true),
        closed: Some(false),
    };
    let mut saved = BTreeMap::new();
    saved.insert(id.clone(), original);
    restore(saved);

    let snap = snapshot();
    assert_eq!(
        snap.get(&id).copied(),
        Some(original),
        "every field must survive the copy, not only the ones a caller happened to check"
    );

    restore(snap);
    assert_eq!(
        state(&id),
        original,
        "and the round trip back through restore must reproduce the exact same state"
    );
}

/// `restore` is also how a host implements "revert to my saved layout" against a session
/// that is already live: declared, with the user's own decisions already layered on top.
/// The doc comment only promises unknown ids are kept — it says nothing about ids restore
/// already has an entry for, and a version that only fills gaps (`entry().or_insert`, as
/// natural a typo of `insert` as this crate has) would make "revert to saved" a silent no-op
/// for every panel already on screen, while still passing the "survives a panel that has not
/// declared itself yet" test, which never restores into an already-populated entry. This also
/// exercises the reverse of that test's ordering: declare, decide, restore, then declare again.
#[test]
fn restore_overwrites_a_panels_already_live_decision_not_just_unknown_ids() {
    let id = fresh("revert-to-saved-layout-while-live");
    declare(
        crate::components::labels::Id(&id),
        "Revert",
        PanelCaps::layout(),
    );
    assert!(apply(&id, PanelVerb::Hide));
    assert_eq!(state(&id).hidden, Some(true), "the live decision took hold");

    let mut saved = BTreeMap::new();
    saved.insert(
        id.clone(),
        PanelState {
            hidden: Some(false),
            ..PanelState::default()
        },
    );
    restore(saved);
    assert_eq!(
        state(&id).hidden,
        Some(false),
        "a saved snapshot must win over a live decision, or revert-to-saved does nothing"
    );

    // The panel existing again next frame (redeclare) must not disturb what was just restored.
    declare(
        crate::components::labels::Id(&id),
        "Revert",
        PanelCaps::layout(),
    );
    assert_eq!(
        state(&id).hidden,
        Some(false),
        "declaring does not resurrect the decision restore just overwrote"
    );
}
