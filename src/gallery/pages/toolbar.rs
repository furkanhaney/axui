use egui::Ui;

use crate::components as kit;
use crate::components::labels::{A11y, Tooltip};
use crate::components::ToolbarActionKind;
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "toolbar",
    title: "Toolbar actions",
    group: Group::Actions,
    icon: Icon::Hand,
    summary: "Compact 30 pt controls for dashboard toolbars: an icon, a short label and a \
              tooltip, in neutral, selected or danger emphasis. Use them where dialog \
              buttons would be too heavy. When an action is relevant but refused right now, \
              gate it so it stays focusable and explains why.",
    api: &[
        "components::toolbar_action",
        "components::toolbar_action_min_width",
        "components::toolbar_icon_action",
        "components::toolbar_toggle",
        "components::toolbar_icon_toggle",
        "components::toolbar_menu_item",
        "components::toolbar_split_action",
        "components::toolbar_split_action_width",
        "components::ToolbarActionKind",
        "components::ToolbarSplitSegment",
        "components::ToolbarSplitResponse",
        "components::compact_state_button",
        "components::CompactStateButtonKind",
        "components::icon_button_at",
        "components::IconButtonKind",
        "components::chip_at",
        "components::gate",
        "components::gate_widget",
        "components::blocked_help",
        "components::Blocked",
        "components::Availability",
    ],
    accessibility: &[
        "A visible label must appear inside the accessible name (WCAG 2.5.3); a mismatch \
         panics before painting.",
        "Icon-only controls require both an accessible name and a tooltip; there is no \
         way to leave the tooltip out.",
        "Toggles expose their selected state, not only the accent fill.",
        "A gated control stays enabled, focusable and hoverable. It is announced as \
         disabled and its reason is the node description; pressing it runs nothing.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "actions",
            title: "Actions and toggles",
            about: "Labelled and icon-only actions, plus a toggle that shows its selected state.",
            run: actions,
        },
        Example {
            id: "split",
            title: "Split action",
            about: "A primary action with an attached segment for its alternatives.",
            run: split,
        },
        Example {
            id: "menu",
            title: "Menu rows and state buttons",
            about: "Menu rows mark the current choice; compact state buttons are 24 pt marks.",
            run: menu,
        },
        Example {
            id: "gated",
            title: "A control that refuses and says why",
            about: "Hover or focus the blocked button to read the reason and the way out.",
            run: gated,
        },
        Example {
            id: "positioned",
            title: "Placed at a point",
            about: "For painter-driven cards: allocate a rect, then place controls inside it.",
            run: positioned,
        },
    ],
    source: include_str!("toolbar.rs"),
};

// example: actions
fn actions(ui: &mut Ui, state: &mut State) {
    let mut filtered = *state.flag("toolbar filtered");
    let log = state.text("toolbar log");
    ui.horizontal(|ui| {
        if kit::toolbar_action(
            ui,
            Icon::Plus,
            "Add",
            A11y("Add item"),
            Tooltip("Add an item"),
            ToolbarActionKind::Neutral,
        )
        .clicked()
        {
            *log = "Added".into();
        }
        if kit::toolbar_action(
            ui,
            Icon::Clear,
            "Clear",
            A11y("Clear all"),
            Tooltip("Remove every item"),
            ToolbarActionKind::Danger,
        )
        .clicked()
        {
            *log = "Cleared".into();
        }
        if kit::toolbar_toggle(
            ui,
            Icon::Search,
            "Filter",
            A11y("Filter"),
            Tooltip("Show only matching items"),
            filtered,
        )
        .clicked()
        {
            filtered = !filtered;
        }
        if kit::toolbar_icon_action(
            ui,
            Icon::Gear,
            A11y("Options"),
            Tooltip("Open options"),
            ToolbarActionKind::Neutral,
        )
        .clicked()
        {
            *log = "Options".into();
        }
    });
    ui.label(format!("Last: {log}"));
    *state.flag("toolbar filtered") = filtered;
}
// end

