use egui::{Align2, Rect, Ui, Vec2};

use crate::components as kit;
use crate::design::icons::Icon;
use crate::design::palette;
use crate::design::typography::Token;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "cards",
    title: "Cards",
    group: Group::Layout,
    icon: Icon::Cube,
    summary: "Cards are the surfaces a dashboard is made of. `card` is the clickable glass \
              card: it lifts and rings on hover and you paint its contents. Pair it with \
              `card_grid` for a responsive 1 to 4 column layout, `choice_card` when the \
              user picks one path out of a few, `picture_card` when a drawing names each \
              choice better than an icon (a board size, a puzzle shape), and `one_level_card` when the page tracks \
              its nesting depth.",
    api: &[
        "components::card",
        "components::card_bg",
        "components::card_grid",
        "components::one_level_card",
        "components::choice_card",
        "components::picture_card",
        "components::panel::selectable_card",
        "components::thumb_tile",
        "components::dashboard_card_grid",
        "components::dashboard_stat_grid",
        "components::dashboard_create_card",
        "components::dashboard_create_card_with_height",
        "components::stat_value",
        "components::hover_t",
    ],
    accessibility: &[
        "`choice_card` and `dashboard_create_card` name themselves for screen readers; \
         a choice card also reports whether it is selected.",
        "`card` itself is a bare click target: give its response a name with \
         `a11y_label` when you paint your own contents.",
        "Hover lift is decoration only; nothing is revealed on hover that is not also \
         reachable from the keyboard.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "clickable",
            title: "A clickable card",
            about: "`card` allocates the size, animates hover, and hands back `t` so your \
                    own painting can follow the same ease.",
            run: clickable,
        },
        Example {
            id: "grid",
            title: "A responsive grid with a create cell",
            about: "`dashboard_card_grid` picks the column count and width; the last cell \
                    is the standard create card.",
            run: grid,
        },
        Example {
            id: "choices",
            title: "Choose one path",
            about: "Square choice cards behave like radio buttons: the caller keeps the \
                    selection.",
            run: choices,
        },
        Example {
            id: "pictures",
            title: "Choose by picture",
            about: "`picture_card` hands you a square and an ink; paint the choice there. \
                    The selected card's ink is the accent.",
            run: pictures,
        },
        Example {
            id: "stats",
            title: "Summary figures",
            about: "`dashboard_stat_grid` sizes denser cells; `stat_value` paints a figure \
                    over its label inside any rect.",
            run: stats,
        },
        Example {
            id: "frames",
            title: "Selectable and depth-limited cards",
            about: "`selectable_card` is a frame whose ring marks the current item; \
                    `one_level_card` draws a card under a page's PanelBudget.",
            run: frames,
        },
    ],
    source: include_str!("cards.rs"),
};

// example: clickable
fn clickable(ui: &mut Ui, state: &mut State) {
    let opened = state.count("opened", 0);
    let card = kit::card(ui, Vec2::new(280.0, kit::DASH_CARD_HEIGHT));
    let painter = ui.painter();
    let thumb = Rect::from_min_size(
        card.rect.min + Vec2::splat(16.0),
        Vec2::splat(kit::DASH_THUMB_SIDE),
    );
    kit::thumb_tile(painter, thumb, None, 'n', card.t);
    let x = thumb.right() + 14.0;
    Token::CardTitle.paint(
        painter,
        egui::pos2(x, card.rect.center().y - 10.0),
        Align2::LEFT_CENTER,
        "Night sky",
        palette::fg(),
    );
    Token::Metadata.paint(
        painter,
        egui::pos2(x, card.rect.center().y + 10.0),
        Align2::LEFT_CENTER,
        format!("opened {opened} times"),
        palette::fg(),
    );
    kit::a11y_label(&card.resp, "Open Night sky");
    if card.resp.clicked() {
        *opened += 1;
    }
}
// end

