//! What the interface promises of how a page looks and reads, tried on every
//! backend: each of these was once drawn differently by one of them.
use super::tests::on_each;
use super::*;
use crate::app::hosted::{Caret, Corner, Document, Input, Mesh};
use crate::design::palette;
use crate::surface::{Ink, Pictures as _, Readout, Surface as _, Tile, Tone};
use accesskit::Role;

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

#[cfg(feature = "egui")]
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

#[test]
fn a_document_opens_with_the_caret_at_its_start() {
    on_each(|setup| {
        let mut bench = document(setup, 200);
        bench.focus("Text");
        assert_eq!((bench.app().state.1.at, bench.app().state.1.from), (0, 0));
        bench.type_text("a");
        assert!(bench.app().state.0.starts_with("aline 0\n"));
        // From there on it is the person's, or where the page puts it.
        bench.app_mut().state.1.select(3, 5);
        bench.settle();
        bench.type_text("b");
        assert!(bench.app().state.0.starts_with("alib 0\n"));
    });
}

const BOARD: Rect = Rect {
    x: 20.0,
    y: 20.0,
    width: 200.0,
    height: 120.0,
};

#[test]
fn a_target_is_a_tab_stop_with_a_ring_and_leaves_the_page_every_key() {
    on_each(|setup| {
        for kind in 0..4 {
            let state = (kind, false, 0, Vec::new(), Vec::new());
            let mut bench = setup().page(state, |(kind, off, clicks, heard, moves), ctx| {
                heard.extend(ctx.input());
                moves.extend(ctx.key_moves());
                ctx.body(*off, |ui| {
                    let click = match *kind {
                        0 => ui.target(BOARD, "Board").click,
                        1 => ui.stroke_target(BOARD, "Board").pressed.map(|p| p.at),
                        2 => ui.work_target(BOARD, "Board").clicked.map(|c| c.1),
                        _ => ui.grab_target(BOARD, "Board").click,
                    };
                    *clicks += i32::from(click.is_some());
                    // The page's own paint does not hide the ring.
                    ui.paint(BOARD, &mut |canvas| canvas.fill(BOARD, 0.0, Ink::GOOD));
                    ui.button(80.0, "After");
                });
            });
            assert_eq!(bench.part("Board").kind, Kind::Image);
            bench.key(Shortcut::Plain, Key::Tab);
            assert_eq!(bench.focused().map(|p| p.name.as_str()), Some("Board"));
            assert_eq!(bench.focus_faults(), []);
            let ring = |b: &Bench<_>| {
                let accent = palette::current().accent.to_srgba_unmultiplied();
                let last = b
                    .painted()
                    .iter()
                    .rposition(|p| p.line == Some((accent, 2.0)));
                let ground = b
                    .painted()
                    .iter()
                    .rposition(|p| p.rect == BOARD && p.line.is_none());
                last > ground
            };
            assert!(ring(&bench), "{:?}", bench.painted());
            for key in [Key::ArrowRight, Key::ArrowDown, Key::Enter, Key::Space] {
                bench.key(Shortcut::Plain, key);
            }
            assert_eq!(bench.focused().map(|p| p.name.as_str()), Some("Board"));
            let (_, _, clicks, heard, moves) = &bench.app().state;
            assert_eq!(*clicks, 0);
            assert!(matches!(heard[..], [Input::Press(Key::Enter)]));
            let down = moves.iter().filter(|m| m.down && m.key != Key::Tab);
            assert_eq!(down.count(), 4);
            bench.click(BOARD.center());
            assert_eq!(bench.app().state.2, 1);
            // Switched off it takes nothing, so Tab passes it.
            bench.key(Shortcut::Plain, Key::Tab);
            bench.app_mut().state.1 = true;
            bench.settle();
            assert!(!bench
                .painted()
                .iter()
                .any(|p| p.line.is_some_and(|l| l.1 == 2.0)));
        }
    });
}

