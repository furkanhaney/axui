use egui::{Sense, Ui, Vec2};

use crate::components as kit;
use crate::components::labels::{A11y, ClearLabel, Placeholder};
use crate::design::geometry::Radius;
use crate::design::icons::{draw_icon, Icon};
use crate::design::palette;
use crate::design::typography::Token;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "icons",
    title: "Icons",
    group: Group::Foundations,
    icon: Icon::Sparkle,
    summary: "Line icons drawn in code, so they are sharp at any zoom and take the \
              palette's color. A sidebar rail needs a distinct icon per row; Axui \
              panics in debug builds when two rows share one.",
    api: &[
        "design::icons::Icon",
        "design::icons::draw_icon",
        "design::icons::Icon::ALL",
    ],
    accessibility: &[
        "An icon is never the only label: icon buttons take an accessible name and a \
         tooltip as required arguments.",
    ],
    playground: None,
    examples: &[Example {
        id: "catalog",
        title: "The catalog",
        about: "Every icon with its name. Filter to find one for a new rail row.",
        run: catalog,
    }],
    source: include_str!("icons.rs"),
};

// example: catalog
fn catalog(ui: &mut Ui, state: &mut State) {
    let filter = state.text("icon filter");
    kit::search_field(
        ui,
        filter,
        260.0,
        A11y("Filter icons"),
        ClearLabel("Clear filter"),
        Placeholder("Filter icons"),
    );
    ui.add_space(12.0);
    let needle = filter.to_lowercase();
    let pal = palette::current();
    ui.horizontal_wrapped(|ui| {
        for icon in Icon::ALL {
            if !icon.name().to_lowercase().contains(&needle) {
                continue;
            }
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(96.0, 72.0), Sense::hover());
            if resp.hovered() {
                ui.painter()
                    .rect_filled(rect, Radius::Surface.pt(), pal.hover_ground());
            }
            let glyph = egui::Rect::from_center_size(
                egui::pos2(rect.center().x, rect.top() + 24.0),
                Vec2::splat(24.0),
            );
            draw_icon(ui.painter(), glyph, icon, pal.fg);
            Token::Caption.paint(
                ui.painter(),
                egui::pos2(rect.center().x, rect.bottom() - 14.0),
                egui::Align2::CENTER_CENTER,
                icon.name(),
                pal.fg_dim,
            );
        }
    });
}
// end
