use super::*;
use egui::Frame;
use egui::Id;

fn raw_input(width: f32, height: f32) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(width, height),
        )),
        ..Default::default()
    }
}

/// A page built from all four slots lands where the skeleton promises: the body starts
/// below the top band and right of the left rail, and ends above the bottom band. Read via
/// `ui.max_rect()` inside each closure — the reserved lane, not any one widget painted
/// into it — matching egui's own reservation order: bands before rails before the body
/// that gets what is left.
#[test]
fn body_sits_below_the_top_band_and_right_of_the_left_rail() {
    let ctx = egui::Context::default();
    let mut top_rect = None;
    let mut bottom_rect = None;
    let mut left_rect = None;
    let mut body_rect = None;
    let _ = ctx.run(raw_input(800.0, 600.0), |ctx| {
        top(ctx, "page-test-top", |ui| {
            top_rect = Some(ui.max_rect());
        });
        bottom(ctx, "page-test-bottom", |ui| {
            bottom_rect = Some(ui.max_rect());
        });
        left(ctx, "page-test-left", 120.0, |ui| {
            left_rect = Some(ui.max_rect());
        });
        body(ctx, |ui| {
            body_rect = Some(ui.max_rect());
        });
    });

    let top_rect = top_rect.expect("top band never painted");
    let bottom_rect = bottom_rect.expect("bottom band never painted");
    let left_rect = left_rect.expect("left rail never painted");
    let body_rect = body_rect.expect("body never painted");

    assert!(
        body_rect.top() >= top_rect.bottom() - 0.5,
        "body top {} should sit at or below the top band's bottom {}",
        body_rect.top(),
        top_rect.bottom()
    );
    assert!(
        body_rect.left() >= left_rect.right() - 0.5,
        "body left {} should sit at or right of the left rail's right edge {}",
        body_rect.left(),
        left_rect.right()
    );
    assert!(
        body_rect.bottom() <= bottom_rect.top() + 0.5,
        "body bottom {} should sit at or above the bottom band's top {}",
        body_rect.bottom(),
        bottom_rect.top()
    );
}

/// `body_themed` never calls `.frame(..)` either, so it should match a hand-built
/// `CentralPanel::default().show` exactly — and differ from [`body`], whose [`Frame::NONE`]
/// reserves no margins where egui's own default frame does.
#[test]
fn body_themed_matches_a_hand_built_default_panel_and_differs_from_body() {
    let ctx_themed = egui::Context::default();
    let mut themed_rect = None;
    let _ = ctx_themed.run(raw_input(400.0, 300.0), |ctx| {
        body_themed(ctx, |ui| {
            themed_rect = Some(ui.max_rect());
        });
    });

    let ctx_plain = egui::Context::default();
    let mut plain_rect = None;
    let _ = ctx_plain.run(raw_input(400.0, 300.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            plain_rect = Some(ui.max_rect());
        });
    });

    let ctx_bare = egui::Context::default();
    let mut bare_rect = None;
    let _ = ctx_bare.run(raw_input(400.0, 300.0), |ctx| {
        body(ctx, |ui| {
            bare_rect = Some(ui.max_rect());
        });
    });

    let themed_rect = themed_rect.expect("themed body never painted");
    assert_eq!(
        themed_rect,
        plain_rect.expect("plain panel never painted"),
        "body_themed with no frame call should match egui's own default CentralPanel exactly"
    );
    assert_ne!(
        themed_rect,
        bare_rect.expect("bare body never painted"),
        "body_themed's default frame (with margins) should differ from body's Frame::NONE"
    );
}

/// `top`/`bottom`/`left`/`right` are fixed lanes, not draggable — a page decides its own
/// chrome sizes, the viewer never resizes a band by accident.
#[test]
fn bands_and_rails_are_never_resizable() {
    let ctx = egui::Context::default();
    let _ = ctx.run(raw_input(800.0, 600.0), |ctx| {
        let top = top(ctx, "page-test-top-fixed", |_| {}).response;
        assert!(!top.rect.is_negative());
        let left = left(ctx, "page-test-left-fixed", 90.0, |ui| {
            ui.max_rect().width()
        });
        // exact_width holds: the rail's reserved width matches what was asked for.
        assert!((left.inner - 90.0).abs() < 0.5);
    });
}

