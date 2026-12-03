use axui::text::unicode::{Layout, LayoutOptions, Motion, TextSystem};
fn system() -> TextSystem {
    TextSystem::new([
        include_bytes!("../assets/fonts/inter/Inter-Regular.ttf").to_vec(),
        include_bytes!("../assets/fonts/noto-unicode/NotoSansArabic-Regular.ttf").to_vec(),
        include_bytes!("../assets/fonts/noto-unicode/NotoSansHebrew-Regular.ttf").to_vec(),
        include_bytes!("../assets/fonts/noto-unicode/NotoColorEmoji.ttf").to_vec(),
        include_bytes!("../assets/fonts/noto-indic/NotoSansDevanagari-Regular.ttf").to_vec(),
    ])
}
fn options() -> LayoutOptions {
    LayoutOptions {
        width: 600.,
        height: 300.,
        font_size: 24.,
        line_height: 36.,
        weight: 400,
        tracking: 0.,
        monospace: false,
        wrap: true,
        presentation: axui::text::unicode::Presentation::Paragraphs,
    }
}
#[test]
fn layout_raster_and_hits_share_one_coordinate_system() {
    let mut system = system();
    for text in [
        "Latin e\u{301}",
        "العربية",
        "עברית",
        "abc العربية 123 עברית xyz",
        "कि क्षमा",
        "👩🏽‍💻 🇹🇷",
    ] {
        let layout = Layout::new(&mut system, text, options());
        assert_eq!(layout.missing_glyphs(), 0, "font coverage: {text}");
        let raster = layout.raster(&mut system, 0..0, None, [255; 4], [0; 4]);
        assert!(
            raster.pixels.chunks_exact(4).filter(|p| p[3] != 0).count() > 20,
            "painted {text}"
        );
        for range in axui::text::unicode::graphemes(text) {
            let [x, y, _, _] = layout.caret_rect(range.start).expect("visible caret");
            let hit = layout.hit(x + 0.1, y + 12.).unwrap();
            assert!(text.is_char_boundary(hit), "hit inside UTF-8");
        }
    }
}
#[test]
fn rtl_visual_left_moves_into_logical_text() {
    let mut system = system();
    let text = "שלום";
    let mut layout = Layout::new(&mut system, text, options());
    let start = layout.caret_rect(0).unwrap()[0];
    let end = layout.caret_rect(text.len()).unwrap()[0];
    assert!(start > end, "RTL logical start is visually on the right");
    assert!(layout.move_caret(&mut system, 0, Motion::Left) > 0);
}
#[test]
fn final_newline_has_an_editable_empty_line() {
    let mut system = system();
    for text in ["a\n", "a\r\n", "\n"] {
        let layout = Layout::new(&mut system, text, options());
        let end = layout.caret_rect(text.len()).unwrap();
        assert_eq!(end[0], 0.0);
        assert!(end[1] >= 36.0);
    }
}
#[test]
fn selection_and_text_paint_without_a_gui() {
    let mut system = system();
    let layout = Layout::new(&mut system, "abc العربية xyz", options());
    let plain = layout.raster(&mut system, 0..0, None, [255; 4], [40, 80, 150, 255]);
    let selected = layout.raster(
        &mut system,
        4.."abc العربية".len(),
        Some(4),
        [255; 4],
        [40, 80, 150, 255],
    );
    assert_ne!(plain.pixels, selected.pixels);
    assert!(selected
        .pixels
        .chunks_exact(4)
        .any(|p| p == [40, 80, 150, 255]));
}

#[test]
fn arrows_follow_the_visual_run_inside_mixed_direction_paragraphs() {
    let mut system = system();
    let text = "abc אבג xyz";
    let mut layout = Layout::new(&mut system, text, options());
    let at = "abc א".len();
    let x = layout.caret_rect(at).unwrap()[0];
    let left = layout.move_caret(&mut system, at, Motion::Left);
    let right = layout.move_caret(&mut system, at, Motion::Right);
    assert!(
        layout.caret_rect(left).unwrap()[0] < x,
        "left must move visually left inside the Hebrew run"
    );
    assert!(
        layout.caret_rect(right).unwrap()[0] > x,
        "right must move visually right inside the Hebrew run"
    );
}

