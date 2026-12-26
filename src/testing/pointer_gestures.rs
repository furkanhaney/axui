//! WCAG 2.2 SC 2.5.1 pointer-gesture inventory.
//!
//! The criterion is narrower than "anything that drags". A drag whose route may
//! wander is not a path-based gesture: only a route, direction, speed, shape, or
//! multiple simultaneous pointers that the component interprets brings it into
//! SC 2.5.1. Dragging can still require a non-dragging alternative under SC
//! 2.5.7; this inventory deliberately does not pretend to settle that later,
//! separate criterion.
//!
//! Keep this list at the lowest owner of a shared pointer recognizer. A Kit
//! change that begins interpreting a pinch, a prescribed swipe/shape, or any
//! other multipoint/path gesture must add a [`PointerGesture::requires_single_point`]
//! entry and a headless interaction witness for the named alternative. A consumer
//! that composes ordinary Kit controls with its own canvas gesture owns that
//! gesture and records it in its own contract.

/// One shared pointer-input mechanism and its SC 2.5.1 disposition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PointerGesture {
    /// Stable Kit API or component name.
    pub component: &'static str,
    /// The implementation file that owns the pointer interpretation.
    pub source: &'static str,
    /// Why this mechanism is, or is not, subject to SC 2.5.1.
    pub disposition: PointerGestureDisposition,
}

/// The SC 2.5.1 disposition of a pointer mechanism.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PointerGestureDisposition {
    /// The Kit mechanism interprets a multipoint or prescribed-path gesture.
    ///
    /// The associated text names a pointer-only, non-path alternative that
    /// achieves the same functionality. An empty alternative is a contract
    /// failure, not an implicit exception.
    RequiresSinglePointAlternative {
        /// The concrete single-pointer, non-path operation.
        alternative: &'static str,
    },
    /// A free drag may wander; only its resulting displacement/end point is
    /// meaningful. It is not a path gesture (but may be in scope for SC 2.5.7).
    FreeDragging {
        /// The observable reason its route is not prescribed.
        reason: &'static str,
    },
    /// Kit offers direct point activation as well as its optional drag affordance.
    SinglePointActivation {
        /// The concrete click/tap operation.
        alternative: &'static str,
    },
    /// The underlying platform, rather than Kit, interprets the pointer action.
    UnderlyingPlatform {
        /// The platform-owned action.
        reason: &'static str,
    },
}

impl PointerGesture {
    /// Record a true SC 2.5.1 gesture and its required single-point alternative.
    #[must_use]
    pub const fn requires_single_point(
        component: &'static str,
        source: &'static str,
        alternative: &'static str,
    ) -> Self {
        Self {
            component,
            source,
            disposition: PointerGestureDisposition::RequiresSinglePointAlternative { alternative },
        }
    }

    const fn free_dragging(
        component: &'static str,
        source: &'static str,
        reason: &'static str,
    ) -> Self {
        Self {
            component,
            source,
            disposition: PointerGestureDisposition::FreeDragging { reason },
        }
    }

    const fn single_point_activation(
        component: &'static str,
        source: &'static str,
        alternative: &'static str,
    ) -> Self {
        Self {
            component,
            source,
            disposition: PointerGestureDisposition::SinglePointActivation { alternative },
        }
    }

    const fn underlying_platform(
        component: &'static str,
        source: &'static str,
        reason: &'static str,
    ) -> Self {
        Self {
            component,
            source,
            disposition: PointerGestureDisposition::UnderlyingPlatform { reason },
        }
    }
}

/// Current Kit-owned pointer mechanisms that could be mistaken for SC 2.5.1 gestures.
///
/// This is intentionally nonempty: deleting every pointer mechanism must not make a
/// universal assertion easier to pass. At this revision, none interprets multipoint input
/// or a prescribed pointer path, so no entry currently needs an SC 2.5.1 alternative.
pub const KIT_POINTER_GESTURE_INVENTORY: &[PointerGesture] = &[
    PointerGesture::single_point_activation(
        "controls::stepped_slider",
        "src/components/controls/mod.rs",
        "one click/tap on any track point selects its nearest named stop",
    ),
    PointerGesture::single_point_activation(
        "controls::slider",
        "src/components/controls/mod.rs",
        "one click/tap on the track directly selects its value",
    ),
    PointerGesture::free_dragging(
        "dnd::drag_source",
        "src/components/dnd.rs",
        "egui captures an ordinary grab; the source does not inspect a prescribed route",
    ),
    PointerGesture::free_dragging(
        "selection::Marquee",
        "src/components/selection/mod.rs",
        "only the press and current end point define the rectangle; the route between them is ignored",
    ),
    PointerGesture::free_dragging(
        "splitter::Splitter",
        "src/components/splitter/mod.rs",
        "the active-axis displacement is read from a captured free drag; perpendicular drift is ignored",
    ),
    PointerGesture::underlying_platform(
        "titlebar::show window drag",
        "src/components/titlebar/mod.rs",
        "Kit forwards StartDrag; moving the window is interpreted by the underlying platform",
    ),
];

