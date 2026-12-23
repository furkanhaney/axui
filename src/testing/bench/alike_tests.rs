//! What the interface promises of how a page looks and reads, tried on every
//! backend: each of these was once drawn differently by one of them.
use super::tests::on_each;
use super::*;
use crate::app::hosted::{Caret, Document};
use crate::design::palette;
use crate::surface::Ink;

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
                        // It learns its height after the row learned its own.
                        ui.row(|ui| {
                            ui.stack(|ui| ui.region(20.0, 38.0, |ui| ui.space(1.0)));
                            ui.region(20.0, 30.0, |ui| ui.space(1.0));
                        });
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

#[test]
fn one_part_too_wide_moves_and_cuts_nothing_else() {
    fn page(ui: &mut crate::app::hosted::Ui<'_>, wide: f32, part: &str) {
        ui.row(|ui| {
            for i in 0..4 {
                ui.button(wide / 4.0, &format!("{part} {i}"));
            }
        });
        ui.columns(2, |ui, i| {
            let width = if i == 0 { wide } else { 30.0 };
            ui.button(width, &format!("{part} column {i}"));
        });
        ui.trailing(|ui| {
            ui.button(60.0, &format!("{part} end"));
        });
        ui.centered(|ui| {
            ui.button(60.0, &format!("{part} middle"));
        });
        ui.wrapped(8.0, |ui| {
            for i in 0..5 {
                ui.button(90.0, &format!("{part} wraps {i}"));
            }
        });
        ui.card(|ui| {
            ui.fill_width();
            ui.button(wide, &format!("{part} carded"));
        });
        ui.separator();
        ui.button(ui.width(), &format!("{part} filling"));
    }
    on_each(|setup| {
        // What must be the same whether the row, the card and the column are
        // too wide or not.
        let kept = |wide: f32| {
            let mut bench = setup().size(400.0, 1200.0).page(wide, |wide, ctx| {
                ctx.scroll("page", false, |ui| page(ui, *wide, "Page"));
                ctx.dialog("d", "Asks", 300.0, |ui| page(ui, *wide, "Dialog"));
            });
            bench.settle();
            let names = ["end", "middle", "wraps 0", "wraps 3", "wraps 4", "filling"];
            let places = ["Page", "Dialog"].into_iter().flat_map(|part| {
                let bench = &bench;
                names.map(|name| {
                    (
                        format!("{part} {name}"),
                        bench.part(&format!("{part} {name}")).rect,
                    )
                })
            });
            places.collect::<Vec<_>>()
        };
        let (fits, wide) = (kept(200.0), kept(700.0));
        for ((name, a), (_, b)) in fits.iter().zip(&wide) {
            assert!(
                (a.x - b.x).abs() < 0.6 && (a.y - b.y).abs() < 0.6,
                "{name}: {a:?} {b:?}"
            );
            assert!((a.width - b.width).abs() < 0.6, "{name}: {a:?} {b:?}");
        }
    });
}

#[test]
fn what_slides_is_as_wide_as_what_is_in_it() {
    on_each(|setup| {
        let mut bench = setup().size(400.0, 300.0).page((), |(), ctx| {
            ctx.body(false, |ui| {
                ui.sliding("names", |ui| {
                    ui.row(|ui| {
                        for i in 0..8 {
                            ui.button(100.0, &format!("Name {i}"));
                        }
                    });
                });
            });
        });
        bench.point_at(bench.part("Name 1").rect.center());
        for _ in 0..10 {
            bench.wheel(-200.0, 0.0);
        }
        bench.settle();
        let last = bench.part("Name 7").rect;
        assert!(last.right() <= 400.5, "{last:?}");
    });
}

#[test]
fn a_ring_lies_half_on_each_side_of_its_radius() {
    on_each(|setup| {
        let bench = setup().page((), |(), ctx| {
            ctx.body(false, |ui| {
                ui.drawing(100.0, 100.0, |canvas, rect| {
                    canvas.ring(rect.center(), 30.0, 4.0, Ink::ACCENT);
                });
            });
        });
        let rings = bench.painted().iter().filter(|b| b.line.is_some());
        let sizes: Vec<_> = rings.map(|b| b.rect.width).collect();
        assert_eq!(sizes, [64.0]);
    });
}

