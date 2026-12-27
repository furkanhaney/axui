//! A picture that is worked on, on both backends.
use super::tests::on_each;
use super::{Bench, Kind, Mouse, Page};
use crate::app::hosted::{
    Button, Choice, Entry, Find, Key, Opened, Place, Pull, Shortcut, Wording, Work,
};
use crate::components::menu::{Item, MenuRow, RowMark};
use crate::surface::{Point, Rect};

const BOARD: Rect = Rect {
    x: 40.0,
    y: 40.0,
    width: 300.0,
    height: 200.0,
};
const AT: Point = Point { x: 100.0, y: 100.0 };

/// What the board answered on every frame it had something to say.
#[derive(Default)]
struct Told {
    works: Vec<Work>,
    off: bool,
}
impl Told {
    fn pulls(&self) -> Vec<Pull> {
        self.works.iter().filter_map(|work| work.pull).collect()
    }
    fn clicks(&self) -> Vec<(Button, Point)> {
        self.works.iter().filter_map(|work| work.clicked).collect()
    }
    fn presses(&self) -> Vec<(Button, Point)> {
        self.works.iter().filter_map(|work| work.pressed).collect()
    }
}

fn each(check: impl Fn(&mut Bench<Page<Told>>)) {
    on_each(|setup| {
        let mut bench = setup().page(Told::default(), |told, ctx| {
            ctx.body(told.off, |ui| {
                let work = ui.work_target(BOARD, "Board");
                told.works.push(work);
            });
        });
        check(&mut bench);
    });
}

const BUTTONS: [(Mouse, Button); 3] = [
    (Mouse::Main, Button::Primary),
    (Mouse::Middle, Button::Middle),
    (Mouse::Other, Button::Secondary),
];

#[test]
fn every_button_pulls_from_where_it_went_down_until_it_is_let_go() {
    each(|bench| {
        for (mouse, button) in BUTTONS {
            bench.app_mut().state.works.clear();
            bench.point_at(AT);
            bench.hold(mouse);
            for x in [103.0, 120.0, 150.0, 600.0] {
                bench.point_at(Point::new(x, 100.0));
            }
            bench.let_go(mouse);
            bench.settle();
            let told = &bench.app().state;
            assert_eq!(told.presses(), [(button, AT)]);
            assert_eq!(told.clicks(), []);
            let pulls = told.pulls();
            assert!(pulls.iter().all(|p| p.button == button && p.from == AT));
            assert_eq!(pulls.iter().filter(|p| p.began).count(), 1);
            assert!(pulls[0].began);
            assert_eq!(pulls.iter().filter(|p| p.let_go).count(), 1);
            let last = pulls.last().expect("a pull");
            assert!(last.let_go && last.at.x == 600.0, "{last:?}");
            // Every step adds up to the whole way, and none is lost.
            let way: f32 = pulls.iter().map(|p| p.moved.0).sum();
            assert_eq!(way, 500.0, "{pulls:?}");
        }
    });
}

#[test]
fn a_click_is_where_the_button_went_down_and_no_pull() {
    each(|bench| {
        for (mouse, button) in BUTTONS {
            bench.app_mut().state.works.clear();
            bench.point_at(AT);
            bench.hold(mouse);
            bench.point_at(AT.offset(2.0, 1.0));
            bench.let_go(mouse);
            bench.settle();
            let told = &bench.app().state;
            assert_eq!(told.clicks(), [(button, AT)]);
            assert_eq!(told.pulls(), []);
        }
        bench.app_mut().state.works.clear();
        bench.double_click(AT);
        let works = &bench.app().state.works;
        assert_eq!(works.iter().filter(|w| w.clicked.is_some()).count(), 2);
        assert_eq!(works.iter().filter(|w| w.double_clicked).count(), 1);
    });
}

#[test]
fn a_button_is_held_until_it_is_let_go_wherever_it_goes() {
    each(|bench| {
        for (mouse, button) in BUTTONS {
            bench.point_at(AT);
            let held = |bench: &Bench<Page<Told>>| {
                let last = bench.app().state.works.last().expect("a frame");
                last.held
            };
            assert_eq!(held(bench), None);
            bench.hold(mouse);
            assert_eq!(held(bench), Some((button, AT)));
            let away = Point::new(600.0, 100.0);
            bench.point_at(away);
            assert_eq!(held(bench), Some((button, away)));
            bench.let_go(mouse);
            assert_eq!(held(bench), None);
        }
        // One that went down beside it is not held on it.
        bench.app_mut().state.works.clear();
        bench.point_at(Point::new(600.0, 400.0));
        bench.hold(Mouse::Main);
        bench.point_at(AT);
        bench.let_go(Mouse::Main);
        assert!(bench.app().state.works.iter().all(|w| w.held.is_none()));
    });
}