// example: grid
fn grid(ui: &mut Ui, state: &mut State) {
    let count = state.count("projects", 5);
    let (columns, width) = kit::dashboard_card_grid(ui.available_width());
    ui.spacing_mut().item_spacing = Vec2::splat(kit::DASH_CARD_GAP);
    let names: Vec<String> = (1..=*count).map(|n| format!("Project {n}")).collect();
    let mut cells: Vec<Option<&str>> = names.iter().map(|n| Some(n.as_str())).collect();
    cells.push(None);
    for row in cells.chunks(columns) {
        ui.horizontal(|ui| {
            for cell in row {
                let size = Vec2::new(width, kit::DASH_CARD_HEIGHT);
                match cell {
                    Some(name) => {
                        let card = kit::card(ui, size);
                        Token::CardTitle.paint(
                            ui.painter(),
                            card.rect.center(),
                            Align2::CENTER_CENTER,
                            *name,
                            palette::fg(),
                        );
                        kit::a11y_label(&card.resp, name);
                    }
                    None => {
                        if kit::dashboard_create_card(ui, width, "New project") {
                            *count += 1;
                        }
                    }
                }
            }
        });
    }
}
// end

// example: choices
fn choices(ui: &mut Ui, state: &mut State) {
    let path = state.pick("path");
    ui.horizontal(|ui| {
        let options = [
            (Icon::Cube, "Blank", ["Start from", "nothing"]),
            (Icon::Box, "Template", ["Begin with a", "ready layout"]),
            (Icon::Tag, "Import", ["Bring in an", "existing file"]),
        ];
        for (i, (icon, title, text)) in options.into_iter().enumerate() {
            if kit::choice_card(ui, 150.0, icon, title, text, *path == i) {
                *path = i;
            }
        }
    });
}
// end

// example: pictures
fn pictures(ui: &mut Ui, state: &mut State) {
    let size = state.pick("board");
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        for (i, (side, about)) in [(4, "A quick one"), (8, "The usual"), (12, "A long sitting")]
            .into_iter()
            .enumerate()
        {
            let title = format!("{side} × {side}");
            let card = Vec2::new(170.0, 180.0);
            if kit::picture_card(ui, card, &title, about, *size == i, |p, rect, ink| {
                let step = rect.width() / side as f32;
                for k in 0..=side {
                    let t = k as f32 * step;
                    let stroke = egui::Stroke::new(1.0, ink);
                    p.hline(rect.x_range(), rect.top() + t, stroke);
                    p.vline(rect.left() + t, rect.y_range(), stroke);
                }
            }) {
                *size = i;
            }
        }
    });
}
// end

// example: stats
fn stats(ui: &mut Ui, _state: &mut State) {
    let (columns, width) = kit::dashboard_stat_grid(ui.available_width());
    let facts = [
        ("128", "ENTITIES"),
        ("14", "LAYERS"),
        ("0", "ERRORS"),
        ("3", "SCENES"),
    ];
    ui.spacing_mut().item_spacing = Vec2::splat(kit::DASH_CARD_GAP);
    for row in facts.chunks(columns) {
        ui.horizontal(|ui| {
            for (value, label) in row {
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(width, 56.0), egui::Sense::hover());
                kit::card_bg(ui.painter(), rect, false);
                let active = *value != "0";
                kit::stat_value(ui.painter(), rect, kit::labels::Value(value), label, active);
            }
        });
    }
}
// end

// example: frames
fn frames(ui: &mut Ui, state: &mut State) {
    let current = state.pick("current");
    let mut budget = kit::PanelBudget::new();
    for i in 0..2 {
        let frame = kit::panel::selectable_card(*current == i);
        let shown = frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(format!("Profile {}", i + 1));
        });
        if shown.response.interact(egui::Sense::click()).clicked() {
            *current = i;
        }
    }
    let card = kit::one_level_card(ui, &mut budget, Vec2::new(200.0, 40.0));
    Token::Body.paint(
        ui.painter(),
        card.rect.center(),
        Align2::CENTER_CENTER,
        "Depth-limited card",
        palette::fg(),
    );
}
// end
