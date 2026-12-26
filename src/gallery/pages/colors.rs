use crate::app::hosted::Ui;
use crate::components::theme_thumbnail::ASPECT;
use crate::design::icons::Icon;
use crate::design::theme::Theme;
use crate::design::typography::Token;
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};
use crate::surface::{Ink, Role};

pub(super) const PAGE: Page = Page {
    id: "colors",
    title: "Colors",
    group: Group::Foundations,
    icon: Icon::Paint,
    summary: "A page never names a color: it names an ink, for what the color means. Every \
              theme answers with its own, and the accent follows the person's choice. \
              `Ink::at` makes one see-through.",
    api: &[
        "surface::Ink",
        "surface::Role",
        "Ui::themed",
        "Ui::theme_thumbnail",
        "Context::set_theme",
        "Context::set_palette",
        "design::theme::Theme",
        "components::theme_thumbnail::ASPECT",
    ],
    egui: &[
        "design::palette::current",
        "design::palette::accent",
        "design::palette::Palette",
        "components::theme_thumbnail::paint",
    ],
    accessibility: &[
        "The text inks (`STRONG`, `DIM`, `FAINT`) keep WCAG contrast against `PAGE`, `PANEL` \
         and `WELL` in every theme; palette tests hold the ratios.",
        "Never carry meaning in color alone: `DANGER` and `GOOD` pair with words or icons.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "surfaces",
            title: "Grounds and text",
            about: "Grounds from back to front, and the three strengths of text.",
            run: Part(surfaces),
        },
        Example {
            id: "signals",
            title: "Accent and signals",
            about: "The accent marks what is chosen and the main action; the rest carry status.",
            run: Part(signals),
        },
        Example {
            id: "data",
            title: "Data",
            about: "`Role::Series` counts through colors that stay apart for color-blind \
                    readers; `Role::Own` is for a color that is itself the subject.",
            run: Part(data),
        },
        Example {
            id: "thumbnails",
            title: "Another theme",
            about: "A theme as a tiny window, for a picker, and a part of the page drawn in it.",
            run: Part(thumbnails),
        },
    ],
    source: include_str!("colors.rs"),
};

// example: surfaces
fn surfaces(ui: &mut Ui<'_>, _state: &mut State) {
    ui.wrapped(12.0, |ui| {
        for (name, ink) in [
            ("PAGE", Ink::PAGE),
            ("PANEL", Ink::PANEL),
            ("WELL", Ink::WELL),
            ("EDGE", Ink::EDGE),
            ("STRONG", Ink::STRONG),
            ("DIM", Ink::DIM),
            ("FAINT", Ink::FAINT),
        ] {
            swatch(ui, name, ink);
        }
    });
}
// end

// example: signals
fn signals(ui: &mut Ui<'_>, _state: &mut State) {
    ui.wrapped(12.0, |ui| {
        for (name, ink) in [
            ("ACCENT", Ink::ACCENT),
            ("ACCENT_SOFT", Ink::ACCENT_SOFT),
            ("GOOD", Ink::GOOD),
            ("WARN", Ink::WARN),
            ("DANGER", Ink::DANGER),
            ("GOLD", Ink::GOLD),
        ] {
            swatch(ui, name, ink);
        }
    });
}
// end

// example: data
fn data(ui: &mut Ui<'_>, _state: &mut State) {
    ui.wrapped(12.0, |ui| {
        for place in 0..8 {
            swatch(
                ui,
                &format!("Series({place})"),
                Ink::of(Role::Series(place)),
            );
        }
        swatch(ui, "Own", Ink::of(Role::Own(181, 101, 29)));
    });
}
// end

// example: thumbnails
fn thumbnails(ui: &mut Ui<'_>, _state: &mut State) {
    ui.row(|ui| {
        for theme in [Theme::DARK, Theme::LIGHT] {
            let room = ui.claim(160.0, 160.0 * ASPECT);
            ui.theme_thumbnail(room, theme);
        }
    });
    ui.themed(Theme::LIGHT.id(), |ui| {
        ui.card(|ui| ui.text(Token::Body, "This card is always light."));
    });
}
// end

/// A named color: the page's own, not a part of Axui.
fn swatch(ui: &mut Ui<'_>, name: &str, ink: Ink) {
    ui.region(112.0, 66.0, |ui| {
        ui.figure(112.0, 44.0, name, |canvas, room| {
            canvas.fill(room, 8.0, ink);
            canvas.outline(room, 8.0, 1.0, Ink::EDGE);
        });
        ui.text(Token::Metadata, name);
    });
}
