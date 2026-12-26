//! The rules in `surface`'s module docs, held against its source and against
//! the desktop host.
#![cfg(feature = "egui")]

/// Words that tie the contract to a backend, to the standard library or to
/// the rest of Axui. Any one of them stops the file compiling on its own.
const FORBIDDEN: [&str; 10] = [
    "egui", "eframe", "epaint", "emath", "winit", "wgpu", "std", "crate", "super", "axui",
];

/// Every forbidden word in the code of `source`, with its line number.
fn leaks(source: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (i, line) in source.lines().enumerate() {
        let code = line.split("//").next().unwrap_or_default();
        for word in code.split(|c: char| !c.is_alphanumeric() && c != '_') {
            if FORBIDDEN.contains(&word) {
                found.push((i + 1, word.to_owned()));
            }
        }
    }
    found
}

#[test]
fn the_contract_names_no_backend() {
    assert_eq!(leaks(include_str!("../src/surface.rs")), []);
}

/// A second backend has to implement what these say, so only `desktop` may
/// know the one there is.
#[test]
fn the_hosted_interface_names_no_toolkit() {
    for (file, source) in [
        ("hosted.rs", include_str!("../src/app/hosted.rs")),
        ("backend.rs", include_str!("../src/app/hosted/backend.rs")),
        ("parts.rs", include_str!("../src/app/hosted/parts.rs")),
        ("bench", include_str!("../src/testing/bench/mod.rs")),
        ("part.rs", include_str!("../src/testing/bench/part.rs")),
        ("image.rs", include_str!("../src/app/hosted/image.rs")),
        ("mesh.rs", include_str!("../src/app/hosted/mesh.rs")),
        ("drawing.rs", include_str!("../src/design/icons/drawing.rs")),
    ] {
        // The name of a feature is no use of what it turns on.
        let source = source
            .replace("feature = \"wgpu\"", "")
            .replace("feature = \"egui\"", "");
        let mut found = leaks(&source);
        found.retain(|(_, word)| !["std", "crate", "super"].contains(&word.as_str()));
        assert_eq!(found, [], "{file}");
    }
}

#[test]
fn the_scan_catches_a_leak() {
    for line in [
        "use egui::Rect;",
        "use eframe as host;",
        "pub fn native(self) -> egui::Rect {",
        "use crate::app::hosted::Ui;",
        "use std::vec::Vec;",
    ] {
        assert_eq!(leaks(&format!("\n{line}")).len(), 1, "missed: {line}");
    }
    assert_eq!(leaks("/// Unlike egui, this is a contract."), []);
}

#[cfg(feature = "app")]
mod desktop {
    use axui::app::hosted::{Button, Context, Image, Passage, Span, Trace, Ui};
    #[cfg(feature = "accesskit")]
    use axui::app::hosted::{Divider, Ground, Landing, Load, Piece, Place, Sweep, Touched};
    use axui::design::typography::Token;
    use axui::surface::{Grab, Grid, Ink, Pictures, Point, Readout, Rect, Role, Side, Style};
    use axui::surface::{Surface, Tile, Tone};
    use egui::{Event, Key, Modifiers, PointerButton, Pos2};

    const AREA: Rect = Rect {
        x: 20.,
        y: 30.,
        width: 210.,
        height: 40.,
    };

    fn pair() -> Grid {
        Grid {
            bounds: AREA,
            columns: 2,
            rows: 1,
            gap: 10.,
        }
    }