#[test]
fn a_finger_that_stays_put_is_the_secondary_button_and_nothing_else() {
    each(|bench| {
        let told = |bench: &mut Bench<Page<Told>>, seconds| {
            bench.app_mut().state.works.clear();
            bench.touch(AT, seconds);
            let told = &bench.app().state;
            (told.clicks(), told.pulls())
        };
        assert_eq!(told(bench, 0.3), (vec![(Button::Primary, AT)], vec![]));
        assert_eq!(told(bench, 1.5), (vec![(Button::Secondary, AT)], vec![]));
        // It clicked while the finger was still down, and held nothing then.
        let works = &bench.app().state.works;
        let click = works.iter().position(|w| w.clicked.is_some());
        let click = click.expect("a click");
        assert!(works.len() - click > 4, "{click} of {}", works.len());
        assert!(works[click..].iter().all(|w| w.held.is_none()));
        assert!(works.iter().filter(|w| w.double_clicked).count() == 0);
        // Up before a frame could tell that it stayed: still no first button.
        bench.app_mut().state.works.clear();
        bench.touch_late(AT);
        assert_eq!(bench.app().state.clicks(), [(Button::Secondary, AT)]);
        // A slow mouse is no finger.
        bench.app_mut().state.works.clear();
        bench.point_at(AT);
        bench.hold(Mouse::Main);
        bench.steps(8);
        bench.let_go(Mouse::Main);
        assert_eq!(bench.app().state.clicks(), [(Button::Primary, AT)]);
        // Nor is a finger that went somewhere a click of any kind.
        bench.app_mut().state.works.clear();
        bench.at_once(|bench| bench.touch_down(AT));
        bench.point_at(AT.offset(60.0, 0.0));
        bench.steps(8);
        bench.let_go(Mouse::Main);
        assert_eq!(bench.app().state.clicks(), []);
        assert_eq!(
            bench
                .app()
                .state
                .pulls()
                .iter()
                .filter(|p| p.let_go)
                .count(),
            1
        );
    });
}

#[test]
fn a_board_with_the_keyboard_has_no_use_for_enter() {
    on_each(|setup| {
        let mut bench = setup().page((false, false), |told: &mut (bool, bool), ctx| {
            ctx.body(false, |ui| {
                ui.work_target(BOARD, "Board");
                ui.space(280.0);
                told.1 = ui.button(80.0, "Go");
            });
            told.0 = ctx.control_focused();
        });
        bench.focus("Board");
        assert!(bench.part("Board").focused && !bench.app().state.0);
        bench.focus("Go");
        assert!(bench.app().state.0);
    });
}

#[test]
fn a_line_too_long_for_its_room_ends_in_an_ellipsis() {
    use crate::surface::{Ink, Pictures as _, Side, Style};
    const LONG: &str = "Quite a long name for so small a picture";
    on_each(|setup| {
        let bench = setup().page(0.0, |whole: &mut f32, ctx| {
            ctx.body(false, |ui| {
                ui.paint(BOARD, &mut |canvas| {
                    let ink = Ink::STRONG;
                    *whole = canvas.measure(Style::Body, LONG).0;
                    let mut cut = |y, side, width| {
                        let sides = (side, Side::Middle);
                        let at = Point::new(180.0, y);
                        canvas.write_cut(at, sides, Style::Body, width, LONG, ink);
                    };
                    cut(60.0, Side::Start, 100.0);
                    cut(100.0, Side::Middle, 100.0);
                    cut(140.0, Side::End, 100.0);
                    cut(180.0, Side::Start, 900.0);
                });
            });
        });
        let drawn = bench.drawn();
        assert_eq!(drawn.len(), 4);
        for (line, left) in drawn.iter().zip([180.0, 130.0, 80.0]) {
            assert!(line.words.starts_with("Quite"), "{line:?}");
            let (rect, right) = (line.rect, left + 100.0);
            assert!(rect.x >= left - 1.0 && rect.right() <= right + 1.0);
            assert!(rect.width > 70.0, "{line:?}");
        }
        assert!((drawn[3].rect.width - bench.app().state).abs() < 2.0);
    });
}

