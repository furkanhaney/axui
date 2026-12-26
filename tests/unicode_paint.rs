#![cfg(feature = "egui")]
use axui::design::typography::Token;
use egui::{Align2, Color32, Context, LayerId, Pos2, Rect};

fn frame(
    ctx: &Context,
    text: &str,
    token: Token,
    color: Color32,
    scale: f32,
    pos: Pos2,
) -> (egui::FullOutput, Rect) {
    let mut rect = Rect::NOTHING;
    let output = ctx.run(egui::RawInput::default(), |ctx| {
        rect = token.paint_scaled_declared(
            &ctx.layer_painter(LayerId::background()),
            pos,
            Align2::CENTER_CENTER,
            text,
            color,
            scale,
        );
    });
    (output, rect)
}
fn texture(output: &egui::FullOutput) -> egui::TextureId {
    output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Mesh(mesh) => Some(mesh.texture_id),
            _ => None,
        })
        .expect("declared text is painted by the independent core")
}
#[test]
fn declared_labels_shape_without_egui_fonts_and_keep_natural_bounds() {
    for density in [1.0, 1.5, 2.0] {
        let ctx = Context::default();
        ctx.set_pixels_per_point(density);
        ctx.set_fonts(egui::FontDefinitions {
            font_data: std::collections::BTreeMap::default(),
            families: std::collections::BTreeMap::default(),
        });
        for text in [
            "e\u{301}",
            "العربية",
            "עברית",
            "कि क्षमा",
            "தமிழ்",
            "ਪੰਜਾਬੀ",
            "👩🏽‍💻",
            "abc العربية 123 עברית",
        ] {
            let (output, rect) = frame(
                &ctx,
                text,
                Token::CardTitle,
                Color32::WHITE,
                1.0,
                Pos2::new(300.0, 200.0),
            );
            assert!(
                rect.width() > 1.0 && rect.width() < 350.0,
                "natural width: {text}: {rect:?}"
            );
            assert_eq!(rect.center(), Pos2::new(300.0, 200.0));
            let id = texture(&output);
            assert!(!output
                .shapes
                .iter()
                .any(|s| matches!(s.shape, egui::Shape::Text(_))));
            let pixels = &output
                .textures_delta
                .set
                .iter()
                .find(|(tid, _)| *tid == id)
                .unwrap()
                .1
                .image;
            let egui::ImageData::Color(image) = pixels;
            assert!(
                image.pixels.iter().filter(|p| p.a() > 0).count() > 10,
                "visible glyphs: {text}"
            );
            assert!(image.width() as f32 <= rect.width() * density + 1.1);
        }
    }
}
#[test]
fn moving_text_reuses_the_image_but_color_weight_and_scale_do_not() {
    let ctx = Context::default();
    let (first, rect) = frame(
        &ctx,
        "العربية e\u{301}",
        Token::Body,
        Color32::RED,
        1.0,
        Pos2::new(200.0, 100.0),
    );
    let original = texture(&first);
    let (moved, next) = frame(
        &ctx,
        "العربية e\u{301}",
        Token::Body,
        Color32::RED,
        1.0,
        Pos2::new(210.0, 120.0),
    );
    assert_eq!(texture(&moved), original);
    assert_eq!(next.size(), rect.size());
    assert!(!moved
        .textures_delta
        .set
        .iter()
        .any(|(id, _)| *id == original));
    for (token, color, scale) in [
        (Token::Body, Color32::BLUE, 1.0),
        (Token::Control, Color32::RED, 1.0),
        (Token::Body, Color32::RED, 2.0),
    ] {
        let (changed, bounds) = frame(
            &ctx,
            "العربية e\u{301}",
            token,
            color,
            scale,
            Pos2::new(200.0, 100.0),
        );
        assert_ne!(texture(&changed), original);
        if scale == 2.0 {
            assert!((bounds.width() - rect.width() * 2.0).abs() <= 2.0);
        }
    }
}
#[cfg(feature = "accesskit")]
#[test]
fn accessibility_keeps_exact_text_and_unclipped_core_bounds() {
    let ctx = Context::default();
    ctx.enable_accesskit();
    let text = "e\u{301} العربية 👩🏽‍💻";
    let (output, rect) = frame(
        &ctx,
        text,
        Token::CardTitle,
        Color32::WHITE,
        1.5,
        Pos2::new(-20.0, 30.0),
    );
    let tree = output.platform_output.accesskit_update.unwrap();
    let node = tree
        .nodes
        .iter()
        .map(|(_, n)| n)
        .find(|n| n.value() == Some(text))
        .unwrap();
    assert_eq!(node.role(), egui::accesskit::Role::Label);
    let bounds = node.bounds().unwrap();
    assert_eq!(bounds.x0 as f32, rect.left());
    assert_eq!(bounds.x1 as f32, rect.right());
    assert!(
        bounds.x0 < 0.0,
        "clipping must not erase evidence of overflow"
    );
}

