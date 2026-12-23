//! Is every control in this frame named? — one question, asked the same way by every app.
//!
//! The kit has carried the HOOKS for a while ([`crate::components::a11y_label`]
//! and its siblings): a hand-painted click target tells egui what it is, so a screen reader
//! announces it and a label-driven test can find it. What the kit did not carry is the
//! PROOF. Atlas wrote a sweep over its own screens, found a rename dialog whose field had
//! been nameless for weeks, and kept the sweep — inside Atlas. Every other app on the kit
//! would have to notice the problem, invent the same predicate and write the same message.
//!
//! An unnamed control is invisible to a screen reader and unreachable to a label-driven
//! test, and those are the same failure seen from two sides. Neither is an Atlas question.
//!
//! ```ignore
//! let tree = kit::drive::tree(kit::drive::Screen::DESK, |ctx| my_screen(ctx));
//! kit::a11y::assert_every_control_named(&tree, "Library ▸ empty");
//! ```
//!
//! Feature-gated on `accesskit` because the types are accesskit's; an eframe app already
//! pulls them in, so a consumer adds `features = ["accesskit"]` to its dev-dependency and
//! nothing else. The kit's own gallery runs this gate — see `a11y_tests.rs`.
//!
//! # What these sweeps do not walk
//!
//! Every function here reads the accessibility TREE, and the tree is a record of widgets
//! that registered themselves. **Nothing drawn rather than built is in it.** A string that
//! reaches the screen through `Painter::galley` contributes no node, so it is invisible to a
//! screen reader and to every sweep below — and a surface made mostly of painted text passes
//! them while being visibly broken.
//!
//! That is not a hypothetical. Fifteen apps adopted [`assert_text_fits_screen`] in one round
//! and two of the first five to report passed it VACUOUSLY: the launcher's whole surface
//! yields nine `Role::Button` nodes, because its tile labels, its clock and its search field
//! are painted; the store's card names and blurbs go through `Token::CardTitle` and raw
//! galleys, so only its install-state switches were ever swept. A third app's adversary had
//! already exploited the hole on purpose, painting a caption into an empty strip that no tree
//! relation can see. The instrument was sound; its REACH was a fraction of "every app now
//! checks its text".
//!
//! ## The rule
//!
//! **Chrome is declared. Scene is painted.**
//!
//! - **Chrome** — anything a person reads as INTERFACE: a tile's name, a clock, a column
//!   header, a card title or blurb, a stat's value and its caption, a HUD readout, a menu
//!   row. It goes through [`Token::paint_declared`](crate::design::typography::Token::paint_declared),
//!   [`Token::paint_scaled_declared`](crate::design::typography::Token::paint_scaled_declared), or
//!   [`typography::declare_painted_text`](crate::design::typography::declare_painted_text) beside a
//!   hand-rolled `painter.galley`. Each declares the words and the rect as the `Role::Label`
//!   egui would have built for a plain `ui.label`, so the sweeps below read it with no
//!   predicate here needing to change.
//! - **Scene** — anything a person reads as CONTENT INSIDE a viewport: a 3-D scene's
//!   per-body annotations, a fluid field's per-cell numbers, a map's place names at every
//!   zoom. It stays on [`Token::paint`](crate::design::typography::Token::paint). Declaring it would
//!   put thousands of nodes into a tree egui rebuilds every frame, and a screen reader handed
//!   ten thousand sibling labels is not more accessible than one handed none. Such a surface
//!   owes a person a declared SUMMARY — what is selected, what is under the cursor, how many
//!   bodies there are — not a node per glyph.
//!
//! ## What a consumer's sweep can promise as a result
//!
//! It can promise: no BUILT text, and no painted text the app chose to declare, leaves the
//! screen. It cannot promise anything about the rest, and the honest way to say so in a
//! consumer is to count what was swept. A sweep over a surface whose text is painted reports
//! a handful of nodes and passes; the same sweep after that surface's chrome is declared
//! reports its labels by name. **If adopting the declaring path does not raise a surface's
//! swept-text count, the surface was not adopting it.** Two more limits worth stating where
//! a consumer will read them:
//!
//! - A declared rect is judged against the SCREEN, not against its container. A label
//!   clipped by a narrow card inside a roomy window fails nothing here; `ctx.used_rect()` —
//!   the union of everything actually painted — is the instrument for that, and Settings and
//!   World both drive their row witnesses on it.
//! - Declared painted text parents to the accesskit root, because a `Painter` does not know
//!   which `Ui` it is inside. A screen reader announces it at window level rather than in its
//!   panel's run. Correct reading order needs a built widget.

/// What the checks here are written in, so that a test needs no other crate.
use crate::components::painting::native;
use crate::surface::Rect;
pub use egui::accesskit::{Action, Live, Node, NodeId, Role, Toggled, TreeUpdate};

/// The roles a person OPERATES. Purely presentational nodes stay out: the gate is "nothing
/// you can operate is nameless", not "every node has prose", and a label that names a static
/// heading tells a screen-reader user nothing they did not already hear.
pub const INTERACTIVE: [Role; 15] = [
    Role::MenuItem,
    Role::MenuItemCheckBox,
    Role::MenuItemRadio,
    Role::Button,
    Role::DefaultButton,
    Role::CheckBox,
    Role::RadioButton,
    Role::Switch,
    Role::Slider,
    Role::ScrollBar,
    Role::SpinButton,
    Role::TextInput,
    Role::MultilineTextInput,
    Role::PasswordInput,
    Role::ComboBox,
];

/// Whether this node is one a person operates.
#[must_use]
pub fn is_interactive(node: &Node) -> bool {
    INTERACTIVE.contains(&node.role())
}

/// Whether a keyboard user can actually Tab to this node — broader than [`INTERACTIVE`] on
/// purpose. A bring-to-front pre-interact rect (an `egui::Area`'s own click sense, ahead of
/// its body) is a real Tab stop with `Role::Unknown`, so restricting the sweep to the
/// [`INTERACTIVE`] role whitelist let it through unnamed and unannounced (the Text app's a11y
/// sweep, `d811ff1..afce85d`, found this ahead of the document editor and the title-bar find
/// field). `Action::Focus` is the primary signal; a node can also already BE the tree's
/// current focus without re-advertising the action to request what it already holds.
///
/// The one deliberate exclusion is accesskit's own "nothing is focused" convention: when no
/// widget in the frame owns keyboard focus, [`TreeUpdate::focus`] must still name a valid
/// node, and it is set to the tree's root — an ambient placeholder with no bounds and no
/// `Action::Focus` of its own, not a stop a person ever Tabs to. Excluding it by "does this
/// node have real on-screen bounds" is what tells the two apart without reading `tree.tree`
/// (`Option<Tree>`, omitted on most updates and therefore not a reliable root id source).
#[must_use]
pub fn is_focus_reachable(id: NodeId, node: &Node, tree: &TreeUpdate) -> bool {
    node.supports_action(Action::Focus) || (id == tree.focus && node.bounds().is_some())
}

/// Whether this node carries a name a screen reader can announce. Whitespace is not a name —
/// a control labelled `" "` passes a null check and announces silence.
#[must_use]
pub fn is_named(node: &Node) -> bool {
    node.label().is_some_and(|label| !label.trim().is_empty())
}

/// Every operable control in the frame that no screen reader could announce, described well
/// enough to find: the role, and the rect it occupies.
#[must_use]
pub fn unnamed_controls(tree: &TreeUpdate) -> Vec<String> {
    tree.nodes
        .iter()
        .filter(|(_, node)| is_interactive(node) && !is_named(node) && !node.is_hidden())
        .map(|(_, node)| {
            let bounds = node
                .bounds()
                .map_or_else(|| "no bounds".to_string(), |rect| format!("{rect:?}"));
            format!("{:?} at {bounds}", node.role())
        })
        .collect()
}

/// The sweep, as an assertion. `screen` names WHERE — a sweep that says only "something is
/// unnamed" sends the reader back through every route the test walked.
///
/// Its contract is NAMES ON OPERABLE THINGS, and stays that: a static heading needs no name,
/// because a screen reader already reads its text. What this cannot tell you is whether that
/// text is on the screen — [`assert_text_fits_screen`] is the sibling that asks.
///
/// Like [`fits_screen_faults`] and [`text_fits_screen_faults`], it REFUSES a frame with no
/// operable control rather than passing it. That refusal is not pedantry: "for every control
/// in this frame, it is named" is true of a frame with no controls, so without it this sweep
/// gets easier to satisfy as a surface is emptied and reports a clean bill over a toolbar
/// that has been deleted. An adversarial deleter took four apps on this kit apart in one
/// afternoon through exactly that door. `unnamed_controls` stays a pure query — a caller
/// counting faults on a deliberately-empty frame is asking a different question — and the
/// ASSERTION is where the gate lives.
///
/// # Panics
/// When any operable control in `tree` has no accessible name, and when `tree` has no
/// operable control at all.
pub fn assert_every_control_named(tree: &TreeUpdate, screen: &str) {
    assert!(
        tree.nodes
            .iter()
            .any(|(_, node)| is_interactive(node) && !node.is_hidden()),
        "{screen}: this frame has no operable control for a naming sweep to name, so the \
         sweep verifies nothing — check the rig drew the surface, and if it really has \
         nothing to press, say so with `assert_at_least` on its text instead"
    );
    let unnamed = unnamed_controls(tree);
    assert!(
        unnamed.is_empty(),
        "{screen}: every control a person can operate must carry an accessible name — an \
         unnamed control is unusable to a screen reader and unreachable to every \
         label-driven test; unnamed: {unnamed:#?}"
    );
}

/// The programmatic state or value a component promises through AccessKit.
///
/// This is deliberately exact rather than an `Option` soup: a component with no user-settable
/// state says [`None`](Self::None), while toggles, numeric controls and text controls name the
/// channel assistive technology must be able to read. It is the value half of WCAG 2.2 SC 4.1.2;
/// [`ExpectedComponent::role`] and [`ExpectedComponent::name`] are the other two.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ExpectedValue<'a> {
    /// A command button or other component with no persistent user-settable value.
    None,
    /// A checkbox, switch or selected item.
    Toggled(Toggled),
    /// A slider or spin button's current number.
    Numeric(f64),
    /// A text field or combo box's current text.
    Text(&'a str),
}

/// One component's WCAG 2.2 SC 4.1.2 contract in one rendered state.
///
/// A generic sweep can prove that every control has *a* role, but it cannot know that the
/// control named "Volume" was meant to be a slider rather than a button. Consumers provide
/// these expectations for the controls that define a surface. The exact accessible name is
/// also an existence pin: deleting the component cannot make the assertion pass vacuously.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExpectedComponent<'a> {
    /// Exact accessible name, after trimming.
    pub name: &'a str,
    /// Exact AccessKit role the component promises.
    pub role: Role,
    /// Exact state/value exposed in this rendered state.
    pub value: ExpectedValue<'a>,
    /// Whether assistive technology must be told the component is disabled.
    pub disabled: bool,
}