#[test]
fn an_image_handed_over_is_shown_on_every_frame() {
    use crate::app::hosted::{Image, Laid};
    on_each(|setup| {
        let image = Image::new(4, 2, vec![255; 32]).expect("it fits");
        let mut bench = setup().page(image.handed_over(), |image, ctx| {
            assert!(ctx.image_side() >= 1024);
            ctx.copy_image(image);
            ctx.body(false, |ui| {
                ui.image_at(BOARD, image);
                let laid = Laid {
                    turns: 1,
                    opacity: 90,
                    ..Laid::default()
                };
                ui.image_laid_at(BOARD.inset(20.0), image, laid);
            });
        });
        let was = bench.pictures().to_vec();
        assert_eq!(was.len(), 2);
        assert!(was[0].is(&was[1]) && was[1].rect == BOARD.inset(20.0));
        assert!(bench.app_mut().state.set(1, 1, vec![9; 4]));
        bench.settle();
        assert_eq!(bench.pictures().len(), 2);
        assert!(bench.app().state.pixels().is_empty());
        assert!(bench.copied_image().is_none());
    });
}

#[test]
fn the_wheel_turns_or_zooms_and_a_board_switched_off_hears_nothing() {
    each(|bench| {
        bench.point_at(AT);
        bench.app_mut().state.works.clear();
        bench.wheel(0.0, -30.0);
        bench.pinch(1.5);
        let works = &bench.app().state.works;
        let wheel: f32 = works.iter().map(|w| w.wheel).sum();
        let zoom: f32 = works.iter().map(|w| w.zoom).product();
        assert!(wheel < 0.0, "{wheel}");
        assert!((zoom - 1.5).abs() < 0.01, "{zoom}");
        assert!(works.iter().all(|w| w.wheel == 0.0 || w.zoom == 1.0));
        bench.app_mut().state.off = true;
        bench.settle();
        bench.app_mut().state.works.clear();
        bench.drag(AT, AT.offset(80.0, 0.0));
        bench.click(AT);
        bench.wheel(0.0, -30.0);
        let works = &bench.app().state.works;
        assert!(works.iter().all(|work| *work == Work::default()));
    });
}

#[test]
fn a_menu_opens_where_the_board_was_clicked_and_goes_away() {
    #[derive(Default)]
    struct Shown {
        opened: Opened,
        chosen: Vec<String>,
        ask: Option<Point>,
    }
    on_each(|setup| {
        let mut bench = setup().page(Shown::default(), |shown, ctx| {
            ctx.body(false, |ui| {
                let work = ui.work_target(BOARD, "Board");
                let other = |(button, _): &(Button, Point)| *button == Button::Secondary;
                let at = work.clicked.filter(other).map(|(_, at)| at);
                let items = [
                    Item::Heading("Vertex"),
                    MenuRow::new("split", "Split")
                        .about("Gives each its own")
                        .into(),
                    Item::Separator,
                    MenuRow::new("delete", "Delete")
                        .unless(Some("It is locked"))
                        .into(),
                ];
                shown.opened = ui.menu_at("board", at.or(shown.ask.take()), &items);
                shown.chosen.extend(shown.opened.chosen.clone());
            });
        });
        assert!(!bench.has("Split") && !bench.app().state.opened.open);
        bench.click_with(Mouse::Other, AT);
        assert!(bench.app().state.opened.open);
        let row = bench.part("Split");
        assert_eq!(row.about.as_deref(), Some("Gives each its own"));
        assert!(
            row.rect.x >= AT.x && row.rect.x < AT.x + 20.0,
            "{:?}",
            row.rect
        );
        assert!(
            row.rect.y >= AT.y && row.rect.y < AT.y + 60.0,
            "{:?}",
            row.rect
        );
        // A row that refuses leaves it open.
        bench.press("Delete");
        assert!(bench.app().state.opened.open && bench.app().state.chosen.is_empty());
        bench.press("Split");
        assert!(!bench.has("Split") && !bench.app().state.opened.open);
        assert_eq!(bench.app().state.chosen, ["split"]);
        // Again elsewhere, and away with Escape or a press beside it.
        let second = AT.offset(120.0, 40.0);
        bench.click_with(Mouse::Other, second);
        assert!(bench.part("Split").rect.x >= second.x);
        bench.key(Shortcut::Plain, Key::Escape);
        assert!(!bench.has("Split") && !bench.app().state.opened.open);
        bench.click_with(Mouse::Other, AT);
        assert!(bench.has("Split"));
        bench.click(Point::new(600.0, 400.0));
        assert!(!bench.has("Split") && !bench.app().state.opened.open);
        // Opened from the keyboard, its first row has it.
        bench.app_mut().state.ask = Some(AT);
        bench.settle();
        assert_eq!(bench.focused().map(|p| p.name.as_str()), Some("Split"));
        assert_eq!(bench.app().state.chosen, ["split"]);
    });
}

