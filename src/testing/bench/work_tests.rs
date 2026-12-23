//! A picture that is worked on, on both backends.
use super::tests::on_each;
use super::{Bench, Mouse, Page};
use crate::app::hosted::{Button, Key, Opened, Pull, Shortcut, Work};
use crate::components::menu::{Item, MenuRow};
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
