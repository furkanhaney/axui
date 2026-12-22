use egui::{vec2, Ui};

use crate::components as kit;
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "surfaces",
    title: "App surfaces",
    group: Group::Layout,
    icon: Icon::Image,
    summary: "Named frames for whole-window grounds, panels over an image stage, and a few \
              frames made for one app's screen. A surface picks a frame here instead of \
              re-deriving fill, edge, radius and margin. Use the grounds and over-stage \
              glass for any canvas-style app; the app-specific frames are listed for \
              completeness and suit only the screens they were drawn for.",
    api: &[
        "components::panel::app_background",
        "components::panel::stage",
        "components::panel::transparent",
        "components::panel::preview_canvas",
        "components::preview_canvas_bg",
        "components::panel::nav_panel",
        "components::panel::left_edge_separator",
        "components::panel::equalize_close_peer_heights",
        "components::panel::overstage",
        "components::panel::overstage_scope",
        "components::panel::overstage_bar",
        "components::panel::overstage_popup",
        "components::panel::overstage_flyout_panel",
        "components::panel::overstage_instrument_card",
        "components::panel::campaign_card_frame",
        "components::panel::fleet_machine_panel",
        "components::panel::new_project_form",
        "components::panel::scene_builder_observations_dock",
        "components::panel::scene_builder_body_editor_dock",
        "components::titlebar::draw_rasat_mark",
        "components::image_glyph",
        "surface::Pictures",
        "surface::Canvas",
        "surface::Ink",
        "surface::Style",
        "surface::Pointer",
        "surface::Stroke",
        "surface::Press",
        "surface::Point",
    ],
    accessibility: &[
        "Frames are paint only and add no semantics; the content placed inside carries \
         the names.",
        "`preview_canvas` stays dark in both themes on purpose, so rendered pixels are \
         judged against one ground; `stage` follows the theme.",
        "`draw_rasat_mark` and `image_glyph` only paint; give the control that holds them an \
         accessible name.",
        "A `picture` is one named item, whatever is painted in it; it takes no focus, so \
         put its actions in controls or keys beside it.",
        "`equalize_close_peer_heights` changes height only, so reading order is unchanged.",
    ],
    playground: None,
    examples: &[
        #[cfg(feature = "app")]
        Example {
            id: "board",
            title: "Picture",
            about: "A game board through the portable drawing contract: theme inks, clipped to its rectangle.",
            run: board,
        },
        Example {
            id: "grounds",
            title: "Grounds and marks",
            about: "The four whole-surface fills, the fixed preview colour, and the two painted marks.",
            run: grounds,
        },
        Example {
            id: "overstage",
            title: "Glass over a stage",
            about: "Glass frames stacked over an image stage; the one stock egui button is there to show `overstage_scope` restyling it.",
            run: overstage,
        },
        Example {
            id: "nav",
            title: "Navigation panel",
            about: "The left rail expanded and collapsed, with the separator that continues its edge.",
            run: nav,
        },
        Example {
            id: "pair",
            title: "Equal-height pair",
            about: "Two panels of nearly equal height are stretched to match before they end.",
            run: pair,
        },
        Example {
            id: "app_frames",
            title: "App-specific frames",
            about: "Frames made for one app's screen: briefing card, fleet row, project form and the Scene Builder docks.",
            run: app_frames,
        },
    ],
    source: include_str!("surfaces.rs"),
};

#[cfg(feature = "app")]
// example: board
fn board(ui: &mut Ui, _state: &mut State) {
    use crate::surface::{Ink, Pictures, Rect, Surface};
    let at = ui.next_widget_position();
    let mut ui = crate::app::hosted::Ui::from(ui);
    let frame = Rect {
        x: at.x,
        y: at.y,
        width: ui.bounds().width.min(320.),
        height: 96.,
    };
    ui.picture(frame, "Example board", &mut |canvas| {
        canvas.fill(frame, 8., Ink::WELL);
        canvas.outline(frame, 8., 1., Ink::FAINT);
        let mut cell = Rect {
            x: frame.x + 24.,
            y: frame.y + 36.,
            width: 24.,
            height: 24.,
        };
        for ink in [Ink::ACCENT, Ink::ACCENT, Ink::STRONG] {
            canvas.fill(cell.inset(2.), 5., ink);
            cell.x += cell.width;
        }
        cell.x += 2. * cell.width;
        canvas.disc(cell.center(), 8., Ink::GOOD);
    });
}
// end

