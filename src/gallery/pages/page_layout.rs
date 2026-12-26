use crate::app::hosted::{Context, Edge, Place, Ui};
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::{Part, Window};
use crate::gallery::{Example, Group, Page, State};
use crate::surface::Ink;

pub(super) const PAGE: Page = Page {
    id: "page-layout",
    title: "Page layout",
    group: Group::Layout,
    icon: Icon::Select,
    summary: "The skeleton of a window. An app's `frame` gets the window as a `Context` and \
              draws from the outside in: the sidebar, the bands and panels, then one body. \
              `scroll_column` is the usual body: it scrolls at the window's edge and keeps \
              its text to a readable width. `floating` puts a part over the page.",
    api: &[
        "app::hosted::App",
        "app::hosted::Context",
        "app::hosted::Ui",
        "Context::body",
        "Context::scroll",
        "Context::scroll_column",
        "Context::band",
        "Context::floating",
        "app::hosted::Place",
        "Ui::popup",
        "Ui::scroll",
        "Ui::scroll_up_to",
        "Ui::scroll_from",
        "Ui::scroll_across",
        "Ui::reveal",
        "Ui::reveal_first",
        "Ui::pan",
        "Ui::visible",
        "Ui::room",
        "Ui::width",
        "Ui::height",
        "Ui::gap",
        "Ui::row_gap",
        "Ui::fill_width",
        "Ui::set_height",
        "Ui::enabled",
        "Context::width",
        "Context::height",
        "Context::density",
        "Ui::density",
        "Context::zoom",
        "Context::set_zoom",
        "Context::fullscreen",
        "Context::set_fullscreen",
        "Context::set_window_size",
        "Context::set_title",
        "Context::close",
        "Context::paint_over",
        "Context::capture",
        "Context::capture_when",
        "Context::record",
    ],
    egui: &[
        "components::page::body",
        "components::page::body_framed",
        "components::page::body_themed",
        "components::page::scroll_body",
        "components::page::scroll_column",
        "components::page::rows_body",
        "components::page::rows_column",
        "components::page::list_body",
        "components::page::list_column",
        "components::page::List",
        "components::page::MARGIN",
        "components::page::top",
        "components::page::top_framed",
        "components::page::bottom",
        "components::page::bottom_framed",
        "components::page::left",
        "components::page::left_framed",
        "components::page::right",
        "components::page::right_framed",
        "components::page::row_start",
        "components::page::row_end",
        "components::panel_surface::declare",
        "components::panel_surface::state",
        "components::panel_surface::apply",
        "components::panel_surface::hidden",
        "components::panel_surface::snapshot",
        "components::panel_surface::restore",
        "components::panel_surface::PanelCaps",
        "components::panel_surface::PanelVerb",
        "components::panel_surface::PanelState",
        "components::shell::band",
        "components::shell::navigation_band",
        "components::shell::Facet",
        "components::shell::Place",
        "components::shell::ShellState",
        "components::shell::ShellEvent",
        "components::chrome::show_app_name",
        "components::chrome::show_app_name_pref",
        "components::scroll::install_style",
    ],
    accessibility: &[
        "Parts are heard in the order they are drawn, so draw the page as it is read.",
        "A body or a part that is not enabled is skipped by the keyboard and said to be \
         unavailable.",
        "Page Up, Page Down, Home and End scroll the body.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "scrolling",
            title: "A band and a reading column",
            about: "The bar stays at the window's edge while the column stops at 480 points.",
            run: Window(scrolling),
        },
        Example {
            id: "over",
            title: "A part over the page",
            about: "In a corner of what the panels leave. The page under it is still used.",
            run: Window(over),
        },
        Example {
            id: "inside",
            title: "A part that scrolls inside the page",
            about: "No higher than 120 points, and as low as its content when that is less.",
            run: Part(inside),
        },
        Example {
            id: "wide",
            title: "A window over something large",
            about: "Drag or scroll any way; `visible` says what to draw.",
            run: Part(wide),
        },
    ],
    source: include_str!("page_layout.rs"),
};

// example: scrolling
fn scrolling(ctx: &Context<'_>, _state: &mut State) {
    ctx.band("status", Edge::Bottom, |ui| {
        ui.text(Token::Metadata, "40 paragraphs");
    });
    ctx.scroll_column("story", 480.0, |ui| {
        ui.title("A long story");
        for n in 1..=40 {
            ui.text(Token::Body, format!("Paragraph {n} of the story."));
        }
    });
}
// end

// example: over
fn over(ctx: &Context<'_>, state: &mut State) {
    let presses = state.count("over", 0);
    ctx.scroll_column("page", 640.0, |ui| {
        if ui.primary(140.0, "Press me") {
            *presses += 1;
        }
    });
    ctx.floating("count", Place::BottomRight(24.0, 24.0), |ui| {
        ui.popup(12.0, |ui| {
            ui.text(Token::Body, format!("Pressed {presses} times"))
        });
    });
}
// end

// example: inside
fn inside(ui: &mut Ui<'_>, state: &mut State) {
    let count = state.whole("inside rows", 4);
    ui.number("Rows", count, 1..=40, "");
    ui.scroll_up_to("inside", 120.0, |ui| {
        for n in 1..=*count {
            ui.text(Token::Body, format!("Row {n}"));
        }
    });
}
// end

// example: wide
fn wide(ui: &mut Ui<'_>, _state: &mut State) {
    let width = ui.width();
    ui.region(width, 160.0, |ui| {
        ui.pan("map", |ui| {
            let seen = ui.visible();
            ui.figure(2000.0, 1000.0, "A large plan", |canvas, room| {
                for step in 0..=40 {
                    let x = room.x + step as f32 * 50.0;
                    if x < seen.x || x > seen.right() {
                        continue;
                    }
                    let top = crate::surface::Point::new(x, room.y);
                    canvas.line(top, top.offset(0.0, room.height), 1.0, Ink::EDGE);
                }
            });
        });
    });
}
// end