/// Return exact SC 2.5.1 inventory faults without panicking.
///
/// A nonempty inventory is required: an empty universal sweep would only prove that
/// nobody listed a mechanism. Entries that do need this criterion must name a real,
/// pointer-only alternative; free drags and underlying-platform actions are classified
/// rather than silently counted as passes.
#[must_use]
pub fn pointer_gesture_faults(inventory: &[PointerGesture]) -> Vec<String> {
    let mut faults = Vec::new();
    if inventory.is_empty() {
        faults.push("empty WCAG 2.5.1 pointer-gesture inventory".to_owned());
    }
    for gesture in inventory {
        if gesture.component.trim().is_empty() {
            faults.push("pointer-gesture entry has a blank component".to_owned());
        }
        if gesture.source.trim().is_empty() {
            faults.push(format!("{} has no source anchor", gesture.component));
        }
        let alternative = match gesture.disposition {
            PointerGestureDisposition::RequiresSinglePointAlternative { alternative }
            | PointerGestureDisposition::SinglePointActivation { alternative } => Some(alternative),
            PointerGestureDisposition::FreeDragging { reason }
            | PointerGestureDisposition::UnderlyingPlatform { reason } => {
                if reason.trim().is_empty() {
                    faults.push(format!("{} has no scope explanation", gesture.component));
                }
                None
            }
        };
        if alternative.is_some_and(|alternative| alternative.trim().is_empty()) {
            faults.push(format!(
                "{} requires a named single-pointer, non-path alternative",
                gesture.component
            ));
        }
    }
    faults
}

/// Assert a non-vacuous SC 2.5.1 inventory and every required alternative.
pub fn assert_wcag_2_5_1(inventory: &[PointerGesture], surface: &str) {
    let faults = pointer_gesture_faults(inventory);
    assert!(
        faults.is_empty(),
        "{surface}: WCAG 2.5.1 pointer-gesture inventory faults: {faults:#?}"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_is_nonempty_and_anchors_every_shared_drag_site() {
        assert_wcag_2_5_1(KIT_POINTER_GESTURE_INVENTORY, "Kit pointer-input inventory");
        assert_eq!(KIT_POINTER_GESTURE_INVENTORY.len(), 6);

        let controls = include_str!("../components/controls/drawn.rs");
        assert!(
            controls.contains("Vec2::new(ui.available_width(), 54.0),\n        Sense::click_and_drag(),")
                && controls.contains("Vec2::new(ui.available_width(), BAND_CONTROL_H),\n        Sense::click_and_drag(),"),
            "the two shared sliders must retain their direct single-point interaction sites"
        );
        assert!(
            include_str!("../components/dnd.rs")
                .contains(".interact(response.rect, id, egui::Sense::click_and_drag())"),
            "a new drag-source implementation needs an inventory decision"
        );
        assert!(
            include_str!("../components/splitter/drawn.rs")
                .contains("ui.interact(hit_rect, id, Sense::drag())"),
            "a new splitter interaction needs an inventory decision"
        );
        assert!(
            include_str!("../components/titlebar/drawn.rs")
                .contains("egui::ViewportCommand::StartDrag"),
            "a new title-bar window-drag route needs an inventory decision"
        );
        assert!(
            include_str!("../components/selection/drawn.rs").contains("pub struct Marquee"),
            "the shared marquee helper must remain an explicit inventory entry"
        );
    }

    #[test]
    fn source_has_no_unclassified_multipoint_or_path_recognizer() {
        const KIT_INPUT_SOURCES: [&str; 5] = [
            include_str!("../components/controls/drawn.rs"),
            include_str!("../components/dnd.rs"),
            include_str!("../components/selection/drawn.rs"),
            include_str!("../components/splitter/drawn.rs"),
            include_str!("../components/titlebar/drawn.rs"),
        ];
        for source in KIT_INPUT_SOURCES {
            for recognizer in ["multi_touch", "zoom_delta", "rotation_delta", "pinch"] {
                assert!(
                    !source.contains(recognizer),
                    "{recognizer} introduces a multipoint/path recognizer: add an inventory entry and a single-point witness"
                );
            }
        }
    }

    #[test]
    fn a_real_path_or_multipoint_gesture_without_an_alternative_is_red() {
        let faults = pointer_gesture_faults(&[PointerGesture::requires_single_point(
            "test::pinch_zoom",
            "test.rs",
            "",
        )]);
        assert_eq!(faults.len(), 1, "{faults:#?}");
        assert!(faults[0].contains("test::pinch_zoom"), "{faults:#?}");
    }
}