#[test]
fn a_picture_too_large_for_the_card_is_shown_all_the_same() {
    use crate::app::hosted::Image;
    on_each(|setup| {
        let image = Image::new(40_000, 2, [90, 90, 90, 255].repeat(80_000)).expect("it fits");
        let bench = setup().page(image, |image, ctx| {
            ctx.body(false, |ui| ui.image_at(BOARD, image));
        });
        let shown = bench.pictures();
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].rect, BOARD);
    });
}

/// Two parts over the page, the second kept off the first.
#[derive(Default)]
struct Over {
    first: Option<Rect>,
    second: Option<Rect>,
    contrast: f64,
    open: bool,
    sheet: bool,
    pressed: usize,
}

#[test]
fn parts_over_the_page_say_where_they_stand_and_stay_under_a_sheet() {
    on_each(|setup| {
        let mut bench = setup().page(Over::default(), |over, ctx| {
            ctx.body(false, |_| {});
            let under = Place::Under(Point::new(50.0, 60.0));
            let first = ctx.floating("first", under, |ui| {
                ui.region(120.0, 70.0, |ui| {
                    over.pressed += usize::from(ui.button(80.0, "Under"));
                });
            });
            let above = Place::Over(Point::new(first.right() + 8.0, 200.0));
            let second = ctx.floating("second", above, |ui| {
                ui.region(90.0, 40.0, |ui| ui.label("Second"));
            });
            (over.first, over.second) = (Some(first), Some(second));
            ctx.sheet("sheet", "Sheet", &mut over.sheet, |ui| ui.label("On top"));
        });
        bench.settle();
        let rect = |x, y, width, height| Rect {
            x,
            y,
            width,
            height,
        };
        let over = &bench.app().state;
        assert_eq!(over.first, Some(rect(50.0, 60.0, 120.0, 70.0)));
        assert_eq!(over.second, Some(rect(178.0, 160.0, 90.0, 40.0)));
        let button = bench.part("Under").rect.center();
        bench.click(button);
        assert_eq!(bench.app().state.pressed, 1);
        bench.app_mut().state.sheet = true;
        bench.settle();
        bench.click(button);
        assert_eq!(bench.app().state.pressed, 1, "the sheet lies over it");
    });
}

#[test]
fn a_number_whose_label_is_elsewhere_is_heard_by_it_and_a_fold_keeps_its_note() {
    on_each(|setup| {
        let mut bench = setup().page(Over::default(), |over, ctx| {
            ctx.body(false, |ui| {
                ui.fold_noted("View", "Active", &mut over.open, |ui| {
                    let wording = Wording {
                        show: &|v| format!("{v:.1}"),
                        read: &|s| s.parse().ok(),
                    };
                    ui.quantity_alone("Contrast", &mut over.contrast, 0.0..=4.0, 0.1, wording);
                });
            });
        });
        assert!(bench.shows("Active") && !bench.has("Contrast"));
        bench.press("View");
        bench.settle();
        assert!(bench.app().state.open && bench.shows("Active"));
        assert!(bench.has("Contrast") && !bench.shows("Contrast"));
        bench.fill("Contrast", "2.5");
        bench.settle();
        assert_eq!(bench.app().state.contrast, 2.5);
    });
}

/// A search with what it found under it, and what was gone to.
#[derive(Default)]
struct Finder {
    words: String,
    field: Rect,
    list: Rect,
    focused: bool,
    down: usize,
    bar: Rect,
}

