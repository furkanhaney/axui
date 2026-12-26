use crate::app::hosted::{Context, Edge, Frame, Strip, Ui, Wall};
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::{Part, Window};
use crate::gallery::{Example, Group, Page, State};
use crate::surface::Ink;

pub(super) const PAGE: Page = Page {
    id: "panels",
    title: "Panels and wells",
    group: Group::Layout,
    icon: Icon::Box,
    summary: "Panels stand around a window's page: things on the left, what is chosen on the \
              right, controls at the foot. Draw them before the body, which takes the room \
              they leave. A well is a recessed ground inside the page, for an input or a \
              notice.",
    api: &[
        "Context::band",
        "app::hosted::Edge",
        "Context::strip",
        "app::hosted::Strip",
        "app::hosted::Wall",
        "Context::side_panel",
        "Context::list_panel",
        "Context::detail_panel",
        "Context::detail_panel_between",
        "Context::nav_panel",
        "Context::rail",
        "Context::bottom_panel",
        "Context::bottom_panel_between",
        "Ui::inset",
        "Ui::framed",
    ],
    egui: &[
        "components::one_level_panel",
        "components::PanelBudget",
        "components::settings::section_card",
        "components::panel::raised_panel",
        "components::panel::raised_surface",
        "components::panel::editor_card",
        "components::panel::editor_well",
        "components::panel::compact_editor_well",
        "components::panel::command_field_well",
        "components::panel::caution_well",
        "components::panel::danger_well",
        "components::shell::well",
        "components::shell::well_scoped",
    ],
    accessibility: &[
        "Panels add no role of their own: put a heading inside them and let the content \
         carry the meaning.",
        "Caution and danger differ from a plain well by color alone, so always say the \
         severity in words.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "around",
            title: "Panels around a page",
            about: "A list the person can widen, details of what is chosen, and a band of \
                    totals at the foot.",
            run: Window(around),
        },
        Example {
            id: "strip",
            title: "A strip that is pulled",
            about: "The app decides the size, so it can let it snap: here under 100 points it \
                    shows icons only.",
            run: Window(strip),
        },
        Example {
            id: "wells",
            title: "Wells",
            about: "A plain one, and the ground of a caution and of a danger.",
            run: Part(wells),
        },
    ],
    source: include_str!("panels.rs"),
};

// example: around
fn around(ctx: &Context<'_>, state: &mut State) {
    let planets = ["Mercury", "Venus", "Earth", "Mars"];
    let at = state.pick("planet");
    ctx.list_panel("planets", 200.0, (150.0, 320.0), |ui| {
        for (i, name) in planets.into_iter().enumerate() {
            if ui.list_item(name, *at == i) {
                *at = i;
            }
        }
    });
    ctx.detail_panel("facts", 240.0, |ui| {
        ui.text(Token::CardTitle, planets[*at]);
        ui.fact("Order", &format!("{} from the Sun", *at + 1));
    });
    ctx.band("totals", Edge::Bottom, |ui| {
        ui.text(Token::Metadata, format!("{} planets", planets.len()));
    });
    ctx.scroll_column("page", 640.0, |ui| ui.title(planets[*at]));
}
// end

// example: strip
fn strip(ctx: &Context<'_>, state: &mut State) {
    let size = state.number("strip size", 200.0);
    let places = [("Library", Icon::Layers), ("Recent", Icon::Queue)];
    let folded = *size < 100.0;
    let shape = Strip {
        wall: Wall::Left,
        size: if folded { 56.0 } else { *size as f32 },
        ground: Ink::PANEL,
        ruled: true,
    };
    let at = state.pick("strip place");
    let pulled = ctx.strip("places", shape, |ui| {
        ui.inset(8.0, 8.0, None, |ui| {
            for (i, (label, icon)) in places.into_iter().enumerate() {
                if ui.nav_row(icon, label, *at == i, folded).clicked {
                    *at = i;
                }
            }
        });
    });
    if let Some(to) = pulled {
        *state.number("strip size", 200.0) = f64::from(to.clamp(56.0, 320.0));
    }
    ctx.scroll_column("page", 640.0, |ui| {
        ui.title(places[*state.pick("strip place")].0)
    });
}
// end

// example: wells
fn wells(ui: &mut Ui<'_>, _state: &mut State) {
    let well = Frame {
        ground: Ink::WELL,
        edge: Some(Ink::EDGE),
        radius: 8.0,
        padding: 12.0,
    };
    ui.framed(well, |ui| {
        ui.text(Token::Body, "A part of the page to write in.");
    });
    let caution = Frame {
        edge: Some(Ink::WARN),
        ..well
    };
    ui.framed(caution, |ui| {
        ui.text(Token::Body, "Caution: changing this restarts the service.");
    });
    let danger = Frame {
        ground: Ink::DANGER_SOFT,
        edge: Some(Ink::DANGER),
        ..well
    };
    ui.framed(danger, |ui| {
        ui.text(
            Token::Body,
            "Danger: a deleted project cannot be brought back.",
        );
    });
}
// end