    fn tile(label: &str) -> Tile<'_> {
        Tile {
            label,
            tone: Tone::Neutral,
            font_size: 20.,
            radius: 8.,
            selected: false,
        }
    }

    fn frame(
        ctx: &egui::Context,
        events: Vec<Event>,
        mut draw: impl FnMut(&mut Ui<'_>),
        enabled: bool,
    ) -> egui::FullOutput {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                Pos2::ZERO,
                egui::vec2(400., 300.),
            )),
            events,
            ..Default::default()
        };
        ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                if !enabled {
                    ui.disable();
                }
                draw(&mut Ui::from(ui));
            });
        })
    }

    /// Runs one frame per batch of events and counts each tile's activations.
    fn presses(batches: Vec<Vec<Event>>, enabled: bool) -> [usize; 2] {
        let ctx = egui::Context::default();
        let mut count = [0; 2];
        let warm_up = [Vec::new(), Vec::new()];
        for events in warm_up.into_iter().chain(batches) {
            let _ = frame(
                &ctx,
                events,
                |ui| {
                    for (i, label) in ["A", "B"].into_iter().enumerate() {
                        if ui.tile(pair().cell(i, 0), tile(label)) {
                            count[i] += 1;
                        }
                    }
                },
                enabled,
            );
        }
        count
    }

    fn button(pos: Pos2, pressed: bool) -> Vec<Event> {
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ]
    }

    fn key(key: Key, pressed: bool) -> Vec<Event> {
        vec![Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]
    }

    #[test]
    fn rectangles_are_made_from_any_two_corners_and_overlap_where_both_are() {
        let rect = Rect::between(Point::new(9., 2.), Point::new(4., 8.));
        let (x, y, width, height) = (4., 2., 5., 6.);
        assert_eq!(
            rect,
            Rect {
                x,
                y,
                width,
                height
            }
        );
        let other = Rect::between(Point::new(7., 0.), Point::new(20., 5.));
        let shared = Rect::between(Point::new(7., 2.), Point::new(9., 5.));
        assert_eq!(rect.overlap(other), Some(shared));
        assert_eq!(other.overlap(rect), Some(shared));
        let beside = Rect::between(Point::new(9., 2.), Point::new(12., 8.));
        assert_eq!(rect.overlap(beside), None);
    }

    #[test]
    fn a_click_activates_once_and_a_disabled_page_never_does() {
        let b = Pos2::new(180., 50.);
        let click = || vec![button(b, true), Vec::new(), button(b, false), Vec::new()];
        assert_eq!(presses(click(), true), [0, 1]);
        assert_eq!(presses(click(), false), [0, 0]);
        // Held but not released: nothing yet.
        assert_eq!(presses(vec![button(b, true), Vec::new()], true), [0, 0]);
    }

    #[test]
    fn tab_follows_drawing_order_and_enter_or_space_activates() {
        for press in [Key::Enter, Key::Space] {
            let tab = || vec![key(Key::Tab, true), key(Key::Tab, false)];
            let hit = || vec![key(press, true), key(press, false), Vec::new()];
            let mut first = tab();
            first.extend(hit());
            assert_eq!(presses(first, true), [1, 0], "{press:?}");
            let mut second = tab();
            second.extend(tab());
            second.extend(hit());
            assert_eq!(presses(second, true), [0, 1], "{press:?}");
        }
    }

    /// The text shapes of a frame: their clip, extent and font size.
    fn texts(output: &egui::FullOutput) -> Vec<(egui::Rect, egui::Rect, f32)> {
        output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some((
                    s.clip_rect,
                    t.galley.rect.translate(t.pos.to_vec2()),
                    t.galley.job.sections[0].format.font_id.size,
                )),
                _ => None,
            })
            .collect()
    }

    fn readout(value: &str) -> (egui::Rect, egui::Rect, f32) {
        let ctx = egui::Context::default();
        let output = frame(
            &ctx,
            Vec::new(),
            |ui| {
                ui.readout(
                    AREA,
                    Readout {
                        name: "Result",
                        value,
                        inset: 12.,
                        radius: 8.,
                        font_size: 24.,
                        min_font_size: 14.,
                    },
                );
            },
            true,
        );
        texts(&output)[0]
    }

    #[test]
    fn a_long_value_shrinks_then_loses_its_beginning() {
        let (left, right) = (AREA.x + 12., AREA.x + AREA.width - 12.);
        let (_, short, size) = readout("42");
        assert_eq!(size, 24.);
        assert!((short.right() - right).abs() < 0.5);

        let (_, medium, size) = readout(&"8".repeat(18));
        assert!((14.0..24.0).contains(&size), "{size}");
        assert!(medium.left() >= left - 0.5);

        let (clip, long, size) = readout(&"8".repeat(80));
        assert_eq!(size, 14.);
        assert!(long.left() < left, "the fixture must overflow");
        assert!((long.right() - right).abs() < 0.5, "the end stays visible");
        assert!(clip.left() >= left && clip.right() <= right);
    }

    #[test]
    fn a_tile_cuts_a_label_that_does_not_fit() {
        let cell = pair().cell(0, 0);
        let ctx = egui::Context::default();
        let output = frame(
            &ctx,
            Vec::new(),
            |ui| {
                ui.tile(cell, tile("a label much too long for its tile"));
            },
            true,
        );
        let (clip, text, size) = texts(&output)[0];
        assert_eq!(size, 20.);
        assert!(text.width() > cell.width, "the fixture must overflow");
        assert!(clip.left() >= cell.x && clip.right() <= cell.x + cell.width);
    }

    #[test]
    fn a_picture_is_painted_once_and_nothing_leaves_it() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let mut painted = 0;
        let output = frame(
            &ctx,
            Vec::new(),
            |ui| {
                ui.picture(AREA, "Board", &mut |canvas| {
                    painted += 1;
                    canvas.fill(AREA.inset(-50.), 0., Ink::ACCENT);
                    canvas.disc(AREA.center(), 500., Ink::GOOD);
                    canvas.outline(AREA, 4., 1., Ink::FAINT);
                    canvas.title(AREA.center(), &"wide ".repeat(40), Ink::STRONG);
                });
                // A later control is not caught in the picture's clip.
                ui.tile(
                    Rect {
                        y: 200.,
                        ..pair().cell(0, 0)
                    },
                    tile("after"),
                );
            },
            true,
        );
        assert_eq!(painted, 1);
        let clips: Vec<egui::Rect> = output.shapes.iter().map(|s| s.clip_rect).collect();
        let area = egui::Rect::from_min_size(
            egui::pos2(AREA.x, AREA.y),
            egui::vec2(AREA.width, AREA.height),
        );
        assert_eq!(clips.iter().filter(|&&c| c == area).count(), 4);
        assert!(clips.iter().any(|c| c.bottom() >= 200.), "the tile shows");
    }

    #[cfg(feature = "accesskit")]
    #[test]
    fn a_picture_has_a_name_and_takes_no_focus() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let output = frame(
            &ctx,
            Vec::new(),
            |ui| ui.picture(AREA, "Board", &mut |_| {}),
            true,
        );
        let update = output.platform_output.accesskit_update.expect("a tree");
        let named: Vec<_> = update
            .nodes
            .iter()
            .filter(|(_, n)| n.label() == Some("Board"))
            .collect();
        assert_eq!(named.len(), 1);
        assert!(!named[0].1.supports_action(egui::accesskit::Action::Focus));
    }

    /// Each button reports through its own field, once, where it was pressed.
    #[test]
    fn a_target_tells_the_two_buttons_apart() {
        for (which, enabled) in [
            (PointerButton::Primary, true),
            (PointerButton::Secondary, true),
            (PointerButton::Primary, false),
        ] {
            let ctx = egui::Context::default();
            let at = Pos2::new(60., 50.);
            let press = |pressed| {
                vec![
                    Event::PointerMoved(at),
                    Event::PointerButton {
                        pos: at,
                        button: which,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ]
            };
            let (mut clicks, mut others) = (Vec::new(), Vec::new());
            for events in [Vec::new(), press(true), press(false), Vec::new()] {
                let _ = frame(
                    &ctx,
                    events,
                    |ui| {
                        let pointer = ui.target(AREA, "Board");
                        clicks.extend(pointer.click);
                        others.extend(pointer.other_click);
                    },
                    enabled,
                );
            }
            let here = vec![Point::new(60., 50.)];
            let primary = which == PointerButton::Primary;
            let want = |hit: bool| {
                if hit && enabled {
                    here.clone()
                } else {
                    Vec::new()
                }
            };
            assert_eq!(clicks, want(primary));
            assert_eq!(others, want(!primary));
        }
    }

    /// A stroke starts on the target and is followed off it, until release. A
    /// target follows a press only while it may still be a click.
    #[test]
    fn a_stroke_is_followed_off_its_target_and_ends_on_release() {
        for which in [PointerButton::Primary, PointerButton::Secondary] {
            let button = |x: f32, y: f32, pressed| {
                let pos = Pos2::new(x, y);
                let modifiers = Modifiers::NONE;
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: which,
                        pressed,
                        modifiers,
                    },
                ]
            };
            let batches = [
                Vec::new(),
                button(60., 50., true),
                vec![Event::PointerMoved(Pos2::new(90., 200.))],
                button(90., 200., false),
                Vec::new(),
            ];
            let (inside, outside) = (Point::new(60., 50.), Point::new(90., 200.));
            for stroke in [true, false] {
                let ctx = egui::Context::default();
                let (mut presses, mut held) = (Vec::new(), Vec::new());
                for events in batches.clone() {
                    let mut now = None;
                    let draw = |ui: &mut Ui<'_>| {
                        if stroke {
                            let s = ui.stroke_target(AREA, "Grid");
                            presses.extend(s.pressed);
                            now = s.held;
                        } else {
                            now = ui.target(AREA, "Grid").held;
                        }
                    };
                    let _ = frame(&ctx, events, draw, true);
                    held.push(now);
                }
                let off = stroke.then_some(outside);
                assert_eq!(held, [None, Some(inside), off, None, None]);
                if stroke {
                    let other = which == PointerButton::Secondary;
                    assert_eq!(presses.len(), 1);
                    assert_eq!((presses[0].at, presses[0].other), (inside, other));
                }
            }
        }
    }

    #[test]
    fn a_stroke_target_feels_the_wheel_only_under_the_pointer() {
        for (y, turned) in [(50., true), (200., false)] {
            let ctx = egui::Context::default();
            let wheel = Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0., -40.),
                modifiers: Modifiers::NONE,
            };
            let moved = Event::PointerMoved(Pos2::new(60., y));
            let mut sum = 0.;
            for events in [vec![moved.clone()], vec![moved], vec![wheel]] {
                let draw = |ui: &mut Ui<'_>| sum += ui.stroke_target(AREA, "Grid").wheel;
                let _ = frame(&ctx, events, draw, true);
            }
            assert_eq!(sum < 0., turned, "at {y}: {sum}");
        }
    }

    #[test]
    fn keys_are_told_by_their_place_and_when_they_come_up() {
        let event = |pressed, repeat| Event::Key {
            key: Key::O,
            physical_key: Some(Key::Semicolon),
            pressed,
            repeat,
            modifiers: Modifiers::SHIFT,
        };
        let ctx = egui::Context::default();
        let mut seen = Vec::new();
        for events in [
            vec![event(true, false)],
            vec![event(true, true)],
            vec![event(false, false)],
        ] {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                seen.extend(axui::app::hosted::Context::from(ctx).key_moves());
            });
        }
        assert!(seen
            .iter()
            .all(|k| k.place == axui::app::hosted::Key::Semicolon && k.shift && !k.command));
        let downs: Vec<_> = seen.iter().map(|k| (k.down, k.repeat)).collect();
        assert_eq!(downs, [(true, false), (true, true), (false, false)]);
    }

    /// Letters and keys keep their order, long text comes whole, and a paste
    /// is not typing.
    #[test]
    fn typing_comes_in_order() {
        use axui::app::hosted::{Context, Key as K, Typed};
        let mut events = vec![egui::Event::Text("a".into())];
        events.extend(key(Key::Backspace, true));
        events.push(egui::Event::Paste("no".into()));
        events.push(egui::Event::Text("ği".into()));
        events.extend(key(Key::Backspace, false));
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut seen = Vec::new();
        let _ = egui::Context::default().run(input, |ctx| seen = Context::from(ctx).typed());
        let seen: Vec<String> = seen
            .iter()
            .map(|t| match t {
                Typed::Text(text) => text.clone(),
                Typed::Press(k) => format!("{:?}", k.key == K::Backspace),
            })
            .collect();
        assert_eq!(seen, ["a", "true", "ği"]);
    }

    /// Both ends, the keyboard and a press on the track keep to the steps.
    #[test]
    fn an_amount_moves_by_its_step_and_reads_in_the_callers_words() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let mut value = 40;
        let mut all = Vec::new();
        let tab = || key(Key::Tab, true);
        let batches = [
            Vec::new(),
            tab(),
            key(Key::ArrowRight, true),
            button(Pos2::new(120., 24.), true),
            button(Pos2::new(120., 24.), false),
            key(Key::End, true),
        ];
        let mut read = Vec::new();
        for events in batches {
            let draw = |ui: &mut Ui<'_>| {
                ui.amount("Volume", &mut value, 0..=100, 5, |v| format!("%{v}"));
            };
            let output = frame(&ctx, events, draw, true);
            read = output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                    _ => None,
                })
                .collect();
            all.push(value);
        }
        assert_eq!(all[..3], [40, 40, 45]);
        assert!(all[4] != 45 && all[4] % 5 == 0, "{all:?}");
        assert_eq!(all[5], 100);
        assert_eq!(read, ["%100"]);
    }

    #[test]
    fn a_position_moves_by_a_hundredth_from_the_keyboard() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let mut at = 10.;
        let mut all = Vec::new();
        for events in [
            Vec::new(),
            key(Key::Tab, true),
            key(Key::ArrowRight, true),
            key(Key::Home, true),
            key(Key::End, true),
        ] {
            let mut moved = false;
            let draw = |ui: &mut Ui<'_>| {
                moved |= ui.position("Timeline", &mut at, 50., |v| format!("{v:.1}"));
            };
            let _ = frame(&ctx, events, draw, true);
            all.push((at, moved));
        }
        let expected = [
            (10., false),
            (10., false),
            (10.5, true),
            (0., true),
            (50., true),
        ];
        assert_eq!(all, expected);
    }

    #[test]
    fn a_ruled_line_lights_up_even_under_its_own_button() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let mut lights = Vec::new();
        for x in [30., 390.] {
            for _ in 0..2 {
                let moved = vec![Event::PointerMoved(Pos2::new(x, 26.))];
                let draw = |ui: &mut Ui<'_>| {
                    ui.region(200., 60., |ui| {
                        ui.ruled(8., 6., |ui| {
                            ui.tool_named(
                                axui::design::icons::Icon::Pen,
                                "Edit",
                                "Edit this item",
                                "",
                                axui::components::ToolbarActionKind::Neutral,
                            );
                        });
                    });
                };
                let output = frame(&ctx, moved, draw, true);
                let lit = output.shapes.iter().any(|s| match &s.shape {
                    egui::Shape::Rect(r) => r.rect.width() == 200. && r.fill.a() > 0,
                    _ => false,
                });
                lights.push(lit);
            }
        }
        assert_eq!([lights[1], lights[3]], [true, false]);
    }

    /// A press on the button belongs to the button, anywhere else to the row.
    #[test]
    fn a_handle_is_pressed_except_on_its_own_buttons() {
        use axui::components::menu::Item;
        let menu = [Item::action("copy", "Copy")];
        for (x, command, on_row) in [(300., true, true), (20., false, false)] {
            let ctx = egui::Context::default();
            axui::design::typography::install_fonts(&ctx);
            let at = Pos2::new(x, 20.);
            let mut press = button(at, true);
            let mut release = button(at, false);
            for event in press.iter_mut().chain(&mut release) {
                if let Event::PointerButton { modifiers, .. } = event {
                    modifiers.command = command;
                }
            }
            let (mut row, mut inner) = (Vec::new(), 0);
            for events in [Vec::new(), press, release, Vec::new()] {
                let input = egui::RawInput {
                    modifiers: Modifiers {
                        command,
                        ..Modifiers::NONE
                    },
                    screen_rect: Some(egui::Rect::from_min_size(
                        Pos2::ZERO,
                        egui::vec2(400., 300.),
                    )),
                    events,
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let done = Ui::from(ui).handle(30., "Row", &menu, |ui| {
                            inner += usize::from(ui.chip("Stop", false));
                        });
                        if done.clicked {
                            row.push((done.command, done.shift));
                        }
                    });
                });
            }
            assert_eq!(inner, usize::from(!on_row));
            assert_eq!(row, if on_row { vec![(true, false)] } else { vec![] });
        }
    }

    #[test]
    fn a_handles_menu_opens_with_the_other_button_and_names_its_choice() {
        use axui::components::menu::Item;
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let menu = [
            Item::action("copy", "Copy output"),
            Item::action("kill", "Kill"),
        ];
        let other = |pressed| Event::PointerButton {
            pos: Pos2::new(200., 20.),
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let moved = Event::PointerMoved(Pos2::new(200., 20.));
        let mut opened = false;
        for events in [vec![moved], vec![other(true)], vec![other(false)]] {
            let draw = |ui: &mut Ui<'_>| {
                opened |= ui.handle(30., "Row", &menu, |_| {}).other_clicked;
            };
            let _ = frame(&ctx, events, draw, true);
        }
        assert!(opened);
        let mut chosen = None;
        let mut at = None;
        for step in 0..5 {
            let events = match (step, at) {
                (3, Some(at)) => button(at, true),
                (4, Some(at)) => button(at, false),
                _ => Vec::new(),
            };
            let draw = |ui: &mut Ui<'_>| {
                chosen = chosen
                    .take()
                    .or(ui.handle(30., "Row", &menu, |_| {}).chosen);
            };
            let output = frame(&ctx, events, draw, true);
            at = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == "Kill" => {
                        Some(t.pos + t.galley.size() / 2.)
                    }
                    _ => None,
                })
                .or(at);
        }
        assert_eq!(chosen.as_deref(), Some("kill"));
    }

    /// The end stays in view as lines come, and what was scrolled to does not
    /// move once the person has scrolled up.
    #[test]
    fn a_log_stays_at_its_end_until_it_is_scrolled_up() {
        let ctx = egui::Context::default();
        let mut lines = 10;
        let mut top = Vec::new();
        let wheel = |y| Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0., y),
            modifiers: Modifiers::NONE,
        };
        for step in 0..60 {
            let mut events = vec![Event::PointerMoved(Pos2::new(100., 60.))];
            if step == 20 {
                events.push(wheel(60.));
            }
            lines += 1;
            let draw = |ui: &mut Ui<'_>| {
                ui.log("log", 100., |ui| {
                    let first = ui.claim(50., 0.).y;
                    for _ in 0..lines {
                        ui.claim(50., 20.);
                    }
                    top.push((first, ui.visible().y));
                });
            };
            let _ = frame(&ctx, events, draw, true);
        }
        let end = |i: usize| top[i].0;
        assert!(end(15) < end(5) - 100., "follows: {top:?}");
        assert!((end(59) - end(50)).abs() < 1., "holds: {top:?}");
    }

    #[test]
    fn a_pan_moves_both_ways_and_says_what_shows() {
        let ctx = egui::Context::default();
        let mut seen = Vec::new();
        for step in 0..30 {
            let mut events = vec![Event::PointerMoved(Pos2::new(100., 60.))];
            if step == 3 {
                events.push(Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(-50., -70.),
                    modifiers: Modifiers::NONE,
                });
            }
            let draw = |ui: &mut Ui<'_>| {
                ui.region(200., 100., |ui| {
                    ui.pan("pan", |ui| {
                        let all = ui.claim(900., 800.);
                        let view = ui.visible();
                        seen.push((view.x - all.x, view.y - all.y));
                    });
                });
            };
            let _ = frame(&ctx, events, draw, true);
        }
        let (first, last) = (seen[2], seen[29]);
        assert!((last.0 - first.0 - 50.).abs() < 1., "{first:?} {last:?}");
        assert!((last.1 - first.1 - 70.).abs() < 1., "{first:?} {last:?}");
    }

    #[test]
    fn a_trail_has_every_place_between_two_frames() {
        let ctx = egui::Context::default();
        let moves = [(10., 10.), (40., 90.), (80., 20.)];
        let events = moves.map(|(x, y)| Event::PointerMoved(Pos2::new(x, y)));
        let mut trail = Vec::new();
        let _ = frame(&ctx, events.to_vec(), |ui| trail = ui.trail(), true);
        assert_eq!(trail, moves.map(|(x, y)| Trace::Moved(Point::new(x, y))));
        let on = Pos2::new(60., 50.);
        let mut events = button(on, true);
        events.push(Event::PointerMoved(Pos2::new(90., 60.)));
        events.extend(button(Pos2::new(90., 60.), false));
        events.push(Event::PointerGone);
        let _ = frame(&ctx, events, |ui| trail = ui.trail(), true);
        trail.retain(|t| !matches!(t, Trace::Moved(_)));
        let (down, up) = (Point::new(60., 50.), Point::new(90., 60.));
        let (down, up) = (
            Trace::Pressed(down, Button::Primary),
            Trace::Released(up, Button::Primary),
        );
        assert_eq!(trail, [down, up, Trace::Gone]);
    }

    /// Both ends of a quick click can fall between two frames, with the
    /// pointer already elsewhere by the second.
    #[test]
    fn a_press_says_where_it_was_and_with_which_button() {
        let ctx = egui::Context::default();
        let _ = frame(
            &ctx,
            Vec::new(),
            |ui| _ = ui.stroke_target(AREA, "Grid"),
            true,
        );
        for (which, other) in [
            (PointerButton::Primary, false),
            (PointerButton::Secondary, true),
        ] {
            let at = |pos, pressed| Event::PointerButton {
                pos,
                button: which,
                pressed,
                modifiers: Modifiers::NONE,
            };
            let (on, off) = (Pos2::new(60., 50.), Pos2::new(300., 200.));
            let events = vec![
                Event::PointerMoved(on),
                at(on, true),
                at(on, false),
                Event::PointerMoved(off),
            ];
            let mut stroke = axui::surface::Stroke::default();
            let draw = |ui: &mut Ui<'_>| stroke = ui.stroke_target(AREA, "Grid");
            let _ = frame(&ctx, events, draw, true);
            let press = stroke.pressed.expect("it was on the grid");
            assert_eq!((press.at, press.other), (Point::new(60., 50.), other));
            assert_eq!(stroke.held, None);
        }
    }

    #[test]
    fn a_field_says_when_the_keyboard_leaves_it() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let (mut first, mut second) = (String::new(), String::new());
        let mut left = Vec::new();
        for events in [
            Vec::new(),
            key(Key::Tab, true),
            vec![Event::Text("7".to_owned())],
            key(Key::Tab, true),
            Vec::new(),
            key(Key::Enter, true),
            Vec::new(),
        ] {
            let draw = |ui: &mut Ui<'_>| {
                let a = ui.entry(90., &mut first, "First", "");
                let b = ui.entry(90., &mut second, "Second", "");
                left.push((a.left, a.submitted, b.left, b.submitted));
            };
            let _ = frame(&ctx, events, draw, true);
        }
        let count = |f: fn(&(bool, bool, bool, bool)) -> bool| left.iter().filter(|l| f(l)).count();
        assert_eq!(first, "7");
        assert_eq!([count(|l| l.0), count(|l| l.1)], [1, 0], "{left:?}");
        assert_eq!([count(|l| l.2), count(|l| l.3)], [1, 1], "{left:?}");
    }

    #[test]
    fn a_part_in_another_theme_leaves_the_page_in_its_own() {
        use axui::app::hosted::Frame;
        use axui::design::{palette, theme::Theme};
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        palette::set_current_theme(Theme::DARK.id());
        let mut inks = Vec::new();
        let draw = |ui: &mut Ui<'_>| {
            let frame = Frame {
                ground: Ink::PAGE,
                edge: None,
                radius: 4.,
                padding: 8.,
            };
            ui.themed(Theme::LIGHT.id(), |ui| {
                inks.push(palette::current_theme());
                ui.framed(frame, |ui| ui.label("Light"));
            });
            inks.push(palette::current_theme());
        };
        let shapes = frame(&ctx, Vec::new(), draw, true).shapes;
        assert_eq!(inks, [Theme::LIGHT.id(), Theme::DARK.id()]);
        let light = palette::palette(Theme::LIGHT.id()).bg;
        assert!(shapes
            .iter()
            .any(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.fill == light)));
    }

    #[test]
    fn a_painted_choice_tells_one_click_from_two() {
        let ctx = egui::Context::default();
        let on = Pos2::new(20., 20.);
        let (mut one, mut two) = (0, 0);
        let mut events = vec![Vec::new()];
        for _ in 0..2 {
            events.push(button(on, true));
            events.push(button(on, false));
        }
        for events in events {
            let draw = |ui: &mut Ui<'_>| {
                let row = ui.painted_choice(60., 40., "Forest", false, |_, _, _| {});
                one += usize::from(row.clicked);
                two += usize::from(row.double_clicked);
            };
            let _ = frame(&ctx, events, draw, true);
        }
        assert_eq!((one, two), (2, 1));
    }

    #[test]
    fn a_settings_card_answers_its_lines() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let (mut switched, mut picked) = (0, Vec::new());
        for events in [
            Vec::new(),
            key(Key::Tab, true),
            key(Key::Space, true),
            key(Key::Tab, true),
            key(Key::Tab, true),
            key(Key::Space, true),
        ] {
            let draw = |ui: &mut Ui<'_>| {
                ui.section_card(None, "Look", |ui| {
                    switched += usize::from(ui.switch_line("Compact", None, false));
                    let modes = [("Light", true), ("Dark", false)];
                    picked.extend(ui.choice_line("mode", "Mode", None, &modes));
                });
            };
            let _ = frame(&ctx, events, draw, true);
        }
        assert_eq!((switched, picked), (1, vec![1]));
    }

    #[test]
    fn a_region_keeps_its_size_however_little_is_in_it() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let (mut before, mut after, mut gap) = (0., 0., 0.);
        let draw = |ui: &mut Ui<'_>| {
            (before, gap) = (ui.room().y, ui.row_gap());
            ui.region(120., 90., |ui| ui.label("Short"));
            after = ui.room().y;
        };
        let _ = frame(&ctx, Vec::new(), draw, true);
        assert!((after - before - gap - 90.).abs() < 0.5, "{before} {after}");
    }

    #[test]
    fn a_tip_shows_over_a_button_and_leaves_it_working() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        ctx.style_mut(|s| {
            s.interaction.tooltip_delay = 0.;
            s.interaction.show_tooltips_only_when_still = false;
        });
        let on = Pos2::new(24., 20.);
        let (mut shown, mut clicks) = (false, 0);
        for events in [
            Vec::new(),
            vec![Event::PointerMoved(on)],
            Vec::new(),
            Vec::new(),
            button(on, true),
            button(on, false),
        ] {
            let draw = |ui: &mut Ui<'_>| {
                ui.tip("What it does", |ui| {
                    clicks += usize::from(ui.chip("Do it", false))
                });
            };
            let output = frame(&ctx, events, draw, true);
            shown |= output.shapes.iter().any(
                |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == "What it does"),
            );
        }
        assert!(shown, "the tip");
        assert_eq!(clicks, 1);
    }

    #[test]
    fn a_tip_over_a_painted_place_leaves_the_click_to_what_is_under_it() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        ctx.style_mut(|style| {
            style.interaction.tooltip_delay = 0.;
            style.interaction.show_tooltips_only_when_still = false;
        });
        let on = Pos2::new(AREA.x + 4., AREA.y + 4.);
        let (mut shown, mut clicks) = (false, 0);
        for events in [
            Vec::new(),
            vec![Event::PointerMoved(on)],
            Vec::new(),
            Vec::new(),
            button(on, true),
            button(on, false),
        ] {
            let draw = |ui: &mut Ui<'_>| {
                clicks += usize::from(ui.target(AREA, "Card").click.is_some());
                ui.tip_at(AREA, "What it means");
            };
            let output = frame(&ctx, events, draw, true);
            shown |= output.shapes.iter().any(
                |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == "What it means"),
            );
        }
        assert!(shown, "the tip");
        assert_eq!(clicks, 1);
    }

    #[test]
    fn the_systems_copy_is_the_copy_shortcut_and_is_taken_once() {
        use axui::app::hosted::{Context, Key, Shortcut};
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            events: vec![Event::Copy],
            ..Default::default()
        };
        let mut taken = Vec::new();
        let _ = ctx.run(input, |ctx| {
            let page = Context::from(ctx);
            for (modifier, key) in [
                (Shortcut::Plain, Key::C),
                (Shortcut::Command, Key::X),
                (Shortcut::Command, Key::C),
                (Shortcut::Command, Key::C),
            ] {
                taken.push(page.consume(modifier, key));
            }
        });
        assert_eq!(taken, [false, false, true, false]);
    }

    #[test]
    fn the_systems_paste_is_the_paste_shortcut_and_is_taken_once() {
        use axui::app::hosted::{Context, Key, Shortcut};
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            events: vec![Event::Paste("a file".into())],
            ..Default::default()
        };
        let mut taken = [false; 2];
        let _ = ctx.run(input, |ctx| {
            let page = Context::from(ctx);
            taken = [(); 2].map(|()| page.consume(Shortcut::Command, Key::V));
        });
        assert_eq!(taken, [true, false]);
    }

    #[test]
    fn an_app_says_whether_its_window_keeps_its_layout() {
        use axui::app::hosted::{host, App, Context};
        struct Keeps(bool);
        impl App for Keeps {
            fn frame(&mut self, _: &Context<'_>) {}
            fn keeps_layout(&self) -> bool {
                self.0
            }
        }
        for keeps in [true, false] {
            assert_eq!(host(Keeps(keeps)).persist_egui_memory(), keeps);
        }
    }

    #[cfg(feature = "accesskit")]
    #[test]
    fn what_is_painted_reads_as_a_label_a_meter_or_a_picture() {
        use egui::accesskit::Role;
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        ctx.enable_accesskit();
        let room = |y| axui::surface::Rect {
            x: 10.0,
            y,
            width: 80.0,
            height: 20.0,
        };
        let mut open = false;
        let output = frame(
            &ctx,
            Vec::new(),
            |page| {
                page.spoken(room(100.0), "Area 12 mm");
                page.meter(room(140.0), "Speed", 30.0, 200.0, "Strokes in an hour");
                page.figure(40.0, 40.0, "A map", |_, _| {});
                page.fold_with("Layers", "3 hidden", &mut open, |_| {});
            },
            true,
        );
        let written = output
            .shapes
            .iter()
            .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == "3 hidden"));
        assert!(written);
        let node = |label| node(&output, label);
        assert_eq!(node("Area 12 mm").role(), Role::Label);
        assert_eq!(node("A map").role(), Role::Image);
        let meter = node("Speed");
        assert_eq!(meter.role(), Role::Meter);
        assert_eq!(meter.numeric_value(), Some(30.0));
        assert_eq!(meter.max_numeric_value(), Some(200.0));
        assert_eq!(meter.description(), Some("Strokes in an hour"));
    }

    #[test]
    fn tab_is_typed_only_in_a_field_that_says_so() {
        use axui::app::hosted::Entry;
        let typed = |entry: Entry<'static>| {
            let ctx = egui::Context::default();
            axui::design::typography::install_fonts(&ctx);
            let mut text = String::new();
            for step in 0..4 {
                let events = if step == 3 {
                    key(egui::Key::Tab, true)
                } else {
                    Vec::new()
                };
                let draw = |page: &mut axui::app::hosted::Ui<'_>| {
                    page.enter(entry.focus(step == 0), &mut text);
                };
                frame(&ctx, events, draw, true);
            }
            text
        };
        assert_eq!(typed(Entry::new("Words", 200.0).lines(3)), "");
        assert_eq!(typed(Entry::new("Words", 200.0).lines_with_tabs(3)), "\t");
    }

    #[test]
    fn plain_words_and_headings_wear_the_theme() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let draw = |page: &mut axui::app::hosted::Ui<'_>| {
            page.label("plain");
            page.heading("heading");
            page.title("title");
        };
        let pal = axui::design::palette::current();
        let mut seen = Vec::new();
        for shape in frame(&ctx, Vec::new(), draw, true).shapes {
            if let egui::Shape::Text(t) = shape.shape {
                let ink = t.galley.job.sections[0].format.color;
                seen.push((t.galley.text().to_owned(), ink));
            }
        }
        let want = [
            ("plain", pal.fg_dim),
            ("heading", pal.fg),
            ("title", pal.fg),
        ];
        assert_eq!(seen, want.map(|(text, ink)| (text.to_owned(), ink)));
    }

    #[test]
    fn words_painted_between_two_pixels_are_moved_onto_one() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let mut corners = Vec::new();
        for _ in 0..2 {
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut page = axui::app::hosted::Ui::from(ui);
                    let passage = axui::app::hosted::Passage::new(
                        "Two words",
                        axui::design::typography::Token::Control,
                        axui::surface::Ink::STRONG,
                    );
                    let room = axui::surface::Rect {
                        x: 20.3,
                        y: 31.7,
                        width: 101.0,
                        height: 40.5,
                    };
                    page.passage_at(room, &passage.centred());
                });
            });
            corners = output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Mesh(m) => Some(m.vertices[0].pos),
                    _ => None,
                })
                .collect();
        }
        assert_eq!(corners.len(), 1);
        assert_eq!(corners[0], corners[0].round());
    }

    #[test]
    fn alt_with_the_command_key_is_a_shortcut_of_its_own() {
        let press = |alt| {
            let ctx = egui::Context::default();
            let modifiers = egui::Modifiers {
                alt,
                ..egui::Modifiers::COMMAND
            };
            let input = egui::RawInput {
                modifiers,
                events: vec![Event::Key {
                    key: egui::Key::Num1,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                }],
                ..Default::default()
            };
            let mut taken = [false; 2];
            let _ = ctx.run(input, |ctx| {
                let page = Context::from(ctx);
                taken = [
                    axui::app::hosted::Shortcut::CommandAlt,
                    axui::app::hosted::Shortcut::Command,
                ]
                .map(|with| page.consume(with, axui::app::hosted::Key::Digit(1)));
            });
            taken
        };
        assert_eq!(press(true), [true, false]);
        assert_eq!(press(false), [false, true]);
    }

    #[test]
    fn a_command_hides_the_sidebar_and_brings_it_back() {
        let dir = std::env::temp_dir().join(format!("axui-sidebar-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("sidebar.toml");
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let mut shown = Vec::new();
        let mut room = Vec::new();
        for step in 0..12 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(900., 500.),
                )),
                time: Some(f64::from(step)),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                let page = Context::from(ctx);
                page.sidebar_file(&file);
                if step == 4 || step == 8 {
                    shown.push(page.toggle_sidebar("contract"));
                }
                page.sidebar("contract", 0, &[(0, "All", axui::design::icons::Icon::Tag)]);
                room.push(ctx.available_rect().width());
            });
        }
        std::fs::remove_file(&file).unwrap();
        std::fs::remove_dir(&dir).unwrap();
        assert_eq!(shown, [false, true]);
        assert!(room[7] > room[3], "hidden gives its room back: {room:?}");
        assert!((room[11] - room[3]).abs() < 0.5, "it returns: {room:?}");
    }

    #[test]
    fn things_in_the_sidebar_may_share_an_icon_and_none_says_so() {
        use axui::app::hosted::Thing;
        use axui::design::icons::Icon;
        let file = std::env::temp_dir().join(format!("axui-things-{}.toml", std::process::id()));
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let thing = |label, depth| Thing {
            label,
            icon: Icon::Folder,
            depth,
        };
        let things = [thing("sda", 0), thing("sda1", 1)];
        let at = Pos2::new(60., 55.);
        let mut clicked = Vec::new();
        for step in 0..7 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(900., 500.),
                )),
                events: match step {
                    4 => button(at, true),
                    5 => button(at, false),
                    _ => Vec::new(),
                },
                ..Default::default()
            };
            let shown = if step == 6 { &things[..0] } else { &things[..] };
            let _ = ctx.run(input, |ctx| {
                let page = Context::from(ctx);
                page.sidebar_file(&file);
                clicked.extend(page.sidebar_things("things", None, shown, "None yet"));
            });
        }
        assert_eq!(clicked, [1]);
        assert!(!file.exists(), "showing it writes nothing");
    }

    #[test]
    fn an_embedded_page_feels_the_pointer_and_then_the_keyboard() {
        use axui::app::hosted::{By, Embedded, Given};
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let at = Pos2::new(60., 50.);
        let wheel = Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0., -1.),
            modifiers: Modifiers::NONE,
        };
        let mut seen: Vec<Embedded> = Vec::new();
        for events in [
            vec![Event::PointerMoved(at)],
            vec![Event::Text("lost".into()), wheel],
            button(at, true),
            button(at, false),
            vec![Event::Text("a".into()), Event::Copy],
            key(Key::Escape, true),
            key(Key::ArrowUp, true),
        ] {
            let draw = |ui: &mut Ui<'_>| {
                seen.push(ui.embed(AREA, "Page"));
                ui.chip("After", false);
            };
            let _ = frame(&ctx, events, draw, true);
        }
        let point = Point::new(60., 50.);
        assert_eq!(seen[0].events, [Given::Moved(point)]);
        let turned = Given::Wheel {
            at: point,
            by: By::Lines,
            across: 0.,
            down: -1.,
        };
        assert_eq!(
            (&seen[1].events[..], seen[1].focused),
            (&[turned][..], false)
        );
        assert_eq!(seen[2].events.len(), 2);
        assert_eq!(seen[4].events, [Given::Text("a".into()), Given::Copy]);
        assert!(
            seen[5].focused && seen[6].focused,
            "both keys are the page's"
        );
        assert!(matches!(seen[6].events[..], [Given::Key(k)] if k.down));
    }

    #[test]
    fn cells_keep_tab_and_take_the_keyboard_when_asked() {
        use axui::app::hosted::{Embedded, Given};
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let mut seen: Vec<Embedded> = Vec::new();
        for (step, events) in [vec![], vec![], key(Key::Tab, true), vec![]]
            .into_iter()
            .enumerate()
        {
            let draw = |ui: &mut Ui<'_>| {
                seen.push(ui.cells(AREA, "Cells", step == 0));
                ui.chip("After", false);
            };
            let _ = frame(&ctx, events, draw, true);
        }
        assert!(seen[1].focused);
        assert!(
            matches!(seen[2].events[..], [Given::Key(k)] if k.down),
            "{:?}",
            seen[2]
        );
        assert!(seen[3].focused, "Tab stays in it");
    }

    #[test]
    fn a_device_hears_of_a_new_amount_once() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let mut heard = Vec::new();
        let mut chosen = 0;
        let press = |k| [key(k, true), key(k, false)].concat();
        let steps = [
            vec![],
            vec![],
            button(Pos2::new(100., 14.), true),
            vec![Event::PointerMoved(Pos2::new(150., 14.))],
            vec![Event::PointerMoved(Pos2::new(200., 14.))],
            button(Pos2::new(200., 14.), false),
            press(Key::Tab),
            press(Key::ArrowRight),
            press(Key::ArrowRight),
            press(Key::Tab),
            vec![],
            button(Pos2::new(100., 90.), true),
            button(Pos2::new(100., 90.), false),
            vec![],
        ];
        for (step, events) in steps.into_iter().enumerate() {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(400., 300.),
                )),
                time: Some(step as f64 * 0.1),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                Context::from(ctx).body(false, |ui| {
                    let volume = ui.amount_once("Volume", 40, 0..=100, 1, |v| format!("{v}%"));
                    heard.extend(volume.map(|v| (step, v)));
                    ui.setting_line("Name", None, |ui| ui.label("Desk"));
                    chosen += usize::from(ui.radio_line("Headphones", None, false));
                });
            });
        }
        assert_eq!(heard.len(), 2, "{heard:?}");
        assert_eq!(heard[0].0, 5, "when it is let go");
        assert!(
            heard[1].0 > 8,
            "when the keyboard goes elsewhere: {heard:?}"
        );
        assert_eq!(heard[1].1, 42);
        assert_eq!(chosen, 1);
    }

    #[test]
    fn the_explorer_opens_a_file_and_gives_its_place_away() {
        use axui::components::explorer::Explorer;
        let dir = std::env::temp_dir().join(format!("axui-explorer-{}", std::process::id()));
        let root = dir.join("root");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("note.md"), "x").unwrap();
        let mut tree = Explorer::new("contract", &root)
            .pane_file(dir.join("pane.toml"))
            .memory(dir.join("open.txt"));
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let at = Pos2::new(120., 14.);
        let mut opened = Vec::new();
        let mut room = Vec::new();
        let mut drawn = 0;
        for step in 0..9 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(900., 500.),
                )),
                time: Some(f64::from(step) * 0.1),
                events: match step {
                    2 => vec![egui::Event::PointerMoved(at)],
                    3 => button(at, true),
                    4 => button(at, false),
                    _ => Vec::new(),
                },
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                let page = Context::from(ctx);
                if step < 6 {
                    opened.extend(page.explorer(&mut tree).opened);
                } else {
                    page.in_place_of_explorer(&tree, |ui| {
                        drawn += 1;
                        ui.text(Token::Body, "Two results");
                    });
                }
                room.push(ctx.available_rect().width());
            });
        }
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(opened, [root.join("note.md")]);
        assert!(drawn > 0);
        assert!((room[5] - room[8]).abs() < 0.5, "one width: {room:?}");
    }

    #[test]
    fn a_document_takes_typing_where_its_caret_was_put() {
        use axui::app::hosted::{Caret, Document};
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let mut text = "one two three".to_owned();
        let mut caret = Caret::default();
        let mut seen = Vec::new();
        for step in 0..6 {
            if step == 1 {
                caret.select(4, 7);
            }
            let events = match step {
                // Pressed as the caret is put there: meant for something else.
                1 => vec![Event::Text("lost".to_owned())],
                2 => vec![Event::Text("2".to_owned())],
                4 => vec![Event::Text("!".to_owned())],
                _ => Vec::new(),
            };
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(400., 300.),
                )),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                let page = Context::from(ctx);
                page.body(false, |ui| {
                    let shown = Document::new("page", "Notes", 15.).wrap(step % 2 == 0);
                    let changed = ui.document(shown, &mut text, &mut caret);
                    seen.push((changed, caret.selection()));
                });
                assert_eq!(page.typing(), step > 0, "step {step}");
            });
        }
        assert_eq!(text, "one 2! three");
        assert_eq!(seen[1], (false, (4, 7)));
        assert_eq!(seen[2], (true, (5, 5)));
        assert_eq!(seen[4], (true, (6, 6)));
        assert_eq!((caret.at, caret.from), (6, 6));
    }

    #[test]
    fn code_has_colours_and_the_apps_own_change_is_one_step_of_undo() {
        use axui::app::hosted::{Caret, Document};
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let mut text = "let a".to_owned();
        let mut caret = Caret::default();
        let mut size = 15.;
        let ink = axui::design::palette::current().accent;
        let colours = |text: &str| vec![(text.len().min(3), Ink::ACCENT)];
        let command = |key| {
            vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::COMMAND,
            }]
        };
        let mut seen = Vec::new();
        for step in 0..8 {
            match step {
                1 => caret.select(4, 5),
                3 => {
                    caret.replaced(std::mem::replace(&mut text, "let a\nlet a".into()));
                    caret.select(10, 11);
                }
                _ => {}
            }
            let events = match step {
                5 => command(Key::Z),
                6 => vec![Event::PointerMoved(Pos2::new(50., 50.))],
                7 => vec![Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: egui::vec2(0., 1.),
                    modifiers: Modifiers::COMMAND,
                }],
                _ => Vec::new(),
            };
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(400., 300.),
                )),
                time: Some(f64::from(step)),
                events,
                ..Default::default()
            };
            let drawn = ctx.run(input, |ctx| {
                Context::from(ctx).body(false, |ui| {
                    ui.wheel_sizes(&mut size);
                    let shown = Document::new("code", "main.rs", size).read_only(step == 7);
                    ui.code(shown, &mut text, &mut caret, &colours);
                });
            });
            let coloured = drawn.shapes.iter().any(|s| match &s.shape {
                egui::Shape::Text(t) => {
                    let first = &t.galley.job.sections[0];
                    first.format.color == ink && first.byte_range == (0..3)
                }
                _ => false,
            });
            assert!(coloured, "step {step}");
            seen.push((text.clone(), caret.selection(), caret.focused));
        }
        assert_eq!(seen[2], ("let a".to_owned(), (4, 5), true));
        assert_eq!(seen[4], ("let a\nlet a".to_owned(), (10, 11), true));
        assert_eq!(seen[5], ("let a".to_owned(), (4, 5), true));
        assert!(size > 15.);
    }

    #[test]
    fn open_documents_are_chosen_and_closed_on_their_rail() {
        use axui::app::hosted::OpenTab;
        use axui::components::tabs::{HorizontalTabAction, TabMenu};
        use axui::design::file_icons::FileIcon;
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let tab = |label, selected| OpenTab {
            label,
            selected,
            dirty: selected,
            mark: Some(FileIcon::for_path(std::path::Path::new(label), false)),
        };
        let tabs = [tab("a.rs", true), tab("b.toml", false)];
        let at = Pos2::new(150., 20.);
        let mut done = Vec::new();
        for step in 0..5 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(600., 300.),
                )),
                events: match step {
                    2 => button(at, true),
                    3 => button(at, false),
                    _ => Vec::new(),
                },
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                let menu = TabMenu::default();
                done.extend(Context::from(ctx).document_tabs("open", &tabs, menu).action);
            });
        }
        assert_eq!(done, [HorizontalTabAction::Select(1)]);
    }

    /// Finding from a search field: the match shows although the keyboard is
    /// elsewhere, and is brought into the room.
    #[test]
    fn a_document_shows_and_reaches_a_selection_without_the_keyboard() {
        use axui::app::hosted::{Caret, Document};
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let mut text = "line\n".repeat(200) + "found it";
        let mut query = String::new();
        let mut caret = Caret::default();
        let mut found = Vec::new();
        for step in 0..8 {
            if step == 2 {
                caret.select(1000, 1005);
            }
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(400., 300.),
                )),
                time: Some(f64::from(step)),
                ..Default::default()
            };
            let ground = ctx.style().visuals.selection.bg_fill;
            let drawn = ctx.run(input, |ctx| {
                let page = Context::from(ctx);
                page.action_bar("find", |ui| {
                    ui.search(&mut query, "Find", step == 3);
                });
                page.body(false, |ui| {
                    let shown = Document::new("page", "Notes", 15.);
                    ui.document(shown, &mut text, &mut caret);
                });
            });
            found.push(drawn.shapes.iter().any(|s| match &s.shape {
                egui::Shape::Text(t) => {
                    let marked = |s: &egui::text::LayoutSection| s.format.background == ground;
                    let end = t.pos.y + t.galley.size().y;
                    t.galley.job.sections.iter().any(marked) && end < 310.
                }
                _ => false,
            }));
            assert_eq!(caret.selection().1, if step < 2 { 0 } else { 1005 });
        }
        assert!(!found[1]);
        assert!(found[7], "{found:?}");
    }

    /// A bar spaces what is in it, so a page adds no gaps of its own.
    #[cfg(feature = "accesskit")]
    #[test]
    fn what_is_in_a_bar_stands_apart() {
        use axui::design::icons::Icon;
        use axui::testing::drive;
        let mut session = drive::Session::new(drive::Screen::new(900., 300.));
        let mut query = String::new();
        let tree = session.settle(&mut |ctx: &egui::Context| {
            Context::from(ctx).action_bar("bar", |ui| {
                ui.search(&mut query, "Find", false);
                ui.tool_button(Icon::Plus, "Add", "Add");
                ui.enabled(true, |ui| {
                    ui.icon_button(Icon::Copy, "Copy", "Copy");
                });
                ui.icon_toggle(Icon::Pen, "Edit", "Edit", false);
                ui.group_rule();
                ui.icon_button(Icon::Reset, "Reload", "Reload");
            });
        });
        let mut all = drive::named_controls(&tree);
        all.retain(|(name, _)| !name.is_empty());
        let of = |name: &str| all.iter().find(|(n, _)| n == name).expect(name).1;
        let gap = |a: &str, b: &str| of(b).x - of(a).right();
        for (a, b) in [("Add", "Copy"), ("Copy", "Edit")] {
            assert_eq!(gap(a, b), 8., "{a}, {b}");
        }
        assert_eq!(gap("Edit", "Reload"), 21.);
        // What is named is where the words go, 8 inside the field's edge.
        assert_eq!(gap("Find", "Add"), 16.);
    }

    /// The search keeps the actions beside it clear, which must not become
    /// height when it stands on its own in a column.
    #[test]
    fn a_search_down_a_column_takes_only_its_own_height() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let mut query = String::new();
        let mut taken = 0.;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            Context::from(ctx).body(false, |ui| {
                ui.column(300., |ui| {
                    let before = ui.room().y;
                    ui.search(&mut query, "Find", false);
                    taken = ui.room().y - before;
                });
            });
        });
        assert!((30. ..60.).contains(&taken), "{taken}");
    }

    #[test]
    fn a_picture_paints_within_a_part_and_blends_and_letters_in_any_face() {
        use axui::surface::{Letters, Point, Side};
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let part = Rect { width: 20., ..AREA };
        let corner = |x, ink| (Point::new(AREA.x, AREA.y) + Point::new(x, 0.) * 2., ink);
        let mut kept = Vec::new();
        let drawn = ctx.run(egui::RawInput::default(), |ctx| {
            Context::from(ctx).body(false, |ui| {
                ui.paint(AREA, &mut |canvas| {
                    canvas.within(part, &mut |canvas| {
                        kept.push(canvas.bounds().width);
                        canvas.within(AREA, &mut |canvas| kept.push(canvas.bounds().width));
                        let corners = [
                            corner(0., Ink::PAGE),
                            corner(5., Ink::ACCENT),
                            corner(9., Ink::GOLD),
                        ];
                        canvas.blend(&corners, &[[0, 1, 2], [0, 1, 7]]);
                    });
                    for (face, text) in [("", "Mine"), ("nobody has this", "Mine"), ("", "मेरा")]
                    {
                        let letters = Letters { size: 20., face };
                        let start = (Side::Start, Side::Start);
                        let end = Point::new(AREA.x, AREA.y);
                        let took = canvas.letter(end, start, letters, text, Ink::STRONG);
                        let (wide, high) = canvas.measure_letters(letters, text);
                        assert_eq!((took.width, took.height), (wide, high));
                        assert!(took.x == AREA.x && wide > 20. && high > 15.);
                    }
                });
            });
        });
        assert_eq!(kept[..2], [20., 20.], "a part of a part stays in it");
        let blended = |s: &egui::epaint::ClippedShape| match &s.shape {
            egui::Shape::Mesh(m) => m.indices == [0, 1, 2] && m.vertices.len() == 3,
            _ => false,
        };
        assert!(drawn.shapes.iter().any(blended));
    }

    #[test]
    fn a_game_reads_its_clock_the_keys_held_and_the_wheel() {
        let ctx = egui::Context::default();
        let mut times = Vec::new();
        for (time, shift, turned) in [(5., false, 0.), (5.25, true, 30.), (5.75, false, 0.)] {
            let input = egui::RawInput {
                time: Some(time),
                modifiers: egui::Modifiers {
                    shift,
                    ..Default::default()
                },
                events: vec![Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0., turned),
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                let page = Context::from(ctx);
                times.push(page.now());
                assert_eq!(page.held().shift, shift);
                assert!(!page.held().command);
                assert!(page.touched() && !page.pointer_down());
                assert_eq!(page.height(), ctx.content_rect().height());
                if turned > 0. {
                    assert!(page.wheel() > 0.);
                }
                page.repaint_after(std::time::Duration::from_millis(250));
            });
        }
        assert_eq!(times, [5., 5.25, 5.75]);
    }

    #[test]
    fn a_face_shows_once_it_is_there_and_no_font_is_refused() {
        let font = include_bytes!("../assets/fonts/jetbrains-mono/JetBrainsMono-Regular.ttf");
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let mut widths = Vec::new();
        for step in 0..3 {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                let page = Context::from(ctx);
                if step == 0 {
                    assert!(page.add_face("contract-mono", font.to_vec()));
                    assert!(!page.add_face("contract-broken", b"no font".to_vec()));
                }
                page.body(false, |ui| {
                    ui.row(|ui| {
                        ui.text_in_face("contract-broken", Token::Body, "iii");
                        let before = ui.width();
                        ui.text_in_face("contract-mono", Token::Body, "iiii");
                        widths.push(before - ui.width());
                    });
                });
            });
        }
        assert!(widths[0].abs() < 0.5, "not there yet: {widths:?}");
        assert!(widths[2] > 20., "drawn in wide letters: {widths:?}");
    }

    /// What the accessibility tree says of the control named `label`.
    fn node<'a>(out: &'a egui::FullOutput, label: &str) -> &'a egui::accesskit::Node {
        let tree = out.platform_output.accesskit_update.as_ref();
        let mut nodes = tree.expect("a tree").nodes.iter();
        let found = nodes.find(|(_, n)| n.label() == Some(label));
        &found.unwrap_or_else(|| panic!("no {label}")).1
    }

    /// A dialog is heard by the name it was given, else by the heading it
    /// begins with. A heading further on belongs to a part of it.
    #[test]
    fn a_dialog_says_what_it_is_called() {
        let called = |show: &dyn Fn(&Context<'_>)| {
            let ctx = egui::Context::default();
            axui::design::typography::install_fonts(&ctx);
            ctx.enable_accesskit();
            let mut out = egui::FullOutput::default();
            for _ in 0..2 {
                out = ctx.run(egui::RawInput::default(), |ctx| show(&Context::from(ctx)));
            }
            let tree = out.platform_output.accesskit_update.expect("a tree");
            let dialog = |n: &&(_, egui::accesskit::Node)| {
                n.1.role() == egui::accesskit::Role::Dialog && n.1.is_modal()
            };
            let (_, node) = tree.nodes.iter().find(dialog).expect("a dialog");
            node.label().map(str::to_owned)
        };
        let name = called(&|page| {
            page.dialog("ask", "Leave", 200., |ui| ui.heading("Sure?"));
        });
        assert_eq!(name.as_deref(), Some("Leave"));
    }

    #[test]
    fn a_box_is_ticked_and_a_fold_opens_from_the_keyboard() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        ctx.enable_accesskit();
        let (mut ticked, mut open, mut inside, mut changes) = (false, false, 0, 0);
        let mut run = |events| {
            frame(
                &ctx,
                events,
                |ui| {
                    changes += usize::from(ui.checkbox("Two sides", &mut ticked));
                    ui.fold("Import issues", &mut open, |_| inside += 1);
                },
                true,
            )
        };
        run(Vec::new());
        run(key(Key::Tab, true));
        run(key(Key::Space, true));
        run(key(Key::Space, false));
        run(key(Key::Tab, true));
        run(key(Key::Space, true));
        let out = run(key(Key::Space, false));
        let toggled = node(&out, "Two sides").toggled();
        assert_eq!(toggled, Some(egui::accesskit::Toggled::True));
        assert!(node(&out, "Import issues").is_expanded().unwrap_or(false));
        assert_eq!((ticked, open, changes), (true, true, 1));
        assert!(inside > 0);
    }

    #[test]
    fn a_chosen_handle_says_so_and_a_spinner_what_it_waits_for() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let out = frame(
            &ctx,
            Vec::new(),
            |ui| {
                ui.handle_choice(30., "First song", true, &[], |_| {});
                ui.handle(30., "Second song", &[], |_| {});
                ui.painted_toggle(30., 20., "Rigid", true, |_, _, _| {});
                ui.painted_toggle(30., 20., "Lock", false, |_, _, _| {});
                ui.quantity_as(
                    "Long",
                    &mut 0.2,
                    0.0..=9.0,
                    0.01,
                    axui::app::hosted::Wording {
                        show: &|m| format!("{:.0} cm", m * 100.),
                        read: &|_| None,
                    },
                );
                ui.spinner("Rendering");
                let kind = axui::components::ToolbarActionKind::Danger;
                ui.icon_action(
                    axui::design::icons::Icon::Clear,
                    "Clear answers",
                    "Clear",
                    kind,
                );
            },
            true,
        );
        let chosen = |label| node(&out, label).toggled();
        assert_eq!(chosen("First song"), Some(egui::accesskit::Toggled::True));
        assert_eq!(chosen("Second song"), None);
        assert_eq!(chosen("Rigid"), Some(egui::accesskit::Toggled::True));
        assert_eq!(chosen("Lock"), Some(egui::accesskit::Toggled::False));
        let long = node(&out, "Long");
        assert_eq!(long.value(), Some("20 cm"));
        node(&out, "Rendering");
        node(&out, "Clear answers");
    }

    #[test]
    fn a_field_gives_the_keyboard_back() {
        let ctx = egui::Context::default();
        let mut typing = Vec::new();
        let mut text = String::new();
        for (focus, release) in [(true, false), (false, false), (false, true), (false, false)] {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                let page = Context::from(ctx);
                page.body(false, |ui| {
                    ui.enter(
                        axui::app::hosted::Entry::new("Hebrew", 100.).focus(focus),
                        &mut text,
                    );
                });
                if release {
                    page.release_keyboard();
                }
                typing.push(page.typing());
            });
        }
        assert_eq!(typing[1..], [true, false, false]);
    }

    #[test]
    fn wrapped_text_is_as_high_as_it_was_measured() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let words = "Anyone may use, copy, change and sell it, if they keep the notice.";
        let (mut wide, mut narrow, mut line) = (0., 0., (0., 0.));
        let _ = frame(
            &ctx,
            Vec::new(),
            |ui| {
                wide = ui.text_height(Token::Body, words, 2000.);
                narrow = ui.text_height(Token::Body, words, 120.);
                line = ui.text_size(20., "Wide");
            },
            true,
        );
        assert!(narrow > 3. * wide, "{narrow} for {wide}");
        assert!(line.0 > 20. && line.1 > 20. && line.1 < 32., "{line:?}");
    }

    #[test]
    fn a_picture_is_copied_shown_small_and_kept_crisp() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        ctx.enable_accesskit();
        let picture = Image::new(2, 1, vec![200; 8]).expect("two pixels").crisp();
        let tile = Rect::centered(Point::new(80., 80.), 40., 40.);
        let (mut clicks, mut modal) = (0, Vec::new());
        let mut run = |events: Vec<Event>, sheet: bool| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            ctx.run(input, |ctx| {
                let page = Context::from(ctx);
                modal.push(page.modal_open());
                page.body(false, |ui| {
                    clicks += usize::from(ui.thumbnail(tile, "Open a.png", Some(&picture), 'a'));
                    ui.thumbnail(AREA, "Open b.png", None, 'b');
                });
                page.sheet("s", "Sheet", &mut { sheet }, |ui| ui.label("Hello"));
                page.copy_image(&picture);
            })
        };
        let out = run(Vec::new(), false);
        let copied = out.platform_output.commands.iter().any(|c| match c {
            egui::OutputCommand::CopyImage(image) => image.size == [2, 1],
            _ => false,
        });
        assert!(copied, "the clipboard gets the picture");
        let filter = |t: &(egui::TextureId, egui::epaint::ImageDelta)| t.1.options;
        let sharp = out.textures_delta.set.iter().map(filter).any(|o| {
            (o.magnification, o.minification)
                == (egui::TextureFilter::Nearest, egui::TextureFilter::Linear)
        });
        assert!(sharp, "square when enlarged, blended when shrunk");
        let _ = run(button(Pos2::new(80., 80.), true), false);
        let _ = run(button(Pos2::new(80., 80.), false), false);
        let _ = run(Vec::new(), true);
        let _ = run(Vec::new(), true);
        assert_eq!(clicks, 1);
        assert_eq!(modal.first(), Some(&false));
        assert_eq!(modal.last(), Some(&true));
    }

    #[test]
    fn a_passage_is_shaped_said_and_cut() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        axui::design::typography::install_fonts(&ctx);
        let long = "سؤال طويل جدًا ".repeat(9);
        let (mut cut, mut room, mut under) = ([false; 2], AREA, 0.);
        let mut out = egui::FullOutput::default();
        for _ in 0..2 {
            let draw = |ui: &mut Ui<'_>| {
                room = ui.room();
                ui.passage(&Passage::new("مرحبا", Token::Body, Ink::STRONG).centred());
                under = ui.room().y;
                let cell = Rect::centered(Point::new(120., 200.), 90., 30.);
                for (n, text) in ["نعم", long.as_str()].into_iter().enumerate() {
                    let words = Passage::new(text, Token::Body, Ink::DIM).lines(1);
                    cut[n] = ui.passage_at(cell, &words);
                }
            };
            out = frame(&ctx, Vec::new(), draw, true);
        }
        assert_eq!(cut, [false, true]);
        assert!(under > room.y + 14., "it takes room in the flow");
        let tree = out.platform_output.accesskit_update.expect("a tree");
        let said: Vec<_> = tree.nodes.iter().filter_map(|(_, n)| n.value()).collect();
        assert_eq!(said, ["مرحبا"], "only the one in the flow is read");
    }

    #[test]
    fn strong_and_italic_runs_share_one_paragraph() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let spans = [
            Span::new("Licence: ", Ink::STRONG).strong(),
            Span::new("to be decided", Ink::DIM).italic(),
        ];
        let mut out = egui::FullOutput::default();
        for _ in 0..2 {
            let draw = |ui: &mut Ui<'_>| _ = ui.prose(Token::Body, &spans, false);
            out = frame(&ctx, Vec::new(), draw, true);
        }
        let runs = out.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.job.sections.clone()),
            _ => None,
        });
        let runs = runs.expect("a paragraph");
        assert_ne!(runs[0].format.font_id, runs[1].format.font_id);
        assert_eq!(
            [runs[0].format.italics, runs[1].format.italics],
            [false, true]
        );
    }

    #[test]
    fn a_mesh_is_prepared_once_and_wears_an_image() {
        use axui::app::hosted::{Corner, Image, Mesh};
        let corners = |x: f32| {
            [(0., 0.), (50., 0.), (0., 50.)].map(|(dx, dy)| Corner {
                on: Point::new(dx / 50., dy / 50.),
                ..Corner::new(Point::new(x + dx, 40. + dy), Ink::ACCENT)
            })
        };
        assert!(Mesh::new(corners(0.).to_vec(), vec![[0, 1, 3]]).is_none());
        let mesh = Mesh::new(corners(10.).to_vec(), vec![[0, 1, 2]]).unwrap();
        let image = Image::new(1, 1, vec![255; 4]).unwrap().reduced();
        let ctx = egui::Context::default();
        let mut drawn = Vec::new();
        for wearing in [None, None, Some(&image)] {
            let shown = ctx.run(egui::RawInput::default(), |ctx| {
                Context::from(ctx).body(false, |ui| ui.mesh(AREA, &mesh, wearing));
            });
            drawn.extend(shown.shapes.into_iter().filter_map(|s| match s.shape {
                egui::Shape::Mesh(mesh) => Some(mesh),
                _ => None,
            }));
        }
        assert_eq!(drawn.len(), 3);
        assert!(std::sync::Arc::ptr_eq(&drawn[0], &drawn[1]));
        assert_ne!(drawn[0].texture_id, drawn[2].texture_id);
        assert_eq!(drawn[2].vertices[1].uv, egui::pos2(1., 0.));
        assert_eq!(drawn[2].indices, [0, 1, 2]);
    }

    #[test]
    fn the_unsaved_question_answers_with_what_was_pressed() {
        use axui::app::close_guard::{CloseChoice, ClosePrompt};
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let prompt = ClosePrompt::new("Save it?")
            .choice(CloseChoice::Save, "Save")
            .choice(CloseChoice::Discard, "Throw away");
        let mut at = None;
        let mut answer = None;
        for step in 0..6 {
            let events = match (step, at) {
                (4, Some(at)) => button(at, true),
                (5, Some(at)) => button(at, false),
                _ => Vec::new(),
            };
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(400., 300.),
                )),
                events,
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                let page = axui::app::hosted::Context::from(ctx);
                answer = answer.or(page.close_question(&prompt));
            });
            at = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == "Throw away" => {
                        Some(t.pos + t.galley.size() / 2.)
                    }
                    _ => None,
                })
                .or(at);
        }
        assert_eq!(answer, Some(CloseChoice::Discard));
    }

    #[test]
    fn a_notice_is_sent_away_by_its_button() {
        use axui::app::hosted::{Context, Notice};
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let (mut at, mut gone) = (None, false);
        for step in 0..6 {
            let events = match (step, at) {
                (4, Some(at)) => button(at, true),
                (5, Some(at)) => button(at, false),
                _ => Vec::new(),
            };
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(400., 300.),
                )),
                events,
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                let page = Context::from(ctx);
                page.body(false, |ui| ui.label("Page"));
                gone |= page.notice(&Notice {
                    id: "loading",
                    message: "Still reading",
                    error: None,
                    dismiss: "Dismiss",
                    remaining: None,
                });
            });
            at = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == "Dismiss" => {
                        Some(t.pos + t.galley.size() / 2.)
                    }
                    _ => None,
                })
                .or(at);
            assert!(step < 5 || gone, "{at:?}");
            assert!(step >= 5 || !gone);
        }
    }

    /// Where each text of a frame is, by its words.
    fn written(output: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
        let text = |shape: &egui::Shape| match shape {
            egui::Shape::Text(t) => Some((
                t.galley.text().to_owned(),
                t.galley.rect.translate(t.pos.to_vec2()),
            )),
            _ => None,
        };
        output
            .shapes
            .iter()
            .filter_map(|s| text(&s.shape))
            .collect()
    }

    #[test]
    fn a_key_moves_nothing_and_a_row_keeps_its_height() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let mut tops = Vec::new();
        for keyed in [false, true] {
            let draw = |ui: &mut Ui<'_>| {
                for name in ["one", "two"] {
                    let line = |ui: &mut Ui<'_>| {
                        // A row that leaves no space after it, and one that does.
                        ui.list_item_with(axui::design::icons::Icon::File, name, false);
                        ui.label("beside");
                    };
                    if keyed {
                        ui.keyed(name, line);
                    } else {
                        line(ui);
                    }
                }
                ui.rows(30., 5., 3, |ui, row| {
                    ui.label(&format!("row {row}"));
                    if row == 0 {
                        ui.label("and more than fits");
                        ui.label("in one row");
                    }
                });
            };
            let out = written(&frame(&ctx, Vec::new(), draw, true));
            tops.push(out.iter().map(|(_, rect)| rect.top()).collect::<Vec<_>>());
            let row = |name: &str| out.iter().find(|(words, _)| words == name).unwrap().1;
            assert_eq!(row("row 1").top() - row("row 0").top(), 35.);
            assert_eq!(row("row 2").top() - row("row 1").top(), 35.);
        }
        assert_eq!(tops[0], tops[1]);
    }

    #[test]
    fn a_tables_rows_are_as_high_as_it_was_told() {
        use axui::components::table::{Column, SortValue, Table};
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let mut out = Vec::new();
        for _ in 0..3 {
            let draw = |ui: &mut Ui<'_>| {
                let table = Table::new("t", vec![Column::new("A", 80.)]).row_height(28.);
                ui.table(
                    table,
                    4,
                    |row, _| SortValue::from(row),
                    |ui, row, _| ui.label(&format!("row {row}")),
                );
                ui.label("below");
            };
            out = written(&frame(&ctx, Vec::new(), draw, true));
        }
        let tops: Vec<f32> = out
            .iter()
            .filter(|(words, _)| words.starts_with("row"))
            .map(|(_, rect)| rect.top())
            .collect();
        assert_eq!(tops.len(), 4);
        assert!(tops.windows(2).all(|w| w[1] - w[0] == 28.), "{tops:?}");
    }

    #[test]
    fn a_document_wraps_only_when_asked_and_its_tabs_line_up() {
        use axui::app::hosted::{Caret, Document};
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let long = "word ".repeat(60);
        let mut text = format!("{long}\na\t1\nabc\t2\n\t3\n\t\t4");
        let mut rows = Vec::new();
        for wrap in [true, false] {
            let mut stops = Vec::new();
            for _ in 0..2 {
                let mut caret = Caret::default();
                let shown = Document::new("page", "Notes", 15.).wrap(wrap);
                let draw = |ui: &mut Ui<'_>| {
                    ui.document(shown, &mut text, &mut caret);
                };
                let out = frame(&ctx, Vec::new(), draw, true);
                for shape in &out.shapes {
                    let egui::Shape::Text(text) = &shape.shape else {
                        continue;
                    };
                    rows.push((wrap, text.galley.rows.len()));
                    let last = |row: &egui::epaint::text::PlacedRow| {
                        row.glyphs.last().map_or(0., |glyph| glyph.pos.x)
                    };
                    let tail = text.galley.rows.len() - 4;
                    stops = text.galley.rows[tail..].iter().map(last).collect();
                }
            }
            let near = |a: f32, b: f32| (a - b).abs() < 1.;
            assert!(
                near(stops[0], stops[1]) && near(stops[1], stops[2]),
                "{stops:?}"
            );
            assert!(near(stops[3], 2. * stops[2]), "{stops:?}");
        }
        assert!(
            rows.iter().all(|&(wrap, rows)| wrap == (rows > 5)),
            "{rows:?}"
        );
    }

    #[test]
    fn a_stacked_chart_says_which_band_is_pointed_at() {
        use axui::components::chart::{ChartSpec, Series};
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let (low, high) = ([(0., 10.), (1., 10.)], [(0., 30.), (1., 30.)]);
        let series = [("low", &low), ("high", &high)].map(|(id, samples)| Series {
            id,
            samples,
            color: None,
        });
        let spec = ChartSpec {
            series: &series,
            x_label: &|x| x.to_string(),
            caption: None,
            accessible_name: "Lines",
            compact: false,
            x_ticks: None,
        };
        let meshes = |out: &egui::FullOutput| -> Vec<egui::Color32> {
            let color = |shape: &egui::Shape| match shape {
                // Not the letters, which are laid over them.
                egui::Shape::Mesh(mesh) if mesh.vertices.len() > 90 => Some(mesh.vertices[0].color),
                _ => None,
            };
            let all = out.shapes.iter();
            all.filter_map(|shape| color(&shape.shape)).collect()
        };
        let (mut seen, mut fills) = (Vec::new(), Vec::new());
        for y in [290., 172., 172., 60., 60.] {
            let moved = vec![Event::PointerMoved(Pos2::new(200., y))];
            let draw = |ui: &mut Ui<'_>| seen.push(ui.chart(200., true, &spec));
            fills.push(meshes(&frame(&ctx, moved, draw, true)));
        }
        // Left alone, no band is greyed. Pointed at one, the other is.
        assert_eq!(fills[0].len(), 2);
        assert_eq!((fills[2][0], fills[4][1]), (fills[0][0], fills[0][1]));
        assert_ne!((fills[2][1], fills[4][0]), (fills[0][1], fills[0][0]));
        seen.remove(0);
        assert_eq!((seen[1].series, seen[1].value), (Some(0), Some(10.)));
        assert_eq!((seen[3].series, seen[3].value), (Some(1), Some(30.)));
        assert_eq!(seen[3].room.height, 200.);
    }

    /// Arrows and Escape go to it like any key; Tab still lets go.
    #[test]
    fn a_part_that_captures_input_holds_it_until_let_go() {
        use axui::app::hosted::{Key as K, Taken};
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let on = Pos2::new(60., 50.);
        let steps = [
            (Vec::new(), false),
            (button(on, true), true),
            (button(on, false), true),
            (key(Key::ArrowUp, true), true),
            (key(Key::Escape, true), true),
            (vec![Event::Text("ğü".to_owned())], true),
            (key(Key::F7, false), true),
            (vec![Event::Copy], true),
            (key(Key::Tab, true), false),
            (Vec::new(), false),
            (button(on, true), true),
            (button(on, false), true),
            (button(Pos2::new(300., 250.), true), false),
        ];
        let mut seen = Vec::new();
        for (step, (events, held)) in steps.into_iter().enumerate() {
            let mut now = None;
            let draw = |ui: &mut Ui<'_>| {
                now = Some(ui.capture_input(AREA, "Screen"));
                ui.chip("After", false);
            };
            let _ = frame(&ctx, events, draw, true);
            let now = now.expect("it was drawn");
            assert_eq!(now.held, held, "step {step}");
            seen.push(now);
        }
        let down = |i: usize| match &seen[i].events[..] {
            [Taken::Key(k)] => (k.key, k.down),
            other => panic!("{other:?}"),
        };
        assert_eq!(down(3), (K::ArrowUp, true));
        assert_eq!(down(4), (K::Escape, true));
        assert_eq!(down(6), (K::F7, false));
        assert_eq!(seen[5].events, [Taken::Text("ğü".to_owned())]);
        let copied = seen[7].events.iter().map(|e| match e {
            Taken::Key(k) => (k.key, k.down),
            other => panic!("{other:?}"),
        });
        assert_eq!(copied.collect::<Vec<_>>(), [(K::C, true), (K::C, false)]);
        assert_eq!(seen[1].buttons, [true, false, false]);
        assert!(!seen[1].activated && seen[2].activated);
        let at = Point::new(60., 50.);
        let release = Taken::Button {
            at,
            button: Button::Primary,
            down: false,
        };
        assert_eq!(seen[2].events, [release]);
    }

    #[test]
    fn stops_answer_only_a_new_choice() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let stops = [(-1., "Low"), (0., "Middle"), (1., "High")];
        let mut answers = Vec::new();
        for events in [Vec::new(), key(Key::Tab, true), key(Key::ArrowRight, true)] {
            let draw = |ui: &mut Ui<'_>| answers.push(ui.stops("Spin", &stops, 1));
            let _ = frame(&ctx, events, draw, true);
        }
        assert_eq!(answers, [None, None, Some(2)]);
    }

    /// One line fills its room to the last letter that fits; more lines break
    /// between words.
    #[test]
    fn a_line_too_long_is_cut_at_its_end_and_not_at_a_word() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let text = "short extraordinarilylongword";
        let place = Rect {
            x: 0.,
            y: 0.,
            width: 120.,
            height: 60.,
        };
        let shown = |lines| {
            let draw = |ui: &mut Ui<'_>| {
                ui.text_at(place, Token::Body, text, Ink::STRONG, lines, false);
            };
            let shapes = frame(&ctx, Vec::new(), draw, true).shapes;
            let rows = shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text().starts_with("short") => {
                    Some(t.galley.rows.iter().map(|r| r.text()).collect::<Vec<_>>())
                }
                _ => None,
            });
            rows.expect("it is drawn")
        };
        let one = shown(1);
        assert!(
            one.len() == 1 && one[0].starts_with("short extra"),
            "{one:?}"
        );
        assert_eq!(shown(2)[0].trim(), "short");
    }

    #[test]
    fn text_is_measured_at_the_size_it_is_drawn() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let (mut plain, mut same, mut large) = ((0., 0.), (0., 0.), (0., 0.));
        let draw = |ui: &mut Ui<'_>| {
            plain = ui.measure(Style::Body, 1.0, "Words");
            large = ui.measure(Style::Body, 2.0, "Words");
            ui.paint(AREA, &mut |c| same = c.measure(Style::Body, "Words"));
        };
        let _ = frame(&ctx, Vec::new(), draw, true);
        assert_eq!(plain, same);
        assert!((large.0 / plain.0 - 2.0).abs() < 0.1, "{plain:?} {large:?}");
    }

    #[test]
    fn text_starts_or_ends_at_its_point_and_an_own_colour_is_kept() {
        let ctx = egui::Context::default();
        let own = Ink::of(Role::Own(1, 2, 3));
        let output = frame(
            &ctx,
            Vec::new(),
            |ui| {
                ui.paint(AREA, &mut |canvas| {
                    canvas.text_after(Point::new(40., 50.), 12., "after", own);
                    canvas.text_before(Point::new(200., 50.), 12., "before", own);
                    let corner = |x, y| Point::new(x, y);
                    canvas.shape(&[corner(30., 35.), corner(50., 35.), corner(40., 60.)], own);
                });
            },
            true,
        );
        let (mut words, mut shapes) = (0, 0);
        for clipped in &output.shapes {
            match &clipped.shape {
                egui::Shape::Text(t) => {
                    let line = t.galley.rect.translate(t.pos.to_vec2());
                    let (edge, want) = match t.galley.text() {
                        "after" => (line.left(), 40.),
                        "before" => (line.right(), 200.),
                        _ => continue,
                    };
                    assert!((edge - want).abs() < 1., "{line:?}");
                    assert!((line.center().y - 50.).abs() < 1., "{line:?}");
                    words += 1;
                }
                egui::Shape::Path(p) if p.fill == egui::Color32::from_rgb(1, 2, 3) => shapes += 1,
                _ => {}
            }
        }
        assert_eq!((words, shapes), (2, 1));
    }

    #[cfg(feature = "accesskit")]
    #[test]
    fn a_part_is_named_and_leaves_the_click_to_its_target() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let at = Pos2::new(60., 50.);
        let mut clicks = 0;
        let mut named = 0;
        for events in [Vec::new(), button(at, true), button(at, false)] {
            let draw = |ui: &mut Ui<'_>| {
                clicks += usize::from(ui.target(AREA, "Board").click.is_some());
                ui.part(pair().cell(0, 0), "Row 1: empty");
            };
            let output = frame(&ctx, events, draw, true);
            let update = output.platform_output.accesskit_update.expect("a tree");
            let text = |n: &egui::accesskit::Node| {
                axui::testing::accessibility::text_of(n) == Some("Row 1: empty")
            };
            named = update.nodes.iter().filter(|(_, n)| text(n)).count();
        }
        assert_eq!((clicks, named), (1, 1));
    }

    /// A floating part is no dialog: Tab goes from the page into it and out
    /// again, and the page under it still takes clicks.
    #[cfg(feature = "accesskit")]
    #[test]
    fn tab_walks_through_a_floating_part() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        axui::design::typography::install_fonts(&ctx);
        let at = Pos2::new(60., 50.);
        let mut focus = Vec::new();
        let mut clicks = 0;
        let tab = || key(Key::Tab, true);
        let batches = [Vec::new(), Vec::new(), tab(), tab(), tab()];
        for events in batches
            .into_iter()
            .chain([button(at, true), button(at, false)])
        {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(400., 300.),
                )),
                events,
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                let page = Context::from(ctx);
                page.body(false, |ui| {
                    clicks += usize::from(ui.tile(pair().cell(0, 0), tile("Under")));
                });
                page.floating("card", Place::BottomRight(10., 10.), |ui| {
                    ui.popup(8.0, |ui| {
                        ui.button(80., "Over");
                    });
                });
            });
            let tree = output.platform_output.accesskit_update.expect("a tree");
            let on = tree.nodes.iter().find(|(id, _)| *id == tree.focus);
            focus.push(on.and_then(|(_, n)| n.label().map(str::to_owned)));
        }
        let walked: Vec<_> = focus[2..5].iter().flatten().map(String::as_str).collect();
        assert!(walked.contains(&"Over"), "Tab goes in: {focus:?}");
        assert!(walked.contains(&"Under"), "and out: {focus:?}");
        assert_eq!(clicks, 1);
    }

    #[test]
    fn a_floating_part_keeps_clear_of_the_panels() {
        let ctx = egui::Context::default();
        let (mut at, mut density, mut top) = (Vec::new(), 0., 0.);
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(400., 300.),
                )),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                let page = Context::from(ctx);
                page.side_panel("facts", 150., |ui| density = ui.density());
                page.band("tools", axui::app::hosted::Edge::Top, |ui| {
                    top = ui.claim(40., 50.).bottom()
                });
                for place in [
                    Place::BottomRight(10., 20.),
                    Place::BottomLeft(10., 20.),
                    Place::TopLeft(10., 20.),
                    Place::TopRight(10., 20.),
                ] {
                    page.floating(&format!("{place:?}"), place, |ui| {
                        at.push(ui.claim(40., 30.));
                    });
                }
            });
        }
        let [right, left, over, across] = at[at.len() - 4..] else {
            panic!("four parts")
        };
        assert!((230. - right.right()).abs() < 20., "{right:?}");
        assert!((left.x - 10.).abs() < 1., "{left:?}");
        assert!((right.bottom() - 280.).abs() < 1., "{right:?}");
        assert!((over.x - 10.).abs() < 1., "{over:?}");
        assert!((over.y - top - 20.).abs() < 10., "{over:?} under {top}");
        assert!((across.y - over.y).abs() < 1., "{across:?}");
        assert!((across.right() - right.right()).abs() < 1., "{across:?}");
        assert!((density - ctx.pixels_per_point()).abs() < f32::EPSILON);
    }

    /// What a grab target reports for each batch of events, and what
    /// `hovering` says of the same place.
    fn grabs(batches: Vec<Vec<Event>>) -> Vec<(Grab, Option<Point>)> {
        let ctx = egui::Context::default();
        let mut seen = Vec::new();
        for events in [vec![Vec::new()], batches].concat() {
            let draw = |ui: &mut Ui<'_>| {
                seen.push((ui.grab_target(AREA, "Map"), ui.hovering(AREA)));
            };
            let _ = frame(&ctx, events, draw, true);
        }
        seen
    }

    #[test]
    fn a_grab_is_a_drag_or_a_click_and_never_both() {
        let (from, to) = (Pos2::new(60., 50.), Pos2::new(100., 40.));
        let still = grabs(vec![button(from, true), button(from, false), Vec::new()]);
        let clicks: Vec<Point> = still.iter().filter_map(|(g, _)| g.click).collect();
        assert_eq!(clicks, [Point::new(60., 50.)]);
        assert!(still.iter().all(|(g, _)| g.moved == (0., 0.)));
        let press = || [button(from, true), button(from, false)];
        let twice = grabs([press(), press()].concat());
        let doubles = twice.iter().filter(|(g, _)| g.double_clicked).count();
        assert_eq!(doubles, 1);

        let drag = grabs(vec![
            button(from, true),
            vec![Event::PointerMoved(to)],
            button(to, false),
            Vec::new(),
        ]);
        let across: f32 = drag.iter().map(|(g, _)| g.moved.0).sum();
        let down: f32 = drag.iter().map(|(g, _)| g.moved.1).sum();
        assert_eq!((across, down), (40., -10.));
        assert!(drag.iter().all(|(g, _)| g.click.is_none()));
    }

    #[test]
    fn a_wheel_counts_only_over_the_target() {
        let turn = |at: Pos2| {
            let wheel = Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0., -30.),
                modifiers: Modifiers::NONE,
            };
            let seen = grabs(vec![vec![Event::PointerMoved(at)], vec![wheel]]);
            *seen.last().unwrap()
        };
        let (over, hovering) = turn(Pos2::new(60., 50.));
        assert_eq!((over.wheel, over.zoom), (-30., 1.));
        assert_eq!(over.hover, Some(Point::new(60., 50.)));
        assert_eq!(hovering, over.hover);
        let (off, hovering) = turn(Pos2::new(60., 200.));
        assert_eq!((off.wheel, off.hover, hovering), (0., None, None));
    }

    #[test]
    fn text_lies_on_its_point_by_the_sides_asked_for() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let at = Point::new(120., 50.);
        for (side, part) in [(Side::Start, 0.), (Side::Middle, 0.5), (Side::End, 1.)] {
            let mut size = (0., 0.);
            let draw = |ui: &mut Ui<'_>| {
                ui.paint(AREA, &mut |canvas| {
                    size = canvas.measure(Style::Caption, "Lima");
                    canvas.write(at, (side, side), Style::Caption, 1., "Lima", Ink::STRONG);
                });
            };
            let output = frame(&ctx, Vec::new(), draw, true);
            let line = texts(&output)[0].1;
            assert!((line.width() - size.0).abs() < 1., "{line:?} {size:?}");
            assert!((line.height() - size.1).abs() < 1., "{line:?} {size:?}");
            let lies = line.min + line.size() * part;
            assert!((lies.x - at.x).abs() < 1., "{side:?}: {line:?}");
            assert!((lies.y - at.y).abs() < 1., "{side:?}: {line:?}");
        }
    }

    /// Smoothed one by one, neighbouring triangles would show a line between.
    #[test]
    fn triangles_are_one_flat_mesh() {
        let ctx = egui::Context::default();
        let corner = |x, y| Point::new(x, y);
        let (a, b) = (corner(30., 35.), corner(90., 65.));
        let own = Ink::of(Role::Own(1, 2, 3)).at(128);
        let draw = |ui: &mut Ui<'_>| {
            ui.paint(AREA, &mut |canvas| {
                let halves = [[a, corner(90., 35.), b], [a, b, corner(30., 65.)]];
                canvas.triangles(&halves, own);
            });
        };
        let output = frame(&ctx, Vec::new(), draw, true);
        let meshes: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Mesh(mesh) => Some(mesh.indices.len()),
                _ => None,
            })
            .collect();
        assert_eq!(meshes, [6]);
    }

    #[test]
    fn a_long_list_draws_only_the_rows_in_view() {
        let ctx = egui::Context::default();
        let mut drawn = Vec::new();
        for _ in 0..2 {
            drawn.clear();
            let draw = |ui: &mut Ui<'_>| {
                ui.rows(20., 5., 10_000, |ui, i| {
                    drawn.push(i);
                    ui.label("row");
                });
            };
            let _ = frame(&ctx, Vec::new(), draw, true);
        }
        assert_eq!(drawn[0], 0);
        assert!(drawn.windows(2).all(|w| w[1] == w[0] + 1), "{drawn:?}");
        // 300 points hold twelve rows of 25.
        assert!((10..=16).contains(&drawn.len()), "{}", drawn.len());
    }

    #[test]
    fn a_painted_button_says_when_it_is_pointed_at_and_pressed() {
        let ctx = egui::Context::default();
        let at = Pos2::new(40., 20.);
        let (mut clicks, mut hovers) = (0, Vec::new());
        for events in [
            Vec::new(),
            button(at, true),
            button(at, false),
            vec![Event::PointerMoved(Pos2::new(390., 290.))],
        ] {
            let mut over = false;
            let draw = |ui: &mut Ui<'_>| {
                let hit = ui.painted(100., 40., "Ada", |_, _, row| over = row.pointed);
                clicks += usize::from(hit);
            };
            let _ = frame(&ctx, events, draw, true);
            hovers.push(over);
        }
        assert_eq!(clicks, 1);
        assert_eq!((hovers[0], hovers[2], hovers[3]), (false, true, false));
    }

    /// Two pieces on a ground: `events` frame by frame, and what came of each.
    fn listing(batches: Vec<Vec<Event>>) -> Vec<(Touched, Ground, Option<Sweep>, Landing)> {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let rect = |x| axui::surface::Rect {
            x,
            y: 20.,
            width: 80.,
            height: 40.,
        };
        let mut all = Vec::new();
        for (step, events) in batches.into_iter().enumerate() {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(400., 300.),
                )),
                time: Some(step as f64 * 0.1),
                events,
                ..Default::default()
            };
            let mut last = None;
            let _ = ctx.run(input, |ctx| {
                Context::from(ctx).body(false, |ui| {
                    let (mut touched, mut swept) = (Touched::default(), None);
                    let mut landing = Landing::default();
                    let ground = ui.ground("files", &[], |ui, sweep| {
                        swept = sweep;
                        let load = || Load {
                            kind: "files".to_owned(),
                            ids: vec![7, 8],
                        };
                        let piece = Piece::new(7, rect(20.), "Seven").carries(&load);
                        touched = ui.piece(piece, &[], |_, _| ());
                        ui.piece(Piece::new(9, rect(200.), "Nine"), &[], |_, _| ());
                        landing = ui.landing(rect(200.));
                    });
                    last = Some((touched, ground, swept, landing));
                });
            });
            all.extend(last);
        }
        all
    }

    #[test]
    fn a_piece_is_clicked_or_carried_to_a_landing_once() {
        let (at, there) = (Pos2::new(40., 40.), Pos2::new(230., 40.));
        let seen = listing(vec![
            Vec::new(),
            vec![Event::PointerMoved(at)],
            button(at, true),
            button(at, false),
            button(at, true),
            vec![Event::PointerMoved(Pos2::new(90., 40.))],
            vec![Event::PointerMoved(there)],
            vec![Event::PointerMoved(there)],
            button(there, false),
            Vec::new(),
        ]);
        let clicks: Vec<bool> = seen.iter().map(|s| s.0.clicked).collect();
        assert_eq!(clicks.iter().filter(|c| **c).count(), 1, "{clicks:?}");
        assert!(seen[3].0.clicked);
        assert!(seen[7].0.carried && !seen[4].0.carried);
        assert_eq!(seen[7].3.over.as_ref().map(|l| l.ids.len()), Some(2));
        let dropped: Vec<usize> = (0..seen.len())
            .filter(|i| seen[*i].3.dropped.is_some())
            .collect();
        assert_eq!(dropped, [8]);
        assert!(seen.iter().all(|s| s.2.is_none()), "nothing was swept");
        assert_eq!(seen[9].3, Landing::default());
    }

    #[test]
    fn a_drag_over_the_ground_sweeps_from_where_it_was_pressed() {
        let (from, to) = (Pos2::new(150., 100.), Pos2::new(60., 30.));
        let seen = listing(vec![
            Vec::new(),
            vec![Event::PointerMoved(from)],
            button(from, true),
            vec![Event::PointerMoved(to)],
            vec![Event::PointerMoved(to)],
            button(to, false),
            Vec::new(),
        ]);
        let began: Vec<bool> = seen.iter().map(|s| s.2.is_some_and(|s| s.began)).collect();
        assert_eq!(began.iter().filter(|b| **b).count(), 1, "{began:?}");
        let sweep = seen[4].2.expect("a sweep");
        assert_eq!((sweep.rect.x, sweep.rect.right()), (60., 150.));
        let piece = |x| axui::surface::Rect {
            x,
            y: 20.,
            width: 80.,
            height: 40.,
        };
        assert!(sweep.touches(piece(20.)) && !sweep.touches(piece(200.)));
        assert!(seen[6].2.is_none(), "it ends with the button");
        assert!(seen.iter().all(|s| !s.0.clicked && !s.0.carried));
    }

    #[test]
    fn an_edge_between_two_parts_follows_the_pointer_to_its_limit() {
        let ctx = egui::Context::default();
        let mut size = 150.0;
        let (mut left, mut sizes) = (0.0, Vec::new());
        for step in 0..7 {
            let edge = Pos2::new(left + 150., 100.);
            let along = |by| vec![Event::PointerMoved(edge + egui::vec2(by, 0.))];
            let events = match step {
                1 => along(0.),
                2 => button(edge, true),
                3 => along(20.),
                4 => along(500.),
                5 => button(edge + egui::vec2(500., 0.), false),
                _ => Vec::new(),
            };
            let mut widths = [0.0; 2];
            let draw = |ui: &mut Ui<'_>| {
                left = ui.room().x;
                let divider = Divider {
                    id: "panes",
                    label: "Resize the panes",
                    down: false,
                    least: 100.,
                    most: 200.,
                };
                ui.split(divider, &mut size, |ui, second| {
                    widths[usize::from(second)] = ui.width();
                });
            };
            let _ = frame(&ctx, events, draw, true);
            assert_eq!(widths[0], size, "the parts move with the edge");
            sizes.push(size);
        }
        assert_eq!(sizes, [150., 150., 150., 170., 200., 200., 200.]);
    }

    #[test]
    fn a_page_sets_how_far_a_list_is_scrolled_and_hears_of_it() {
        let ctx = egui::Context::default();
        let mut offset = 0.0;
        let mut first = Vec::new();
        for step in 0..4 {
            if step == 2 {
                offset = 400.0;
            }
            let mut rows = Vec::new();
            let draw = |ui: &mut Ui<'_>| {
                ui.scroll_from("list", &mut offset, |ui| {
                    ui.rows(20., 0., 100, |_, row| rows.push(row));
                });
            };
            let _ = frame(&ctx, Vec::new(), draw, true);
            first.push(rows[0]);
        }
        assert_eq!(offset, 400.0);
        assert_eq!(first[1], 0);
        assert!((18..=20).contains(&first[3]), "{first:?}");
    }

    #[test]
    fn a_dividing_line_takes_a_gap_and_no_more() {
        let ctx = egui::Context::default();
        let mut moved = Vec::new();
        let draw = |ui: &mut Ui<'_>| {
            let part = Rect {
                height: 40.,
                ..ui.room()
            };
            let (at, mut size) = (
                Divider {
                    id: "",
                    label: "Name",
                    down: false,
                    least: 9.,
                    most: 99.,
                },
                50.,
            );
            let mut line = |ui: &mut Ui<'_>, id| {
                let before = ui.room();
                ui.divider(part, Divider { id, ..at }, &mut size);
                moved.push((ui.room().x - before.x, ui.room().y - before.y));
            };
            line(ui, "first");
            line(ui, "second");
            ui.row(|ui| line(ui, "in a row"));
        };
        let _ = frame(&ctx, Vec::new(), draw, true);
        assert_eq!(moved, [(0., 3.), (0., 3.), (8., 0.)]);
    }

    /// One app that shows another: the guest is drawn, saved under its own
    /// name, and gets the window's menus only when asked.
    #[test]
    fn a_guest_is_shown_saved_and_ended_with_its_window() {
        use axui::app::hosted::{host, App, Guest, Host, Hosted, OpenTab, Saved, WindowTabs};
        use axui::app::runtime::hosting::{AppRegistration, HostContext, NamespacedStorage};
        use axui::app::runtime::{AppSpec, Harness, KitApp};
        use axui::components::tabs::{HorizontalTabAction, TabRailResponse};
        use eframe::App as _;
        use std::cell::Cell;
        thread_local!(static ENDED: Cell<usize> = const { Cell::new(0) });

        struct Inner(usize);
        impl App for Inner {
            fn frame(&mut self, ctx: &Context<'_>) {
                self.0 += 1;
                ctx.body(false, |ui| {
                    ui.button(90., "Inside");
                });
            }
            fn dirty(&self) -> bool {
                true
            }
            fn on_exit(&mut self) {
                ENDED.set(ENDED.get() + 1);
            }
            fn save(&self, saved: &mut Saved<'_>) {
                saved.set("drawn", (self.0 > 0).to_string());
            }
        }
        struct Outer {
            guest: Guest,
            picked: Option<usize>,
        }
        impl App for Outer {
            fn frame(&mut self, ctx: &Context<'_>) {
                self.guest.show(ctx);
            }
            fn guests(&mut self) -> Vec<&mut Guest> {
                vec![&mut self.guest]
            }
            fn window_tabs(&self) -> Option<WindowTabs<'_>> {
                Some(WindowTabs {
                    tabs: vec![OpenTab {
                        label: self.guest.spec().name,
                        selected: true,
                        dirty: self.guest.dirty(),
                        mark: None,
                    }],
                    add: Some("Another"),
                    menu: Default::default(),
                })
            }
            fn on_window_tabs(&mut self, _: &Context<'_>, done: TabRailResponse) {
                if let Some(HorizontalTabAction::Select(at)) = done.action {
                    self.picked = Some(at);
                }
            }
            fn save(&self, saved: &mut Saved<'_>) {
                saved.set("drawn", "outer".to_owned());
            }
        }
        #[derive(Default)]
        struct Store(std::collections::HashMap<String, String>);
        impl eframe::Storage for Store {
            fn get_string(&self, key: &str) -> Option<String> {
                self.0.get(key).cloned()
            }
            fn set_string(&mut self, key: &str, value: String) {
                self.0.insert(key.to_owned(), value);
            }
            fn flush(&mut self) {}
        }

        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let creation = eframe::CreationContext::_new_kittest(ctx.clone());
        let context = HostContext {
            creation: &creation,
            storage: None,
        };
        let registration = AppRegistration {
            spec: AppSpec {
                name: "Inner",
                app_id: "test.inner",
                ..AppSpec::default()
            },
            create: |_, _, _| Ok(host(Inner(0))),
            legacy_keys: &[],
        };
        let guest = Host::from(&context)
            .admit(registration, Harness::default(), Vec::new())
            .expect("a guest");
        let mut outer = Hosted::new(Outer {
            guest,
            picked: None,
        });
        ctx.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            outer.update(ctx, &mut frame)
        });
        assert_eq!(node(&out, "Inside").role(), egui::accesskit::Role::Button);
        let tabs = outer.work_tabs().expect("tabs");
        assert_eq!((tabs.len(), tabs[0].dirty), (1, true));
        assert_eq!(outer.work_tab_add().as_deref(), Some("Another"));
        drop(tabs);
        outer.on_work_tab(&ctx, HorizontalTabAction::Select(0));
        assert_eq!(outer.0.picked, Some(0));

        let mut store = Store::default();
        outer.save(&mut store);
        assert_eq!(store.0.get("drawn").map(String::as_str), Some("outer"));
        let inner = NamespacedStorage::new("test.inner", &mut store);
        assert_eq!(
            eframe::Storage::get_string(&inner, "drawn").as_deref(),
            Some("true")
        );
        outer.on_exit(None);
        assert_eq!(ENDED.get(), 1);
    }

    /// The window belongs to its own app, so only that one may keep it open.
    #[test]
    fn a_window_asks_its_own_app_before_it_closes_and_no_guest() {
        use axui::app::hosted::{App, Guest, Host, Hosted, Registration};
        use axui::app::runtime::{hosting::HostContext, AppSpec, Harness};
        use eframe::App as _;
        use std::cell::Cell;
        thread_local!(static GUEST: Cell<usize> = const { Cell::new(0) });

        struct Inner;
        impl App for Inner {
            fn frame(&mut self, _: &Context<'_>) {}
            fn may_close(&mut self) -> bool {
                GUEST.set(GUEST.get() + 1);
                false
            }
        }
        struct Outer {
            guest: Guest,
            asked: usize,
            stays: bool,
        }
        impl App for Outer {
            fn frame(&mut self, ctx: &Context<'_>) {
                self.guest.show(ctx);
            }
            fn may_close(&mut self) -> bool {
                self.asked += 1;
                !self.stays
            }
        }
        let ctx = egui::Context::default();
        let creation = eframe::CreationContext::_new_kittest(ctx.clone());
        let context = HostContext {
            creation: &creation,
            storage: None,
        };
        let spec = AppSpec {
            app_id: "test.closing",
            ..AppSpec::default()
        };
        let guest = Host::from(&context)
            .admit(
                Registration::new(spec, |_, _, _| Ok(Box::new(Inner))),
                Harness::default(),
                Vec::new(),
            )
            .expect("a guest");
        let mut outer = Hosted::new(Outer {
            guest,
            asked: 0,
            stays: false,
        });
        for (stays, asked) in [(false, 1), (true, 2)] {
            outer.0.stays = stays;
            let mut input = egui::RawInput::default();
            let window = input.viewports.entry(egui::ViewportId::ROOT).or_default();
            window.events.push(egui::ViewportEvent::Close);
            let mut frame = eframe::Frame::_new_kittest();
            let out = ctx.run(input, |ctx| outer.update(ctx, &mut frame));
            let kept = out.viewport_output[&egui::ViewportId::ROOT]
                .commands
                .contains(&egui::ViewportCommand::CancelClose);
            assert_eq!((outer.0.asked, GUEST.get(), kept), (asked, 0, stays));
        }
    }

    /// The registration that names no toolkit keeps the same things.
    #[test]
    fn a_neutral_registration_makes_a_guest_that_keeps_its_own_values() {
        use axui::app::hosted::{App, Host, Registration, Saved};
        use axui::app::runtime::hosting::{HostContext, HostedApp, NamespacedStorage};
        use axui::app::runtime::{AppSpec, Harness, KitApp as _};
        use eframe::{App as _, Storage};

        struct Inner(String);
        impl App for Inner {
            fn frame(&mut self, _: &Context<'_>) {}
            fn dirty(&self) -> bool {
                self.0 == "old"
            }
            fn save(&self, saved: &mut Saved<'_>) {
                saved.set("words", "new".to_owned());
            }
        }
        #[derive(Default)]
        struct Store(std::collections::HashMap<String, String>);
        impl Storage for Store {
            fn get_string(&self, key: &str) -> Option<String> {
                self.0.get(key).cloned()
            }
            fn set_string(&mut self, key: &str, value: String) {
                self.0.insert(key.to_owned(), value);
            }
            fn flush(&mut self) {}
        }

        let spec = AppSpec {
            name: "Inner",
            app_id: "test.neutral",
            ..AppSpec::default()
        };
        let registration = Registration::new(spec, |host, _, _| {
            Ok(Box::new(Inner(host.saved("words").unwrap_or_default())))
        })
        .legacy_keys(&["words"]);
        let mut store = Store::default();
        store.set_string("words", "old".to_owned());
        let admitted = |store: &Store| {
            let mut creation = eframe::CreationContext::_new_kittest(egui::Context::default());
            creation.storage = Some(store);
            let context = HostContext {
                creation: &creation,
                storage: Some(store),
            };
            let guest = Host::from(&context).admit(registration, Harness::default(), Vec::new());
            assert_eq!(guest.expect("a guest").spec().name, "Inner");
            HostedApp::create(registration, &creation, Harness::default(), Vec::new()).unwrap()
        };
        let mut first = admitted(&store);
        assert!(first.dirty(), "it read the key it had before");
        first.save(&mut store);
        let inner = NamespacedStorage::new("test.neutral", &mut store);
        assert_eq!(inner.get_string("words").as_deref(), Some("new"));
        assert!(!admitted(&store).dirty(), "then its own");
    }

    /// A button over a card is pressed in its place, and by the keyboard too.
    #[test]
    fn a_button_over_a_card_is_pressed_alone_by_pointer_and_by_keyboard() {
        let run = |batches: Vec<Vec<Event>>| {
            let ctx = egui::Context::default();
            axui::design::typography::install_fonts(&ctx);
            let (mut card, mut over, mut next) = (0, 0, Vec::new());
            for events in [vec![Vec::new(), Vec::new()], batches].concat() {
                let draw = |ui: &mut Ui<'_>| {
                    let mut room = AREA;
                    let hit = ui.painted_card(200., 100., "Card", |_, r, _| room = r);
                    let pill = Rect {
                        x: room.x + 100.,
                        y: room.y + 60.,
                        width: 60.,
                        height: 30.,
                    };
                    card += usize::from(hit);
                    over += usize::from(ui.painted_over(pill, "Open", "Open it", |_, _, _| {}));
                    next.push(ui.room().y);
                };
                let _ = frame(&ctx, events, draw, true);
            }
            assert!(next.iter().all(|&y| y >= 108.), "the flow goes on below");
            (card, over)
        };
        let click = |at| vec![button(at, true), button(at, false), Vec::new()];
        assert_eq!(run(click(Pos2::new(130., 80.))), (0, 1));
        assert_eq!(run(click(Pos2::new(40., 30.))), (1, 0));
        let tab = || vec![key(Key::Tab, true), key(Key::Tab, false)];
        let enter = || vec![key(Key::Enter, true), key(Key::Enter, false), Vec::new()];
        assert_eq!(run([tab(), enter()].concat()), (1, 0));
        assert_eq!(run([tab(), tab(), enter()].concat()), (0, 1));
    }

    #[test]
    fn an_image_is_prepared_once_and_again_when_it_changes() {
        let ctx = egui::Context::default();
        let red = [255, 0, 0, 255].repeat(2);
        assert!(Image::new(2, 2, red.clone()).is_none(), "too few pixels");
        assert!(Image::new(0, 0, Vec::new()).is_none());
        let mut image = Image::new(2, 1, red.clone()).unwrap();
        let mut sent = Vec::new();
        for n in 0..4 {
            if n == 2 {
                assert!(!image.set(3, 1, red.clone()), "refused");
                assert!(image.set(1, 2, red.clone()));
            }
            let output = frame(&ctx, Vec::new(), |ui| ui.image_at(AREA, &image), true);
            let ours = |id: &egui::TextureId| *id != egui::TextureId::default();
            let new = output.textures_delta.set.iter().filter(|(id, _)| ours(id));
            sent.push(new.map(|(_, d)| d.image.size()).collect::<Vec<_>>());
            assert_eq!(output.textures_delta.free, []);
        }
        assert_eq!(sent, [vec![[2, 1]], vec![], vec![[1, 2]], vec![]]);
        drop(image);
        let output = frame(&ctx, Vec::new(), |_| {}, true);
        assert_eq!(
            output.textures_delta.free.len(),
            1,
            "nothing is left behind"
        );
    }

    /// Focus on a button is not typing: the page's own keys still work.
    #[test]
    fn only_a_text_field_counts_as_typing() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let mut text = String::new();
        let mut seen = Vec::new();
        let tab = || vec![key(Key::Tab, true), key(Key::Tab, false), Vec::new()];
        for events in [vec![Vec::new()], tab(), tab()].concat() {
            let draw = |ui: &mut Ui<'_>| {
                ui.button(90., "Button");
                ui.entry(120., &mut text, "Field", "");
            };
            let _ = frame(&ctx, events, draw, true);
            let page = Context::from(&ctx);
            seen.push((page.typing(), page.control_focused()));
            let part = |x: f32| axui::surface::Rect {
                x,
                y: 0.0,
                width: 400.0,
                height: 400.0,
            };
            let focused = page.typing() || page.control_focused();
            assert_eq!(page.focus_within(part(0.0)), focused);
            assert!(!page.focus_within(part(4_000.0)));
        }
        assert_eq!(seen[0], (false, false));
        assert_eq!(seen[3], (false, true), "{seen:?}");
        assert_eq!(seen[6], (true, false), "{seen:?}");
    }

    /// A match inside a link splits its text but not the link.
    #[test]
    fn a_link_in_prose_answers_its_number_wherever_it_is_pressed() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let span = |text, link, ground| Span {
            ground,
            link,
            ..Span::new(text, Ink::STRONG)
        };
        let spans = [
            span("Read ", None, None),
            span("the gar", Some(3), None),
            span("den", Some(3), Some(Ink::ACCENT)),
            span(" first.", None, None),
        ];
        let mut runs = Vec::new();
        let read = |ui: &mut Ui<'_>| ui.prose(Token::Body, &spans, false);
        for _ in 0..2 {
            let output = frame(&ctx, Vec::new(), |ui| _ = read(ui), true);
            // The first row alone: a galley's own box takes in the indent.
            let row = |s: &egui::epaint::ClippedShape| match &s.shape {
                egui::Shape::Text(t) => Some(
                    t.galley.rows[0]
                        .rect_without_leading_space()
                        .translate(t.pos.to_vec2()),
                ),
                _ => None,
            };
            runs = output.shapes.iter().filter_map(row).collect();
        }
        assert_eq!(runs.len(), 3, "before, the link, after");
        let press = |at: Pos2| {
            let mut answer = None;
            for events in [button(at, true), button(at, false)] {
                let _ = frame(&ctx, events, |ui| answer = answer.or(read(ui)), true);
            }
            answer
        };
        let link = runs[1];
        assert_eq!(press(link.left_center() + egui::vec2(3., 0.)), Some(3));
        assert_eq!(press(link.right_center() - egui::vec2(3., 0.)), Some(3));
        assert_eq!(press(runs[0].center()), None);
    }

    /// What a page is scrolled to is on screen on the next frames.
    #[test]
    fn revealed_prose_is_scrolled_into_view() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let mut seen = false;
        for n in 0..30 {
            let output = frame(
                &ctx,
                Vec::new(),
                |ui| {
                    ui.scroll("page", 200., |ui| {
                        for i in 0..60 {
                            let line = format!("line {i}");
                            let span = Span::new(&line, Ink::STRONG);
                            ui.prose(Token::Body, &[span], n == 1 && i == 50);
                        }
                    });
                },
                true,
            );
            seen = output.shapes.iter().any(|s| match &s.shape {
                egui::Shape::Text(t) => t.galley.text() == "line 50" && s.clip_rect.contains(t.pos),
                _ => false,
            });
        }
        assert!(seen);
    }

    #[cfg(feature = "accesskit")]
    #[test]
    fn a_dialog_is_left_by_escape_and_holds_the_page_back() {
        let ctx = egui::Context::default();
        axui::design::typography::install_fonts(&ctx);
        let under = Pos2::new(30., 280.);
        let (mut left, mut clicks) = (Vec::new(), 0);
        for events in [
            Vec::new(),
            Vec::new(),
            key(Key::Escape, true),
            button(under, true),
            button(under, false),
        ] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(400., 300.),
                )),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                let page = Context::from(ctx);
                page.body(false, |ui| {
                    let low = Rect {
                        y: 265.,
                        x: 10.,
                        ..AREA
                    };
                    clicks += usize::from(ui.tile(low, tile("Under")));
                });
                left.push(page.dialog("ask", "Sure?", 200., |ui| ui.label("Sure?")));
            });
        }
        assert_eq!(left[..3], [false, false, true]);
        assert!(left[3..].contains(&true), "a press outside: {left:?}");
        assert_eq!(clicks, 0);
    }

    #[test]
    fn an_inset_never_turns_a_rectangle_inside_out() {
        assert_eq!(AREA.inset(5.).center(), AREA.center());
        assert_eq!(AREA.inset(-1.).width, AREA.width + 2.);
        let gone = AREA.inset(1000.);
        assert_eq!((gone.width, gone.height), (0., 0.));
        assert_eq!(gone.center(), AREA.center());
    }

    #[test]
    fn a_grid_puts_gaps_between_cells_only() {
        let (a, b) = (pair().cell(0, 0), pair().cell(1, 0));
        assert_eq!((a.x, a.width, a.height), (20., 100., 40.));
        assert_eq!((b.x, b.x + b.width), (130., AREA.x + AREA.width));
    }
}