#[test]
fn a_search_of_the_pages_own_has_its_words_and_hangs_a_list_under_itself() {
    on_each(|setup| {
        let mut bench = setup().page(Finder::default(), |finder, ctx| {
            ctx.body(false, |ui| {
                ui.row(|ui| {
                    let find = Find {
                        hint: "Search\u{2026}",
                        clear: Some("Clear filter"),
                        ..Find::new("Search everything")
                    };
                    let field = ui.find(200.0, find, &mut finder.words);
                    (finder.field, finder.focused) = (field.rect, field.focused);
                    ui.region(50.0, 30.0, |ui| finder.bar = ui.room());
                });
            });
            if finder.focused && ctx.consume(Shortcut::Plain, Key::ArrowDown) {
                finder.down += 1;
            }
            if !finder.words.is_empty() {
                let under = Point::new(finder.field.x, finder.field.bottom() + 5.0);
                finder.list = ctx.floating("found", Place::Under(under), |ui| {
                    ui.region(240.0, 60.0, |ui| ui.label("Tasks"));
                });
            }
        });
        bench.settle();
        let before = bench.app().state.field;
        assert_eq!((before.width, before.height), (200.0, 30.0));
        assert!(bench.app().state.bar.x >= before.right());
        assert!(!bench.app().state.focused);
        bench.fill("Search everything", "ta");
        bench.settle();
        assert!(bench.shows("Tasks") && bench.app().state.focused);
        bench.key(Shortcut::Plain, Key::ArrowDown);
        let finder = &bench.app().state;
        assert_eq!((finder.field, finder.down), (before, 1));
        assert_eq!(finder.list.x, before.x);
        assert_eq!(finder.list.y, before.bottom() + 5.0);
        bench.press("Clear filter");
        bench.settle();
        assert!(bench.app().state.words.is_empty() && !bench.shows("Tasks"));
    });
}

#[test]
fn a_large_search_is_taller_and_works_as_the_small_one() {
    on_each(|setup| {
        let mut bench = setup().page(Finder::default(), |finder, ctx| {
            ctx.body(false, |ui| {
                let find = Find::new("Search apps");
                finder.field = ui.find_large(400.0, find, &mut finder.words).rect;
            });
        });
        bench.settle();
        let field = bench.app().state.field;
        assert_eq!((field.width, field.height), (400.0, 44.0));
        bench.fill("Search apps", "ta");
        bench.settle();
        assert_eq!(bench.app().state.words, "ta");
        bench.press("Clear search");
        bench.settle();
        assert!(bench.app().state.words.is_empty());
    });
}

/// A colour, a switch that may refuse, and buttons that wrap.
#[derive(Default)]
struct Tools {
    rgba: [u8; 4],
    why: Option<&'static str>,
    switched: usize,
}

fn tools(tools: &mut Tools, ctx: &crate::app::hosted::Context<'_>) {
    ctx.body(false, |ui| {
        ui.color_and_opacity("Ink", &mut tools.rgba);
        let paint = |_: &mut dyn crate::surface::Canvas, _, _| {};
        let on = ui.painted_toggle_unless(tools.why, 30.0, 18.0, "Complete", false, paint);
        tools.switched += usize::from(on);
        ui.column(200.0, |ui| {
            ui.wrapped(6.0, |ui| {
                for name in ["One", "Two", "Three"] {
                    ui.tip("What it is", |ui| {
                        ui.button(80.0, name);
                    });
                }
            });
        });
    });
}

#[test]
fn a_colour_seen_through_is_picked_from_a_picture_and_keeps_its_opacity() {
    on_each(|setup| {
        let first = Tools {
            rgba: [200, 40, 40, 90],
            ..Tools::default()
        };
        let mut bench = setup().page(first, tools);
        bench.press("Ink");
        bench.settle();
        assert_eq!(bench.app().state.rgba, [200, 40, 40, 90], "only opened");
        let red = bench.part("Red").rect;
        bench.click(Point::new(red.x + 20.0, red.y - 100.0));
        bench.settle();
        let [r, g, b, a] = bench.app().state.rgba;
        assert_ne!([r, g, b], [200, 40, 40]);
        assert_eq!(a, 90);
    });
}