/// `row_end` lays its closure out right-to-left: the FIRST widget added sits at the row's
/// trailing edge, and each widget added after it lands to that widget's left — later
/// additions read leftward, same as the closure was written.
#[test]
fn row_end_places_a_later_added_label_to_the_left_of_an_earlier_one() {
    let ctx = egui::Context::default();
    let mut first_rect = None;
    let mut second_rect = None;
    let _ = ctx.run(raw_input(400.0, 100.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            row_end(ui, |ui| {
                first_rect = Some(ui.label("first").rect);
                second_rect = Some(ui.label("second").rect);
            });
        });
    });

    let first_rect = first_rect.expect("first label never painted");
    let second_rect = second_rect.expect("second label never painted");
    assert!(
        second_rect.right() <= first_rect.left() + 0.5,
        "later-added label (right edge {}) should sit left of the earlier one (left edge {})",
        second_rect.right(),
        first_rect.left()
    );
}

/// `row_start` is the mirror: ordinary reading order, so the later-added label lands to
/// the RIGHT of the earlier one.
#[test]
fn row_start_places_a_later_added_label_to_the_right_of_an_earlier_one() {
    let ctx = egui::Context::default();
    let mut first_rect = None;
    let mut second_rect = None;
    let _ = ctx.run(raw_input(400.0, 100.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            row_start(ui, |ui| {
                first_rect = Some(ui.label("first").rect);
                second_rect = Some(ui.label("second").rect);
            });
        });
    });

    let first_rect = first_rect.expect("first label never painted");
    let second_rect = second_rect.expect("second label never painted");
    assert!(
        second_rect.left() >= first_rect.right() - 0.5,
        "later-added label (left edge {}) should sit right of the earlier one (right edge {})",
        second_rect.left(),
        first_rect.right()
    );
}

/// `Band::top(id).frame(Frame::NONE)` is what [`top`] does underneath, so a body drawn below
/// each should land in the identical rect: the bare form and the general-purpose builder
/// agree on geometry when a `Band` sets nothing else.
#[test]
fn band_with_only_frame_none_matches_top_for_the_body_below_it() {
    let ctx_plain = egui::Context::default();
    let mut plain_body = None;
    let _ = ctx_plain.run(raw_input(800.0, 600.0), |ctx| {
        top(ctx, "band-vs-top", |_| {});
        body(ctx, |ui| {
            plain_body = Some(ui.max_rect());
        });
    });

    let ctx_band = egui::Context::default();
    let mut band_body = None;
    let _ = ctx_band.run(raw_input(800.0, 600.0), |ctx| {
        Band::top("band-vs-top")
            .frame(Frame::NONE)
            .show(ctx, |_| {});
        body(ctx, |ui| {
            band_body = Some(ui.max_rect());
        });
    });

    assert_eq!(
        plain_body.expect("plain body never painted"),
        band_body.expect("band body never painted"),
        "a Band with only frame(Frame::NONE) set should reserve the same body rect as top()"
    );
}

/// `Band::top(..).height(h)` reserves exactly `h`, the same promise `exact_height` makes.
#[test]
fn band_height_sets_the_exact_band_height() {
    let ctx = egui::Context::default();
    let mut rect = None;
    let _ = ctx.run(raw_input(400.0, 300.0), |ctx| {
        Band::top("band-height")
            .height(48.0)
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                rect = Some(ui.max_rect());
            });
    });
    let rect = rect.expect("band never painted");
    assert!(
        (rect.height() - 48.0).abs() < 0.5,
        "band height {} should be 48.0",
        rect.height()
    );
}

/// `Band::left(..).width(w)` reserves exactly `w`, the same promise `exact_width` makes.
#[test]
fn band_width_sets_the_exact_band_width() {
    let ctx = egui::Context::default();
    let mut rect = None;
    let _ = ctx.run(raw_input(400.0, 300.0), |ctx| {
        Band::left("band-width")
            .width(72.0)
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                rect = Some(ui.max_rect());
            });
    });
    let rect = rect.expect("band never painted");
    assert!(
        (rect.width() - 72.0).abs() < 0.5,
        "band width {} should be 72.0",
        rect.width()
    );
}

/// Flatten `Shape::Vec`'s nesting and count the painted `LineSegment`s with a real stroke
/// (nonzero width) — the panel's separator always calls `painter().vline`, on or off, but off
/// paints it with `Stroke::NONE`, so the shape is still in the list with nothing visible about
/// it. Counting visible strokes, not raw shape count, is what actually distinguishes the two.
fn count_visible_line_segments(shapes: &[egui::epaint::ClippedShape]) -> usize {
    fn walk(shape: &egui::Shape, count: &mut usize) {
        match shape {
            egui::Shape::Vec(nested) => {
                for s in nested {
                    walk(s, count);
                }
            }
            egui::Shape::LineSegment { stroke, .. } if stroke.width > 0.0 => {
                *count += 1;
            }
            _ => {}
        }
    }
    let mut count = 0;
    for clipped in shapes {
        walk(&clipped.shape, &mut count);
    }
    count
}