#[test]
fn wraps_use_the_platform_breaker() {
    let mut system = system();
    for (prefix, tail) in [("}", "%aa"), ("#", "〈aa")] {
        let mut narrow = options();
        narrow.wrap = false;
        let width = Layout::new(&mut system, tail, narrow).content_size()[0] + 1.0;
        narrow.width = width;
        narrow.wrap = true;
        let text = format!("{prefix}{tail}");
        let layout = Layout::new(&mut system, &text, narrow);
        let inside_tail = prefix.len() + tail.chars().next().unwrap().len_utf8();
        assert!(
            layout.caret_rect(inside_tail).unwrap()[1] >= narrow.line_height,
            "the allowed break after {prefix:?} must keep {tail:?} together"
        );
    }
}

#[test]
fn all_mandatory_separators_create_lines_without_changing_offsets() {
    let mut system = system();
    for separator in [
        "\n", "\r", "\r\n", "\u{b}", "\u{c}", "\u{85}", "\u{2028}", "\u{2029}",
    ] {
        for wrap in [true, false] {
            let text = format!("a{separator}b{separator}");
            let mut opts = options();
            opts.wrap = wrap;
            let layout = Layout::new(&mut system, &text, opts);
            let start_b = 1 + separator.len();
            assert_eq!(
                layout.caret_rect(start_b).unwrap()[1],
                36.0,
                "{separator:?}"
            );
            assert_eq!(
                layout.caret_rect(text.len()).unwrap()[1],
                72.0,
                "{separator:?}"
            );
            assert_eq!(layout.hit(0.1, 48.0), Some(start_b));
        }
    }
    let layout = Layout::new(&mut system, "a\n\rb", options());
    assert_eq!(
        layout.caret_rect(3).unwrap()[1],
        72.0,
        "LF CR are two breaks"
    );
}

#[test]
fn single_line_presentation_preserves_source_offsets_and_scrolls_hits_with_pixels() {
    use axui::text::unicode::Presentation;
    let mut system = system();
    let text = "a\r\ne\u{301}\u{2028}🇹🇷long long long tail";
    let mut opts = options();
    opts.presentation = Presentation::SingleLine;
    opts.width = 100.0;
    let mut layout = Layout::new(&mut system, text, opts);
    assert_eq!(layout.content_size()[1], opts.line_height);
    layout.reveal(&mut system, text.len());
    let [x, y, _, _] = layout.caret_rect(text.len()).unwrap();
    assert!(x >= 0.0 && x < opts.width, "scrolled caret {x}");
    assert_eq!(y, 0.0);
    assert_eq!(layout.hit(x, y + 12.0), Some(text.len()));
    layout.reveal(&mut system, 0);
    assert_eq!(layout.caret_rect(0).unwrap()[0], 0.0);
    assert_eq!(
        Presentation::SingleLine.prepare_input("a\r\nb\u{2028}c"),
        "a  b c"
    );
}

#[test]
fn passwords_paint_only_grapheme_bullets_and_map_hits_back_to_source() {
    use axui::text::unicode::Presentation;
    let mut system = system();
    let text = "e\u{301}👩🏽‍💻🇹🇷";
    let mut opts = options();
    opts.presentation = Presentation::Password;
    let mut layout = Layout::new(&mut system, text, opts);
    opts.presentation = Presentation::SingleLine;
    let bullets = Layout::new(&mut system, "•••", opts);
    assert_eq!(
        layout
            .raster(&mut system, 0..0, None, [255; 4], [0; 4])
            .pixels,
        bullets
            .raster(&mut system, 0..0, None, [255; 4], [0; 4])
            .pixels
    );
    for range in axui::text::unicode::graphemes(text) {
        let [x, y, _, _] = layout.caret_rect(range.start).unwrap();
        assert_eq!(layout.hit(x + 0.1, y + 12.0), Some(range.start));
        assert_eq!(
            layout.move_caret(&mut system, range.start, Motion::Right),
            range.end
        );
    }
}