#[test]
fn a_painted_switch_refuses_with_its_reason() {
    on_each(|setup| {
        let mut bench = setup().page(Tools::default(), tools);
        bench.press("Complete");
        assert_eq!(bench.app().state.switched, 1);
        bench.app_mut().state.why = Some("Nothing is drawn yet");
        bench.settle();
        let part = bench.part("Complete");
        assert!(part.off && part.on == Some(false), "{part:?}");
        bench.click(part.rect.center());
        bench.settle();
        assert_eq!(bench.app().state.switched, 1);
    });
}

#[test]
fn parts_with_a_tip_go_on_to_the_next_line() {
    on_each(|setup| {
        let bench = setup().page(Tools::default(), tools);
        let [one, two, three] = ["One", "Two", "Three"].map(|name| bench.part(name).rect);
        assert_eq!((two.y, two.x), (one.y, one.right() + 6.0));
        assert_eq!((three.x, three.y), (one.x, one.bottom() + 6.0));
    });
}

#[test]
fn a_card_that_is_on_or_off_is_heard_so_and_keeps_its_own_button() {
    on_each(|setup| {
        let mut bench = setup().page((false, 0), |(on, copies), ctx| {
            ctx.body(false, |ui| {
                let card = ui.handle_toggle(60.0, "Include Fish", *on, &[], |ui| {
                    ui.label("Fish");
                    *copies += usize::from(ui.button(80.0, "Recolour"));
                });
                *on ^= card.clicked;
            });
        });
        let card = |bench: &Bench<_>| {
            let part = bench.part("Include Fish");
            (part.kind, part.on)
        };
        assert_eq!(card(&bench), (Kind::Check, Some(false)));
        bench.focus("Include Fish");
        bench.key(Shortcut::Plain, Key::Space);
        assert_eq!(card(&bench), (Kind::Check, Some(true)));
        bench.press("Recolour");
        assert_eq!(bench.app().state, (true, 1));
    });
}

#[test]
fn a_spaced_column_keeps_its_own_gap_and_the_page_its_own() {
    on_each(|setup| {
        let bench = setup().page((), |(), ctx| {
            ctx.body(false, |ui| {
                ui.column_spaced(200.0, 0.0, |ui| {
                    ui.button(80.0, "One");
                    ui.button(80.0, "Two");
                });
                ui.column(200.0, |ui| {
                    ui.button(80.0, "Three");
                    ui.button(80.0, "Four");
                });
            });
        });
        let apart =
            |above: &str, below: &str| bench.part(below).rect.y - bench.part(above).rect.bottom();
        assert!(apart("One", "Two").abs() < 0.6, "{}", apart("One", "Two"));
        assert!(apart("Three", "Four") > 2.0, "{}", apart("Three", "Four"));
    });
}

#[test]
fn a_seek_bar_goes_to_the_cell_that_is_pointed_at_or_typed() {
    on_each(|setup| {
        let mut bench = setup().page((0, Vec::new()), |(at, painted), ctx| {
            ctx.body(false, |ui| {
                let shown = |cell: usize| format!("Frame {} of 5", cell + 1);
                let mut seen = 0;
                let next = ui.seek_bar(20.0, "Timeline", (*at, 5), shown, |_, _, at| seen = at);
                painted.push(seen);
                if let Some(next) = next {
                    *at = next;
                }
            });
        });
        let heard = |bench: &Bench<_>| {
            let part = bench.part("Timeline");
            (part.kind, part.value)
        };
        let at = |cell: usize| (Kind::Slider, Some(format!("Frame {} of 5", cell + 1)));
        assert_eq!(heard(&bench), at(0));
        let room = bench.part("Timeline").rect;
        let spot = |part: f32| Point::new(room.x + room.width * part, room.center().y);
        // Just before the end of the fourth cell, which is not rounded up.
        bench.click(spot(0.79));
        assert_eq!(bench.app().state.0, 3);
        assert_eq!(heard(&bench), at(3));
        // One press goes one cell, and no further than the last.
        bench.focus("Timeline");
        bench.key(Shortcut::Plain, Key::ArrowLeft);
        assert_eq!(bench.app().state.0, 2);
        bench.key(Shortcut::Plain, Key::End);
        bench.key(Shortcut::Plain, Key::ArrowRight);
        assert_eq!(bench.app().state.0, 4);
        bench.key(Shortcut::Plain, Key::Home);
        assert_eq!(heard(&bench), at(0));
        assert_eq!(bench.app().state.1.last(), Some(&0));
        bench.drag(spot(0.1), spot(0.92));
        assert_eq!(heard(&bench), at(4));
    });
}

