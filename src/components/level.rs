//! The level badge: "LEVEL n" and how far that level has come, in one capsule. The word, a
//! hairline, then `done` of `total` steps as a segmented bar and in numbers. A game whose
//! levels can be revisited puts arrows to the level before and after either side of the
//! number (‹ 3 ›); one whose level only climbs leaves them out.
//!
//! The steps are cells while they can be told apart and a plain bar once they cannot, so a
//! level of eight steps and one of eighty share the same capsule.

use egui::{Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

use crate::design::icons::{draw_icon, Icon};
use crate::design::palette;
use crate::design::typography::Token;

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

/// What painting a capsule hands back.
pub struct LevelResponse {
    /// The whole capsule, hover only: give it a tooltip of your own.
    pub response: egui::Response,
    /// -1 when the arrow to the level before was clicked, +1 for the one after.
    pub step: Option<i32>,
}

/// The capsule at the left of the available width, `HEIGHT` tall.
pub fn capsule(ui: &mut egui::Ui, level: &Level<'_>) -> LevelResponse {
    let (row, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), HEIGHT), Sense::hover());
    capsule_in(ui, row, level)
}

/// The width the capsule takes with its bar at full length.
#[must_use]
pub fn width(ui: &egui::Ui, level: &Level<'_>) -> f32 {
    fixed_width(ui.painter(), level) + BAR_MAX
}

fn fixed_width(p: &egui::Painter, level: &Level<'_>) -> f32 {
    let pal = palette::current();
    let label = Token::Overline.layout_no_wrap(p, level.label.to_owned(), pal.fg_dim);
    let number = Token::SectionTitle.layout_no_wrap(p, level.level.to_string(), pal.fg);
    let count = Token::Body.layout_no_wrap(p, count_text(level), pal.fg_dim);
    let arrows = if level.steps.is_some() {
        2.0 * (ARROW + ARROW_GAP)
    } else {
        0.0
    };
    PAD + label.size().x
        + 7.0
        + arrows
        + number.size().x
        + PAD
        + 1.0
        + PAD
        + 10.0
        + count.size().x
        + PAD
}

pub(crate) fn count_text(level: &Level<'_>) -> String {
    format!("{}/{}", level.done, level.total)
}

/// The capsule at the left of `rect`, vertically centred in it: the bar takes what width is
/// left, up to its full length, and never less than its least.
pub fn capsule_in(ui: &mut egui::Ui, rect: Rect, level: &Level<'_>) -> LevelResponse {
    let pal = palette::current();
    let id = ui.id().with(("axui.level", level.label));
    let fixed = fixed_width(ui.painter(), level);
    let bar_w = (rect.width() - fixed).clamp(BAR_MIN, BAR_MAX);
    let capsule = Rect::from_min_size(
        Pos2::new(rect.left(), rect.center().y - HEIGHT / 2.0),
        Vec2::new(fixed + bar_w, HEIGHT),
    );
    let response = ui.interact(capsule, id, Sense::hover());
    let name = level.accessible_name.to_owned();
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::ProgressIndicator, true, &name)
    });
    crate::components::told::a11y_progress(
        &response,
        f64::from(level.done),
        f64::from(level.total),
    );

    let y = capsule.center().y;
    let round = HEIGHT / 2.0;
    {
        let p = ui.painter();
        p.rect_filled(capsule, round, pal.panel);
        p.rect_stroke(
            capsule,
            round,
            Stroke::new(1.0, pal.edge),
            StrokeKind::Inside,
        );
    }
    let p = ui.painter().clone();
    let mut x = capsule.left() + PAD;
    let label = Token::Overline.layout_no_wrap(&p, level.label.to_owned(), pal.fg_dim);
    let w = label.size().x;
    p.galley(Pos2::new(x, y - label.size().y / 2.0), label, pal.fg_dim);
    x += w + 7.0;

    let number = Token::SectionTitle.layout_no_wrap(&p, level.level.to_string(), pal.fg);
    let mut step = None;
    let mut arrow = |ui: &mut egui::Ui, x: f32, s: Step<'_>, icon: Icon, dir: i32| {
        let r = Rect::from_center_size(Pos2::new(x + ARROW / 2.0, y), Vec2::splat(ARROW));
        let sense = if s.open {
            Sense::click()
        } else {
            Sense::hover()
        };
        let resp = ui.interact(r, id.with(dir), sense);
        let label = s.label.to_owned();
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, s.open, &label));
        let hot = s.open && resp.hovered();
        if hot {
            p.circle_filled(r.center(), ARROW / 2.0, pal.edge);
        }
        let ink = if !s.open {
            pal.fg_faint.gamma_multiply(0.5)
        } else if hot {
            pal.fg
        } else {
            pal.fg_dim
        };
        draw_icon(
            &p,
            Rect::from_center_size(r.center(), Vec2::splat(14.0)),
            icon,
            ink,
        );
        if s.open && resp.clicked() {
            step = Some(dir);
        }
        crate::components::tooltip(resp, s.label);
    };
    if let Some([back, _]) = level.steps {
        arrow(ui, x, back, Icon::Back, -1);
        x += ARROW + ARROW_GAP;
    }
    let w = number.size().x;
    p.galley(Pos2::new(x, y - number.size().y / 2.0), number, pal.fg);
    x += w;
    if let Some([_, forward]) = level.steps {
        x += ARROW_GAP;
        arrow(ui, x, forward, Icon::Forward, 1);
        x += ARROW;
    }
    x += PAD;
    p.vline(x, (y - 8.0)..=(y + 8.0), Stroke::new(1.0, pal.edge));
    x += 1.0 + PAD;
    steps_bar(
        &p,
        Rect::from_min_size(
            Pos2::new(x, y - BAR_THICK / 2.0),
            Vec2::new(bar_w, BAR_THICK),
        ),
        level.done,
        level.total,
    );
    x += bar_w + 10.0;
    let count = Token::Body.layout_no_wrap(&p, count_text(level), pal.fg_dim);
    p.galley(Pos2::new(x, y - count.size().y / 2.0), count, pal.fg_dim);
    LevelResponse { response, step }
}

/// `done` of `total` as a bar of discrete steps, or a plain bar when the steps would be too
/// thin to tell apart.
fn steps_bar(p: &egui::Painter, r: Rect, done: u32, total: u32) {
    let pal = palette::current();
    let (on, off) = (pal.fg_dim, pal.edge);
    let total = total.max(1);
    let done = done.min(total);
    let n = total as f32;
    let gap = if r.width() / n > 5.0 { 2.0 } else { 1.0 };
    let seg = (r.width() - gap * (n - 1.0)) / n;
    if seg < 2.0 {
        p.rect_filled(r, r.height() / 2.0, off);
        if done > 0 {
            let w = r.width() * done as f32 / n;
            p.rect_filled(
                Rect::from_min_size(r.min, Vec2::new(w, r.height())),
                r.height() / 2.0,
                on,
            );
        }
        return;
    }
    for k in 0..total {
        let x = r.left() + k as f32 * (seg + gap);
        let cell = Rect::from_min_size(Pos2::new(x, r.top()), Vec2::new(seg, r.height()));
        p.rect_filled(cell, 2.0, if k < done { on } else { off });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
                    .layout_no_wrap(ui.painter(), text.to_owned(), egui::Color32::WHITE)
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
