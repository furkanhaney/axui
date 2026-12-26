//! The level badge: "LEVEL n" and how far that level has come, in one capsule. The word, a
//! hairline, then `done` of `total` steps as a segmented bar and in numbers. A game whose
//! levels can be revisited puts arrows to the level before and after either side of the
//! number (‹ 3 ›); one whose level only climbs leaves them out.
//!
//! The steps are cells while they can be told apart and a plain bar once they cannot, so a
//! level of eight steps and one of eighty share the same capsule.
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

/// The capsule's height.
pub const HEIGHT: f32 = 30.0;

/// The bar's width when there is room for it, and the least it is drawn at.
pub(crate) const BAR_MAX: f32 = 160.0;
pub(crate) const BAR_MIN: f32 = 48.0;
pub(crate) const BAR_THICK: f32 = 8.0;
/// Space inside the capsule's ends and either side of the hairline.
pub(crate) const PAD: f32 = 12.0;
/// An arrow's square, and the gap between it and the number.
pub(crate) const ARROW: f32 = 20.0;
pub(crate) const ARROW_GAP: f32 = 2.0;

/// One arrow beside the number: whether it can be used, and what it says (its tooltip and
/// accessible name), e.g. "Previous level", or why it is shut ("Finish this level first").
#[derive(Clone, Copy, Debug)]
pub struct Step<'a> {
    pub open: bool,
    pub label: &'a str,
}

/// What one capsule shows.
#[derive(Clone, Copy, Debug)]
pub struct Level<'a> {
    /// The word before the number, in the caller's language ("LEVEL", "SEVİYE").
    pub label: &'a str,
    pub level: u32,
    /// Steps done of this level's `total`.
    pub done: u32,
    pub total: u32,
    /// The capsule's accessible name, e.g. "Level 3, 5 of 24".
    pub accessible_name: &'a str,
    /// Arrows to the level before and after; `None` draws none.
    pub steps: Option<[Step<'a>; 2]>,
}

pub(crate) fn count_text(level: &Level<'_>) -> String {
    format!("{}/{}", level.done, level.total)
}

#[cfg(all(test, feature = "egui"))]
mod tests {
    use super::*;
    use crate::design::typography::Token;
    use egui::Color32;
    use egui::Pos2;
    use egui::Rect;

    fn run(level: &Level<'_>, pointer: Option<Pos2>, click: bool) -> (Rect, Option<i32>) {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut out = (Rect::NOTHING, None);
        for frame in 0..3 {
            let mut input = egui::RawInput::default();
            if let Some(pos) = pointer {
                input.events.push(egui::Event::PointerMoved(pos));
                if click && frame == 1 {
                    for pressed in [true, false] {
                        input.events.push(egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        });
                    }
                }
            }
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let r = capsule(ui, level);
                    out.0 = r.response.rect;
                    if r.step.is_some() {
                        out.1 = r.step;
                    }
                });
            });
        }
        out
    }

    fn measure(text: &str, token: Token) -> f32 {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut w = 0.0;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                w = token
                    .layout_no_wrap(ui.painter(), text.to_owned(), Color32::WHITE)
                    .size()
                    .x;
            });
        });
        w
    }

    fn level(steps: Option<[Step<'static>; 2]>) -> Level<'static> {
        Level {
            label: "LEVEL",
            level: 3,
            done: 5,
            total: 24,
            accessible_name: "Level 3, 5 of 24",
            steps,
        }
    }

    #[test]
    fn arrows_widen_the_capsule_and_its_bar_stays_at_full_length() {
        let (plain, _) = run(&level(None), None, false);
        let open = Step {
            open: true,
            label: "x",
        };
        let (with, _) = run(&level(Some([open, open])), None, false);
        assert_eq!(plain.height(), HEIGHT);
        assert!((with.width() - plain.width() - 2.0 * (ARROW + ARROW_GAP)).abs() < 0.5);
    }

    #[test]
    fn an_open_arrow_steps_and_a_shut_one_does_not() {
        let open = Step {
            open: true,
            label: "Previous level",
        };
        let shut = Step {
            open: false,
            label: "Finish this level first",
        };
        let spec = level(Some([open, shut]));
        let (rect, _) = run(&spec, None, false);
        // The capsule's word, then the back arrow; the forward one follows the number.
        let label_w = measure("LEVEL", Token::Overline);
        let back = Pos2::new(
            rect.left() + PAD + label_w + 7.0 + ARROW / 2.0,
            rect.center().y,
        );
        assert_eq!(run(&spec, Some(back), true).1, Some(-1));
        let number_w = measure("3", Token::SectionTitle);
        let forward = Pos2::new(
            back.x + ARROW / 2.0 + ARROW_GAP + number_w + ARROW_GAP + ARROW / 2.0,
            back.y,
        );
        assert_eq!(run(&spec, Some(forward), true).1, None);
    }
}