#[test]
fn painted_text_cache_evicts_old_labels_and_bounds_texture_memory() {
    let ctx = Context::default();
    let (first, _) = frame(&ctx, "first", Token::Body, Color32::WHITE, 1.0, Pos2::ZERO);
    let original = texture(&first);
    for i in 0..150 {
        frame(
            &ctx,
            &format!("label {i} العربية"),
            Token::Body,
            Color32::WHITE,
            1.0,
            Pos2::ZERO,
        );
    }
    let manager = ctx.tex_manager();
    let manager = manager.read();
    let allocated: Vec<_> = manager
        .allocated()
        .filter(|(_, m)| m.name == "Unicode painted text")
        .collect();
    assert!(allocated.len() <= 128);
    assert!(allocated.iter().map(|(_, m)| m.bytes_used()).sum::<usize>() <= 16 * 1024 * 1024);
    assert!(!allocated.iter().any(|(id, _)| **id == original));
    drop(manager);
    let (again, _) = frame(&ctx, "first", Token::Body, Color32::WHITE, 1.0, Pos2::ZERO);
    assert_ne!(texture(&again), original);
}

#[test]
fn measured_runs_wrap_and_paint_without_egui_fonts() {
    let ctx = Context::default();
    ctx.set_fonts(egui::FontDefinitions::empty());
    for density in [1.0, 1.5, 2.0] {
        ctx.set_pixels_per_point(density);
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            let painter = ctx.layer_painter(LayerId::background());
            for (row, text) in [
                "abc e\u{301} 👩🏽‍💻 repeated words repeated words",
                "العربية العربية العربية العربية",
                "क्षमा क्षमा क्षमा क्षमा",
            ]
            .iter()
            .enumerate()
            {
                let run = Token::Body.wrapped_text_run(&painter, *text, Color32::WHITE, 95.0, 2);
                assert_eq!(run.text(), *text);
                assert!(run.row_count() <= 2);
                assert!(
                    run.size().x <= 98.0,
                    "ink overhang stays small: {:?}",
                    run.size()
                );
                if run.truncated() {
                    assert!(run.displayed_text().ends_with('…'));
                }
                let pos = Pos2::new(10.0, 10.0 + row as f32 * 80.0);
                let rect = run.paint(&painter, pos, Color32::LIGHT_BLUE);
                assert_eq!(rect.size(), run.size());
            }
        });
        assert!(output
            .shapes
            .iter()
            .any(|shape| matches!(shape.shape, egui::Shape::Mesh(_))));
        assert!(!output
            .shapes
            .iter()
            .any(|shape| matches!(shape.shape, egui::Shape::Text(_))));
    }
}

#[test]
fn long_labels_allocate_all_rows_and_scroll_the_final_pixels_into_view() {
    fn capture(text: &str, bottom: bool) -> (f32, egui::ColorImage) {
        let ctx = Context::default();
        ctx.set_fonts(egui::FontDefinitions::empty());
        let mut height = 0.0;
        let mut image = None;
        for _ in 0..3 {
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 200.0))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        egui::ScrollArea::vertical()
                            .scroll_bar_visibility(
                                egui::scroll_area::ScrollBarVisibility::AlwaysVisible,
                            )
                            .vertical_scroll_offset(if bottom {
                                (height - 184.0_f32).max(0.0)
                            } else {
                                0.0
                            })
                            .show(ui, |ui| {
                                height = axui::text::controls::label(ui, text, Token::Body)
                                    .rect
                                    .height();
                            });
                    });
                },
            );
            let id = texture(&output);
            for (texture, delta) in &output.textures_delta.set {
                if *texture == id {
                    let egui::ImageData::Color(pixels) = &delta.image;
                    image = Some((**pixels).clone());
                }
            }
        }
        (height, image.unwrap())
    }
    let text = format!("{}LAST العربية", "first\n".repeat(1000));
    let (height, top) = capture(&text, false);
    let (_, bottom) = capture(&text, true);
    assert_eq!(height, 1001.0 * Token::Body.spec().line_height);
    assert!(
        top.height() <= 200 && bottom.height() <= 200,
        "raster is only a viewport"
    );
    assert_ne!(
        top.pixels, bottom.pixels,
        "scroll must change actual text pixels"
    );
    let (_, last) = capture("LAST العربية", false);
    assert_eq!(bottom.width(), last.width());
    let tail = bottom.pixels.len() - last.pixels.len();
    assert_eq!(
        &bottom.pixels[tail..],
        &last.pixels,
        "the last paragraph must be completely visible"
    );
}

#[test]
fn tall_label_viewports_use_distinct_contiguous_raster_tiles() {
    let ctx = Context::default();
    ctx.set_fonts(egui::FontDefinitions::empty());
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 2600.0))),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                axui::text::controls::label(ui, &"العربية\n".repeat(1000), Token::Body);
            });
        },
    );
    let tiles: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Mesh(mesh) => Some(mesh),
            _ => None,
        })
        .collect();
    assert_eq!(tiles.len(), 2);
    assert_ne!(tiles[0].texture_id, tiles[1].texture_id);
    let bounds: Vec<_> = tiles
        .iter()
        .map(|mesh| Rect::from_points(&mesh.vertices.iter().map(|v| v.pos).collect::<Vec<_>>()))
        .collect();
    assert!(bounds.iter().all(|r| r.height() <= 2048.0));
    assert_eq!(bounds[0].bottom(), bounds[1].top());
    assert_eq!(bounds[1].bottom(), 2600.0);
}