#[test]
fn static_text_image_retains_overhang_and_matches_viewport_pixels() {
    let mut system = system();
    for text in ["jé", "العربية", "कि क्षमा", "👩🏽‍💻", " "] {
        let layout = Layout::new(&mut system, text, options());
        let image = layout.text_image(&mut system, [240, 100, 20, 255]);
        assert!(!image.clipped);
        let viewport = layout.raster(&mut system, 0..0, None, [240, 100, 20, 255], [0; 4]);
        for y in 0..viewport.height {
            for x in 0..viewport.width {
                let ix = x as i32 - image.origin[0] as i32;
                let iy = y as i32 - image.origin[1] as i32;
                if ix >= 0
                    && iy >= 0
                    && ix < image.raster.width as i32
                    && iy < image.raster.height as i32
                {
                    let a = (y * viewport.width + x) * 4;
                    let b = (iy as usize * image.raster.width + ix as usize) * 4;
                    assert_eq!(
                        &viewport.pixels[a..a + 4],
                        &image.raster.pixels[b..b + 4],
                        "{text} at {x},{y}"
                    );
                }
            }
        }
    }
}

#[test]
fn fitted_labels_keep_clusters_and_bound_all_visual_rows() {
    let mut system = system();
    for text in [
        "abc e\u{301} 👩🏽‍💻 abc e\u{301} 👩🏽‍💻",
        "العربية العربية العربية العربية",
        "क्षमा क्षमा क्षमा क्षमा",
        "one\ntwo\nthree\nfour",
        "a\u{2028}b\u{2029}c",
    ] {
        for rows in [1, 2] {
            let fit = Layout::fitted(
                &mut system,
                text,
                LayoutOptions {
                    width: 95.0,
                    ..options()
                },
                rows,
            );
            assert!(fit.layout.row_count() <= rows, "{}", fit.layout.text());
            assert!(fit.layout.content_size()[0] <= 95.01);
            assert!(axui::text::unicode::is_boundary(text, fit.retained_bytes));
            if fit.truncated {
                assert_eq!(
                    fit.layout.text(),
                    format!("{}…", &text[..fit.retained_bytes])
                );
            } else {
                assert_eq!(fit.layout.text(), text);
            }
        }
    }
}

#[test]
fn fitted_labels_detect_content_beyond_the_raster_viewport() {
    let mut system = system();
    let text = "paragraph\n".repeat(1000);
    let fit = Layout::fitted(&mut system, &text, options(), 2);
    assert!(fit.truncated);
    assert!(fit.layout.row_count() <= 2);
    assert!(fit.retained_bytes < 30);
    for rows in [0, 1] {
        let fit = Layout::fitted(
            &mut system,
            "too wide",
            LayoutOptions {
                width: 1.0,
                ..options()
            },
            rows,
        );
        assert_eq!(fit.layout.text(), "");
        assert_eq!(fit.retained_bytes, 0);
        assert!(fit.truncated);
    }
}

#[test]
fn label_alignment_preserves_wraps_and_rtl_natural_bounds() {
    let mut system = system();
    for text in ["aa bb ", "العربية العربية ", "abc אבג xyz "] {
        let mut fit = Layout::fitted(
            &mut system,
            text,
            LayoutOptions {
                width: 120.0,
                ..options()
            },
            2,
        );
        let rows = fit.layout.row_count();
        let size = fit.layout.content_size();
        fit.layout.align_left(&mut system);
        assert_eq!(fit.layout.row_count(), rows);
        assert_eq!(fit.layout.content_size(), size);
        let image = fit.layout.text_image(&mut system, [255; 4]);
        assert!(image.bounds[2] <= size[0].ceil() + 4.0);
        assert!(!image.clipped);
    }
}

#[test]
fn long_label_measurement_and_absolute_viewports_reach_the_last_paragraph() {
    let mut system = system();
    let text = format!("{}LAST العربية", "first\n".repeat(1000));
    let mut layout = Layout::new(&mut system, &text, options());
    let size = layout.total_size(&mut system);
    assert_eq!(size[1], 1001.0 * options().line_height);
    layout.viewport(
        &mut system,
        options().line_height,
        size[1] - options().line_height,
    );
    let hit = layout.hit(1.0, 12.0).unwrap();
    assert!(hit >= 6000, "viewport must reach last paragraph, got {hit}");
    let bottom = layout.raster(&mut system, 0..0, None, [255; 4], [0; 4]);
    assert_eq!(bottom.height, options().line_height as usize);
    assert!(bottom.pixels.chunks_exact(4).any(|p| p[3] > 0));
    layout.viewport(&mut system, options().line_height, 0.0);
    let top = layout.raster(&mut system, 0..0, None, [255; 4], [0; 4]);
    assert_ne!(top.pixels, bottom.pixels);
    assert!(layout.hit(1.0, 12.0).unwrap() < 6);
}
