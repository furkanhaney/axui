use egui::Ui;

use crate::design::icons::Icon;
use crate::design::palette;
use crate::design::typography::{Token, ALL_TOKENS};
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "typography",
    title: "Typography",
    group: Group::Foundations,
    icon: Icon::TypeT,
    summary: "Text is set by role, not by size: pick the Token that says what the text \
              IS. There are exactly four sizes; roles differ by weight, tracking, case \
              and color.",
    api: &[
        "design::typography::Token",
        "design::typography::ALL_TOKENS",
        "design::typography::SIZES",
    ],
    accessibility: &[
        "Sizes are logical points: they scale with the person's zoom and the OS.",
        "Overline and Caption are for labels, never for sentences someone must read.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "roles",
            title: "Every role",
            about: "Each token with its name, size and weight, set in itself.",
            run: roles,
        },
        Example {
            id: "rich",
            title: "In a label",
            about: "Token::rich gives egui a RichText in the role's font and color.",
            run: rich,
        },
    ],
    source: include_str!("typography.rs"),
};

// example: roles
fn roles(ui: &mut Ui, _state: &mut State) {
    let pal = palette::current();
    for token in ALL_TOKENS {
        let spec = token.spec();
        ui.horizontal(|ui| {
            ui.add_sized(
                [140.0, 20.0],
                egui::Label::new(Token::Mono.rich(spec.name, pal)),
            );
            ui.add_sized(
                [56.0, 20.0],
                egui::Label::new(Token::Caption.rich(format!("{} pt", spec.size), pal)),
            );
            ui.label(token.rich("Sphinx of black quartz", pal));
        });
    }
}
// end

// example: rich
fn rich(ui: &mut Ui, _state: &mut State) {
    let pal = palette::current();
    ui.label(Token::CardTitle.rich("Weekly report", pal));
    ui.label(Token::Body.rich("Twelve apps built, none failing.", pal));
    ui.label(Token::Caption.rich("Updated a minute ago", pal));
}
// end