#[test]
fn a_readout_is_a_status_with_a_name_and_a_value() {
    on_each(|setup| {
        let bench = setup().page((), |(), ctx| {
            ctx.body(false, |ui| {
                let shown = Readout {
                    name: "Display",
                    value: "12",
                    radius: 8.0,
                    inset: 10.0,
                    font_size: 30.0,
                    min_font_size: 12.0,
                };
                ui.readout(BOARD, shown);
            });
        });
        let part = bench.part("Display");
        assert_eq!(
            (part.kind, part.value.as_deref()),
            (Kind::Words, Some("12"))
        );
    });
}

#[test]
fn a_line_keeps_its_height_and_ends_with_its_last_part() {
    on_each(|setup| {
        let bench = setup().page((), |(), ctx| {
            ctx.body(false, |ui| {
                ui.button(60.0, "Top");
                ui.line(200.0, 60.0, |_| {});
                ui.button(60.0, "Under an empty one");
                ui.line(200.0, 60.0, |ui| _ = ui.button(60.0, "In"));
                ui.button(60.0, "Under one part");
                ui.row(|ui| {
                    ui.line(200.0, 60.0, |ui| _ = ui.button(60.0, "Short"));
                    ui.button(60.0, "Next");
                });
            });
        });
        let rect = |name: &str| bench.part(name).rect;
        let gap = |a: &str, b: &str| rect(b).y - rect(a).bottom();
        let between = gap("Top", "Under an empty one");
        assert!((between - 66.0).abs() < 0.6, "{between}");
        let between = gap("Under an empty one", "Under one part");
        assert!((between - 66.0).abs() < 0.6, "{between}");
        let next = rect("Next").x - rect("Short").right();
        assert!((0.0..=12.0).contains(&next), "{next}");
    });
}

#[test]
fn a_row_that_wraps_answers_the_width_of_a_whole_line() {
    on_each(|setup| {
        let bench = setup().page([0.0; 3], |widths, ctx| {
            ctx.body(false, |ui| {
                widths[0] = ui.width();
                ui.wrapped(6.0, |ui| {
                    widths[1] = ui.width();
                    ui.button(90.0, "One");
                    widths[2] = ui.width();
                });
            });
        });
        let [page, first, later] = bench.app().state;
        assert_eq!((first, later), (page, page));
    });
}

#[test]
fn what_the_page_places_itself_moves_what_comes_next() {
    on_each(|setup| {
        for kind in 0..6 {
            let bench = setup().page(kind, |kind, ctx| {
                ctx.body(false, |ui| {
                    match *kind {
                        0 => _ = ui.target(BOARD, "Board"),
                        1 => _ = ui.stroke_target(BOARD, "Board"),
                        2 => _ = ui.grab_target(BOARD, "Board"),
                        3 => ui.part(BOARD, "Board"),
                        4 => ui.picture(BOARD, "Board", &mut |_| {}),
                        _ => {
                            let tile = Tile {
                                label: "Board",
                                radius: 6.0,
                                font_size: 14.0,
                                tone: Tone::Neutral,
                                selected: false,
                            };
                            ui.tile(BOARD, tile);
                        }
                    }
                    ui.button(80.0, "After");
                });
            });
            let after = bench.part("After").rect.y - BOARD.bottom();
            assert!((0.0..=8.0).contains(&after), "{kind}: {after}");
        }
    });
}

#[test]
fn what_takes_everything_is_taken_hold_of_aloud_and_lets_go_when_switched_off() {
    on_each(|setup| {
        // Switched off, holding, and how often it was pressed.
        let mut bench = setup().page((false, false, 0), |(off, held, pressed), ctx| {
            ctx.body(false, |ui| {
                ui.enabled(!*off, |ui| {
                    let taken = ui.capture_input(BOARD, "Far screen");
                    *held = taken.held;
                    *pressed += i32::from(taken.activated);
                });
            });
        });
        let screen = bench.part("Far screen");
        assert!(!bench.app().state.1);
        bench.press_aloud(&screen);
        assert!(bench.app().state.1 && bench.app().state.2 == 1);
        for off in [true, false] {
            bench.app_mut().state.0 = off;
            bench.settle();
            assert!(!bench.app().state.1, "{off}");
        }
    });
}