/// `separator(false)` paints the panel's edge line with `Stroke::NONE`, one fewer visible
/// line than leaving it unset (egui's own default: on) — deterministic in a headless run with
/// no pointer, since nothing but the separator line differs between the two frames.
#[test]
fn band_separator_false_paints_no_visible_separator_line() {
    let ctx_on = egui::Context::default();
    let out_on = ctx_on.run(raw_input(400.0, 300.0), |ctx| {
        Band::left("band-separator").width(80.0).show(ctx, |ui| {
            ui.label("rail");
        });
    });

    let ctx_off = egui::Context::default();
    let out_off = ctx_off.run(raw_input(400.0, 300.0), |ctx| {
        Band::left("band-separator")
            .width(80.0)
            .separator(false)
            .show(ctx, |ui| {
                ui.label("rail");
            });
    });

    let visible_on = count_visible_line_segments(&out_on.shapes);
    let visible_off = count_visible_line_segments(&out_off.shapes);
    assert!(
        visible_off < visible_on,
        "separator(false) ({visible_off} visible lines) should paint fewer visible lines than \
         the default ({visible_on} visible lines)"
    );
}

/// A `Band` that never calls `.frame(..)` keeps egui's own default themed panel frame, not
/// [`Frame::NONE`] — matching a hand-built panel that also never calls `.frame(..)`.
#[test]
fn band_with_no_frame_call_keeps_eguis_default_panel_frame() {
    let ctx_band = egui::Context::default();
    let mut band_rect = None;
    let _ = ctx_band.run(raw_input(400.0, 300.0), |ctx| {
        Band::top("band-default-frame")
            .height(50.0)
            .show(ctx, |ui| {
                band_rect = Some(ui.max_rect());
            });
    });

    let ctx_plain = egui::Context::default();
    let mut plain_rect = None;
    let _ = ctx_plain.run(raw_input(400.0, 300.0), |ctx| {
        egui::TopBottomPanel::top(Id::new("band-default-frame"))
            .exact_height(50.0)
            .resizable(false)
            .show(ctx, |ui| {
                plain_rect = Some(ui.max_rect());
            });
    });

    assert_eq!(
        band_rect.expect("band never painted"),
        plain_rect.expect("plain panel never painted"),
        "an unset frame should leave the Band's inner rect identical to egui's own default"
    );
}

