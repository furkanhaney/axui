use crate::app::hosted::{SplitTool, Ui};
use crate::components::ToolbarActionKind;
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};
use crate::surface::Point;

pub(super) const PAGE: Page = Page {
    id: "toolbar",
    title: "Toolbar actions",
    group: Group::Actions,
    icon: Icon::Hand,
    summary: "Compact 30 pt controls for bars: an icon, a short label and a \
              tooltip, in neutral, selected or danger emphasis. Use them where the large \
              buttons would be too heavy.",
    api: &[
        "Ui::tool",
        "Ui::tool_button",
        "Ui::tool_named",
        "Ui::tool_toggle",
        "Ui::tool_toggle_named",
        "Ui::icon_button",
        "Ui::icon_toggle",
        "Ui::icon_action",
        "components::ToolbarActionKind",
        "Ui::split_tool",
        "Ui::split_tool_width",
        "app::hosted::SplitTool",
        "app::hosted::SplitPressed",
        "Ui::button_over",
        "Ui::group_rule",
        "Ui::tip",
        "Ui::tip_at",
        "Ui::tip_picture",
    ],
    egui: &[
        "components::toolbar_action",
        "components::toolbar_action_min_width",
        "components::toolbar_icon_action",
        "components::toolbar_toggle",
        "components::toolbar_icon_toggle",
        "components::toolbar_menu_item",
        "components::toolbar_split_action",
        "components::toolbar_split_action_width",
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
        "Toggles say whether they are on, not only by the accent.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "actions",
            title: "Actions and toggles",
            about: "Labelled and icon-only actions, plus a toggle that shows when it is on.",
            run: Part(actions),
        },
        Example {
            id: "split",
            title: "Two in one",
            about: "An action with its alternatives attached.",
            run: Part(split),
        },
        Example {
            id: "over",
            title: "Placed at a point",
            about: "Over something the page has painted, such as a picture.",
            run: Part(over),
        },
        Example {
            id: "hint",
            title: "A tooltip of your own",
            about: "Say what a word cannot: never repeat what is already visible.",
            run: Part(hint),
        },
    ],
    source: include_str!("toolbar.rs"),
};

// example: actions
fn actions(ui: &mut Ui<'_>, state: &mut State) {
    let mut said = None;
    ui.row(|ui| {
        if ui.tool_button(Icon::Plus, "Add", "Add an item") {
            said = Some("Added");
        }
        let danger = ToolbarActionKind::Danger;
        if ui.tool(Icon::Clear, "Clear", "Remove every item", danger) {
            said = Some("Cleared");
        }
        let filtered = state.flag("toolbar filtered");
        if ui.tool_toggle(Icon::Search, "Filter", "Show only what matches", *filtered) {
            *filtered = !*filtered;
        }
        if ui.icon_button(Icon::Gear, "Options", "Open options") {
            said = Some("Options");
        }
    });
    if let Some(said) = said {
        *state.text("toolbar log") = said.to_owned();
    }
    let log = state.text("toolbar log").clone();
    ui.text(Token::Metadata, format!("Last: {log}"));
}
// end

// example: split
fn split(ui: &mut Ui<'_>, state: &mut State) {
    let said = state.text("split said");
    let pressed = ui.split_tool(SplitTool {
        icon: Icon::ArrowDown,
        label: "Export PNG",
        name: "Export PNG",
        tooltip: "Save it as a picture",
        end: (Icon::More, "More formats", "Choose another format"),
        least: 120.0,
    });
    if pressed.main {
        *said = "Exported".into();
    }
    if pressed.end {
        *said = "Pick a format".into();
    }
    ui.text(Token::Metadata, said.as_str());
}
// end

// example: over
fn over(ui: &mut Ui<'_>, state: &mut State) {
    let presses = state.count("over pressed", 0);
    let room = ui.claim(240.0, 90.0);
    crate::surface::Pictures::paint(ui, room, &mut |canvas| {
        canvas.fill(room, 8.0, crate::surface::Ink::WELL);
    });
    let corner = Point::new(room.right() - 24.0, room.y + 24.0);
    if ui.button_over(corner, Icon::Search, "Look closer", "Show it larger") {
        *presses += 1;
    }
    ui.text(Token::Metadata, format!("Looked {presses} times"));
}
// end

// example: hint
fn hint(ui: &mut Ui<'_>, _state: &mut State) {
    ui.tip("Builds every app from source, in about two minutes", |ui| {
        ui.text(Token::Body, "Rebuild");
    });
}
// end
