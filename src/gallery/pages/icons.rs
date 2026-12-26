use crate::app::hosted::{Find, Ui};
use crate::design::icons::Icon;
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};
use crate::surface::{Canvas, Ink, Pictures, Point, Rect, Side, Style};

pub(super) const PAGE: Page = Page {
    id: "icons",
    title: "Icons",
    group: Group::Foundations,
    icon: Icon::Sparkle,
    summary: "Line icons drawn in code, so they are sharp at any zoom and take the \
              theme's color. A sidebar needs a distinct icon per row; Axui \
              panics in debug builds when two rows share one.",
    api: &[
        "design::icons::Icon",
        "design::icons::Icon::ALL",
        "Ui::icon_at",
    ],
    egui: &["design::icons::draw_icon"],
    accessibility: &[
        "An icon is never the only label: icon buttons take an accessible name and a \
         tooltip as required arguments.",
    ],
    playground: None,
    examples: &[Example {
        id: "catalog",
        title: "The catalog",
        about: "Every icon with its name. Filter to find one for a new row.",
        run: Part(catalog),
    }],
    source: include_str!("icons.rs"),
};

// example: catalog
fn catalog(ui: &mut Ui<'_>, state: &mut State) {
    let filter = state.text("icon filter");
    let find = Find {
        hint: "Filter icons",
        ..Find::new("Filter icons")
    };
    ui.find(260.0, find, filter);
    let needle = filter.to_lowercase();
    ui.wrapped(8.0, |ui| {
        for icon in Icon::ALL {
            if !icon.name().to_lowercase().contains(&needle) {
                continue;
            }
            let room = ui.claim(96.0, 72.0);
            let foot = Point::new(room.center().x, room.bottom() - 14.0);
            ui.paint(room, &mut |canvas: &mut dyn Canvas| {
                let middle = (Side::Middle, Side::Middle);
                canvas.write(foot, middle, Style::Caption, 1.0, icon.name(), Ink::DIM);
            });
            let glyph = Rect::centered(Point::new(room.center().x, room.y + 24.0), 24.0, 24.0);
            ui.icon_at(glyph, icon, Ink::STRONG);
        }
    });
}
// end