// example: split
fn split(ui: &mut Ui, state: &mut State) {
    let said = state.text("split said");
    let primary = kit::ToolbarSplitSegment {
        icon: Icon::ArrowDown,
        accessible_label: "Export PNG",
        tooltip: "Export as PNG",
    };
    let more = kit::ToolbarSplitSegment {
        icon: Icon::More,
        accessible_label: "More export formats",
        tooltip: "Choose another format",
    };
    let width = kit::toolbar_split_action_width(ui, "Export PNG", 120.0);
    let response = kit::toolbar_split_action(ui, primary, "Export PNG", more, 120.0);
    if response.primary.clicked() {
        *said = "Exported".into();
    }
    if response.secondary.clicked() {
        *said = "Pick a format".into();
    }
    ui.label(format!("{said} ({width:.0} pt wide)"));
}
// end

// example: menu
fn menu(ui: &mut Ui, state: &mut State) {
    let mut choice = *state.pick("toolbar sort");
    let mut solo = *state.flag("toolbar solo");
    let mut done = *state.flag("toolbar done");
    ui.set_max_width(220.0);
    for (index, name) in ["Name", "Date", "Size"].into_iter().enumerate() {
        if kit::toolbar_menu_item(ui, Icon::SortAsc, name, choice == index).clicked() {
            choice = index;
        }
    }
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let mark = kit::CompactStateButtonKind::Accent(solo);
        if kit::compact_state_button(ui, "S", A11y("Solo"), mark).clicked() {
            solo = !solo;
        }
        let mark = kit::CompactStateButtonKind::Completion(done);
        if kit::compact_state_button(ui, "D", A11y("Done"), mark).clicked() {
            done = !done;
        }
    });
    *state.pick("toolbar sort") = choice;
    *state.flag("toolbar solo") = solo;
    *state.flag("toolbar done") = done;
}
// end

// example: gated
fn gated(ui: &mut Ui, state: &mut State) {
    let mut read_only = *state.flag("gate read only");
    let availability = if read_only {
        kit::Availability::Blocked(kit::Blocked {
            reason: "This project is read-only",
            remediation: Some("Make a local copy first"),
        })
    } else {
        kit::Availability::Available
    };
    ui.horizontal(|ui| {
        let response = kit::toolbar_action(
            ui,
            Icon::ArrowDown,
            "Export",
            A11y("Export"),
            Tooltip("Export the project"),
            ToolbarActionKind::Neutral,
        );
        if kit::gate(ui, &response, "Export", &availability) {
            *state.text("gate said") = "Exported".into();
        }
        if kit::toolbar_toggle(
            ui,
            Icon::Lock,
            "Read-only",
            A11y("Read-only"),
            Tooltip("Pretend the project is read-only"),
            read_only,
        )
        .clicked()
        {
            read_only = !read_only;
        }
    });
    if let kit::Availability::Blocked(blocked) = &availability {
        ui.label(kit::blocked_help(blocked));
    }
    ui.label(state.text("gate said").as_str());
    *state.flag("gate read only") = read_only;
}
// end

// example: positioned
fn positioned(ui: &mut Ui, state: &mut State) {
    let said = state.text("positioned said");
    let (rect, _) = ui.allocate_exact_size(egui::vec2(320.0, 40.0), egui::Sense::hover());
    let tooltip = Tooltip("Open the card");
    let open = kit::icon_button_at(
        ui,
        rect.left_top() + egui::vec2(0.0, 7.0),
        "open",
        Icon::Search,
        "Open",
        tooltip,
        &kit::IconButtonKind::Primary,
    );
    let share = kit::icon_button_at(
        ui,
        rect.left_top() + egui::vec2(34.0, 7.0),
        "share",
        Icon::ArrowDown,
        "Save",
        Tooltip("Save a copy"),
        &kit::IconButtonKind::Secondary,
    );
    let chip = kit::chip_at(
        ui,
        rect.left_top() + egui::vec2(72.0, 7.0),
        "tag",
        "Tag",
        kit::ChipKind::Neutral,
    );
    for (clicked, name) in [
        (open.clicked(), "Open"),
        (share.clicked(), "Save"),
        (chip.clicked(), "Tag"),
    ] {
        if clicked {
            *said = name.into();
        }
    }
    ui.label(said.as_str());
}
// end