#[test]
fn a_seek_bar_without_cells_is_only_painted() {
    on_each(|setup| {
        let bench = setup().page((None, 0), |(chosen, painted), ctx| {
            ctx.body(false, |ui| {
                let paint = |_: &mut dyn crate::surface::Canvas, _, _| *painted += 1;
                *chosen = ui.seek_bar(20.0, "Timeline", (0, 0), |_| String::new(), paint);
            });
        });
        assert_eq!(bench.app().state.0, None);
        assert!(bench.app().state.1 > 0);
        assert!(!bench.has("Timeline"));
    });
}

#[test]
fn a_painted_button_that_refuses_stays_a_button_and_does_nothing() {
    on_each(|setup| {
        let mut bench = setup().page((None, 0), |(why, runs), ctx| {
            ctx.body(false, |ui| {
                let pressed = ui.painted_unless(*why, 90.0, 30.0, "Segment", |_, _, _| {});
                *runs += usize::from(pressed);
            });
        });
        bench.press("Segment");
        assert_eq!(bench.app().state.1, 1);
        bench.app_mut().state.0 = Some("Load a model first");
        bench.settle();
        assert_eq!(bench.part("Segment").kind, Kind::Button);
        bench.press("Segment");
        assert_eq!(bench.app().state.1, 1);
    });
}

#[test]
fn a_wide_choice_fills_its_room_and_a_plain_one_does_not() {
    on_each(|setup| {
        let bench = setup().page((), |(), ctx| {
            ctx.body(false, |ui| {
                ui.column(400.0, |ui| {
                    ui.choose(Choice::new("Plain", &["A", "B"], Some(0)));
                    ui.choose(Choice::new("Wide", &["A", "B"], Some(0)).wide());
                });
            });
        });
        let wide = |name: &str| bench.part(name).rect.width.round();
        assert_eq!((wide("Plain"), wide("Wide")), (240.0, 400.0));
    });
}

#[test]
fn a_menu_row_with_a_box_is_heard_as_a_switch_and_says_what_it_does() {
    on_each(|setup| {
        let mut bench = setup().page(false, |on, ctx| {
            ctx.body(false, |ui| {
                let row = MenuRow::new("solo", "Solo")
                    .mark(RowMark::Tick(*on))
                    .about("Shows only this class");
                let picked = ui.menu("More", &[Item::Row(row)], |ui| ui.button(80.0, "More"));
                *on ^= picked.is_some();
            });
        });
        for on in [false, true] {
            bench.press("More");
            bench.settle();
            let row = bench.part("Solo");
            assert_eq!((row.kind, row.on), (Kind::Check, Some(on)));
            assert_eq!(row.about.as_deref(), Some("Shows only this class"));
            bench.press("Solo");
            bench.settle();
            assert_eq!(bench.app().state, !on);
        }
    });
}

#[test]
fn a_title_is_typed_where_it_stands_and_larger_than_a_plain_name() {
    on_each(|setup| {
        let state = ("Fish".to_owned(), "Fish".to_owned());
        let mut bench = setup().page(state, |(plain, title), ctx| {
            ctx.body(false, |ui| {
                ui.enter(Entry::new("Plain", 120.0).bare(), plain);
                ui.enter(Entry::new("Title", 120.0).title(), title);
            });
        });
        let (plain, title) = (bench.part("Plain").rect, bench.part("Title").rect);
        assert!(title.height > plain.height, "{title:?} {plain:?}");
        assert_eq!(title.x, plain.x);
        bench.fill("Title", "Whale");
        assert_eq!(bench.app().state.1, "Whale");
    });
}

#[test]
fn a_key_is_held_until_it_comes_up_or_the_window_is_left() {
    on_each(|setup| {
        let mut bench = setup().page(false, |held, ctx| *held = ctx.key_held(Key::E));
        assert!(!bench.app().state);
        bench.key_down(Key::E);
        bench.steps(3);
        assert!(bench.app().state, "it is still down some frames later");
        bench.key_down(Key::A);
        assert!(bench.app().state, "another key does not let it go");
        bench.key_up(Key::E);
        assert!(!bench.app().state);
        bench.key_down(Key::E);
        bench.deactivate();
        bench.step();
        assert!(
            !bench.app().state,
            "the window that is left hears no key up"
        );
    });
}
