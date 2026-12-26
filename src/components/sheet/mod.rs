//! The sheet: the one way a kit app puts something modal over its page.
//!
//! Owner, 2026-09-09, on the phone, with a song's information over the
//! picture and no way out of it but a force quit: "every panel and modal
//! MUST HAVE A CLOSE BUTTON … it is also not scrollable … nothing on Rasat
//! is scrollable until I ask, half stuck, half clipped, with no actions or
//! buttons in sight." A rule from three months earlier, said again. So it
//! lives here, where an app cannot skip it: a sheet has a title bar with a
//! Close button, closes on Esc and on a tap outside, its body scrolls, and
//! it is never taller than the page. An app writes the body; the rest is
//! the kit's.
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

/// The title bar's height, and the close button's square.
pub const HEADER_H: f32 = 44.0;

/// What the sheet reported this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SheetResponse {
    /// The person closed it: the button, Esc, or a tap outside. `open` has
    /// already been set false.
    pub closed: bool,
    /// Which exit it was: "close", "esc" or "outside" — what a log names
    /// when a sheet closes under a finger that meant something else.
    pub how: Option<&'static str>,
}

#[cfg(all(test, feature = "egui"))]
#[path = "tests.rs"]
mod tests;

#[cfg(all(test, feature = "egui"))]
mod visibility_tests {
    #[test]
    fn dismissal_frame_is_owned_but_next_frame_is_clear() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut open = true;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            assert!(!super::shown_this_frame(ctx));
            super::show(ctx, "visibility-test", "Sheet", &mut open, |ui| {
                ui.label("body");
            });
            assert!(super::shown_this_frame(ctx));
        });
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..egui::RawInput::default()
        };
        let _ = ctx.run(input, |ctx| {
            super::show(ctx, "visibility-test", "Sheet", &mut open, |_| {});
            assert!(!open);
            assert!(super::shown_this_frame(ctx));
        });
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            super::show(ctx, "visibility-test", "Sheet", &mut open, |_| {});
            assert!(!super::shown_this_frame(ctx));
        });
    }

    #[test]
    fn ctrl_slash_opens_the_shortcuts_guide() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut open = false;
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Slash,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            }],
            ..egui::RawInput::default()
        };
        let _ = ctx.run(input, |ctx| {
            super::shortcuts(ctx, "shortcuts-guide", &mut open, |ui| {
                ui.label("body");
            });
        });
        assert!(open);
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            super::shortcuts(ctx, "shortcuts-guide", &mut open, |_| {});
        });
        assert!(!open);
    }
}