impl<'a> ExpectedComponent<'a> {
    /// A live command button.
    #[must_use]
    pub const fn button(name: &'a str) -> Self {
        Self {
            name,
            role: Role::Button,
            value: ExpectedValue::None,
            disabled: false,
        }
    }

    /// A checkbox/switch-like component with an exposed on/off state.
    #[must_use]
    pub const fn toggled(name: &'a str, role: Role, value: Toggled) -> Self {
        Self {
            name,
            role,
            value: ExpectedValue::Toggled(value),
            disabled: false,
        }
    }

    /// A numeric component with an exposed current value.
    #[must_use]
    pub const fn numeric(name: &'a str, role: Role, value: f64) -> Self {
        Self {
            name,
            role,
            value: ExpectedValue::Numeric(value),
            disabled: false,
        }
    }

    /// A text-valued component, including an empty field.
    #[must_use]
    pub const fn text(name: &'a str, role: Role, value: &'a str) -> Self {
        Self {
            name,
            role,
            value: ExpectedValue::Text(value),
            disabled: false,
        }
    }

    /// Require this component to be exposed as disabled while preserving its other semantics.
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }
}

/// Faults against WCAG 2.2 SC 4.1.2 that can be determined from one AccessKit tree.
///
/// This is the platform-wide floor. Every visible operable component must have a name; a
/// user-settable component must expose its state/value and the AccessKit action that lets
/// assistive technology set it. Exact intended roles and values are checked separately by
/// [`component_contract_faults`], because no tree can infer what its author meant.
#[must_use]
pub fn wcag_4_1_2_faults(tree: &TreeUpdate) -> Vec<String> {
    let controls: Vec<&Node> = tree
        .nodes
        .iter()
        .map(|(_, node)| node)
        .filter(|node| is_interactive(node) && !node.is_hidden())
        .collect();
    assert!(
        !controls.is_empty(),
        "WCAG 2.2 SC 4.1.2: this frame has no visible operable component, so the contract verifies nothing"
    );

    let mut faults = Vec::new();
    for node in controls {
        let name = node.label().map(str::trim).filter(|name| !name.is_empty());
        let described = name.unwrap_or("<unnamed>");
        if name.is_none() {
            faults.push(format!("{:?} has no accessible name", node.role()));
        }

        let needs_click = matches!(
            node.role(),
            Role::Button
                | Role::DefaultButton
                | Role::CheckBox
                | Role::RadioButton
                | Role::Switch
                | Role::ComboBox
        );
        if needs_click && !node.is_disabled() && !node.supports_action(Action::Click) {
            faults.push(format!(
                "{described:?} ({:?}) cannot be programmatically activated",
                node.role()
            ));
        }

        match node.role() {
            Role::CheckBox | Role::RadioButton | Role::Switch => {
                if node.toggled().is_none() {
                    faults.push(format!(
                        "{described:?} ({:?}) exposes no toggled state",
                        node.role()
                    ));
                }
            }
            Role::Slider | Role::SpinButton | Role::ScrollBar => {
                if node.numeric_value().is_none() {
                    faults.push(format!(
                        "{described:?} ({:?}) exposes no numeric value",
                        node.role()
                    ));
                }
                if node.min_numeric_value().is_none() || node.max_numeric_value().is_none() {
                    faults.push(format!(
                        "{described:?} ({:?}) exposes no complete numeric range",
                        node.role()
                    ));
                }
                if !node.is_disabled() && !node.supports_action(Action::SetValue) {
                    faults.push(format!(
                        "{described:?} ({:?}) exposes a value but no SetValue action",
                        node.role()
                    ));
                }
            }
            Role::TextInput | Role::MultilineTextInput | Role::PasswordInput => {
                if node.value().is_none() {
                    faults.push(format!(
                        "{described:?} ({:?}) exposes no text value",
                        node.role()
                    ));
                }
                if !node.is_disabled() && !node.supports_action(Action::SetValue) {
                    faults.push(format!(
                        "{described:?} ({:?}) exposes a value but no SetValue action",
                        node.role()
                    ));
                }
            }
            Role::ComboBox if node.value().is_none() => faults.push(format!(
                "{described:?} ({:?}) exposes no current value",
                node.role()
            )),
            _ => {}
        }
    }

    // The hole this ratchet originally left: a node reachable by real Tab traversal but
    // outside the `INTERACTIVE` role whitelist never reached the loop above at all. Walk
    // every visible focus-reachable node again and require the two things any such stop owes
    // a screen reader regardless of its role — a name, and a role that is not the accesskit
    // placeholder `Role::Unknown` a bare `ui.interact()` leaves behind.
    for (id, node) in &tree.nodes {
        if node.is_hidden() || is_interactive(node) || !is_focus_reachable(*id, node, tree) {
            continue;
        }
        let bounds = node
            .bounds()
            .map_or_else(|| "no bounds".to_string(), |rect| format!("{rect:?}"));
        if !is_named(node) {
            faults.push(format!(
                "keyboard-focusable {:?} at {bounds} has no accessible name",
                node.role()
            ));
        }
        if node.role() == Role::Unknown {
            faults.push(format!(
                "keyboard-focusable node at {bounds} exposes no meaningful role (Role::Unknown)"
            ));
        }
    }
    faults
}