#[test]
fn a_row_in_a_low_line_keeps_to_its_height() {
    on_each(|setup| {
        let bench = setup().page((), |(), ctx| {
            ctx.body(false, |ui| {
                ui.line(400.0, 30.0, |ui| {
                    ui.icon_button(Icon::Close, "First", "");
                    ui.row(|ui| {
                        ui.icon_button(Icon::Close, "Second", "");
                    });
                    ui.trailing(|ui| {
                        ui.icon_button(Icon::Close, "Last", "");
                    });
                });
                ui.space(0.0);
                ui.button(90.0, "Below");
            });
        });
        let place = |name: &str| bench.part(name).rect;
        for name in ["First", "Second", "Last"] {
            assert!((place(name).center().y - 15.0).abs() < 0.6, "{name}");
        }
        let gap = place("Below").y - 30.0;
        assert!(gap < 12.0, "the line grew: {gap}");
    });
}

#[test]
fn a_grab_target_has_the_wheel_to_itself_and_the_page_still_hears_it() {
    on_each(|setup| {
        // The kind of target, and what the wheel turned as the page heard it
        // before and after, and as the target was told between those.
        for kind in ["grab", "work", "stroke"] {
            let mut bench = setup().page((kind, [0.0; 3]), |(kind, turned), ctx| {
                turned[0] += ctx.wheel();
                ctx.body(false, |ui| {
                    ui.scroll("page", 200.0, |ui| {
                        let room = ui.claim(200.0, 150.0);
                        turned[1] += match *kind {
                            "grab" => ui.grab_target(room, "Map").wheel,
                            "work" => ui.work_target(room, "Map").wheel,
                            _ => ui.stroke_target(room, "Map").wheel,
                        };
                        ui.region(200.0, 400.0, |ui| _ = ui.button(80.0, "Below"));
                    });
                });
                turned[2] += ctx.wheel();
            });
            let below = |bench: &Bench<_>| bench.part("Below").rect.y;
            let start = below(&bench);
            bench.point_at(bench.part("Map").rect.center());
            bench.wheel(0.0, -40.0);
            for _ in 0..20 {
                bench.settle();
            }
            let turned = bench.app().state.1;
            assert!(
                turned.iter().all(|by| (by + 40.0).abs() < 0.5),
                "{turned:?}"
            );
            let went = below(&bench) - start;
            let expected = if kind == "stroke" { -40.0 } else { 0.0 };
            assert!((went - expected).abs() < 0.6, "{kind}: {went}");
        }
    });
}

#[test]
fn a_mesh_that_wears_a_picture_is_counted_as_one() {
    on_each(|setup| {
        let image = Image::new(2, 2, vec![255; 16]).expect("four pixels");
        let bench = setup().page(image, |image, ctx| {
            let corner = |x: f32, y: f32| Corner {
                at: Point::new(BOARD.x + x * BOARD.width, BOARD.y + y * BOARD.height),
                on: Point::new(x, y),
                ink: Ink::STRONG,
            };
            let corners = vec![
                corner(0.0, 0.0),
                corner(1.0, 0.0),
                corner(1.0, 1.0),
                corner(0.0, 1.0),
            ];
            let mesh = Mesh::new(corners, vec![[0, 1, 2], [0, 2, 3]]).expect("a mesh");
            ctx.body(false, |ui| {
                ui.mesh(BOARD.inset(10.0), &mesh, Some(image));
                ui.mesh(BOARD, &mesh, None);
            });
        });
        let [shown] = bench.pictures() else {
            panic!("{:?}", bench.pictures());
        };
        assert_eq!((shown.rect, shown.clip), (BOARD, BOARD.inset(10.0)));
    });
}

