use crate::app::hosted::{Frame, Ui};
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};
use crate::surface::{Ink, Point, Rect, Side, Style};

pub(super) const PAGE: Page = Page {
    id: "cards",
    title: "Cards",
    group: Group::Layout,
    icon: Icon::Cube,
    summary: "Raised surfaces that hold one thing each. `card` groups parts and is not \
              pressed. `painted_card` is pressed as a whole, lifts when it is pointed at, \
              and is painted by the page. `picture_card` is one choice of a few, named by \
              a drawing better than by an icon.",
    api: &[
        "Ui::card",
        "Ui::section_card",
        "Ui::framed",
        "app::hosted::Frame",
        "Ui::fact_card",
        "Ui::painted_card",
        "Ui::picture_card",
        "Ui::thumbnail",
        "Ui::columns",
    ],
    egui: &[
        "components::card",
        "components::card_bg",
        "components::card_grid",
        "components::one_level_card",
        "components::choice_card",
        "components::picture_card",
        "components::panel::selectable_card",
        "components::thumb_tile",
        "components::dashboard_card_grid",
        "components::dashboard_stat_grid",
        "components::dashboard_create_card",
        "components::dashboard_create_card_with_height",
        "components::stat_value",
        "components::hover_t",
    ],
    accessibility: &[
        "A painted card is one button with the name you give it, and has the shared focus \
         ring; Enter and Space press it.",
        "`picture_card` is named by its title and explanation and says whether it is chosen.",
        "`fact_card` is read as one text and takes no focus.",
        "The lift is decoration only: nothing shows on hover that the keyboard cannot reach.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "plain",
            title: "A card and a titled section",
            about: "As wide as their room; the parts inside flow as on the page.",
            run: Part(plain),
        },
        Example {
            id: "clickable",
            title: "A card that is pressed",
            about: "You get its room and whether it is pointed at, and paint the rest.",
            run: Part(clickable),
        },
        Example {
            id: "pictures",
            title: "Choose by picture",
            about: "Paint the choice in the ink you are given: the chosen card's is the accent.",
            run: Part(pictures),
        },
        Example {
            id: "facts",
            title: "Cards that only say something",
            about: "In columns that share the width.",
            run: Part(facts),
        },
        Example {
            id: "own",
            title: "A frame of your own",
            about: "Ground, edge, corner and padding, all in the theme's inks.",
            run: Part(own),
        },
    ],
    source: include_str!("cards.rs"),
};

// example: plain
fn plain(ui: &mut Ui<'_>, _state: &mut State) {
    ui.card(|ui| {
        ui.text(Token::CardTitle, "Backups");
        ui.text(Token::Body, "The last one was made this morning.");
    });
    ui.section_card(Some(Icon::Gauge), "Display", |ui| {
        ui.fact("Resolution", "2560 × 1440");
        ui.fact("Refresh rate", "144 Hz");
    });
}
// end

// example: clickable
fn clickable(ui: &mut Ui<'_>, state: &mut State) {
    let opened = state.count("opened", 0);
    let note = format!("opened {opened} times");
    let pressed = ui.painted_card(280.0, 84.0, "Open Night sky", |canvas, room, row| {
        let start = (Side::Start, Side::Middle);
        let title = Point::new(room.x + 16.0, room.center().y - 10.0);
        let under = title.offset(0.0, 20.0);
        let ink = if row.pointed {
            Ink::ACCENT
        } else {
            Ink::STRONG
        };
        canvas.write(title, start, Style::Heading, 1.0, "Night sky", ink);
        canvas.write(under, start, Style::Note, 1.0, &note, Ink::DIM);
    });
    if pressed {
        *opened += 1;
    }
}
// end

// example: pictures
fn pictures(ui: &mut Ui<'_>, state: &mut State) {
    let size = state.pick("board");
    let boards = [(4, "A quick one"), (8, "The usual"), (12, "A long sitting")];
    ui.row(|ui| {
        for (i, (side, about)) in boards.into_iter().enumerate() {
            let title = format!("{side} × {side}");
            let chosen = *size == i;
            let pressed = ui.picture_card((170.0, 180.0), &title, about, chosen, |c, room, ink| {
                let step = room.width / side as f32;
                for k in 0..=side {
                    let t = k as f32 * step;
                    let (x, y) = (room.x + t, room.y + t);
                    c.line(Point::new(room.x, y), Point::new(room.right(), y), 1.0, ink);
                    c.line(
                        Point::new(x, room.y),
                        Point::new(x, room.bottom()),
                        1.0,
                        ink,
                    );
                }
            });
            if pressed {
                *size = i;
            }
        }
    });
}
// end

// example: facts
fn facts(ui: &mut Ui<'_>, _state: &mut State) {
    let facts = [("128", "Files"), ("14", "Folders"), ("0", "Errors")];
    ui.columns(facts.len(), |ui, i| {
        let (value, label) = facts[i];
        let width = ui.width();
        ui.fact_card(width, 76.0, &format!("{label}: {value}"), |canvas, room| {
            let half = Rect {
                height: room.height / 2.0,
                ..room
            };
            let under = half.center().offset(0.0, half.height);
            canvas.styled(
                half.center().offset(0.0, 4.0),
                Style::Section,
                1.0,
                value,
                Ink::STRONG,
            );
            canvas.styled(under, Style::Note, 1.0, label, Ink::DIM);
        });
    });
}
// end

// example: own
fn own(ui: &mut Ui<'_>, _state: &mut State) {
    let frame = Frame {
        ground: Ink::ACCENT_SOFT,
        edge: Some(Ink::ACCENT),
        radius: 12.0,
        padding: 16.0,
    };
    ui.framed(frame, |ui| {
        ui.text(Token::Body, "New: your notes can hold pictures.");
    });
}
// end