// example: grounds
fn grounds(ui: &mut Ui, _state: &mut State) {
    let frames = [
        ("app_background", kit::panel::app_background()),
        ("stage", kit::panel::stage()),
        ("preview_canvas", kit::panel::preview_canvas()),
        ("transparent", kit::panel::transparent()),
    ];
    ui.horizontal(|ui| {
        for (name, frame) in frames {
            frame.show(ui, |ui| {
                ui.set_min_size(vec2(110.0, 56.0));
                ui.label(name);
            });
        }
    });
    ui.add_space(8.0);
    let (rect, _) = ui.allocate_exact_size(vec2(160.0, 56.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, 4.0, kit::preview_canvas_bg());
    let ink = egui::Color32::WHITE;
    let mark = egui::Rect::from_min_size(rect.min + vec2(12.0, 16.0), vec2(24.0, 24.0));
    kit::titlebar::draw_rasat_mark(ui.painter(), mark, ink, kit::preview_canvas_bg());
    let glyph = egui::Rect::from_min_size(rect.min + vec2(56.0, 20.0), vec2(16.0, 16.0));
    kit::image_glyph(ui.painter(), glyph, ink);
}
// end

// example: overstage
fn overstage(ui: &mut Ui, _state: &mut State) {
    kit::panel::stage().show(ui, |ui| {
        ui.set_width(ui.available_width());
        kit::panel::overstage_bar().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label("overstage_bar");
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            kit::panel::overstage_popup().show(ui, |ui| {
                kit::panel::overstage_scope(ui, |ui| {
                    ui.label("overstage_popup");
                    let _ = ui.button("Stock button");
                });
            });
            kit::panel::overstage_flyout_panel().show(ui, |ui| {
                kit::panel::overstage(ui);
                ui.label("overstage_flyout_panel");
            });
            kit::panel::overstage_instrument_card().show(ui, |ui| {
                kit::panel::overstage(ui);
                ui.label("overstage_instrument_card");
            });
        });
    });
}
// end

// example: nav
fn nav(ui: &mut Ui, _state: &mut State) {
    ui.horizontal_top(|ui| {
        for collapsed in [false, true] {
            let width = if collapsed { 56.0 } else { 160.0 };
            ui.allocate_ui(vec2(width, 120.0), |ui| {
                kit::panel::nav_panel(collapsed).show(ui, |ui| {
                    ui.set_min_size(vec2(width - 32.0, 80.0));
                    ui.label(if collapsed { "" } else { "Library" });
                });
            });
        }
        ui.allocate_ui(vec2(160.0, 120.0), |ui| {
            kit::panel::left_edge_separator(ui);
            ui.add_space(8.0);
            ui.label("  Body, after the rail");
        });
    });
}
// end

// example: pair
fn pair(ui: &mut Ui, _state: &mut State) {
    let frame = kit::panel::raised_panel();
    ui.columns(2, |columns| {
        let mut first = frame.begin(&mut columns[0]);
        first.content_ui.label("Two lines");
        first.content_ui.label("of content");
        let mut second = frame.begin(&mut columns[1]);
        second.content_ui.label("One line");
        let equal = kit::panel::equalize_close_peer_heights(&mut first, &mut second);
        first.end(&mut columns[0]);
        second.end(&mut columns[1]);
        columns[1].label(format!("equalized: {equal}"));
    });
}
// end

// example: app_frames
fn app_frames(ui: &mut Ui, _state: &mut State) {
    let named = [
        ("campaign_card_frame", kit::panel::campaign_card_frame()),
        ("fleet_machine_panel", kit::panel::fleet_machine_panel()),
        ("new_project_form", kit::panel::new_project_form()),
        (
            "scene_builder_observations_dock",
            kit::panel::scene_builder_observations_dock(8),
        ),
        (
            "scene_builder_body_editor_dock",
            kit::panel::scene_builder_body_editor_dock(),
        ),
    ];
    for (name, frame) in named {
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(name);
        });
        ui.add_space(6.0);
    }
}
// end
