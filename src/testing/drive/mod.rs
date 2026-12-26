//! Driving a real screen headlessly: the frames, the tree, and the screens the family ships.
//!
//! Every app on the kit wrote the same four helpers in its own `app_tests.rs`: run the
//! surface for two frames (egui builds the accessibility tree from the PREVIOUS frame's
//! widgets, so one frame reports an empty tree and a sweep over it passes vacuously),
//! hand back that tree, list the named controls with their rects, and name the desk and
//! phone sizes the screenshot harness ships. Text, Sudoku, World and Settings each carry a
//! copy, each spelled in egui's own vocabulary. This module is the one copy, so an app's
//! test names a screen and an app, never a `RawInput`.
//!
//! ```ignore
//! let tree = axui::testing::drive::tree(Screen::DESK, |ctx| app.ui(ctx));
//! axui::testing::accessibility::assert_every_control_named(&tree, "Text · desk");
//! axui::testing::drive::assert_no_overlap(&tree, "Text · desk");
//! ```
//!
//! First step on the road where an app stops naming egui at all: the test harness was the
//! largest door (over four hundred egui uses across the small apps, more than their UI
//! code), and the one that needed no new abstraction to close. Feature-gated on `accesskit`
//! with `a11y`, whose predicates it reads.

use crate::surface::Rect;
use accesskit::TreeUpdate;
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

/// The accessibility tree a frame produced, under the kit's name: an app's test names
/// `drive::Tree`, not `accesskit::TreeUpdate`.
pub type Tree = TreeUpdate;

/// A window size the family ships. The two constants are the screenshot harness's own
/// sizes, so a headless tree and a `RASAT_SIZE` shot answer the same question.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub width: f32,
    pub height: f32,
}

impl Screen {
    /// The desk shot: 1280×900.
    pub const DESK: Self = Self {
        width: 1280.0,
        height: 900.0,
    };
    /// The phone shot: 420×760, the width the family ships as a page in one Android APK.
    pub const PHONE: Self = Self {
        width: 420.0,
        height: 760.0,
    };

    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    /// The screen as the rect the `a11y` fits-screen sweeps take.
    pub fn rect(self) -> Rect {
        Rect {
            x: 0.0,
            y: 0.0,
            width: self.width,
            height: self.height,
        }
    }
}

/// Named, interactive nodes in `tree`, as `(label, rect)` — the controls a person, or a
/// label-driven test, can actually find and act on. Containers and static text are not
/// controls, so they never "overlap" in any sense that matters.
pub fn named_controls(tree: &TreeUpdate) -> Vec<(String, Rect)> {
    tree.nodes
        .iter()
        .filter(|(_, node)| {
            crate::testing::accessibility::is_interactive(node)
                && crate::testing::accessibility::is_named(node)
        })
        .filter_map(|(_, node)| {
            let b = node.bounds()?;
            let name = node.label().unwrap_or_default().to_owned();
            Some((
                name,
                Rect {
                    x: b.x0 as f32,
                    y: b.y0 as f32,
                    width: (b.x1 - b.x0) as f32,
                    height: (b.y1 - b.y0) as f32,
                },
            ))
        })
        .collect()
}

/// Every pair of named controls whose rects share area. Regression shape from Text's
/// phone-width band, which painted the search field over the replace toggle whenever
/// the band's fixed-width content outgrew the window.
pub fn overlap_faults(tree: &TreeUpdate) -> Vec<String> {
    let controls = named_controls(tree);
    let mut faults = Vec::new();
    for i in 0..controls.len() {
        for j in (i + 1)..controls.len() {
            let (a, ra) = &controls[i];
            let (b, rb) = &controls[j];
            let across = ra.right().min(rb.right()) - ra.x.max(rb.x);
            let down = ra.bottom().min(rb.bottom()) - ra.y.max(rb.y);
            if across > 0.0 && down > 0.0 {
                faults.push(format!("{a:?} {ra:?} overlaps {b:?} {rb:?}"));
            }
        }
    }
    faults
}

/// Panics, naming `where_` and every overlapping pair.
pub fn assert_no_overlap(tree: &TreeUpdate, where_: &str) {
    let faults = overlap_faults(tree);
    assert!(
        faults.is_empty(),
        "{where_}: named controls overlap:\n  {}",
        faults.join("\n  ")
    );
}

/// The non-empty marker a keyboard walk reports in place of an unfocused node's name.
/// `a11y::assert_wcag_2_1_2` rejects any exit whose `from`/`to` is empty (trimmed) as a
/// malformed roster entry, so the walk over a page's very first press (nothing focused yet)
/// and its very last (Tab clears focus entirely) must both carry a real string, never `""`.
/// Settings' own `key_walk` used this exact marker before `walk_frames` carried its shape
/// into the kit; a plain empty string here turned every page's first and last transition into
/// a hard failure (found 2026-09-21, `settings/docs/settings.md`).
pub const NOTHING_FOCUSED: &str = "(nothing focused)";

#[cfg(all(test, feature = "egui"))]
#[path = "tests.rs"]
mod drive_tests;
