//! The rules in `surface`'s module docs, held against its source and against
//! the desktop host.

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
    use axui::app::hosted::Ui;
    use axui::surface::{Grid, Ink, Pictures, Point, Readout, Rect, Surface, Tile, Tone};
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
