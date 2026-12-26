use crate::app::hosted::{Image, Ui};
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};
use crate::surface::{Ink, Pictures, Point, Rect};

pub(super) const PAGE: Page = Page {
    id: "surfaces",
    title: "Drawings and images",
    group: Group::Layout,
    icon: Icon::Image,
    summary: "What Axui has no part for, a page paints on a `Canvas`: a game's board, a map, \
              a waveform. The canvas knows shapes, lines and words, in the theme's inks. \
              `claim` takes room in the flow, and the calls that follow draw in it or ask \
              what the pointer did there. An `Image` is made of pixels and kept by the app.",
    api: &[
        "surface::Canvas",
        "surface::Pictures",
        "surface::Surface",
        "surface::Rect",
        "surface::Point",
        "surface::Side",
        "Ui::claim",
        "Ui::figure",
        "Ui::drawing",
        "Ui::painted",
        "Ui::painted_unless",
        "Ui::painted_choice",
        "Ui::painted_toggle",
        "Ui::painted_toggle_unless",
        "Ui::painted_over",
        "Ui::seek_bar",
        "surface::Pointer",
        "surface::Stroke",
        "surface::Press",
        "surface::Grab",
        "Ui::work_target",
        "app::hosted::Work",
        "Ui::trail",
        "Ui::cursor",
        "Ui::mesh",
        "app::hosted::Mesh",
        "app::hosted::Image",
        "Ui::image_at",
        "Ui::image_part_at",
        "Ui::image_rounded_at",
        "Ui::image_laid_at",
        "Context::image_side",
        "Context::prepare_image",
        "Ui::gpu_image_at",
        "Ui::capture_input",
        "Ui::embed",
        "Ui::cells",
    ],
    egui: &[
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
        "components::panel::fleet_machine_panel",
        "components::panel::new_project_form",
        "components::panel::scene_builder_observations_dock",
        "components::panel::scene_builder_body_editor_dock",
        "components::titlebar::draw_rasat_mark",
        "components::image_glyph",
    ],
    accessibility: &[
        "A picture is one named item, whatever is painted in it. It takes no focus, so put \
         its actions in controls or keys beside it.",
        "`drawing` has no name at all: the words beside it must say what it shows.",
        "What is painted as a button (`painted` and its kin) has a name, a focus ring and \
         the keyboard.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "board",
            title: "A picture",
            about: "A game's board: shapes in the theme's inks, cut at the picture's edge.",
            run: Part(board),
        },
        Example {
            id: "squares",
            title: "Where the pointer is",
            about: "`target` answers what the pointer did in a place, after the page drew it.",
            run: Part(squares),
        },
        Example {
            id: "toggles",
            title: "A button that is a drawing",
            about: "You paint it; Axui gives it the name, the keyboard and the focus ring.",
            run: Part(toggles),
        },
        Example {
            id: "seek",
            title: "A slider that is a drawing",
            about: "Cells in a line, such as a film's frames.",
            run: Part(seek),
        },
        Example {
            id: "pixels",
            title: "An image",
            about: "Four numbers to a pixel. An app keeps the `Image`: making it anew every \
                    frame, as here, is only right for a small one.",
            run: Part(pixels),
        },
    ],
    source: include_str!("surfaces.rs"),
};

// example: board
fn board(ui: &mut Ui<'_>, _state: &mut State) {
    let frame = ui.claim(320.0, 96.0);
    ui.picture(frame, "Example board", &mut |canvas| {
        canvas.fill(frame, 8.0, Ink::WELL);
        canvas.outline(frame, 8.0, 1.0, Ink::FAINT);
        let mut cell = Rect {
            x: frame.x + 24.0,
            y: frame.y + 36.0,
            width: 24.0,
            height: 24.0,
        };
        for ink in [Ink::ACCENT, Ink::ACCENT, Ink::STRONG] {
            canvas.fill(cell.inset(2.0), 5.0, ink);
            cell.x += cell.width;
        }
        cell.x += 2.0 * cell.width;
        canvas.disc(cell.center(), 8.0, Ink::GOOD);
    });
}
// end

// example: squares
fn squares(ui: &mut Ui<'_>, state: &mut State) {
    let chosen = state.pick("square");
    let frame = ui.claim(240.0, 60.0);
    let pointer = ui.target(frame, "Four squares");
    let square_at = |at: Point| ((at.x - frame.x) / 60.0) as usize;
    if let Some(at) = pointer.click {
        *chosen = square_at(at).min(3);
    }
    let over = pointer.hover.map(square_at);
    ui.paint(frame, &mut |canvas| {
        for i in 0..4 {
            let square = Rect {
                x: frame.x + i as f32 * 60.0,
                width: 60.0,
                ..frame
            };
            let ink = match i {
                _ if i == *chosen => Ink::ACCENT,
                _ if Some(i) == over => Ink::HOVER_GROUND,
                _ => Ink::WELL,
            };
            canvas.fill(square.inset(3.0), 6.0, ink);
        }
    });
}
// end

// example: toggles
fn toggles(ui: &mut Ui<'_>, state: &mut State) {
    let lit = state.flag("lamp");
    let name = "Lamp";
    if ui.painted_toggle(56.0, 56.0, name, *lit, |canvas, room, row| {
        let ink = if *lit { Ink::GOLD } else { Ink::EDGE };
        canvas.disc(room.center(), 20.0, ink);
        if row.pointed {
            canvas.ring(room.center(), 24.0, 2.0, Ink::ACCENT);
        }
    }) {
        *lit = !*lit;
    }
}
// end

// example: seek
fn seek(ui: &mut Ui<'_>, state: &mut State) {
    let at = state.count("frame", 12);
    let shown = |frame: usize| format!("Frame {}", frame + 1);
    let moved = ui.seek_bar(28.0, "Film", (*at, 60), shown, |canvas, room, at| {
        let step = room.width / 60.0;
        canvas.fill(room, 4.0, Ink::WELL);
        let mut now = room;
        now.x += at as f32 * step;
        now.width = step.max(3.0);
        canvas.fill(now, 1.0, Ink::ACCENT);
    });
    if let Some(to) = moved {
        *at = to;
    }
    ui.text(Token::Metadata, shown(*at));
}
// end

// example: pixels
fn pixels(ui: &mut Ui<'_>, _state: &mut State) {
    let colors = (0..64).flat_map(|i| [(i % 8) * 36, (i / 8) * 36, 140, 255]);
    let Some(image) = Image::new(8, 8, colors.collect()) else {
        return;
    };
    ui.row(|ui| {
        let smooth = ui.claim(96.0, 96.0);
        ui.image_at(smooth, &image);
        ui.spoken(smooth, "Colors, blended");
        let image = image.crisp();
        let crisp = ui.claim(96.0, 96.0);
        ui.image_rounded_at(crisp, &image, WHOLE, 12.0);
        ui.spoken(crisp, "Colors, pixel by pixel");
    });
}
// end

/// All of an image, in fractions of its size.
const WHOLE: Rect = Rect {
    x: 0.0,
    y: 0.0,
    width: 1.0,
    height: 1.0,
};