#[test]
fn a_line_that_wraps_stands_its_small_parts_on_its_middle() {
    on_each(|setup| {
        let bench = setup().size(400.0, 500.0).page((), |(), ctx| {
            ctx.body(false, |ui| {
                ui.wrapped(6.0, |ui| {
                    ui.button(100.0, "First");
                    ui.region(200.0, 60.0, |ui| _ = ui.button(120.0, "Tall"));
                    // The next line, where the small one comes first again.
                    ui.button(100.0, "Second");
                    ui.region(200.0, 90.0, |ui| _ = ui.button(120.0, "Taller"));
                });
                ui.button(100.0, "Under");
            });
        });
        // A region hangs its part from its top.
        for (small, tall, height) in [("First", "Tall", 60.0), ("Second", "Taller", 90.0)] {
            let top = bench.part(tall).rect.y;
            let off = middle(&bench, small) - (top + height / 2.0);
            assert!(off.abs() < 1.0, "{small}: {off}");
        }
        assert!(bench.part("Second").rect.y > bench.part("Tall").rect.bottom());
    });
}

#[test]
fn a_field_that_begins_a_line_stands_on_its_middle() {
    on_each(|setup| {
        let bench = setup().size(400.0, 500.0).page(String::new(), |text, ctx| {
            ctx.body(false, |ui| {
                ui.wrapped(6.0, |ui| {
                    ui.label("Date");
                    ui.button(250.0, "First");
                    ui.entry(200.0, text, "Where", "");
                    ui.primary(130.0, "Log run");
                });
            });
        });
        let off = middle(&bench, "Where") - middle(&bench, "Log run");
        assert!(off.abs() < 1.0, "{off}");
        assert!(bench.part("Where").rect.y >= bench.part("First").rect.bottom());
    });
}

#[test]
fn a_tip_around_several_parts_is_told_of_a_group_around_them() {
    on_each(|setup| {
        let bench = setup().page((), |(), ctx| {
            ctx.body(false, |ui| {
                ui.tip("Both at once", |ui| {
                    ui.button(80.0, "One");
                    ui.button(80.0, "Two");
                });
                ui.tip("Only this", |ui| _ = ui.button(80.0, "Three"));
                ui.wrapped(6.0, |ui| {
                    ui.button(80.0, "Before");
                    ui.tip("Those three", |ui| {
                        for name in ["Four", "Five", "Six"] {
                            ui.button(150.0, name);
                        }
                    });
                    ui.button(80.0, "After");
                });
            });
        });
        let nodes = &bench.tree().nodes;
        let find = |name: &str| nodes.iter().find(|(_, node)| node.label() == Some(name));
        let around = |name: &str| {
            let (id, _) = find(name).expect("a part");
            let holds = nodes.iter().find(|(_, node)| node.children().contains(id));
            let (_, holds) = holds.expect("what it stands in");
            (holds.role(), holds.description().map(str::to_owned))
        };
        let group = (Role::Group, Some("Both at once".to_owned()));
        assert_eq!((around("One"), around("Two")), (group.clone(), group));
        assert_ne!(around("Three").0, Role::Group);
        let three = (Role::Group, Some("Those three".to_owned()));
        assert!(["Four", "Five", "Six"].iter().all(|n| around(n) == three));
        assert!(["Before", "After"]
            .iter()
            .all(|n| around(n).0 != Role::Group));
        let one = nodes
            .iter()
            .filter(|(_, n)| n.description() == Some("Those three"));
        assert_eq!(one.count(), 1);
        let about = |name: &str| bench.part(name).about;
        assert_eq!((about("One"), about("Two")), (None, None));
        assert_eq!(about("Three").as_deref(), Some("Only this"));
    });
}

#[test]
fn a_fact_and_a_shortcut_are_each_heard_as_one() {
    on_each(|setup| {
        // Narrow enough, the action goes under its keys.
        for width in [600.0, 190.0] {
            let bench = setup().size(width, 400.0).page((), |(), ctx| {
                ctx.body(false, |ui| {
                    ui.fact("Size", "4 KB");
                    ui.shortcuts(&[("Ctrl+N", "New"), ("Ctrl+O", "Open")]);
                });
            });
            let words = bench.parts().iter().filter(|p| p.kind == Kind::Words);
            let words: Vec<_> = words.map(|p| p.name.as_str()).collect();
            assert_eq!(words, ["Size: 4 KB", "Ctrl+N: New", "Ctrl+O: Open"]);
            assert!(bench.shows("4 KB") && bench.shows("Open"));
        }
    });
}

