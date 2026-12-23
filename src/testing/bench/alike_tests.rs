//! What the interface promises of how a page looks and reads, tried on every
//! backend: each of these was once drawn differently by one of them.
use super::tests::on_each;
use super::*;

/// Where the middle of a part is, from the top.
fn middle<A: App + 'static>(bench: &Bench<A>, name: &str) -> f32 {
    bench.part(name).rect.center().y
}

#[test]
fn a_strip_stands_level_with_its_neighbours_and_adds_nothing_to_the_row() {
    on_each(|setup| {
        let bench = setup().page((), |(), ctx| {
            ctx.body(false, |ui| {
                ui.row(|ui| {
                    ui.button(90.0, "Before");
                    ui.segments(&[("Day", true), ("Week", false)]);
                    ui.button(90.0, "Beside");
                });
                ui.button(90.0, "Under");
                ui.trailing(|ui| {
                    ui.segments(&[("Left", true), ("Right", false)]);
                });
            });
        });
        let before = bench.part("Before").rect;
        for name in ["Day", "Week", "Beside"] {
            assert!(
                (middle(&bench, name) - before.center().y).abs() < 0.6,
                "{name}"
            );
        }
        let tallest = before.height.max(bench.part("Day").rect.height);
        let next = bench.part("Under").rect.y;
        let top = before.y.min(bench.part("Day").rect.y);
        assert!(
            (next - top - tallest - 3.0).abs() < 0.6,
            "{next} {top} {tallest}"
        );
        // They read from the left in a row that fills from the right too.
        assert!(bench.part("Left").rect.x < bench.part("Right").rect.x);
    });
}

#[test]
fn a_row_stands_its_parts_on_its_middle_whatever_comes_first() {
    on_each(|setup| {
        let mut bench = setup().page(70.0, |tall, ctx| {
            ctx.body(false, |ui| {
                ui.row(|ui| {
                    ui.button(60.0, "Small");
                    ui.separator();
                    ui.row(|ui| {
                        ui.button(60.0, "Within");
                        ui.region(40.0, 34.0, |ui| ui.space(1.0));
                    });
                    ui.region(40.0, *tall, |ui| ui.space(1.0));
                    ui.trailing(|ui| {
                        ui.button(60.0, "End");
                    });
                });
                ui.button(60.0, "Under");
            });
        });
        let faults = |bench: &Bench<_>, tall: f32| {
            let line = middle(bench, "Small");
            for name in ["Within", "End"] {
                assert!((middle(bench, name) - line).abs() < 0.6, "{name} {tall}");
            }
            let under = bench.part("Under").rect.y;
            assert!(
                (under - line - tall / 2.0 - 3.0).abs() < 1.1,
                "{under} {line} {tall}"
            );
        };
        faults(&bench, 70.0);
        // It grows and becomes lower with what is in it.
        for tall in [90.0, 40.0, 130.0] {
            bench.app_mut().state = tall;
            bench.settle();
            faults(&bench, tall);
        }
    });
}

#[test]
fn a_row_tells_the_height_left_below_its_top() {
    on_each(|setup| {
        let bench = setup().page((0.0, 0.0), |(within, page), ctx| {
            ctx.body(false, |ui| {
                *page = ui.height();
                ui.row(|ui| {
                    ui.button(60.0, "Small");
                    ui.region(40.0, 50.0, |ui| ui.space(1.0));
                    *within = ui.height();
                });
            });
        });
        let (within, page) = bench.app().state;
        assert_eq!(within, page);
    });
}
