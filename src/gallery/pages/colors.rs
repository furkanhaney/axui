use egui::{Color32, Sense, Stroke, Ui, Vec2};

use crate::design::icons::Icon;
use crate::design::palette;
use crate::design::typography::Token;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "colors",
    title: "Colors",
    group: Group::Foundations,
    icon: Icon::Paint,
    summary: "Every color comes from the active palette, never a literal. Read \
              `palette::current()` each frame: Dark, Light and Deep swap the whole set, \
              and the accent follows the person's choice.",
    api: &[
        "design::palette::current",
        "design::palette::accent",
        "design::palette::Palette",
        "components::theme_thumbnail::paint",
        "components::theme_thumbnail::ASPECT",
    ],
    accessibility: &[
        "Text roles (fg, fg_dim, fg_faint) keep WCAG contrast against bg, panel and well \
         in every theme; palette tests hold the ratios.",
        "Never carry meaning in color alone: danger and ok pair with words or icons.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "surfaces",
            title: "Surfaces and text",
            about: "Backgrounds from back to front, and the three text strengths.",
            run: surfaces,
        },
        Example {
            id: "signals",
            title: "Accent and signals",
            about: "The accent marks selection and the primary action; the rest carry status.",
            run: signals,
        },
        Example {
            id: "thumbnails",
            title: "Theme thumbnails",
            about: "A whole palette as a tiny window, for a theme picker: any palette, \
                    not only the one in use.",
            run: thumbnails,
        },
    ],
    source: include_str!("colors.rs"),
};

// example: surfaces
fn surfaces(ui: &mut Ui, _state: &mut State) {
    let pal = palette::current();
    ui.horizontal_wrapped(|ui| {
        for (name, color) in [
            ("bg", pal.bg),
            ("panel", pal.panel),
            ("well", pal.well),
            ("edge", pal.edge),
            ("fg", pal.fg),
            ("fg_dim", pal.fg_dim),
            ("fg_faint", pal.fg_faint),
        ] {
            swatch(ui, name, color);
        }
    });
}
// end

// example: thumbnails
fn thumbnails(ui: &mut Ui, _state: &mut State) {
    ui.horizontal(|ui| {
        for theme in [0, 9] {
            let size = Vec2::new(160.0, 160.0 * crate::components::theme_thumbnail::ASPECT);
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            crate::components::theme_thumbnail::paint(ui.painter(), rect, palette::palette(theme));
        }
    });
}
// end

// example: signals
fn signals(ui: &mut Ui, _state: &mut State) {
    let pal = palette::current();
    ui.horizontal_wrapped(|ui| {
        for (name, color) in [
            ("accent", pal.accent),
            ("accent_soft", pal.accent_soft),
            ("ok", pal.ok),
            ("warn", pal.warn),
            ("danger", pal.danger),
            ("star", pal.star),
        ] {
            swatch(ui, name, color);
        }
    });
}
// end

/// A labelled color chip (page furniture, not an Axui component).
fn swatch(ui: &mut Ui, name: &str, color: Color32) {
    let pal = palette::current();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(112.0, 72.0), Sense::hover());
    let chip = rect.with_max_y(rect.top() + 44.0);
    ui.painter().rect_filled(chip, 8.0, color);
    ui.painter().rect_stroke(
        chip,
        8.0,
        Stroke::new(1.0, pal.edge),
        egui::StrokeKind::Inside,
    );
    Token::Metadata.paint(
        ui.painter(),
        egui::pos2(rect.left() + 2.0, chip.bottom() + 6.0),
        egui::Align2::LEFT_TOP,
        name,
        pal.fg_dim,
    );
}