#[test]
fn a_button_that_drops_something_wraps_like_any_other() {
    use crate::components::menu::Item;
    on_each(|setup| {
        let mut bench = setup().size(320.0, 400.0).page(None, |chosen, ctx| {
            ctx.body(false, |ui| {
                ui.wrapped(8.0, |ui| {
                    ui.button(180.0, "First");
                    let items = [Item::action("near", "Near")];
                    if let Some(id) = ui.menu("move", &items, |ui| ui.button(160.0, "Move")) {
                        *chosen = Some(id);
                    }
                    ui.button(100.0, "Between");
                    ui.drop_down(
                        "more",
                        160.0,
                        |ui| ui.button(170.0, "More"),
                        |ui| ui.button(100.0, "Inside"),
                    );
                });
            });
        });
        let place = |bench: &Bench<_>, name: &str| bench.part(name).rect;
        let (first, moved) = (place(&bench, "First"), place(&bench, "Move"));
        let (between, more) = (place(&bench, "Between"), place(&bench, "More"));
        assert!(moved.y >= first.bottom(), "{first:?} {moved:?}");
        assert!((moved.x - first.x).abs() < 0.5, "{first:?} {moved:?}");
        assert!((between.y - moved.y).abs() < 0.5 && between.x >= moved.right() + 7.5);
        assert!(more.y >= between.bottom() && (more.x - first.x).abs() < 0.5);
        bench.press("Move");
        assert!(place(&bench, "Near").y >= moved.bottom());
        bench.press("Near");
        assert_eq!(bench.app().state.as_deref(), Some("near"));
        bench.press("More");
        assert!(place(&bench, "Inside").y >= more.bottom());
        bench.press("Inside");
        assert!(!bench.has("Inside"));
    });
}

#[test]
fn notices_stand_over_each_other_and_are_sent_away_one_by_one() {
    use crate::app::hosted::Notice;
    on_each(|setup| {
        let all = vec!["Saved", "Copied", "Sent"];
        let mut bench = setup().size(600.0, 500.0).page(all, |all, ctx| {
            ctx.body(false, |ui| ui.label("Page"));
            let notices: Vec<_> = all
                .iter()
                .map(|&message| Notice {
                    id: message,
                    message,
                    error: (message == "Copied").then_some("Error"),
                    dismiss: "Dismiss",
                    remaining: None,
                })
                .collect();
            if let Some(index) = ctx.notices(&notices) {
                all.remove(index);
            }
        });
        bench.settle();
        let away = bench.parts().iter().filter(|part| part.name == "Dismiss");
        let mut places: Vec<f32> = away.map(|part| part.rect.y).collect();
        assert_eq!(places.len(), 3);
        places.sort_by(f32::total_cmp);
        assert!(places.windows(2).all(|y| y[1] - y[0] > 30.0), "{places:?}");
        assert!(bench.shows("Error"));
        bench.click(crate::surface::Point::new(545.0, places[1] + 8.0));
        assert_eq!(bench.app().state, ["Saved", "Sent"]);
    });
}

#[test]
fn a_box_that_cannot_be_ticked_says_why_and_stays_as_it_is() {
    on_each(|setup| {
        let mut bench = setup().page(true, |on, ctx| {
            ctx.body(false, |ui| {
                ui.checkbox_unless(Some("Nothing has masks yet."), "With masks", on);
                ui.checkbox_unless(None, "Free", on);
            });
        });
        assert_eq!(bench.part("With masks").on, Some(true));
        bench.press("With masks");
        assert!(bench.app().state);
        assert_eq!(bench.part("With masks").on, Some(true));
        assert!(bench.shows("Nothing has masks yet."));
        bench.press("Free");
        assert!(!bench.app().state);
        assert_eq!(bench.part("With masks").on, Some(false));
    });
}