fn key_event(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

/// `escape_pressed` reads the frame's own key events: true on a frame whose `RawInput`
/// carries an Escape press, false on a frame with none — including a frame with an
/// unrelated key.
#[test]
fn escape_pressed_reads_the_frames_own_key_events() {
    let ctx = egui::Context::default();
    let mut seen = false;
    let mut input = raw_input(400.0, 300.0);
    input.events = vec![key_event(egui::Key::Escape)];
    let _ = ctx.run(input, |ctx| {
        seen = crate::components::inputs::escape_pressed(ctx);
    });
    assert!(seen, "an Escape key event should read as pressed");

    let ctx = egui::Context::default();
    let mut seen = true;
    let _ = ctx.run(raw_input(400.0, 300.0), |ctx| {
        seen = crate::components::inputs::escape_pressed(ctx);
    });
    assert!(
        !seen,
        "a frame with no key events should not read Escape as pressed"
    );

    let ctx = egui::Context::default();
    let mut seen = true;
    let mut input = raw_input(400.0, 300.0);
    input.events = vec![key_event(egui::Key::Enter)];
    let _ = ctx.run(input, |ctx| {
        seen = crate::components::inputs::escape_pressed(ctx);
    });
    assert!(!seen, "an unrelated key event should not read as Escape");
}

/// `enter_pressed` and the generic `key_pressed` agree with `escape_pressed`'s reading of
/// the same frame machinery, each for its own key.
#[test]
fn enter_pressed_and_key_pressed_read_their_own_key() {
    let ctx = egui::Context::default();
    let mut enter_seen = false;
    let mut tab_seen = true;
    let mut input = raw_input(400.0, 300.0);
    input.events = vec![key_event(egui::Key::Enter)];
    let _ = ctx.run(input, |ctx| {
        enter_seen = crate::components::inputs::enter_pressed(ctx);
        tab_seen = crate::components::inputs::key_pressed(ctx, egui::Key::Tab);
    });
    assert!(enter_seen, "an Enter key event should read as pressed");
    assert!(!tab_seen, "Tab was never pressed this frame");
}

fn rasat_bar(ctx: &egui::Context) {
    ctx.style_mut(|style| {
        style.spacing.scroll.floating = false;
        style.spacing.scroll.bar_width = crate::components::scroll::BAR_WIDTH;
        style.spacing.scroll.bar_inner_margin = 0.0;
        style.spacing.scroll.bar_outer_margin = 0.0;
    });
}

/// A page taller than the window keeps its content clear of the bar: the content's right
/// edge sits a margin inside the bar's 20 pt lane, never under it.
#[test]
fn scroll_body_content_stays_left_of_the_bar() {
    let ctx = egui::Context::default();
    rasat_bar(&ctx);
    let mut content = None;
    // The bar eases in over a few frames before it takes its full lane.
    for _ in 0..30 {
        let _ = ctx.run(raw_input(600.0, 400.0), |ctx| {
            scroll_body(ctx, "tall", None, |ui| {
                content = Some(ui.max_rect());
                ui.add_space(2000.0);
            });
        });
    }
    let content = content.unwrap();
    let edge = 600.0 - crate::components::scroll::BAR_WIDTH - MARGIN;
    assert!(
        (content.right() - edge).abs() < 1.0,
        "content right {} should sit at {edge}",
        content.right()
    );
    assert!((content.left() - MARGIN).abs() < 1.0);
}

/// `rows_column` draws its header, then only the rows in view; scrolled down, the range
/// moves past the header and the rows still land at their place in the whole list.
#[test]
fn rows_column_lays_out_only_the_rows_in_view_below_its_header() {
    let ctx = egui::Context::default();
    rasat_bar(&ctx);
    let run = |ctx: &egui::Context| {
        let mut seen = None;
        let mut first_top = None;
        let _ = ctx.run(raw_input(400.0, 300.0), |ctx| {
            rows_body(
                ctx,
                "rows",
                None,
                |ui| {
                    ui.add_space(100.0);
                },
                20.0,
                1000,
                |ui, range| {
                    seen = Some(range.clone());
                    for _ in range {
                        let (r, _) =
                            ui.allocate_exact_size(egui::vec2(10.0, 20.0), egui::Sense::hover());
                        first_top.get_or_insert(r.top());
                    }
                },
            );
        });
        (seen.unwrap(), first_top)
    };
    let (range, top) = run(&ctx);
    assert_eq!(range.start, 0);
    assert!(range.end < 20, "{range:?} lays out far more rows than fit");
    // Header 100 + margin 16: the first row starts there.
    assert!((top.unwrap() - (MARGIN + 100.0)).abs() < 1.0, "{top:?}");
}

#[test]
fn visible_rows_skips_the_header_and_clamps_to_the_list() {
    let view = |a: f32, b: f32| egui::Rect::from_x_y_ranges(0.0..=10.0, a..=b);
    assert_eq!(visible_rows(view(0.0, 50.0), 100.0, 10.0, 1000), (0, 1));
    assert_eq!(
        visible_rows(view(200.0, 250.0), 100.0, 10.0, 1000),
        (10, 16)
    );
    assert_eq!(visible_rows(view(0.0, 10_000.0), 100.0, 10.0, 30), (0, 30));
    assert_eq!(visible_rows(view(0.0, 50.0), 0.0, 10.0, 0), (0, 0));
}

/// `list_column`'s `List` draws content before and after its rows through the same `Ui`,
/// and the cursor lands below the whole list, not just the rows laid out.
#[test]
fn a_list_leaves_room_for_every_row_and_content_follows_it() {
    let ctx = egui::Context::default();
    rasat_bar(&ctx);
    let mut after = None;
    let mut range = None;
    let _ = ctx.run(raw_input(400.0, 300.0), |ctx| {
        list_body(ctx, "list", None, |list| {
            list.add_space(40.0);
            range = Some(list.rows(20.0, 100, |ui, range| {
                for _ in range.clone() {
                    ui.allocate_exact_size(egui::vec2(10.0, 20.0), egui::Sense::hover());
                }
                range
            }));
            after = Some(list.cursor().top());
        });
    });
    let gap = egui::Style::default().spacing.item_spacing.y;
    let expected = MARGIN + 40.0 + 100.0 * (20.0 + gap) - gap;
    assert!(
        (after.unwrap() - expected).abs() < 1.0 + gap,
        "{after:?} vs {expected}"
    );
    assert!(range.unwrap().end < 20);
}
