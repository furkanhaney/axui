use crate::app::hosted::{Context, Divider, Ui};
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::{Part, Window};
use crate::gallery::{Example, Group, Page, State};
use crate::surface::Ink;

pub(super) const PAGE: Page = Page {
    id: "pane",
    title: "Side panes and splits",
    group: Group::Layout,
    icon: Icon::PanelExpand,
    summary: "Parts whose shared edge the person moves. A panel beside the page has its own \
              width, which it remembers. `split` shares a room inside the page between two \
              parts, and `divider` is the edge alone, such as between two columns.",
    api: &[
        "Context::detail_panel_between",
        "Context::bottom_panel_between",
        "Ui::split",
        "Ui::divider",
        "app::hosted::Divider",
    ],
    egui: &[
        "components::pane::Pane",
        "components::pane::PaneSpec",
        "components::pane::PaneMode",
        "components::pane::PaneShown",
        "components::pane::PaneLayout",
        "components::pane::PaneDrag",
        "components::pane::Side",
        "components::pane::HIDDEN_WIDTH",
    ],
    accessibility: &[
        "An edge is named by what it resizes, takes focus and moves with the arrow keys, so \
         no drag is needed.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "details",
            title: "A details pane on the right",
            about: "Drag its left edge between the two widths.",
            run: Window(details),
        },
        Example {
            id: "halves",
            title: "Two parts of a room",
            about: "Your state holds the size of the first; the second gets the rest.",
            run: Part(halves),
        },
    ],
    source: include_str!("pane.rs"),
};

// example: details
fn details(ctx: &Context<'_>, _state: &mut State) {
    ctx.detail_panel_between("details", 240.0, (180.0, 420.0), |ui| {
        ui.text(Token::Body, "Nothing selected");
    });
    ctx.scroll_column("page", 640.0, |ui| ui.title("Photos"));
}
// end

// example: halves
fn halves(ui: &mut Ui<'_>, state: &mut State) {
    let mut size = *state.number("halves", 180.0) as f32;
    let width = ui.width();
    ui.region(width, 140.0, |ui| {
        let edge = Divider {
            id: "halves",
            label: "Resize the outline",
            down: false,
            least: 100.0,
            most: width - 100.0,
        };
        ui.split(edge, &mut size, |ui, second| {
            let ground = if second { Ink::PAGE } else { Ink::WELL };
            ui.inset(12.0, 12.0, Some(ground), |ui| {
                ui.text(Token::Body, if second { "Text" } else { "Outline" });
            });
        });
    });
    *state.number("halves", 180.0) = f64::from(size);
}
// end
