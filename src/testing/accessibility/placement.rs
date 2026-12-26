//! Where things are on the screen: their size, their order, and what covers
//! them or cuts them off.
use super::*;
use crate::surface::{Point, Rect};

fn at(x: f32, y: f32) -> Point {
    Point { x, y }
}
/// How far apart two points are, squared.
fn apart(a: Point, b: Point) -> f32 {
    (a.x - b.x).powi(2) + (a.y - b.y).powi(2)
}
/// The rectangle from its top left corner to its bottom right one. Turned
/// around, it has less than no size, and so covers nothing.
fn corners(from: Point, to: Point) -> Rect {
    Rect {
        x: from.x,
        y: from.y,
        width: to.x - from.x,
        height: to.y - from.y,
    }
}
/// What two rectangles share: of less than no size if they are apart.
fn shared(a: Rect, b: Rect) -> Rect {
    corners(
        at(a.x.max(b.x), a.y.max(b.y)),
        at(a.right().min(b.right()), a.bottom().min(b.bottom())),
    )
}

#[derive(Clone, Copy)]
pub(super) struct RenderedTarget<'a> {
    pub(super) expected: &'a ExpectedTarget<'a>,
    pub(super) rect: Rect,
}

pub(super) fn circle_intersects_rect(center: Point, radius: f32, rect: Rect) -> bool {
    let closest = at(
        center.x.clamp(rect.x, rect.right()),
        center.y.clamp(rect.y, rect.bottom()),
    );
    apart(center, closest) <= radius * radius
}

pub(super) fn circles_intersect(a: Point, b: Point, diameter: f32) -> bool {
    apart(a, b) <= diameter * diameter
}

pub(super) fn target_is_minimum(rect: Rect) -> bool {
    rect.width >= TARGET_SIZE_MINIMUM && rect.height >= TARGET_SIZE_MINIMUM
}

/// Exact rendered-state faults against WCAG 2.2 SC 2.5.8 Target Size (Minimum).
///
/// AccessKit bounds are the actual bounds of the frame, not a nominal constructor size. Every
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
    let visible: Vec<(accesskit::NodeId, &Node)> = tree
        .nodes
        .iter()
        .filter(|(_, node)| !node.is_hidden())
        .map(|(id, node)| (*id, node))
        .collect();
    let controls: Vec<(accesskit::NodeId, &Node)> = visible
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

        let matches: Vec<(accesskit::NodeId, &Node)> = controls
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
                target.rect.width, target.rect.height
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
                                candidate.rect.width, candidate.rect.height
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

/// Resolve and validate the focused node shared by the two focus criteria.
pub(super) fn focused_node<'a>(
    tree: &'a TreeUpdate,
    expected: ExpectedFocus<'_>,
) -> Result<&'a Node, String> {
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
    if rect_of(node).is_none_or(|rect| rect.width <= FIT_SLACK || rect.height <= FIT_SLACK) {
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

/// Whether `rect` retains a meaningful visible fragment after `obscurers` are painted over it.
///
/// A single overlap is not enough: WCAG's minimum permits a partially covered component, while
/// several author-created rectangles can together hide it completely. Subtract each overlap
/// into the remaining rectangles, then ask whether any visible fragment remains. Half-point
/// slivers are rounding noise, consistent with [`FIT_SLACK`].
pub(super) fn remains_visible_after(rect: Rect, obscurers: &[Rect]) -> bool {
    let mut remaining = vec![rect];
    for obscurer in obscurers {
        let mut next = Vec::new();
        for fragment in remaining {
            let covered = shared(fragment, *obscurer);
            if !overlaps_meaningfully(covered) {
                next.push(fragment);
                continue;
            }
            let push = |candidate: Rect, out: &mut Vec<Rect>| {
                if candidate.width > FIT_SLACK && candidate.height > FIT_SLACK {
                    out.push(candidate);
                }
            };
            push(
                corners(at(fragment.x, fragment.y), at(fragment.right(), covered.y)),
                &mut next,
            );
            push(
                corners(
                    at(fragment.x, covered.bottom()),
                    at(fragment.right(), fragment.bottom()),
                ),
                &mut next,
            );
            push(
                corners(at(fragment.x, covered.y), at(covered.x, covered.bottom())),
                &mut next,
            );
            push(
                corners(
                    at(covered.right(), covered.y),
                    at(fragment.right(), covered.bottom()),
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
    let node = match focused_node(tree, expected) {
        Ok(node) => node,
        Err(fault) => return vec![fault],
    };
    let focus_rect = rect_of(node).expect("focused_node checked bounds");
    if !overlaps_meaningfully(shared(focus_rect, screen)) {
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

/// Where a node says it is.
#[must_use]
pub(super) fn rect_of(node: &Node) -> Option<Rect> {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "accesskit bounds are this frame's screen points, well inside f32 range"
    )]
    node.bounds()
        .map(|b| corners(at(b.x0 as f32, b.y0 as f32), at(b.x1 as f32, b.y1 as f32)))
}

pub(super) fn edge_spills(rect: Rect, screen: Rect) -> Vec<(&'static str, f32)> {
    [
        ("left", screen.x - rect.x),
        ("top", screen.y - rect.y),
        ("right", rect.right() - screen.right()),
        ("bottom", rect.bottom() - screen.bottom()),
    ]
    .into_iter()
    .filter(|(_, over)| *over > FIT_SLACK)
    .collect()
}

pub(super) fn overlaps_meaningfully(shared: Rect) -> bool {
    shared.width > FIT_SLACK && shared.height > FIT_SLACK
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
    let mut placed: Vec<(String, Rect)> = Vec::new();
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
            let shared = shared(rect, *other_rect);
            if overlaps_meaningfully(shared) {
                faults.push(format!(
                    "{name:?} at {rect:?} overlaps {other:?} at {other_rect:?} over {:.1}x{:.1}pt",
                    shared.width, shared.height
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
/// let screen = Rect { width: 420.0, height: 760.0, ..Rect::default() };
/// let tree = my_app_frame(screen);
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

/// The text sweep, as an assertion — the sibling of [`assert_fits_screen`], for the half of
/// a screen that sweep does not walk. `where_` names the surface and the size.
///
/// ```ignore
/// let screen = Rect { width: 420.0, height: 760.0, ..Rect::default() };
/// let tree = my_app_frame(screen);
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
         clip, it widens the layout that holds it; faults: {faults:#?}"
    );
}
