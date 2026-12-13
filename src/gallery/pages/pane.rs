use egui::Ui;

use crate::components::pane::{Pane, PaneSpec, Side};
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "pane",
    title: "Side panes",
    group: Group::Layout,
    icon: Icon::PanelExpand,
    summary: "A panel on the left or right edge that resizes by dragging its edge and \
              collapses to a thin strip. It knows nothing about its contents: the \
              Sidebar and the Explorer are panes with content. Each role (sidebar, \
              explorer) shares one width across every app; whether a pane is hidden \
              belongs to each app.",
    api: &[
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
        "The edge is named \"Resize <role>\"; right-clicking it offers the modes, so \
         no drag is needed.",
        "Clicking the hidden strip (it shows an arrow) opens the pane again; an app can bind a \
         command to `toggle_hidden` for the keyboard.",
    ],
    playground: None,
    examples: &[Example {
        id: "details",
        title: "A details pane on the right",
        about: "A role of your own: its name, edge and widths. Drag the left edge.",
        run: details,
    }],
    source: include_str!("pane.rs"),
};

// example: details
fn details(ui: &mut Ui, _state: &mut State) {
    const DETAILS: PaneSpec = PaneSpec {
        role: "details",
        side: Side::Right,
        default_width: 240.0,
        min_width: 180.0,
        max_width: 420.0,
        icons_width: None,
        open_label: "Show Details",
        hide_label: "Hide Details",
    };
    ui.allocate_ui(egui::vec2(ui.available_width(), 160.0), |ui| {
        // The gallery keeps its own file, so trying the drag here leaves your
        // apps alone.
        Pane::new(&DETAILS, "gallery")
            .file(std::env::temp_dir().join("axui-gallery-details.toml"))
            .show_inside(ui, |ui, _mode| {
                ui.add_space(12.0);
                ui.label("Nothing selected");
            });
    });
}
// end