#[test]
fn files_are_counted_while_they_are_held_over_the_window() {
    on_each(|setup| {
        let mut bench = setup().page((0, 0), |(over, dropped), ctx| {
            *over = ctx.files_over();
            *dropped += ctx.dropped_files().len();
            ctx.body(false, |ui| ui.label("Page"));
        });
        bench.hold_files(2);
        assert_eq!(bench.app().state, (2, 0));
        bench.hold_files(0);
        assert_eq!(bench.app().state, (0, 0));
        bench.hold_files(1);
        bench.drop_files(vec!["a.png".into()]);
        assert_eq!(bench.app().state, (0, 1));
    });
}

#[test]
fn a_dialog_keeps_inside_a_narrow_window() {
    on_each(|setup| {
        let bench = setup().size(360.0, 400.0).page((), |(), ctx| {
            ctx.body(false, |ui| ui.label("Page"));
            ctx.dialog("wide", "Wide", 600.0, |ui| {
                let width = ui.width();
                ui.button(width, "Across");
            });
        });
        let across = bench.part("Across").rect;
        assert!(across.x >= 0.0 && across.right() <= 360.0, "{across:?}");
        assert!(across.width > 280.0, "{across:?}");
    });
}

#[test]
fn a_choice_says_what_its_options_do_and_why_it_refuses() {
    use crate::app::hosted::{Choice, Key, Shortcut};
    on_each(|setup| {
        let mut bench = setup().page((0, false), |(role, locked), ctx| {
            let why = locked.then_some("The project is read-only.");
            ctx.body(false, |ui| {
                let options = ["Solid", "Edge"];
                let about = ["Fills its outline.", "Only bounds another part."];
                let choice = Choice::new("Role", &options, Some(*role));
                if let Some(now) = ui.choose(choice.about(&about).unless(why)) {
                    *role = now;
                }
            });
        });
        bench.press("Role");
        let edge = bench.part("Edge");
        assert_eq!(edge.about.as_deref(), Some("Only bounds another part."));
        bench.press("Edge");
        assert_eq!(bench.app().state.0, 1);
        bench.app_mut().state.1 = true;
        bench.settle();
        bench.focus("Role");
        assert!(bench.part("Role").focused);
        bench.key(Shortcut::Plain, Key::Enter);
        assert!(!bench.has("Solid"));
        assert!(bench.shows("The project is read-only."));
        assert_eq!(bench.part("Role").value.as_deref(), Some("Edge"));
    });
}

#[test]
fn an_open_choice_is_at_least_as_wide_as_its_field() {
    use crate::app::hosted::Choice;
    for places in 0..2 {
        on_each(|setup| {
            let mut bench = setup().size(900.0, 600.0).page(places, |&mut places, ctx| {
                let page = |ui: &mut crate::app::hosted::Ui<'_>| {
                    let options = ["Role: Solid part", "Role: Parent edge"];
                    let about = ["It fills its outline.", "It only bounds another."];
                    ui.choose(Choice::new("Role", &options, Some(0)).about(&about));
                };
                ctx.body(false, |ui| match places {
                    0 => page(ui),
                    _ => ui.wrapped(8.0, |ui| {
                        for beside in ["Parent", "Role"] {
                            ui.keyed(beside, |ui| {
                                ui.line(240.0, 30.0, |ui| {
                                    ui.column(240.0, |ui| ui.tip("What it is", page));
                                });
                            });
                        }
                    }),
                });
            });
            let fields = bench.parts().iter().filter(|part| part.name == "Role");
            let field = fields.last().expect("a field").rect;
            bench.click(field.center());
            bench.settle();
            let row = bench.part("Role: Parent edge").rect;
            assert!(
                row.width >= field.width - 16.0,
                "{places}: {row:?} {field:?}"
            );
        });
    }
}
