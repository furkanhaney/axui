//! A strip whose size is the app's, on both backends.
use super::tests::on_each;
use super::{Bench, Mouse, Page};
use crate::app::hosted::{Row, Strip, Wall};
use crate::design::icons::Icon;
use crate::surface::{Ink, Point, Rect};

const NARROW: f32 = 40.0;
const REST: f32 = 160.0;

/// An app whose strip rests at one size and shuts when it is pushed in.
struct Shell {
    wall: Wall,
    size: f32,
    asked: Vec<f32>,
    strip: Rect,
    body: Rect,
    row: Row,
    gone: usize,
    pressed: usize,
}
impl Shell {
    fn at(wall: Wall) -> Self {
        let none = Rect {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        };
        Shell {
            wall,
            size: REST,
            asked: Vec::new(),
            strip: none,
            body: none,
            row: Row::default(),
            gone: 0,
            pressed: 0,
        }
    }
}

fn each(wall: Wall, check: impl Fn(&mut Bench<Page<Shell>>)) {
    on_each(|setup| {
        let mut bench = setup().page(Shell::at(wall), |shell, ctx| {
            let strip = Strip {
                wall: shell.wall,
                size: shell.size,
                ground: Ink::WELL,
                ruled: true,
            };
            let wanted = ctx.strip("places", strip, |ui| {
                shell.strip = ui.room();
                let folded = shell.size < REST;
                shell.row = ui.nav_row(Icon::House, "Home", true, folded);
                shell.gone += usize::from(shell.row.clicked);
                // Wider than any strip: it is cut, and makes nothing wider.
                ui.region(2000.0, 20.0, |ui| ui.label("Long"));
            });
            if let Some(wanted) = wanted {
                shell.asked.push(wanted);
                shell.size = if wanted < REST - 10.0 {
                    NARROW
                } else if wanted <= REST + 10.0 {
                    REST
                } else {
                    wanted.min(300.0)
                };
            }
            ctx.body(false, |ui| {
                shell.body = ui.room();
                shell.pressed += usize::from(ui.button(80.0, "Go"));
            });
        });
        bench.settle();
        check(&mut bench);
    });
}

/// The strip's edge towards the page, and the way that makes it larger.
fn edge(shell: &Shell) -> (Point, (f32, f32)) {
    let (r, middle) = (shell.strip, 200.0);
    match shell.wall {
        Wall::Left => (Point::new(r.right() - 1.0, middle), (1.0, 0.0)),
        Wall::Right => (Point::new(r.x + 1.0, middle), (-1.0, 0.0)),
        Wall::Top => (Point::new(middle, r.bottom() - 1.0), (0.0, 1.0)),
        Wall::Bottom => (Point::new(middle, r.y + 1.0), (0.0, -1.0)),
    }
}

#[test]
fn a_strip_is_pulled_to_the_size_its_app_makes_of_it() {
    for wall in [Wall::Left, Wall::Right, Wall::Top, Wall::Bottom] {
        each(wall, |bench| {
            let (from, way) = edge(&bench.app().state);
            let to = |by: f32| from.offset(way.0 * by, way.1 * by);
            let size = |bench: &Bench<Page<Shell>>| {
                let shell = &bench.app().state;
                let r = shell.strip;
                let drawn = match shell.wall {
                    Wall::Left | Wall::Right => r.width,
                    Wall::Top | Wall::Bottom => r.height,
                };
                assert_eq!(drawn, shell.size, "{:?}", shell.wall);
                drawn
            };
            assert_eq!(size(bench), REST);
            bench.point_at(from);
            bench.settle();
            assert!(bench.app().state.asked.is_empty(), "only pointed at");
            bench.hold(Mouse::Main);
            for (by, then) in [
                (8.0, REST),
                (60.0, 220.0),
                (-30.0, NARROW),
                (-90.0, NARROW),
                // In one pull it opens again, and stops where it must.
                (-6.0, REST),
                (400.0, 300.0),
            ] {
                bench.point_at(to(by));
                bench.settle();
                let last = bench.app().state.asked.last().copied();
                let wanted = (REST + by).max(0.0);
                assert!(
                    last.is_some_and(|last| (last - wanted).abs() < 0.01),
                    "{wall:?} by {by}: {last:?}"
                );
                assert_eq!(size(bench), then, "{wall:?} by {by}");
            }
            bench.let_go(Mouse::Main);
            bench.settle();
            let said = bench.app().state.asked.len();
            bench.point_at(to(0.0));
            bench.settle();
            assert_eq!(bench.app().state.asked.len(), said, "let go");
            assert_eq!(size(bench), 300.0);
        });
    }
}

#[test]
fn a_shut_strip_is_pulled_open_and_leaves_the_page_its_presses() {
    each(Wall::Top, |bench| {
        bench.app_mut().state.size = 1.0;
        bench.settle();
        bench.press("Go");
        assert_eq!(bench.app().state.pressed, 1);
        bench.drag(Point::new(200.0, 3.0), Point::new(200.0, 158.0));
        bench.settle();
        assert_eq!(bench.app().state.size, REST);
    });
}

#[test]
fn a_folded_place_keeps_its_name_and_says_it_is_pointed_at() {
    each(Wall::Left, |bench| {
        for size in [REST, NARROW] {
            bench.app_mut().state.size = size;
            bench.leave();
            bench.settle();
            assert!(!bench.app().state.row.pointed);
            let home = bench.part("Home");
            assert!(home.rect.width <= size, "{size}: {:?}", home.rect);
            bench.point_at(home.rect.center());
            bench.settle();
            assert!(bench.app().state.row.pointed);
            let gone = bench.app().state.gone;
            bench.press("Home");
            assert_eq!(bench.app().state.gone, gone + 1);
        }
    });
}