/// Exact name/role/state/value mismatches for a declared component roster.
///
/// # Panics
/// When `expected` is empty. An empty component contract is satisfied by an empty frame.
#[must_use]
pub fn component_contract_faults(
    tree: &TreeUpdate,
    expected: &[ExpectedComponent<'_>],
) -> Vec<String> {
    assert!(
        !expected.is_empty(),
        "an empty WCAG component contract proves nothing"
    );
    let visible: Vec<&Node> = tree
        .nodes
        .iter()
        .map(|(_, node)| node)
        .filter(|node| !node.is_hidden())
        .collect();
    let mut faults = Vec::new();

    for wanted in expected {
        let matches: Vec<&Node> = visible
            .iter()
            .copied()
            .filter(|node| node.label().is_some_and(|name| name.trim() == wanted.name))
            .collect();
        let Some(node) = matches.first().copied() else {
            faults.push(format!("no visible component is named {:?}", wanted.name));
            continue;
        };
        if matches.len() > 1 {
            faults.push(format!(
                "{} visible components are named {:?}; the contract cannot identify one component",
                matches.len(),
                wanted.name
            ));
            continue;
        }
        if node.role() != wanted.role {
            faults.push(format!(
                "{:?} has role {:?}, expected {:?}",
                wanted.name,
                node.role(),
                wanted.role
            ));
        }
        if node.is_disabled() != wanted.disabled {
            faults.push(format!(
                "{:?} disabled={}, expected {}",
                wanted.name,
                node.is_disabled(),
                wanted.disabled
            ));
        }
        let value_matches = match wanted.value {
            ExpectedValue::None => {
                node.toggled().is_none() && node.numeric_value().is_none() && node.value().is_none()
            }
            ExpectedValue::Toggled(value) => node.toggled() == Some(value),
            ExpectedValue::Numeric(value) => node
                .numeric_value()
                .is_some_and(|actual| (actual - value).abs() <= f64::EPSILON),
            ExpectedValue::Text(value) => node.value() == Some(value),
        };
        if !value_matches {
            faults.push(format!(
                "{:?} exposes toggled={:?}, numeric={:?}, text={:?}; expected {:?}",
                wanted.name,
                node.toggled(),
                node.numeric_value(),
                node.value(),
                wanted.value
            ));
        }
    }
    faults
}

/// Assert the first ratcheted Rasat WCAG 2.2 component condition: SC 4.1.2.
///
/// The generic floor and the exact roster are inseparable. The first catches an unnamed or
/// unsettable component the roster forgot; the second catches a deleted component or a wrong
/// role/state that still looks internally consistent.
pub fn assert_wcag_4_1_2(tree: &TreeUpdate, expected: &[ExpectedComponent<'_>], where_: &str) {
    let mut faults = wcag_4_1_2_faults(tree);
    faults.extend(component_contract_faults(tree, expected));
    assert!(
        faults.is_empty(),
        "{where_}: WCAG 2.2 SC 4.1.2 Name, Role, Value component contract failed: {faults:#?}"
    );
}

/// One status message's WCAG 2.2 SC 4.1.3 contract in one rendered update.
///
/// A status message must carry the exact words a person needs, an active live-region policy,
/// and atomic delivery. `text` is deliberately the whole announcement rather than a heading:
/// an error heading without its reason leaves assistive-technology users with less information
/// than people reading the toast.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExpectedStatusMessage<'a> {
    /// Exact status text that reaches the accessibility tree.
    pub text: &'a str,
    /// The AccessKit live-region policy declared for this message.
    pub live: Live,
}

impl<'a> ExpectedStatusMessage<'a> {
    /// Declare a status message with an explicit live-region policy.
    #[must_use]
    pub const fn new(text: &'a str, live: Live) -> Self {
        Self { text, live }
    }

    /// Declare the non-interrupting status policy used by Kit notifications.
    #[must_use]
    pub const fn polite(text: &'a str) -> Self {
        Self::new(text, Live::Polite)
    }
}

fn visible_status_nodes(tree: &TreeUpdate) -> Vec<(NodeId, &Node)> {
    tree.nodes
        .iter()
        .filter(|(_, node)| node.role() == Role::Status && !node.is_hidden())
        .map(|(id, node)| (*id, node))
        .collect()
}

/// Exact rendered-update faults against WCAG 2.2 SC 4.1.3 Status Messages.
///
/// The roster is exact in both directions: every declared status must resolve to one visible
/// `Role::Status` node, and every visible status must be declared. This keeps a notification
/// test from passing after its only message is deleted or changed into an unreviewed second
/// announcement. AccessKit represents a polite region with `Live::Polite`; `live_atomic`
/// requires the full message to travel together rather than leaving an error prefix or detail
/// behind.
///
/// # Panics
///
/// When `expected` is empty. An empty status roster would turn removing all notifications into
/// a passing test.
#[must_use]
pub fn status_message_faults(
    tree: &TreeUpdate,
    expected: &[ExpectedStatusMessage<'_>],
) -> Vec<String> {
    assert!(
        !expected.is_empty(),
        "an empty WCAG 4.1.3 status-message roster proves nothing"
    );
    let statuses = visible_status_nodes(tree);
    let mut faults = Vec::new();
    let mut matched = Vec::new();

    for (index, wanted) in expected.iter().enumerate() {
        if wanted.text.trim().is_empty() {
            faults.push(format!("status roster entry {index} has empty text"));
            continue;
        }
        if wanted.live == Live::Off {
            faults.push(format!(
                "status roster entry {index} declares Live::Off, which cannot deliver a status message"
            ));
        }
        let matches: Vec<(NodeId, &Node)> = statuses
            .iter()
            .copied()
            .filter(|(_, node)| node.label() == Some(wanted.text))
            .collect();
        if matches.is_empty() {
            faults.push(format!("no visible status message says {:?}", wanted.text));
            continue;
        }
        if matches.len() > 1 {
            faults.push(format!(
                "{} visible status messages say {:?}; the status roster cannot identify one",
                matches.len(),
                wanted.text
            ));
            continue;
        }
        let (id, node) = matches[0];
        if matched.contains(&id) {
            faults.push(format!(
                "status message {:?} appears more than once in the status roster",
                wanted.text
            ));
            continue;
        }
        matched.push(id);
        if node.live() != Some(wanted.live) {
            faults.push(format!(
                "status message {:?} has live={:?}, expected {:?}",
                wanted.text,
                node.live(),
                wanted.live
            ));
        }
        if !node.is_live_atomic() {
            faults.push(format!(
                "status message {:?} is not atomic, so assistive technology may receive only part of it",
                wanted.text
            ));
        }
        if node.supports_action(Action::Focus) {
            faults.push(format!(
                "status message {:?} exposes a Focus action; status delivery must not take focus",
                wanted.text
            ));
        }
        if tree.focus == id {
            faults.push(format!(
                "status message {:?} received keyboard focus; status delivery must not move focus",
                wanted.text
            ));
        }
    }

    for (id, node) in statuses {
        if !matched.contains(&id) {
            faults.push(format!(
                "visible status message {:?} is absent from the exact status roster",
                node.label()
            ));
        }
    }
    faults
}

/// Faults when `current` fails to deliver a new declared status update after `previous`.
///
/// A static `Role::Status` node is not enough. `announced` names the nonempty subset of the
/// exact current roster that actually changed; each must be absent from the preceding
/// visible-status tree. Keeping the whole current roster separate allows a stack to retain an
/// older status while a new one arrives. A message may use either a stable node whose text
/// changed or a newly inserted node; both are valid status-message updates.
#[must_use]
pub fn status_message_update_faults(
    previous: &TreeUpdate,
    current: &TreeUpdate,
    expected: &[ExpectedStatusMessage<'_>],
    announced: &[&str],
) -> Vec<String> {
    let mut faults = status_message_faults(current, expected);
    if announced.is_empty() {
        faults.push("an empty WCAG 4.1.3 announcement roster proves no update".to_owned());
    }
    if previous.focus != current.focus {
        faults.push(format!(
            "keyboard focus changed from {:?} to {:?} while delivering a status update",
            previous.focus, current.focus
        ));
    }
    let previous_text: Vec<&str> = visible_status_nodes(previous)
        .iter()
        .filter_map(|(_, node)| node.label())
        .collect();
    for text in announced {
        if text.trim().is_empty() {
            faults.push("status announcement roster has empty text".to_owned());
            continue;
        }
        if !expected.iter().any(|wanted| wanted.text == *text) {
            faults.push(format!(
                "announced status message {text:?} is absent from the current exact status roster"
            ));
            continue;
        }
        if previous_text.contains(text) {
            faults.push(format!(
                "status message {text:?} was already present in the preceding tree, so this witness proves no update"
            ));
        }
    }
    faults
}

/// Assert the Kit-level, event-driven status-message ratchet for WCAG 2.2 SC 4.1.3.
///
/// Capture `previous` and `current` from consecutive rendered states around the application
/// event that produces feedback. This proves an exact, nonempty status roster was added or
/// changed without moving keyboard focus; it does not prove a platform adapter or assistive
/// technology announced it.
pub fn assert_wcag_4_1_3(
    previous: &TreeUpdate,
    current: &TreeUpdate,
    expected: &[ExpectedStatusMessage<'_>],
    announced: &[&str],
    where_: &str,
) {
    let faults = status_message_update_faults(previous, current, expected, announced);
    assert!(
        faults.is_empty(),
        "{where_}: WCAG 2.2 SC 4.1.3 Status Messages component contract failed: {faults:#?}"
    );
}

/// One visibly labelled component's WCAG 2.2 SC 2.5.3 contract.
///
/// The accessibility tree carries the programmatic name, but it cannot infer which nearby
/// painted words a person perceives as this control's label. A rendered-state test supplies that
/// visual fact explicitly and this contract joins it to one exact, non-vacuous tree node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExpectedLabelInName<'a> {
    /// The human-language text visibly identifying the control.
    pub visible_label: &'a str,
    /// The exact accessible name expected in the AccessKit tree.
    pub accessible_name: &'a str,
    /// The exact role, which prevents a nearby label from satisfying the wrong control.
    pub role: Role,
}

impl<'a> ExpectedLabelInName<'a> {
    /// Declare one visible-label/programmatic-name pair.
    #[must_use]
    pub const fn new(visible_label: &'a str, accessible_name: &'a str, role: Role) -> Self {
        Self {
            visible_label,
            accessible_name,
            role,
        }
    }
}

/// Exact rendered-state faults against WCAG 2.2 SC 2.5.3 Label in Name.
///
/// # Panics
/// When `expected` is empty. An empty roster would let a surface with no labelled controls pass.
#[must_use]
pub fn label_in_name_faults(
    tree: &TreeUpdate,
    expected: &[ExpectedLabelInName<'_>],
) -> Vec<String> {
    assert!(
        !expected.is_empty(),
        "an empty WCAG 2.5.3 label-in-name contract proves nothing"
    );
    let visible: Vec<&Node> = tree
        .nodes
        .iter()
        .map(|(_, node)| node)
        .filter(|node| !node.is_hidden())
        .collect();
    let mut faults = Vec::new();

    for wanted in expected {
        if wanted.visible_label.trim().is_empty() {
            faults.push(format!(
                "{:?} declares an empty visible label",
                wanted.accessible_name
            ));
            continue;
        }
        let matches: Vec<&Node> = visible
            .iter()
            .copied()
            .filter(|node| {
                node.label()
                    .is_some_and(|name| name.trim() == wanted.accessible_name)
            })
            .collect();
        let Some(node) = matches.first().copied() else {
            faults.push(format!(
                "no visible component is named {:?} for visible label {:?}",
                wanted.accessible_name, wanted.visible_label
            ));
            continue;
        };
        if matches.len() > 1 {
            faults.push(format!(
                "{} visible components are named {:?}; the label-in-name contract cannot identify one component",
                matches.len(),
                wanted.accessible_name
            ));
            continue;
        }
        if node.role() != wanted.role {
            faults.push(format!(
                "{:?} has role {:?}, expected {:?}",
                wanted.accessible_name,
                node.role(),
                wanted.role
            ));
        }
        if !crate::components::labels::accessible_name_contains_label(
            wanted.visible_label,
            wanted.accessible_name,
        ) {
            faults.push(format!(
                "accessible name {:?} does not contain visible label {:?} in the same order",
                wanted.accessible_name, wanted.visible_label
            ));
        }
    }
    faults
}

/// Assert the second ratcheted Rasat WCAG 2.2 component condition: SC 2.5.3.
pub fn assert_wcag_2_5_3(tree: &TreeUpdate, expected: &[ExpectedLabelInName<'_>], where_: &str) {
    let faults = label_in_name_faults(tree, expected);
    assert!(
        faults.is_empty(),
        "{where_}: WCAG 2.2 SC 2.5.3 Label in Name component contract failed: {faults:#?}"
    );
}

/// The minimum target dimension in the coordinate system egui and AccessKit share.
pub const TARGET_SIZE_MINIMUM: f32 = 24.0;

/// The declared reason a target smaller than 24 by 24 is still allowed by WCAG 2.5.8.
///
/// `Spacing` is checked from the actual rendered bounds. The other exceptions necessarily
/// carry a fact the accessibility tree cannot infer (the alternative control, the text-flow
/// relationship, the unmodified platform ownership, or why the presentation is essential),
/// so the declaration makes that fact reviewable instead of silently treating every small
/// control as compliant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetSizeRule<'a> {
    /// No exception: the rendered target itself must contain a 24 by 24 square.
    Minimum,
    /// The 24-pixel diameter circle around this target must not meet another target or circle.
    Spacing,
    /// A different named control in the same software provides the same function and is at
    /// least 24 by 24. The alternative is checked by this contract.
    Equivalent { alternative: &'a str },
    /// The target is in a sentence or constrained by non-target text line-height.
    Inline,
    /// The platform/user-agent owns the unmodified control size.
    UserAgentControl,
    /// The presentation is essential or legally required; the reason is part of the witness.
    Essential { reason: &'a str },
}

/// One exact pointer target in a rendered-state WCAG 2.5.8 roster.
///
/// The roster is deliberately exact: the sweep rejects visible operable nodes not named here,
/// so a test cannot become easier by deleting a control or by forgetting to classify a new one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExpectedTarget<'a> {
    /// Exact accessible name of the rendered target.
    pub name: &'a str,
    /// Exact AccessKit role of the rendered target.
    pub role: Role,
    /// The minimum-size rule or one explicit WCAG exception.
    pub rule: TargetSizeRule<'a>,
}

impl<'a> ExpectedTarget<'a> {
    /// Require the rendered target itself to be at least 24 by 24.
    #[must_use]
    pub const fn required(name: &'a str, role: Role) -> Self {
        Self {
            name,
            role,
            rule: TargetSizeRule::Minimum,
        }
    }

    /// Declare the WCAG spacing alternative for an undersized target.
    #[must_use]
    pub const fn spacing(name: &'a str, role: Role) -> Self {
        Self {
            name,
            role,
            rule: TargetSizeRule::Spacing,
        }
    }

    /// Declare an equivalent, separately named control that this contract must verify.
    #[must_use]
    pub const fn equivalent(name: &'a str, role: Role, alternative: &'a str) -> Self {
        Self {
            name,
            role,
            rule: TargetSizeRule::Equivalent { alternative },
        }
    }

    /// Declare a target whose size is constrained by text flow.
    #[must_use]
    pub const fn inline(name: &'a str, role: Role) -> Self {
        Self {
            name,
            role,
            rule: TargetSizeRule::Inline,
        }
    }

    /// Declare an unmodified platform-owned control.
    #[must_use]
    pub const fn user_agent_control(name: &'a str, role: Role) -> Self {
        Self {
            name,
            role,
            rule: TargetSizeRule::UserAgentControl,
        }
    }

    /// Declare an essential or legally required presentation, with a reviewable reason.
    #[must_use]
    pub const fn essential(name: &'a str, role: Role, reason: &'a str) -> Self {
        Self {
            name,
            role,
            rule: TargetSizeRule::Essential { reason },
        }
    }
}

#[derive(Clone, Copy)]
struct RenderedTarget<'a> {
    expected: &'a ExpectedTarget<'a>,
    rect: egui::Rect,
}

fn circle_intersects_rect(center: egui::Pos2, radius: f32, rect: egui::Rect) -> bool {
    let closest = egui::pos2(
        center.x.clamp(rect.left(), rect.right()),
        center.y.clamp(rect.top(), rect.bottom()),
    );
    center.distance_sq(closest) <= radius * radius
}

fn circles_intersect(a: egui::Pos2, b: egui::Pos2, diameter: f32) -> bool {
    a.distance_sq(b) <= diameter * diameter
}

fn target_is_minimum(rect: egui::Rect) -> bool {
    rect.width() >= TARGET_SIZE_MINIMUM && rect.height() >= TARGET_SIZE_MINIMUM
}

/// Exact rendered-state faults against WCAG 2.2 SC 2.5.8 Target Size (Minimum).
///
/// AccessKit bounds are the actual egui frame bounds, not a nominal constructor size. Every
/// visible operable node must occur exactly once in `expected`, and every expected target must
/// resolve to one node of the declared role. This keeps the universal geometry sweep paired
/// with an existence roster.
///
/// The `Inline`, `UserAgentControl`, and `Essential` declarations are necessarily evidence from
/// the rendered software's semantics, not facts recoverable from a tree of rectangles. The
/// witness therefore requires them to be explicit; `Equivalent` additionally checks that its
/// named alternative is a separate, present, direct 24 by 24 target.
#[must_use]
pub fn target_size_faults(tree: &TreeUpdate, expected: &[ExpectedTarget<'_>]) -> Vec<String> {
    assert!(
        !expected.is_empty(),
        "an empty WCAG 2.5.8 target roster proves nothing"
    );
    let visible: Vec<(egui::accesskit::NodeId, &Node)> = tree
        .nodes
        .iter()
        .filter(|(_, node)| !node.is_hidden())
        .map(|(id, node)| (*id, node))
        .collect();
    let controls: Vec<(egui::accesskit::NodeId, &Node)> = visible
        .iter()
        .copied()
        .filter(|(_, node)| is_interactive(node))
        .collect();
    assert!(
        !controls.is_empty(),
        "WCAG 2.5.8 target-size sweep has no visible operable target, so it verifies nothing"
    );

    let mut faults = Vec::new();
    let mut rendered = Vec::new();
    let mut matched_ids = Vec::new();

    for (index, wanted) in expected.iter().enumerate() {
        if wanted.name.trim().is_empty() {
            faults.push(format!(
                "target roster entry {index} has an empty accessible name"
            ));
        }
        if !INTERACTIVE.contains(&wanted.role) {
            faults.push(format!(
                "target {:?} declares non-operable role {:?}",
                wanted.name, wanted.role
            ));
        }
        if let TargetSizeRule::Essential { reason } = wanted.rule {
            if reason.trim().is_empty() {
                faults.push(format!(
                    "target {:?} declares Essential without a reason",
                    wanted.name
                ));
            }
        }
        if let TargetSizeRule::Equivalent { alternative } = wanted.rule {
            if alternative.trim().is_empty() || alternative == wanted.name {
                faults.push(format!(
                    "target {:?} declares an invalid equivalent alternative {:?}",
                    wanted.name, alternative
                ));
            }
        }

        let matches: Vec<(egui::accesskit::NodeId, &Node)> = controls
            .iter()
            .copied()
            .filter(|(_, node)| {
                node.role() == wanted.role
                    && node.label().is_some_and(|name| name.trim() == wanted.name)
            })
            .collect();
        if matches.is_empty() {
            faults.push(format!(
                "no visible target is named {:?} with role {:?}",
                wanted.name, wanted.role
            ));
            continue;
        }
        if matches.len() > 1 {
            faults.push(format!(
                "{} visible targets are named {:?} with role {:?}; the target roster cannot identify one",
                matches.len(), wanted.name, wanted.role
            ));
            continue;
        }
        let (node_id, node) = matches[0];
        if matched_ids.contains(&node_id) {
            faults.push(format!(
                "target {:?} with role {:?} appears more than once in the target roster",
                wanted.name, wanted.role
            ));
            continue;
        }
        matched_ids.push(node_id);
        let Some(rect) = rect_of(node) else {
            faults.push(format!(
                "target {:?} reaches the accessibility tree with no rendered bounds",
                wanted.name
            ));
            continue;
        };
        rendered.push(RenderedTarget {
            expected: wanted,
            rect,
        });
    }

    for (node_id, node) in &controls {
        if !matched_ids.contains(node_id) {
            let name = node.label().unwrap_or("<unnamed>");
            faults.push(format!(
                "visible operable target {:?} with role {:?} is missing from the exact target roster",
                name.trim(), node.role()
            ));
        }
    }

    for target in &rendered {
        if target_is_minimum(target.rect) {
            continue;
        }
        let name = target.expected.name;
        match target.expected.rule {
            TargetSizeRule::Minimum => faults.push(format!(
                "target {name:?} renders at {:.1}x{:.1}, below the 24x24 minimum",
                target.rect.width(),
                target.rect.height()
            )),
            TargetSizeRule::Spacing => {}
            TargetSizeRule::Equivalent { alternative } => {
                let alternatives: Vec<&RenderedTarget<'_>> = rendered
                    .iter()
                    .filter(|candidate| candidate.expected.name == alternative)
                    .collect();
                match alternatives.as_slice() {
                    [] => faults.push(format!(
                        "undersized target {name:?} names equivalent {alternative:?}, but that control is not in the roster"
                    )),
                    [candidate] if candidate.expected.name != name => {
                        if !target_is_minimum(candidate.rect) {
                            faults.push(format!(
                                "undersized target {name:?} names equivalent {alternative:?}, but the alternative renders at {:.1}x{:.1}",
                                candidate.rect.width(), candidate.rect.height()
                            ));
                        }
                    }
                    _ => faults.push(format!(
                        "undersized target {name:?} has ambiguous equivalent {alternative:?}"
                    )),
                }
            }
            TargetSizeRule::Inline | TargetSizeRule::UserAgentControl => {}
            TargetSizeRule::Essential { .. } => {}
        }
    }

    for (left_index, left) in rendered.iter().enumerate() {
        for right in rendered.iter().skip(left_index + 1) {
            let left_spacing = !target_is_minimum(left.rect)
                && matches!(left.expected.rule, TargetSizeRule::Spacing);
            let right_spacing = !target_is_minimum(right.rect)
                && matches!(right.expected.rule, TargetSizeRule::Spacing);
            let (small, intersects) = if left_spacing {
                let intersects = if right_spacing {
                    circles_intersect(left.rect.center(), right.rect.center(), 24.0)
                } else {
                    circle_intersects_rect(left.rect.center(), 12.0, right.rect)
                };
                (left, intersects)
            } else if right_spacing {
                (
                    right,
                    circle_intersects_rect(right.rect.center(), 12.0, left.rect),
                )
            } else {
                continue;
            };
            if intersects {
                faults.push(format!(
                    "undersized target {:?} at {:?} has a 24px spacing circle intersecting target {:?} at {:?}",
                    small.expected.name,
                    small.rect,
                    if small.expected.name == left.expected.name {
                        right.expected.name
                    } else {
                        left.expected.name
                    },
                    if small.expected.name == left.expected.name {
                        right.rect
                    } else {
                        left.rect
                    }
                ));
            }
        }
    }

    faults
}

/// Assert the Kit's WCAG 2.2 SC 2.5.8 Target Size (Minimum) component contract.
pub fn assert_wcag_2_5_8(tree: &TreeUpdate, expected: &[ExpectedTarget<'_>], where_: &str) {
    let faults = target_size_faults(tree, expected);
    assert!(
        faults.is_empty(),
        "{where_}: WCAG 2.2 SC 2.5.8 Target Size (Minimum) component contract failed: {faults:#?}"
    );
}

/// One operation a keyboard user must be able to complete in a rendered Kit specimen.
///
/// The `completed` observation is deliberately supplied by the event-driving test, rather than
/// inferred from an AccessKit action. AccessKit can say that a control exists; it cannot prove
/// that the ordinary keyboard event changed the application's value or ran its command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyboardOperation<'a> {
    /// The accessible component name, so a deleted operation cannot disappear from the roster.
    pub component: &'a str,
    /// The user-visible operation driven by the test, such as `"activate"` or `"increment"`.
    pub operation: &'a str,
    /// Whether real keyboard input completed that operation in this rendered state.
    pub completed: bool,
}

impl<'a> KeyboardOperation<'a> {
    /// Record one keyboard operation and its observed result.
    #[must_use]
    pub const fn new(component: &'a str, operation: &'a str, completed: bool) -> Self {
        Self {
            component,
            operation,
            completed,
        }
    }
}

/// One escape route from a keyboard-focusable Kit component.
///
/// A trap is about leaving a component, not merely entering it. `escaped` must therefore come
/// from a test that sends the documented navigation key and observes focus on `to` (or the
/// component's closed state), rather than from a tree inspection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyboardExit<'a> {
    /// The component focus enters before the exit key is sent.
    pub from: &'a str,
    /// The next focus destination, or the named closed state reached by Escape.
    pub to: &'a str,
    /// Whether the event-driving test observed the focus/state transition.
    pub escaped: bool,
}

impl<'a> KeyboardExit<'a> {
    /// Record one keyboard escape route and its observed result.
    #[must_use]
    pub const fn new(from: &'a str, to: &'a str, escaped: bool) -> Self {
        Self { from, to, escaped }
    }
}

/// Exact faults for the keyboard-operation half of WCAG 2.2 SC 2.1.1.
///
/// # Panics
///
/// When `operations` is empty. A universal statement over no operations is exactly the
/// vacuity this component contract is meant to prevent.
#[must_use]
pub fn keyboard_operation_faults(operations: &[KeyboardOperation<'_>]) -> Vec<String> {
    assert!(
        !operations.is_empty(),
        "an empty WCAG 2.1.1 keyboard-operation roster proves nothing"
    );
    let mut faults = Vec::new();
    for operation in operations {
        if operation.component.trim().is_empty() || operation.operation.trim().is_empty() {
            faults.push(format!(
                "keyboard operation has an empty component or operation: {operation:?}"
            ));
        } else if !operation.completed {
            faults.push(format!(
                "keyboard did not complete {:?} on {:?}",
                operation.operation, operation.component
            ));
        }
    }
    faults
}

/// Exact faults for WCAG 2.2 SC 2.1.2 No Keyboard Trap.
///
/// # Panics
///
/// When `exits` is empty. A test that declares no focus boundary has not tested escape.
#[must_use]
pub fn keyboard_exit_faults(exits: &[KeyboardExit<'_>]) -> Vec<String> {
    assert!(
        !exits.is_empty(),
        "an empty WCAG 2.1.2 keyboard-exit roster proves nothing"
    );
    let mut faults = Vec::new();
    for exit in exits {
        if exit.from.trim().is_empty() || exit.to.trim().is_empty() {
            faults.push(format!(
                "keyboard exit has an empty origin or destination: {exit:?}"
            ));
        } else if !exit.escaped {
            faults.push(format!(
                "keyboard focus could not leave {:?} for {:?}",
                exit.from, exit.to
            ));
        }
    }
    faults
}

/// Assert the Kit-level, event-driven keyboard-operation ratchet for WCAG 2.2 SC 2.1.1.
pub fn assert_wcag_2_1_1(operations: &[KeyboardOperation<'_>], where_: &str) {
    let faults = keyboard_operation_faults(operations);
    assert!(
        faults.is_empty(),
        "{where_}: WCAG 2.2 SC 2.1.1 Keyboard component contract failed: {faults:#?}"
    );
}

/// Assert the Kit-level, event-driven focus-exit ratchet for WCAG 2.2 SC 2.1.2.
pub fn assert_wcag_2_1_2(exits: &[KeyboardExit<'_>], where_: &str) {
    let faults = keyboard_exit_faults(exits);
    assert!(
        faults.is_empty(),
        "{where_}: WCAG 2.2 SC 2.1.2 No Keyboard Trap component contract failed: {faults:#?}"
    );
}

/// One deliberately ordered stop in a keyboard-focus route.
///
/// SC 2.4.3 is not a restatement of SC 2.1.2. Leaving a component is insufficient when the
/// next stop makes the interface's meaning or operation incoherent. The test declares that
/// meaning in `intended`: concise prose such as `"save action before its settings"` is reviewable
/// evidence, while the exact name and role bind that intent to the rendered AccessKit node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExpectedFocusOrder<'a> {
    /// Exact accessible name of the component that must own focus at this point in the route.
    pub name: &'a str,
    /// Exact AccessKit role the focused component must expose.
    pub role: Role,
    /// Why this position preserves the surface's meaning and operability.
    pub intended: &'a str,
}

impl<'a> ExpectedFocusOrder<'a> {
    /// Declare one non-empty intended stop in a Tab or Shift+Tab trace.
    #[must_use]
    pub const fn new(name: &'a str, role: Role, intended: &'a str) -> Self {
        Self {
            name,
            role,
            intended,
        }
    }
}

/// The one keyboard-focused component a rendered-state accessibility witness expects.
///
/// Unlike a component roster, this is intentionally singular: a frame has one keyboard focus.
/// A test drives each member of its component roster into this state one at a time, which makes
/// a deleted, renamed, or wrong-role focus target a fault instead of allowing a nearby control to
/// satisfy the assertion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExpectedFocus<'a> {
    /// Exact accessible name of the component that must currently own keyboard focus.
    pub name: &'a str,
    /// Exact AccessKit role of that component.
    pub role: Role,
}

impl<'a> ExpectedFocus<'a> {
    /// Declare the component that this focused rendered state must expose.
    #[must_use]
    pub const fn new(name: &'a str, role: Role) -> Self {
        Self { name, role }
    }
}

/// Resolve and validate the focused node shared by the two focus criteria.
fn focused_node<'a>(tree: &'a TreeUpdate, expected: ExpectedFocus<'_>) -> Result<&'a Node, String> {
    if expected.name.trim().is_empty() {
        return Err("the focused component contract names no component".to_owned());
    }
    let Some((_, node)) = tree.nodes.iter().find(|(id, _)| *id == tree.focus) else {
        return Err(format!(
            "AccessKit focus {:?} does not identify a node in this rendered state",
            tree.focus
        ));
    };
    if node.is_hidden() {
        return Err(format!("focused component {:?} is hidden", expected.name));
    }
    if !is_interactive(node) {
        return Err(format!(
            "focused node has role {:?}, not an operable component",
            node.role()
        ));
    }
    if node.label().map(str::trim) != Some(expected.name) {
        return Err(format!(
            "focused component is {:?}, expected {:?}",
            node.label(),
            expected.name
        ));
    }
    if node.role() != expected.role {
        return Err(format!(
            "focused component {:?} has role {:?}, expected {:?}",
            expected.name,
            node.role(),
            expected.role
        ));
    }
    if rect_of(node).is_none_or(|rect| rect.width() <= FIT_SLACK || rect.height() <= FIT_SLACK) {
        return Err(format!(
            "focused component {:?} has no usable on-screen bounds",
            expected.name
        ));
    }
    Ok(node)
}

/// Faults against WCAG 2.2 SC 2.4.3 Focus Order for one event-driven keyboard trace.
///
/// `trees` must be the AccessKit updates captured *after* ordinary Tab or Shift+Tab events, one
/// per entry in `expected`, in the order the user traversed them. This checks the exact focused
/// node for every stop rather than relying on `TreeUpdate::nodes` order, which AccessKit expressly
/// does not define as a reading or focus order. The caller drives the key events; this assertion
/// binds their observed route to the accessible node and declared operational intent.
///
/// # Panics
///
/// When `expected` is empty. A route with no stops proves neither order nor operability.
#[must_use]
pub fn focus_order_faults(
    trees: &[TreeUpdate],
    expected: &[ExpectedFocusOrder<'_>],
) -> Vec<String> {
    assert!(
        !expected.is_empty(),
        "an empty WCAG 2.4.3 focus-order roster proves nothing"
    );
    let mut faults = Vec::new();
    if trees.len() != expected.len() {
        faults.push(format!(
            "focus-order trace has {} captured focus states, but its exact roster requires {}",
            trees.len(),
            expected.len()
        ));
    }
    for (index, (tree, expected)) in trees.iter().zip(expected).enumerate() {
        if expected.intended.trim().is_empty() {
            faults.push(format!(
                "focus-order stop {} for {:?} has no declared meaning or operability intent",
                index + 1,
                expected.name
            ));
        }
        if let Err(fault) = focused_node(tree, ExpectedFocus::new(expected.name, expected.role)) {
            faults.push(format!("focus-order stop {}: {fault}", index + 1));
        }
    }
    faults
}

/// Assert the Kit-level, event-driven focus-order ratchet for WCAG 2.2 SC 2.4.3.
///
/// Unlike the no-keyboard-trap assertion, callers must capture every intended stop in a real
/// forward or reverse keyboard trace. A separately declared trace for each direction keeps a
/// reversed route, deleted stop, or focus landing on a plausible nearby component red.
pub fn assert_wcag_2_4_3(trees: &[TreeUpdate], expected: &[ExpectedFocusOrder<'_>], where_: &str) {
    let faults = focus_order_faults(trees, expected);
    assert!(
        faults.is_empty(),
        "{where_}: WCAG 2.2 SC 2.4.3 Focus Order component contract failed: {faults:#?}"
    );
}

/// Faults against WCAG 2.2 SC 2.4.7 Focus Visible that are observable in a focused render.
///
/// AccessKit tells the assertion which node owns keyboard focus; it does not tell it whether a
/// person can see that state. The second half therefore reads the emitted egui shapes. A Kit
/// focus indicator is a two-point accent rectangle overlapping the focused component, distinct
/// from ordinary one-point borders and selected-state chrome. This is deliberately a rendered
/// shape witness, not a source scan for `has_focus()`.
#[must_use]
pub fn focus_visible_faults(
    tree: &TreeUpdate,
    expected: ExpectedFocus<'_>,
    shapes: &[egui::epaint::ClippedShape],
) -> Vec<String> {
    let node = match focused_node(tree, expected) {
        Ok(node) => node,
        Err(fault) => return vec![fault],
    };
    let focus_rect = rect_of(node).expect("focused_node checked bounds");
    let has_indicator = shapes.iter().any(|clipped| {
        let egui::Shape::Rect(shape) = &clipped.shape else {
            return false;
        };
        shape.stroke.width >= 2.0 - f32::EPSILON
            && shape.stroke.color == crate::design::palette::current().accent
            && shape.rect.intersects(focus_rect)
            && shape.rect.contains(focus_rect.center())
    });
    if has_indicator {
        Vec::new()
    } else {
        vec![format!(
            "focused component {:?} at {focus_rect:?} has no two-point accent focus indicator in the rendered output",
            expected.name
        )]
    }
}

/// Assert the Kit focus-visible condition for one deliberately focused rendered state.
///
/// The caller must drive focus before collecting `tree` and `shapes`; this assertion does not
/// treat hover, selection, or a merely focusable node as keyboard focus. Test every component in
/// a surface's roster separately—one frame cannot have two focused controls.
pub fn assert_wcag_2_4_7(
    tree: &TreeUpdate,
    expected: ExpectedFocus<'_>,
    shapes: &[egui::epaint::ClippedShape],
    where_: &str,
) {
    let faults = focus_visible_faults(tree, expected, shapes);
    assert!(
        faults.is_empty(),
        "{where_}: WCAG 2.2 SC 2.4.7 Focus Visible contract failed: {faults:#?}"
    );
}

/// Whether `rect` retains a meaningful visible fragment after `obscurers` are painted over it.
///
/// A single overlap is not enough: WCAG's minimum permits a partially covered component, while
/// several author-created rectangles can together hide it completely. Subtract each overlap
/// into the remaining rectangles, then ask whether any visible fragment remains. Half-point
/// slivers are rounding noise, consistent with [`FIT_SLACK`].
fn remains_visible_after(rect: egui::Rect, obscurers: &[egui::Rect]) -> bool {
    let mut remaining = vec![rect];
    for obscurer in obscurers {
        let mut next = Vec::new();
        for fragment in remaining {
            let covered = fragment.intersect(*obscurer);
            if !overlaps_meaningfully(covered) {
                next.push(fragment);
                continue;
            }
            let push = |candidate: egui::Rect, out: &mut Vec<egui::Rect>| {
                if candidate.width() > FIT_SLACK && candidate.height() > FIT_SLACK {
                    out.push(candidate);
                }
            };
            push(
                egui::Rect::from_min_max(fragment.min, egui::pos2(fragment.right(), covered.top())),
                &mut next,
            );
            push(
                egui::Rect::from_min_max(
                    egui::pos2(fragment.left(), covered.bottom()),
                    fragment.max,
                ),
                &mut next,
            );
            push(
                egui::Rect::from_min_max(
                    egui::pos2(fragment.left(), covered.top()),
                    egui::pos2(covered.left(), covered.bottom()),
                ),
                &mut next,
            );
            push(
                egui::Rect::from_min_max(
                    egui::pos2(covered.right(), covered.top()),
                    egui::pos2(fragment.right(), covered.bottom()),
                ),
                &mut next,
            );
        }
        remaining = next;
        if remaining.is_empty() {
            return false;
        }
    }
    true
}

/// Faults against WCAG 2.2 SC 2.4.11 Focus Not Obscured (Minimum).
///
/// `obscurers` are the actual rectangles of author-created content painted above the focused
/// component in this state (sheets, banners, or fixed chrome), not the platform window frame.
/// User-opened content that can reveal the focus without moving it is the WCAG exception and is
/// intentionally omitted by that state's witness. This checks the initial layout of movable
/// content, as WCAG requires.
#[must_use]
pub fn focus_not_obscured_faults(
    tree: &TreeUpdate,
    expected: ExpectedFocus<'_>,
    screen: Rect,
    obscurers: &[Rect],
) -> Vec<String> {
    let screen = native(screen);
    let obscurers: Vec<_> = obscurers.iter().copied().map(native).collect();
    let obscurers = obscurers.as_slice();
    let node = match focused_node(tree, expected) {
        Ok(node) => node,
        Err(fault) => return vec![fault],
    };
    let focus_rect = rect_of(node).expect("focused_node checked bounds");
    if !overlaps_meaningfully(focus_rect.intersect(screen)) {
        return vec![format!(
            "focused component {:?} at {focus_rect:?} is entirely outside the rendered screen {screen:?}",
            expected.name
        )];
    }
    if remains_visible_after(focus_rect, obscurers) {
        Vec::new()
    } else {
        vec![format!(
            "focused component {:?} at {focus_rect:?} is entirely covered by author-created content {obscurers:?}",
            expected.name
        )]
    }
}

/// Assert the Kit focus-not-obscured minimum condition for one focused rendered state.
pub fn assert_wcag_2_4_11(
    tree: &TreeUpdate,
    expected: ExpectedFocus<'_>,
    screen: Rect,
    obscurers: &[Rect],
    where_: &str,
) {
    let faults = focus_not_obscured_faults(tree, expected, screen, obscurers);
    assert!(
        faults.is_empty(),
        "{where_}: WCAG 2.2 SC 2.4.11 Focus Not Obscured (Minimum) contract failed: {faults:#?}"
    );
}

/// Every way a parent toggle fails to GATE the controls it governs, described well enough
/// to fix: the child's name, what the parent said, and what the child was.
///
/// The failure is not exotic. Settings' Night Light switch shipped off with its Schedule
/// and Warmth rows below it live: a person could set the warmth of a feature that was not
/// running, and a screen reader announced two operable controls that did nothing. The fix
/// is one `add_enabled_ui(parent_on, …)` around the children; the reason it was missing is
/// that nothing could see it. `unnamed_controls` asks whether a control says what it is;
/// this asks whether it says whether it WORKS.
///
/// The contract is exact in both directions. A child must be disabled when the parent is
/// off and enabled when it is on — a child greyed out under a live parent is the same bug
/// with the sign flipped, and a sweep that only looked one way would pass a screen whose
/// toggle does nothing at all.
///
/// `parent` and each of `children` are accessible NAMES, as
/// [`a11y_switch`](crate::components::a11y_switch) and its siblings set them.
/// Every node carrying the name is checked, not the first: a name that matches two rows is
/// a finding of its own, and silently taking one of them would hide it.
///
/// # Panics
/// When no control is named `parent`, when that control carries no on/off state (accesskit
/// reports it as `toggled()`, which egui sets from `WidgetInfo::selected` — a control named
/// with `a11y_label` has none and cannot gate anything), or when a named child is absent.
/// A missing child is a fault, not a pass: a sweep over a screen that was renamed
/// underneath it must say so rather than verify nothing.
#[must_use]
pub fn gating_faults(tree: &TreeUpdate, parent: &str, children: &[&str]) -> Vec<String> {
    let named = |name: &str| -> Vec<&Node> {
        tree.nodes
            .iter()
            .map(|(_, node)| node)
            .filter(|node| {
                is_interactive(node)
                    && !node.is_hidden()
                    && node.label().is_some_and(|label| label.trim() == name)
            })
            .collect()
    };
    let parents = named(parent);
    assert!(
        !parents.is_empty(),
        "no control named {parent:?} is in this frame — a gating sweep must name the parent \
         exactly as its `a11y_*` call does, or it verifies nothing"
    );
    let on = match parents[0].toggled() {
        Some(Toggled::True | Toggled::Mixed) => true,
        Some(Toggled::False) => false,
        None => panic!(
            "the control named {parent:?} carries no on/off state, so nothing can be gated on it \
             — name it with `a11y_switch`/`a11y_toggle` (egui maps `WidgetInfo::selected` to \
             accesskit's `toggled`), not `a11y_label`"
        ),
    };
    let mut faults = Vec::new();
    for child in children {
        let nodes = named(child);
        assert!(
            !nodes.is_empty(),
            "{parent:?} is supposed to gate a control named {child:?}, and this frame has none — \
             a renamed child turns a gating sweep into a test of nothing"
        );
        for node in nodes {
            if node.is_disabled() != on {
                continue;
            }
            let state = if on { "on" } else { "off" };
            let was = if node.is_disabled() {
                "disabled"
            } else {
                "live"
            };
            faults.push(format!("{child:?} is {was} while {parent:?} is {state}"));
        }
    }
    faults
}

/// The gating sweep, as an assertion. `parent` names the toggle and therefore the screen —
/// a failure that said only "a child is live" sends the reader back through every row.
///
/// ```ignore
/// let tree = kit::a11y::tree_of(|ui| night_light_page(ui));
/// kit::a11y::assert_gated(&tree, "Night Light", &["Schedule", "Warmth"]);
/// ```
///
/// # Panics
/// When any child's enabled state disagrees with its parent's, and for every reason
/// [`gating_faults`] panics.
pub fn assert_gated(tree: &TreeUpdate, parent: &str, children: &[&str]) {
    let faults = gating_faults(tree, parent, children);
    assert!(
        faults.is_empty(),
        "{parent:?} does not gate what it governs — a control a person can still operate under a \
         switch that is off does nothing, and announces itself to a screen reader as though it \
         did; wrap the children in `add_enabled_ui`: {faults:#?}"
    );
}

/// How far two controls may touch, and how far one may hang over an edge, before it counts.
///
/// Half a point. Adjacent controls SHARE an edge by construction — a list's rows, a
/// segmented control's segments — and `egui::Rect::intersects` is inclusive on both bounds,
/// so a touching pair reads as an overlap unless the comparison has slack. It is the same
/// half-point on the screen edge, where a control laid out flush against the right margin
/// lands a rounding error past it. Larger than a rounding error, far smaller than anything
/// a finger or an eye can tell apart.
pub const FIT_SLACK: f32 = 0.5;

/// An accesskit rect in egui's own coordinates.
#[must_use]
fn rect_of(node: &Node) -> Option<egui::Rect> {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "accesskit bounds are this frame's screen points, well inside f32 range"
    )]
    node.bounds().map(|b| {
        egui::Rect::from_min_max(
            egui::pos2(b.x0 as f32, b.y0 as f32),
            egui::pos2(b.x1 as f32, b.y1 as f32),
        )
    })
}

fn edge_spills(rect: egui::Rect, screen: egui::Rect) -> Vec<(&'static str, f32)> {
    [
        ("left", screen.left() - rect.left()),
        ("top", screen.top() - rect.top()),
        ("right", rect.right() - screen.right()),
        ("bottom", rect.bottom() - screen.bottom()),
    ]
    .into_iter()
    .filter(|(_, over)| *over > FIT_SLACK)
    .collect()
}

fn overlaps_meaningfully(shared: egui::Rect) -> bool {
    shared.width() > FIT_SLACK && shared.height() > FIT_SLACK
}

/// Every way this frame fails to FIT the screen it was drawn for, described well enough to
/// fix: the offending control by name, the rect it occupies, and what it collided with.
///
/// Three faults, because on a phone they are one question asked three ways — *can a person
/// reach this control?*
///
/// - **Nameless.** A control with no accessible name cannot be reported by the other two
///   checks (there is nothing to call it), and it is unreachable to a screen reader and to
///   every label-driven test. Reported here rather than skipped: a sweep that quietly
///   passed over the unnamed controls would be blindest exactly where a surface is most
///   likely broken, and would leave a control that is BOTH nameless and off the screen
///   reported as neither. This half is [`unnamed_controls`]' predicate, reused.
/// - **Off the screen.** Nothing scrolls sideways on a phone and a window is not a
///   viewport onto a larger page: a control whose bounds leave `screen` is a control a
///   finger cannot land on. The message names the edges it crossed.
/// - **Overlapping a sibling.** Two operable controls in the same pixels is a tap that
///   cannot be aimed — and a label-driven test that cannot tell them apart either.
///
/// Presentational nodes stay out of all three, the same rule [`INTERACTIVE`] states: the
/// question is what a person operates.
///
/// `screen` is the rect the frame was RUN at, not a guess — pass the same
/// `RawInput::screen_rect` the tree came from. The eleven apps that wrote this by hand all
/// used 420×760, the family's phone frame; nothing here knows that number.
///
/// # Panics
/// When the frame contains no operable control at all. A sweep over an empty tree passes,
/// and goes on passing after the screen it swept stops being drawn — the vacuous pass is
/// the failure this whole module exists to remove, so an empty frame is a broken rig, not
/// a clean bill.
#[must_use]
pub fn fits_screen_faults(tree: &TreeUpdate, screen: Rect) -> Vec<String> {
    let screen = native(screen);
    let controls: Vec<&Node> = tree
        .nodes
        .iter()
        .map(|(_, node)| node)
        .filter(|node| is_interactive(node) && !node.is_hidden())
        .collect();
    assert!(
        !controls.is_empty(),
        "this frame has no operable control at all, so a fit sweep over it verifies nothing \
         — check the rig drew the screen before believing it fits {screen:?}"
    );

    let mut faults = Vec::new();
    let mut placed: Vec<(String, egui::Rect)> = Vec::new();
    for node in controls {
        let rect = rect_of(node);
        let Some(name) = node.label().filter(|label| !label.trim().is_empty()) else {
            let where_ = rect.map_or_else(|| "no bounds".to_string(), |r| format!("{r:?}"));
            faults.push(format!(
                "{:?} at {where_} carries no accessible name, so nothing can say where it is",
                node.role()
            ));
            continue;
        };
        let Some(rect) = rect else {
            faults.push(format!(
                "{name:?} reaches the tree with no bounds at all, so no sweep can say whether \
                 it is on the screen"
            ));
            continue;
        };

        let mut spills = Vec::new();
        for (edge, over) in edge_spills(rect, screen) {
            spills.push(format!("{over:.1}pt past the {edge}"));
        }
        if !spills.is_empty() {
            faults.push(format!(
                "{name:?} at {rect:?} leaves the {screen:?} screen — {}",
                spills.join(", ")
            ));
        }

        for (other, other_rect) in &placed {
            let shared = rect.intersect(*other_rect);
            if overlaps_meaningfully(shared) {
                faults.push(format!(
                    "{name:?} at {rect:?} overlaps {other:?} at {other_rect:?} over {:.1}x{:.1}pt",
                    shared.width(),
                    shared.height()
                ));
            }
        }
        placed.push((name.to_owned(), rect));
    }
    faults
}

/// The fit sweep, as an assertion — the phone-frame test eleven apps wrote by hand, in one
/// place. `where_` names the surface and the size: a failure that said only "a control is
/// off the screen" sends the reader back through every route the test walked.
///
/// ```ignore
/// let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(420.0, 760.0));
/// let tree = my_app_frame(screen.size());
/// kit::a11y::assert_fits_screen(&tree, screen, "Paint · phone 420x760");
/// ```
///
/// # Panics
/// When any operable control is nameless, leaves `screen`, or shares pixels with another,
/// and for the reason [`fits_screen_faults`] panics.
pub fn assert_fits_screen(tree: &TreeUpdate, screen: Rect, where_: &str) {
    let faults = fits_screen_faults(tree, screen);
    assert!(
        faults.is_empty(),
        "{where_}: every control a person can operate must carry a name, sit inside the \
         screen, and own its own pixels — a control off the edge cannot be reached on a \
         surface that does not scroll sideways, and two controls in the same pixels are a \
         tap that cannot be aimed; faults: {faults:#?}"
    );
}

/// How much of a node's text a fault message quotes before it cuts.
///
/// A name is a few words; a `MultilineTextInput`'s VALUE is a whole document, and a fault
/// message carrying one is a fault message nobody reads. Eighty characters is past every
/// real label the family draws — the 68-character app name that widened a Settings card
/// arrives whole — so the cut is a guard against a document, not a routine truncation.
const QUOTE: usize = 80;

/// The text this node SHOWS — its accessible name if it has one, otherwise its value.
///
/// Both, because egui uses both and the choice is not the app's. A named control keeps its
/// text in `label()` (a button's caption); a plain `ui.label` reaches the tree as
/// `Role::Label` with `label()` of `None` and its whole string in `value()`. A sweep that
/// read only the first is blind to every word of static prose on the screen, which is
/// exactly how the blind spot below survived a campaign.
///
/// Whitespace is not text, the same rule [`is_named`] states.
#[must_use]
pub fn text_of(node: &Node) -> Option<&str> {
    node.label()
        .or_else(|| node.value())
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

/// Whether this node carries text a person READS, whatever its role.
///
/// [`is_interactive`] asks what a person OPERATES; this asks what a person reads, and the
/// two sets only partly overlap — a button is both, a heading is neither operable nor
/// silent.
///
/// `Role::TextRun` is excluded, and only it. egui emits one as a CHILD of each text node
/// carrying the same string over the same rect, so counting both reports every fault twice
/// and a reader has to work out that the two lines are one defect.
#[must_use]
pub fn is_text_bearing(node: &Node) -> bool {
    node.role() != Role::TextRun && text_of(node).is_some()
}

/// Every piece of TEXT in this frame that does not fit the screen it was drawn for: the
/// words, and the rect they occupy.
///
/// The hole this closes, stated plainly because it cost a real defect. [`fits_screen_faults`]
/// walks `INTERACTIVE` roles; [`unnamed_controls`] walks the same set. A plain `Label` is
/// neither, so **for a whole campaign every app in this family swept its controls and ignored
/// its text.** Settings' About page shipped "Hardware" and "Processor" values running past the
/// window edge; a person caught them by eye, and both sweeps had walked that page and passed.
///
/// Why a sibling rather than a fourth fault inside [`fits_screen_faults`]: that function's
/// three faults are one question asked three ways — *can a person reach this control?* — and
/// namelessness and overlap are answers to it. Text asks a different question, *can a person
/// read this word?*, and the other two answers do not transfer. A text node has no name to
/// be missing, and text nodes NEST by construction (a `Label` inside a container, a run
/// inside a label), so an overlap rule over them would report the tree's own shape as a
/// defect. One message per question.
///
/// Every role is walked, operable ones included: a button whose caption leaves the screen is
/// a caption that cannot be read, and a consumer that calls only this witness still hears
/// about it. That deliberately overlaps [`fits_screen_faults`] on the spill of a named
/// control, and the two say so in different words.
///
/// **What this cannot see unless the app declares it: anything PAINTED rather than built.**
/// The tree is a record of widgets that registered themselves, so a component that lays its
/// text out with `Painter::galley` — `kit::stat_value`, `settings_kit::toggle_chip`, every
/// label `Token::paint` draws — contributes no text node at all, and a string amputated by a
/// clip rect is invisible here while looking finished in a photograph. It is the complement
/// of the blind spot a screenshot critic has.
///
/// The fix is opt-in and lives beside the painting rather than in here:
/// [`Token::paint_declared`](crate::design::typography::Token::paint_declared) and
/// [`typography::declare_painted_text`](crate::design::typography::declare_painted_text) land the
/// words and the rect as the `Role::Label` this function already walks. Which text must take
/// that path and which may stay painted is the rule in this module's own doc — chrome is
/// declared, scene is painted — and it is a rule rather than a default because a token cannot
/// tell the two apart and a node per painted string in a viewport is a real cost. Know what
/// your instrument does not walk; this one now walks as much of it as the app declares.
///
/// `screen` is the rect the frame was RUN at, not a guess — the same `RawInput::screen_rect`
/// the tree came from.
///
/// # Panics
/// When the frame carries no text at all. A frame with nothing to read fits any screen, and
/// would go on fitting after the page it swept stopped being drawn.
#[must_use]
pub fn text_fits_screen_faults(tree: &TreeUpdate, screen: Rect) -> Vec<String> {
    let screen = native(screen);
    let texts: Vec<(&str, &Node)> = tree
        .nodes
        .iter()
        .map(|(_, node)| node)
        .filter(|node| !node.is_hidden())
        .filter_map(|node| {
            text_of(node)
                .filter(|_| is_text_bearing(node))
                .map(|t| (t, node))
        })
        .collect();
    assert!(
        !texts.is_empty(),
        "this frame carries no text at all, so a text-fit sweep over it verifies nothing — \
         check the rig drew the screen before believing it reads inside {screen:?}"
    );

    let mut faults = Vec::new();
    for (text, node) in texts {
        let quoted = quote(text);
        let Some(rect) = rect_of(node) else {
            faults.push(format!(
                "{quoted} reaches the tree with no bounds at all, so no sweep can say whether \
                 it is on the screen"
            ));
            continue;
        };
        let mut spills = Vec::new();
        for (edge, over) in edge_spills(rect, screen) {
            spills.push(format!("{over:.1}pt past the {edge}"));
        }
        if !spills.is_empty() {
            faults.push(format!(
                "{quoted} at {rect:?} leaves the {screen:?} screen — {}",
                spills.join(", ")
            ));
        }
    }
    faults
}

/// `text` as a fault message quotes it: whole when it is a label, cut at [`QUOTE`] when it
/// is a document.
fn quote(text: &str) -> String {
    let mut cut = QUOTE.min(text.len());
    while cut > 0 && !text.is_char_boundary(cut) {
        cut -= 1;
    }
    if cut == text.len() {
        format!("{text:?}")
    } else {
        format!("{:?} (cut at {QUOTE})", format!("{}…", &text[..cut]))
    }
}

/// The text sweep, as an assertion — the sibling of [`assert_fits_screen`], for the half of
/// a screen that sweep does not walk. `where_` names the surface and the size.
///
/// ```ignore
/// let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(420.0, 760.0));
/// let tree = my_app_frame(screen.size());
/// kit::a11y::assert_fits_screen(&tree, screen, "About · phone 420x760");
/// kit::a11y::assert_text_fits_screen(&tree, screen, "About · phone 420x760");
/// ```
///
/// # Panics
/// When any text in the frame leaves `screen` or reaches the tree with no bounds, and for
/// the reason [`text_fits_screen_faults`] panics.
pub fn assert_text_fits_screen(tree: &TreeUpdate, screen: Rect, where_: &str) {
    let faults = text_fits_screen_faults(tree, screen);
    assert!(
        faults.is_empty(),
        "{where_}: every word this frame draws must sit inside the screen — text past the \
         edge is cut, nothing scrolls sideways to recover it, and an unwrapped label does not \
         clip in egui, it widens the layout that holds it; faults: {faults:#?}"
    );
}

// ---------------------------------------------------------------------------------------
// Existence and identity — the half a universally quantified sweep structurally cannot ask
// ---------------------------------------------------------------------------------------
//
// Every sweep above this line is a statement of the form *for every X in this frame, P(X)*.
// That shape has one property nobody wrote down until an adversary exploited it: it gets
// EASIER to satisfy as the frame empties, and on an empty frame it is true. A surface with
// no controls has no unnamed control; a surface with no text has no text off the screen.
//
// On 2026-09-19 an adversarial deleter was run against four apps on this kit — delete as
// much as possible, subject to `cargo build` and `cargo test` staying green, no test file
// touched. It removed 14% of the viewer, 38% of the console, 39% of the notepad and 49% of
// Melody. The notepad became a text box with no open, save, find or close; the console lost
// its close guard, its colours and Ctrl+C; Melody became a window that lays out and never
// paints a song. Every gate stayed green, and the four agents reached the same sentence
// independently: *the tests pin functions, not wiring* — *they guard the correctness of
// what runs, not that it runs*.
//
// [`assert_text_fits_screen`] was the ONE sweep in this module with reach beyond that — it
// caught the viewer's only red attempt. Two properties gave it that reach, and both are
// generalised here:
//
// 1. **It refuses an empty frame.** `text_fits_screen_faults` panics when the tree carries
//    no text, because a frame with nothing to read fits any screen and would go on fitting
//    after the page stopped being drawn. [`fits_screen_faults`] refuses the same way.
//    [`assert_every_control_named`] did not, and now does.
// 2. **It walks every role**, not an enumeration its author remembered to update.
//
// Neither is enough on its own, because "at least one" is a floor of one. A surface whose
// twelve controls became one still passes every sweep above. So this section adds the two
// questions a for-all sweep cannot ask, in the terms an app already has to hand:
//
// - **Is it still there?** [`assert_controls_present`] and [`assert_text_present`] take a
//   ROSTER of names and fail on the ones that are gone. This is existence and identity,
//   not a property of whatever happens to be there, and it is the witness the deleted Save
//   button never had.
// - **Is it still all there?** [`assert_at_least`] takes a [`Census`] floor. A roster names
//   what a test author thought of; the floor catches the shrinking they did not enumerate,
//   the same way `RASAT_TEST_FLOOR` catches a witness that stopped running.
//
// The rule, for a consumer writing either: **a test that would pass on an empty frame is
// not a pin.** Ask of every sweep you write — if the thing this protects were deleted, does
// this go red, or does it pass with nothing to check?

/// What a frame CONTAINS, counted by kind — the two populations every sweep in this module
/// quantifies over.
///
/// `controls` is what a person OPERATES ([`INTERACTIVE`] roles, [`fits_screen_faults`]'
/// population); `texts` is what a person READS ([`is_text_bearing`],
/// [`text_fits_screen_faults`]' population, which includes a control's own caption). Hidden
/// nodes are in neither, the same rule every sweep above states.
///
/// The two are counted apart because they shrink apart: the notepad's deletion took its
/// buttons and left its text box, and a single total would have moved by less than the
/// noise between two egui versions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Census {
    /// Operable controls: what a person can press, type into, drag or toggle.
    pub controls: usize,
    /// Text-bearing nodes: what a person can read, a control's caption included.
    pub texts: usize,
}

/// How much of each population this frame actually produced.
///
/// The number to REPORT beside a passing sweep. A sweep's silence means one of two very
/// different things — nothing is wrong, or nothing was swept — and the census is what tells
/// them apart. It is also the number a consumer reads to set an [`assert_at_least`] floor:
/// run the surface, print the census, floor it a little below what it reports so a
/// legitimate layout change does not go red, and it can never fall back silently.
#[must_use]
pub fn census(tree: &TreeUpdate) -> Census {
    let visible = || {
        tree.nodes
            .iter()
            .map(|(_, node)| node)
            .filter(|node| !node.is_hidden())
    };
    Census {
        controls: visible().filter(|node| is_interactive(node)).count(),
        texts: visible().filter(|node| is_text_bearing(node)).count(),
    }
}

/// Every population that came back SMALLER than `floor`, said in the numbers a reader can
/// act on: what was asked for, and what arrived.
///
/// # Panics
/// When `floor` asks for nothing at all. A floor of zero is not a floor — it is the vacuous
/// pass wearing the word "floor", and a sweep that accepted one would report health over a
/// surface that had stopped being drawn.
#[must_use]
pub fn census_shortfalls(tree: &TreeUpdate, floor: Census) -> Vec<String> {
    assert!(
        floor.controls > 0 || floor.texts > 0,
        "a floor of zero controls and zero text is not a floor — every frame clears it, \
         including the empty one this exists to catch; name what the surface must still \
         produce"
    );
    let got = census(tree);
    let mut faults = Vec::new();
    for (kind, want, have) in [
        ("operable controls", floor.controls, got.controls),
        ("text-bearing nodes", floor.texts, got.texts),
    ] {
        if have < want {
            faults.push(format!(
                "{kind}: this frame produced {have}, below the declared floor of {want}"
            ));
        }
    }
    faults
}

/// The census floor, as an assertion: this surface must still produce at least this much.
///
/// The shrinkage witness. A roster ([`assert_controls_present`]) pins the controls a test
/// author thought to name; this pins the ones they did not, and it is the only sweep here
/// that notices a surface losing HALF of itself while everything named survives.
///
/// Set the floor from a measured run, a little below what [`census`] reports — a layout
/// that legitimately drops a row should not go red, and a page that lost its toolbar
/// should.
///
/// ```ignore
/// let tree = my_app_frame(screen.size());
/// // measured 2026-09-19: 14 controls, 31 text nodes
/// kit::a11y::assert_at_least(&tree, kit::a11y::Census { controls: 12, texts: 26 }, "Text ▸ document");
/// ```
///
/// # Panics
/// When either population is below its floor, and when `floor` asks for nothing.
pub fn assert_at_least(tree: &TreeUpdate, floor: Census, where_: &str) {
    let faults = census_shortfalls(tree, floor);
    assert!(
        faults.is_empty(),
        "{where_}: this surface has shrunk below the floor it declared — a sweep over what \
         REMAINS cannot notice what left, which is how an app loses its toolbar with every \
         gate green; either the surface regressed or the floor is stale, and only one of \
         those is fixed by editing this number: {faults:#?}"
    );
}

/// Every accessible name an operable control in this frame carries, in tree order.
///
/// What a roster failure quotes back, and what a consumer prints once to WRITE a roster.
#[must_use]
pub fn control_names(tree: &TreeUpdate) -> Vec<String> {
    tree.nodes
        .iter()
        .map(|(_, node)| node)
        .filter(|node| is_interactive(node) && !node.is_hidden())
        .filter_map(|node| node.label().map(|label| label.trim().to_owned()))
        .filter(|label| !label.is_empty())
        .collect()
}

/// Every name in `roster` that NO operable control in this frame carries.
///
/// The match is the exact trimmed label, the same rule [`gating_faults`] names its parent
/// and children by — `"Save"` is not satisfied by a `"Save As…"` beside it, because a
/// roster that accepted a prefix would pass a surface whose Save button was deleted and
/// whose Save As survived.
///
/// Hidden controls do not count as present: a person cannot press what is not drawn, and a
/// sweep that accepted a hidden node would pass a toolbar collapsed to nothing.
///
/// # Panics
/// When `roster` is empty. A roster of nothing is satisfied by every frame including the
/// empty one — the vacuous pass this section exists to remove, arriving through the front
/// door.
#[must_use]
pub fn missing_controls(tree: &TreeUpdate, roster: &[&str]) -> Vec<String> {
    assert!(
        !roster.is_empty(),
        "an empty roster is satisfied by every frame, the empty one included — name the \
         controls this surface must still offer, or do not call this"
    );
    let present = control_names(tree);
    roster
        .iter()
        .filter(|wanted| !present.iter().any(|name| name == *wanted))
        .map(|wanted| format!("no operable control is named {wanted:?}"))
        .collect()
}

/// The roster sweep, as an assertion: these controls must still be on this surface, by name.
///
/// This is the witness the deleted button never had. Every sweep above this line asks a
/// question ABOUT the controls in a frame; this one asks whether they are in it. A test
/// that calls a method directly proves the method works and says nothing about whether
/// anything still calls it — which is how a notepad loses open, save, find and close with
/// `cargo test` green.
///
/// Name them as the app's own `a11y_*` call does, and prefer the words a person reads:
/// a roster written from the accessible names is a roster that also fails when the control
/// stops declaring itself, which is the other half of the same defect.
///
/// ```ignore
/// let tree = kit::a11y::tree_of(|ui| notepad(ui));
/// kit::a11y::assert_controls_present(&tree, &["Open", "Save", "Find", "Close"], "Text ▸ toolbar");
/// ```
///
/// # Panics
/// When any name in `roster` is not on an operable, visible control in `tree`, and when
/// `roster` is empty.
pub fn assert_controls_present(tree: &TreeUpdate, roster: &[&str], where_: &str) {
    let missing = missing_controls(tree, roster);
    assert!(
        missing.is_empty(),
        "{where_}: a control this surface promises is not on it — a sweep over what remains \
         passes a screen whose buttons were deleted, so the roster is the only thing that \
         notices; present instead: {:#?}; missing: {missing:#?}",
        control_names(tree)
    );
}

/// Every needle in `roster` that no text in this frame SHOWS.
///
/// Matching is substring, over [`text_of`] — a heading arrives whole, but a value reads
/// `"Ryzen 9 5900XT"` and the thing worth pinning is `"Ryzen"`. Controls count: a button's
/// caption is text a person reads, the same rule [`text_fits_screen_faults`] follows.
///
/// **What this cannot see unless the app declares it: anything PAINTED rather than built.**
/// That limit is this module's own, stated at the top — chrome is declared, scene is
/// painted — and it bites harder here than anywhere else, because a roster over a painted
/// surface fails on words that are plainly on the screen. The fix is the declaring path
/// ([`Token::paint_declared`](crate::design::typography::Token::paint_declared)), not a looser
/// predicate here.
///
/// # Panics
/// When `roster` is empty, for the reason [`missing_controls`] gives.
#[must_use]
pub fn missing_text(tree: &TreeUpdate, roster: &[&str]) -> Vec<String> {
    assert!(
        !roster.is_empty(),
        "an empty roster is satisfied by every frame, the empty one included — name the \
         words this surface must still show, or do not call this"
    );
    let shown: Vec<&str> = tree
        .nodes
        .iter()
        .map(|(_, node)| node)
        .filter(|node| !node.is_hidden() && is_text_bearing(node))
        .filter_map(text_of)
        .collect();
    roster
        .iter()
        .filter(|wanted| !shown.iter().any(|text| text.contains(*wanted)))
        .map(|wanted| format!("no text in this frame contains {wanted:?}"))
        .collect()
}

/// The text roster, as an assertion: these words must still reach this surface.
///
/// [`assert_controls_present`]' sibling, for the half of a screen that has nothing to press.
/// Melody's deletion left a window that lays out and never paints a song; a roster naming
/// the first bar's label is what would have said so.
///
/// # Panics
/// When any needle in `roster` is absent, and when `roster` is empty.
pub fn assert_text_present(tree: &TreeUpdate, roster: &[&str], where_: &str) {
    let missing = missing_text(tree, roster);
    assert!(
        missing.is_empty(),
        "{where_}: a word this surface promises is not on it — either the thing that drew it \
         is gone, or it is painted rather than declared and no tree-based sweep can see it; \
         missing: {missing:#?}"
    );
}

/// One frame of `contents` with accessibility switched on, as the tree it produced.
///
/// Two frames, deliberately: egui builds the accessibility tree from the LAST frame's
/// widgets, so a single frame reports an empty tree and the sweep passes vacuously — the
/// failure mode this helper exists to remove.
///
/// # Panics
/// If egui produced no accessibility tree at all, which means the feature is compiled out
/// and every sweep built on it would silently pass.
#[must_use]
pub fn tree_of(mut contents: impl FnMut(&mut egui::Ui)) -> TreeUpdate {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    // Kit controls lay their text out in the kit's own families; a bare context has none of
    // them bound and the first control panics inside epaint rather than reporting a name.
    crate::design::typography::install_fonts(&ctx);
    let input = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1200.0, 900.0),
        )),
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

#[cfg(test)]
#[path = "tests.rs"]
mod a11y_tests;

#[cfg(test)]
#[path = "modal_tests.rs"]
mod a11y_modal_tests;
