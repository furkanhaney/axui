//! egui host adapter. Text semantics and layout live in `text::unicode`.
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

pub(crate) fn bundled_fonts() -> Vec<Vec<u8>> {
    let fonts: Vec<Vec<u8>> = [
        include_bytes!(concat!(env!("OUT_DIR"), "/inter-regular")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/inter-medium")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/inter-semibold")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/inter-bold")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/jetbrains-mono-regular")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/noto-sans-devanagari")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/noto-sans-tamil")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/noto-sans-gurmukhi")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/noto-arabic")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/noto-hebrew")).as_slice(),
    ]
    .into_iter()
    .map(<[u8]>::to_vec)
    .collect();
    fonts
}

#[cfg(all(test, feature = "egui"))]
mod zoom_tests {
    use super::*;
    use crate::components::labels::A11y;
    use crate::design::typography::Token;
    use egui::Event;
    use egui::Key;
    use egui::Pos2;
    use egui::Rect;
    use egui::Sense;
    use egui::Vec2;
    use std::sync::Arc;
    use std::sync::Mutex;

    /// A password can be typed over several frames, with the caret kept, while
    /// neither its text nor a history of it stays behind; other text undoes.
    #[test]
    fn a_password_leaves_no_copy_between_frames() {
        for private in [true, false] {
            let ctx = egui::Context::default();
            crate::design::typography::install_fonts(&ctx);
            let mut text = String::new();
            let mut id = None;
            let mut frame = |events: Vec<Event>| {
                let input = egui::RawInput {
                    events,
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let rect =
                            Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(200.0, 30.0));
                        let name = A11y("Secret");
                        let r = single_line(ui, &mut text, rect, Token::Body, name, "", private);
                        r.request_focus();
                        id = Some(r.id);
                    });
                });
                text.clone()
            };
            let press = |key, modifiers| Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            };
            frame(Vec::new());
            frame(vec![Event::Text("hut".into())]);
            frame(vec![press(Key::ArrowLeft, egui::Modifiers::NONE)]);
            assert_eq!(frame(vec![Event::Text("n".into())]), "hunt");
            let undone = frame(vec![press(Key::Z, egui::Modifiers::COMMAND)]);
            assert_eq!(undone, if private { "hunt" } else { "hut" });
            let key = id.unwrap().with("unicode-editor");
            let state = ctx.data(|d| d.get_temp::<Arc<Mutex<EditorState>>>(key));
            let state = state.unwrap();
            let kept = state.lock().unwrap().document.clone();
            assert_eq!(kept.text().is_empty(), private);
            assert_eq!(format!("{kept:?}").contains("hu"), !private);
        }
    }

    #[test]
    fn replacing_fallback_fonts_invalidates_cached_layouts() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let original = system(&ctx);
        let mut surface = Surface::default();
        let opts = options(Vec2::new(200.0, 100.0), Token::Body, 1.0, true);
        surface.layout(&mut original.lock().unwrap(), "hello", opts);
        let first_generation = surface.key.as_ref().unwrap().2;
        crate::design::typography::install_fonts_with_fallbacks(
            &ctx,
            [include_bytes!(concat!(env!("OUT_DIR"), "/inter-regular")).to_vec()],
        );
        let replacement = system(&ctx);
        assert!(!Arc::ptr_eq(&original, &replacement));
        surface.layout(&mut replacement.lock().unwrap(), "hello", opts);
        assert_ne!(surface.key.as_ref().unwrap().2, first_generation);
    }

    #[test]
    fn wheel_resizes_only_hovered_multiline_and_preserves_document() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut text = "first\nsecond".to_owned();
        let mut other = text.clone();
        let mut field = "single".to_owned();
        let mut rects = [Rect::NOTHING; 3];
        let mut sizes = [0.0; 3];
        let mut frame = |pointer, delta, modifiers| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 500.0))),
                    modifiers,
                    events: vec![
                        egui::Event::PointerMoved(pointer),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Line,
                            delta: Vec2::new(0.0, delta),
                            modifiers,
                        },
                    ],
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let a = editor(
                            ui,
                            &mut text,
                            Vec2::new(400.0, 100.0),
                            Token::Body,
                            A11y("A"),
                            "",
                        );
                        let b = code_editor(ui, &mut other, Vec2::new(400.0, 100.0), A11y("B"));
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::new(400.0, 40.0), Sense::hover());
                        let c =
                            single_line(ui, &mut field, rect, Token::Body, A11y("C"), "", false);
                        for (i, response) in [a, b, c].iter().enumerate() {
                            rects[i] = response.rect;
                            sizes[i] = ctx.data(|d| {
                                d.get_temp::<Arc<Mutex<EditorState>>>(
                                    response.id.with("unicode-editor"),
                                )
                                .unwrap()
                                .lock()
                                .unwrap()
                                .font_size
                            });
                        }
                    });
                },
            );
            (rects, sizes)
        };
        let (rects, initial) = frame(Pos2::ZERO, 0.0, egui::Modifiers::NONE);
        let (_, enlarged) = frame(rects[0].center(), 1.0, egui::Modifiers::CTRL);
        assert_eq!(enlarged, [initial[0] + 1.0, initial[1], initial[2]]);
        let (_, restored) = frame(rects[0].center(), -1.0, egui::Modifiers::CTRL);
        assert_eq!(restored, initial);
        assert_eq!(
            frame(rects[0].center(), 1.0, egui::Modifiers::NONE).1,
            initial
        );
        assert_eq!(
            frame(rects[2].center(), 1.0, egui::Modifiers::CTRL).1,
            initial
        );
        assert_eq!(
            frame(rects[1].center(), 1.0, egui::Modifiers::CTRL).1,
            [initial[0], initial[1] + 1.0, initial[2]]
        );
        for _ in 0..50 {
            frame(rects[0].center(), 1.0, egui::Modifiers::CTRL);
        }
        assert_eq!(
            frame(rects[0].center(), 1.0, egui::Modifiers::CTRL).1[0],
            32.0
        );
        for _ in 0..50 {
            frame(rects[0].center(), -1.0, egui::Modifiers::CTRL);
        }
        assert_eq!(
            frame(rects[0].center(), -1.0, egui::Modifiers::CTRL).1[0],
            10.0
        );
        assert_eq!(text, "first\nsecond");
        assert_eq!(other, text);
        assert_eq!(field, "single");
        assert_eq!(ctx.zoom_factor(), 1.0);
    }
}
