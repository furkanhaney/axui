//! What of `level` is drawn with egui, for apps written to egui itself.
use super::*;
use crate::design::icons::draw_icon;
use crate::design::icons::Icon;
use crate::design::palette;
use crate::design::typography::Token;
use egui::{Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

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

pub(super) fn fixed_width(p: &egui::Painter, level: &Level<'_>) -> f32 {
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
pub(super) fn steps_bar(p: &egui::Painter, r: Rect, done: u32, total: u32) {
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