/// The words of a page of one document, `lines` long.
fn document(setup: &dyn Fn() -> Setup, lines: usize) -> Bench<Page<(String, Caret)>> {
    let text = (0..lines).map(|i| format!("line {i}")).collect::<Vec<_>>();
    let page = (text.join("\n"), Caret::default());
    setup().size(400.0, 300.0).page(page, |(text, caret), ctx| {
        ctx.body(false, |ui| {
            ui.document(Document::new("text", "Text", 13.0), text, caret);
        });
    })
}

#[test]
fn a_document_has_a_bar_only_when_there_is_more_of_it() {
    on_each(|setup| {
        // What is painted at the far edge, which is the bar.
        let bars = |lines: usize| {
            let mut bench = document(setup, lines);
            bench.settle();
            let far = |b: &&Painted| b.rect.x > 370.0;
            bench.painted().iter().filter(far).count()
        };
        assert_eq!(bars(1), 0);
        assert_eq!(bars(10), 0);
        assert!(bars(200) > 0);
    });
}

#[test]
fn what_is_on_wears_the_themes_inks() {
    on_each(|setup| {
        for theme in Theme::ALL {
            let mut bench = setup().page(true, |on, ctx| {
                ctx.body(false, |ui| {
                    ui.switch("Shuffle", "", on);
                });
            });
            bench.wear(theme);
            let soft = palette::palette(theme.id()).accent_soft;
            let lit = |b: &Painted| b.fill == Some(soft.to_srgba_unmultiplied());
            assert!(bench.painted().iter().any(lit), "{theme:?}");
            // The desktop's found and selected text take theirs from here.
            assert_eq!(palette::visuals(theme.id()).selection.bg_fill, soft);
        }
    });
}

#[test]
fn a_heading_is_one_of_our_sizes() {
    on_each(|setup| {
        let bench = setup().page((), |(), ctx| {
            ctx.body(false, |ui| {
                ui.heading("Heading");
                ui.text(Token::SectionTitle, "Section");
            });
        });
        let tall = |name: &str| bench.part(name).rect.height;
        assert_eq!(tall("Heading"), tall("Section"));
    });
}

#[test]
fn what_is_seen_beside_a_name_is_told_too() {
    on_each(|setup| {
        let mut bench = setup().page((1, 30, 0), |(stop, share, kind), ctx| {
            ctx.body(false, |ui| {
                ui.icon_button(Icon::Search, "Set up", "Changes how it works");
                ui.tip("Not saved yet", |ui| ui.text(Token::Body, "draft.txt"));
                ui.tip("Of both", |ui| {
                    ui.text(Token::Body, "one");
                    ui.text(Token::Body, "two");
                });
                let rect = ui.claim(100.0, 20.0);
                ui.spoken(rect, "Tuesday");
                ui.tip_at(rect, "Three rounds");
                if let Some(to) = ui.stops("Pace", &[(0.0, "Slow"), (1.0, "Fast")], *stop) {
                    *stop = to;
                }
                ui.amount("Volume", share, 0..=100, 1, |v| format!("{v} %"));
                if let Some(to) = ui.choice("Kind", &["Small", "Large"], Some(*kind), "None") {
                    *kind = to;
                }
                ui.link("Help", "https://example.org");
            });
        });
        let about = |bench: &Bench<_>, name: &str| bench.part(name).about;
        for (name, words) in [
            ("Set up", Some("Changes how it works")),
            ("draft.txt", Some("Not saved yet")),
            ("one", None),
            ("two", None),
            ("Tuesday", Some("Three rounds")),
        ] {
            assert_eq!(about(&bench, name).as_deref(), words, "{name}");
        }
        let value = |bench: &Bench<_>, name: &str| bench.part(name).value;
        assert_eq!(value(&bench, "Pace").as_deref(), Some("Fast"));
        assert_eq!(value(&bench, "Volume").as_deref(), Some("30 %"));
        assert_eq!(bench.part("Help").kind, Kind::Link);
        assert_eq!(bench.part("Kind").open, Some(false));
        bench.press("Kind");
        bench.settle();
        let kind = |bench: &Bench<_>| {
            let named = bench.named("Kind").into_iter();
            named
                .filter(|p| p.kind == Kind::Picker)
                .find_map(|p| p.open)
        };
        assert_eq!(kind(&bench), Some(true));
    });
}
