//! Vector icon drawing for the dock + the Turing brand mark, recreated from the
//! monochrome SVGs in boxtest.html using egui's painter (so they scale crisply on
//! the 4K display without any raster assets).

use egui::{Color32, Painter, Pos2, Rect, Stroke, Vec2};

include!("catalog.rs");

/// The no-icons switch (Developer plugin): when armed, [`draw_icon`] paints nothing and
/// every caller keeps its allocated rect. One of the mechanical strip switches — text,
/// numbers, icons, thumbnails — each removing exactly one channel so you can see what the
/// layout still says without it. A button that becomes an empty square when its glyph goes
/// is a button whose meaning lived entirely in the glyph.
///
/// Mirrored once per frame by the app shell, like the theme. `Relaxed` suffices: no
/// cross-thread ordering to protect, and the worst staleness is one frame.
static NO_ICONS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Arm or disarm the no-icons switch. Called by the app shell once per frame, never by
/// components.
pub fn set_no_icons(on: bool) {
    NO_ICONS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether the no-icons switch is armed.
pub fn no_icons() -> bool {
    NO_ICONS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Draw an icon centred in `rect`, stroked in `color`. The source SVGs use a
/// 24x24 viewBox with stroke-width 2, round caps/joins; we map that box into rect.
///
/// Draws nothing while [`no_icons`] is armed — the rect is already allocated by the caller,
/// so the layout holds and only the glyph goes.
pub fn draw_icon(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    if no_icons() {
        return;
    }
    let s = rect.width().min(rect.height());
    let scale = s / 24.0;
    let o = rect.center() - Vec2::splat(12.0 * scale); // origin so (0,0)->top-left of the 24 box
    let pt = |x: f32, y: f32| Pos2::new(o.x + x * scale, o.y + y * scale);
    let sw = 2.0 * scale;
    let stroke = Stroke::new(sw, color);

    let line = |a: (f32, f32), b: (f32, f32)| p.line_segment([pt(a.0, a.1), pt(b.0, b.1)], stroke);
    let poly = |pts: &[(f32, f32)], closed: bool| {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| pt(x, y)).collect();
        for w in v.windows(2) {
            p.line_segment([w[0], w[1]], stroke);
        }
        if closed && v.len() > 2 {
            p.line_segment([v[v.len() - 1], v[0]], stroke);
        }
    };
    let circle = |c: (f32, f32), r: f32| {
        p.circle_stroke(pt(c.0, c.1), r * scale, stroke);
    };
    // An oval, sampled. `circle_stroke` can only draw one radius, and an ellipse icon
    // that is round is an icon for a different tool.
    let ellipse = |c: (f32, f32), rx: f32, ry: f32| {
        const N: usize = 32;
        let mut prev: Option<Pos2> = None;
        for k in 0..=N {
            #[allow(
                clippy::cast_precision_loss,
                reason = "k walks 0..=N with N = 32; exact in f32 far below 2^24, and t is an angle, not a count"
            )]
            let t = std::f32::consts::TAU * (k as f32) / (N as f32);
            let here = pt(c.0 + rx * t.cos(), c.1 + ry * t.sin());
            if let Some(from) = prev {
                p.line_segment([from, here], stroke);
            }
            prev = Some(here);
        }
    };
    // An arc, sampled — the boolean-op icons are contours of overlapping discs, which no
    // combination of `line`/`circle` can express. Angles in degrees, `a0 -> a1` the short way
    // round, `col` so a source disc can be ghosted behind a solid result.
    // A source disc, ghosted: present enough to say "these two shapes", quiet enough that
    // the solid result contour is what the eye lands on.
    let ghost = |c: (f32, f32), r: f32| {
        p.circle_stroke(
            pt(c.0, c.1),
            r * scale,
            Stroke::new(sw, color.gamma_multiply(0.34)),
        );
    };
    let arc = |c: (f32, f32), r: f32, a0: f32, a1: f32, col: Color32| {
        const N: usize = 22;
        let st = Stroke::new(sw, col);
        let mut prev: Option<Pos2> = None;
        for k in 0..=N {
            #[allow(
                clippy::cast_precision_loss,
                reason = "k walks 0..=N with N = 22 arc segments; both are exact in f32 many orders below 2^24, and t is an interpolation parameter, not a count"
            )]
            let t = a0 + (a1 - a0) * (k as f32) / (N as f32);
            let (sn, cs) = t.to_radians().sin_cos();
            let cur = pt(c.0 + r * cs, c.1 + r * sn);
            if let Some(pv) = prev {
                p.line_segment([pv, cur], st);
            }
            prev = Some(cur);
        }
    };

    match icon {
        Icon::Box => {
            p.rect_stroke(
                Rect::from_min_max(pt(4.0, 6.0), pt(20.0, 18.0)),
                2.0 * scale,
                stroke,
                egui::StrokeKind::Middle,
            );
        }
        Icon::Point => {
            // crosshair target: a small ring + four ticks
            circle((12.0, 12.0), 3.5);
            line((12.0, 2.0), (12.0, 7.0));
            line((12.0, 17.0), (12.0, 22.0));
            line((2.0, 12.0), (7.0, 12.0));
            line((17.0, 12.0), (22.0, 12.0));
        }
        Icon::Hand => {
            poly(&[(9.0, 6.0), (12.0, 3.0), (15.0, 6.0)], false);
            poly(&[(9.0, 18.0), (12.0, 21.0), (15.0, 18.0)], false);
            poly(&[(6.0, 9.0), (3.0, 12.0), (6.0, 15.0)], false);
            poly(&[(18.0, 9.0), (21.0, 12.0), (18.0, 15.0)], false);
            line((12.0, 4.0), (12.0, 20.0));
            line((4.0, 12.0), (20.0, 12.0));
        }
        Icon::Paint => {
            // brush: a slanted handle + a stylised tip (approximation of the SVG paths)
            line((9.0, 12.0), (18.0, 3.5));
            line((11.0, 14.0), (20.5, 5.5));
            poly(&[(9.0, 12.0), (11.0, 14.0)], false);
            // tip blob
            circle((7.5, 17.0), 2.6);
            line((4.5, 20.0), (6.0, 18.5));
        }
        Icon::Polygon => {
            // a closed pentagon with small vertex dots (vector-mask tool)
            let v = [
                (12.0, 3.0),
                (20.0, 9.0),
                (17.0, 19.0),
                (7.0, 19.0),
                (4.0, 9.0),
            ];
            poly(&v, true);
            for &(x, y) in &v {
                p.circle_filled(pt(x, y), 1.7 * scale, color);
            }
        }
        Icon::Ellipse => {
            // A wide oval, centred. Wider than tall on purpose: the shape names the
            // tool, and a round one would be the circle glyph.
            ellipse((12.0, 12.0), 9.0, 6.0);
        }
        Icon::Pen => {
            // A nib pointing down-left, the way a hand holds one: shoulders across the
            // top, tapering to a point, with the vent hole and the slit that make it a
            // NIB rather than a kite.
            poly(
                &[
                    (8.0, 3.5),
                    (16.0, 3.5),
                    (16.0, 12.0),
                    (12.0, 20.5),
                    (8.0, 12.0),
                ],
                true,
            );
            p.circle_filled(pt(12.0, 9.0), 1.5 * scale, color);
            line((12.0, 13.5), (12.0, 20.5));
        }
        Icon::TypeT => {
            // A serif T: the bar, the stem, and feet. The feet are what stop it
            // reading as a plus sign or a crosshair at 16 pt.
            line((5.0, 5.5), (19.0, 5.5));
            line((12.0, 5.5), (12.0, 18.5));
            line((8.5, 18.5), (15.5, 18.5));
        }
        Icon::Wand => {
            // diagonal wand (bottom-left shaft, short head) with a plus-shaped spark and two
            // tick sparks at the tip — "click here and the object appears"
            line((4.0, 20.0), (12.5, 11.5)); // shaft
            line((12.5, 11.5), (15.0, 9.0)); // head, same line weight: one wand, two segments
            line((17.5, 3.5), (17.5, 9.5)); // spark, vertical
            line((14.5, 6.5), (20.5, 6.5)); // spark, horizontal
            p.circle_filled(pt(11.0, 4.5), 1.2 * scale, color); // stray mote, upper-left of tip
            p.circle_filled(pt(21.0, 11.5), 1.2 * scale, color); // stray mote, lower-right
        }
        Icon::Sparkle => {
            // one large four-point sparkle + two small companions: the whole frame answered
            // at once. Diamond outline reads "sparkle" at 16 px where thin rays vanish.
            let big = [(9.0, 6.0), (12.5, 13.0), (9.0, 20.0), (5.5, 13.0)];
            poly(&big, true);
            line((18.5, 3.5), (18.5, 8.5)); // small spark, vertical
            line((16.0, 6.0), (21.0, 6.0)); // small spark, horizontal
            line((18.0, 14.5), (18.0, 18.5)); // second small spark
            line((16.0, 16.5), (20.0, 16.5));
        }
        Icon::Erase => {
            poly(
                &[
                    (7.0, 21.0),
                    (3.0, 17.0),
                    (3.0, 15.5),
                    (12.0, 6.5),
                    (13.5, 6.5),
                    (19.0, 12.0),
                    (19.0, 13.5),
                    (13.0, 21.0),
                ],
                false,
            );
            line((22.0, 21.0), (7.0, 21.0));
            line((5.0, 11.0), (14.0, 20.0));
        }
        Icon::ZoomIn => {
            circle((11.0, 11.0), 7.0);
            line((21.0, 21.0), (16.65, 16.65));
            line((11.0, 8.0), (11.0, 14.0));
            line((8.0, 11.0), (14.0, 11.0));
        }
        Icon::ZoomOut => {
            circle((11.0, 11.0), 7.0);
            line((21.0, 21.0), (16.65, 16.65));
            line((8.0, 11.0), (14.0, 11.0));
        }
        Icon::Rotate => {
            // circular arrow
            circle((12.0, 12.0), 9.0);
            poly(&[(21.0, 4.0), (21.0, 9.0), (16.0, 9.0)], false);
        }
        Icon::FlipH => {
            // mirror about a vertical axis: dashed centre line + two outward arrows
            line((12.0, 3.0), (12.0, 21.0));
            poly(&[(9.0, 7.0), (3.0, 12.0), (9.0, 17.0)], true);
            poly(&[(15.0, 7.0), (21.0, 12.0), (15.0, 17.0)], true);
        }
        Icon::FlipV => {
            // mirror about a horizontal axis: dashed centre line + two outward arrows
            line((3.0, 12.0), (21.0, 12.0));
            poly(&[(7.0, 9.0), (12.0, 3.0), (17.0, 9.0)], true);
            poly(&[(7.0, 15.0), (12.0, 21.0), (17.0, 15.0)], true);
        }
        Icon::House => {
            // roof: eaves slightly proud of the walls, apex on the centreline
            poly(&[(3.0, 11.0), (12.0, 3.5), (21.0, 11.0)], false);
            // walls: open at the top — the roof closes the silhouette
            poly(&[(5.0, 9.5), (5.0, 20.5), (19.0, 20.5), (19.0, 9.5)], false);
            // door
            poly(
                &[(10.0, 20.5), (10.0, 15.0), (14.0, 15.0), (14.0, 20.5)],
                false,
            );
        }
        Icon::Lock => {
            // Ink spans y 5..19, centred on the 24-box: this glyph used to sit 1.5 low
            // (shackle crown at 6.5, case foot at 20.5), which every caller inherited as a
            // padlock resting on the bottom of its button. The shape is unchanged — the
            // whole thing moved up 1.5 — because a padlock is symmetric about both axes and
            // has nothing for optical centring to compensate for.
            //
            // shackle: a half-circle rising out of the body, drawn as an arc so the two
            // legs meet the case squarely rather than pinching (the `circle` helper would
            // close it into an O and read as a keyring).
            arc((12.0, 9.0), 4.0, 180.0, 360.0, color);
            line((8.0, 9.0), (8.0, 10.5));
            line((16.0, 9.0), (16.0, 10.5));
            // case
            poly(
                &[(5.5, 10.5), (18.5, 10.5), (18.5, 19.0), (5.5, 19.0)],
                true,
            );
            // keyhole
            circle((12.0, 14.0), 1.3);
            line((12.0, 15.3), (12.0, 16.7));
        }
        Icon::Stats => {
            line((6.0, 20.0), (6.0, 14.0));
            line((12.0, 20.0), (12.0, 9.0));
            line((18.0, 20.0), (18.0, 4.5));
            line((4.0, 20.0), (20.0, 20.0));
        }
        Icon::Image => {
            // frame, horizon ridge, sun — the photo glyph, on the same 24-unit grid as the
            // rest so it sits at the identical optical weight beside Polygon and Grid.
            p.rect_stroke(
                Rect::from_min_max(pt(3.0, 5.0), pt(21.0, 19.0)),
                1.0 * scale,
                stroke,
                egui::StrokeKind::Middle,
            );
            poly(
                &[
                    (3.0, 16.0),
                    (9.0, 10.0),
                    (13.0, 14.0),
                    (16.0, 11.0),
                    (21.0, 16.0),
                ],
                false,
            );
            p.circle_stroke(pt(15.5, 8.5), 1.6 * scale, stroke);
        }
        Icon::TextDoc => {
            // A page (dog-eared corner) with three ragged lines — "ragged" (the third line
            // stops short) is what distinguishes it from a generic rectangle at a glance.
            poly(
                &[
                    (5.0, 3.0),
                    (15.0, 3.0),
                    (19.0, 7.0),
                    (19.0, 21.0),
                    (5.0, 21.0),
                ],
                true,
            );
            poly(&[(15.0, 3.0), (15.0, 7.0), (19.0, 7.0)], false);
            line((8.0, 11.0), (16.0, 11.0));
            line((8.0, 14.5), (16.0, 14.5));
            line((8.0, 18.0), (13.0, 18.0));
        }
        Icon::File => {
            // TextDoc's page without the lines.
            poly(
                &[
                    (5.0, 3.0),
                    (15.0, 3.0),
                    (19.0, 7.0),
                    (19.0, 21.0),
                    (5.0, 21.0),
                ],
                true,
            );
            poly(&[(15.0, 3.0), (15.0, 7.0), (19.0, 7.0)], false);
        }
        Icon::Axe => {
            // A hatchet at file-mark size: long diagonal handle and a solid blade.
            // The broad cutting edge stays recognizable in a 16-point tab slot.
            p.line_segment(
                [pt(5.0, 21.0), pt(14.5, 7.0)],
                Stroke::new(2.8 * scale, color),
            );
            p.add(egui::Shape::convex_polygon(
                [
                    (12.0, 4.0),
                    (16.0, 4.0),
                    (21.0, 5.0),
                    (21.0, 11.0),
                    (16.0, 12.0),
                    (12.0, 9.0),
                ]
                .into_iter()
                .map(|(x, y)| pt(x, y))
                .collect(),
                color,
                Stroke::NONE,
            ));
        }
        Icon::Video => {
            // A frame with a play mark, not a film-strip: legible at 16-20px, where
            // perforation notches blur into the frame stroke.
            p.rect_stroke(
                Rect::from_min_max(pt(3.0, 5.0), pt(21.0, 19.0)),
                2.0 * scale,
                stroke,
                egui::StrokeKind::Middle,
            );
            poly(&[(10.0, 9.5), (16.0, 12.0), (10.0, 14.5)], true);
        }
        Icon::Audio => {
            // Five bars of varying height, centred on the baseline — a waveform read at a
            // glance, not a literal oscilloscope trace.
            let bars = [
                (4.0, 9.0),
                (8.0, 5.0),
                (12.0, 12.0),
                (16.0, 6.0),
                (20.0, 9.5),
            ];
            for (x, half_h) in bars {
                line((x, 12.0 - half_h), (x, 12.0 + half_h));
            }
        }
        Icon::Grid => {
            p.rect_stroke(
                Rect::from_min_max(pt(3.0, 3.0), pt(21.0, 21.0)),
                1.0 * scale,
                stroke,
                egui::StrokeKind::Middle,
            );
            line((9.0, 3.0), (9.0, 21.0));
            line((15.0, 3.0), (15.0, 21.0));
            line((3.0, 9.0), (21.0, 9.0));
            line((3.0, 15.0), (21.0, 15.0));
        }
        Icon::Select => {
            // dashed marquee corners (crop-mark brackets) + a small cursor arrow
            poly(&[(3.0, 7.0), (3.0, 3.0), (7.0, 3.0)], false);
            poly(&[(17.0, 3.0), (21.0, 3.0), (21.0, 7.0)], false);
            poly(&[(3.0, 17.0), (3.0, 21.0), (7.0, 21.0)], false);
            line((21.0, 17.0), (21.0, 19.0));
            // arrow into the lower-right (the "grab" affordance)
            poly(
                &[(10.0, 10.0), (16.5, 12.5), (13.5, 13.5), (12.5, 16.5)],
                true,
            );
        }
        Icon::Classify => {
            // rounded square + a tick: a ticked checkbox, at the same 24-box stroke weight
            // as its siblings (the square is inset so the tick reads at dock size).
            poly(&[(4.0, 4.0), (20.0, 4.0), (20.0, 20.0), (4.0, 20.0)], true);
            poly(&[(8.0, 12.5), (11.0, 15.5), (16.0, 8.5)], false);
        }
        Icon::Folder => {
            // folder: back panel with a raised tab on the left third
            poly(
                &[
                    (3.0, 19.0),
                    (3.0, 6.0),
                    (9.5, 6.0),
                    (12.0, 9.0),
                    (21.0, 9.0),
                    (21.0, 19.0),
                ],
                true,
            );
        }
        Icon::Cube => {
            // isometric cube: hexagon silhouette + the three inner edges meeting mid-face
            poly(
                &[
                    (12.0, 3.0),
                    (20.0, 7.5),
                    (20.0, 16.5),
                    (12.0, 21.0),
                    (4.0, 16.5),
                    (4.0, 7.5),
                ],
                true,
            );
            line((12.0, 12.0), (12.0, 21.0));
            line((12.0, 12.0), (20.0, 7.5));
            line((12.0, 12.0), (4.0, 7.5));
        }
        Icon::Checklist => {
            // one ticked row above two plain rows
            poly(&[(3.5, 6.0), (5.5, 8.0), (8.5, 4.5)], false);
            line((11.0, 6.0), (20.5, 6.0));
            line((11.0, 12.0), (20.5, 12.0));
            line((3.5, 12.0), (8.5, 12.0));
            line((11.0, 18.0), (20.5, 18.0));
            line((3.5, 18.0), (8.5, 18.0));
        }
        Icon::Tag => {
            // label tag pointing right, eyelet near the fold
            poly(
                &[
                    (3.5, 5.5),
                    (12.5, 5.5),
                    (20.5, 12.0),
                    (12.5, 18.5),
                    (3.5, 18.5),
                ],
                true,
            );
            circle((8.0, 12.0), 1.6);
        }
        Icon::Flag => {
            // Pennant on a pole. The pole sits at x=4.0 to match the left ink bearing of
            // every other rail glyph (House 3.0, Cube 4.0, Modules 4.0, Chip/Tag 3.5). It
            // was 6.0, which put the whole Campaign row 2 px right of Home, Scenes, Tasks,
            // Entities and Plugins — a lattice violation found by scripts/checks/lattice.py
            // across three independent golden captures, and confirmed by eye at 3x. The
            // pennant keeps its tip at 19.5 so correcting the bearing does not cost the
            // glyph optical mass against its neighbours.
            line((4.0, 21.0), (4.0, 3.5));
            poly(&[(4.0, 4.5), (19.5, 7.5), (4.0, 10.5)], true);
        }
        Icon::Modules => {
            // 2×2 module grid, top-right tile detached (a slotted-in plugin)
            let sq = |x: f32, y: f32| {
                poly(
                    &[(x, y), (x + 6.0, y), (x + 6.0, y + 6.0), (x, y + 6.0)],
                    true,
                );
            };
            sq(4.0, 4.0);
            sq(4.0, 13.5);
            sq(13.5, 13.5);
            sq(15.0, 2.5); // the detached tile, nudged up-right
        }
        Icon::Chip => {
            // chip die + two pins per side
            poly(&[(7.5, 7.5), (16.5, 7.5), (16.5, 16.5), (7.5, 16.5)], true);
            for &v in &[10.0f32, 14.0] {
                line((v, 7.5), (v, 3.5));
                line((v, 16.5), (v, 20.5));
                line((7.5, v), (3.5, v));
                line((16.5, v), (20.5, v));
            }
        }
        Icon::Cpu => {
            poly(&[(6.5, 6.5), (17.5, 6.5), (17.5, 17.5), (6.5, 17.5)], true);
            poly(&[(9.5, 9.5), (14.5, 9.5), (14.5, 14.5), (9.5, 14.5)], true);
            for &v in &[9.0f32, 15.0] {
                line((v, 6.5), (v, 3.5));
                line((v, 17.5), (v, 20.5));
                line((6.5, v), (3.5, v));
                line((17.5, v), (20.5, v));
            }
        }
        Icon::Memory => {
            poly(&[(3.0, 7.0), (21.0, 7.0), (21.0, 17.0), (3.0, 17.0)], true);
            for x in [6.0f32, 10.0, 14.0, 18.0] {
                poly(
                    &[
                        (x - 1.2, 9.5),
                        (x + 1.2, 9.5),
                        (x + 1.2, 14.5),
                        (x - 1.2, 14.5),
                    ],
                    true,
                );
                line((x, 17.0), (x, 20.0));
            }
        }
        Icon::Gpu => {
            poly(&[(3.0, 6.0), (20.0, 6.0), (20.0, 17.0), (3.0, 17.0)], true);
            circle((11.5, 11.5), 3.5);
            line((11.5, 8.0), (11.5, 15.0));
            line((8.0, 11.5), (15.0, 11.5));
            line((6.0, 17.0), (6.0, 20.0));
            line((9.0, 17.0), (9.0, 20.0));
        }
        Icon::Disk => {
            // A platter cylinder: top rim, two sides, bottom rim, one ghosted parallel.
            //
            // Radius 6 about y 8/12/16, not 7.5 about y 7/12/17. The original ran its top
            // rim to y -0.5 and its bottom to 24.5 — ink OUTSIDE the 24-box that `draw_icon`
            // maps onto the caller's rect, so the platter painted past the rect it was given
            // by 1.5 units at each end and was the only glyph of the seventy-two that did.
            // Uniformly scaled to sit inside, keeping every proportion: the sides still meet
            // the rims exactly at the arc endpoints (x = 12 +/- r), which is what stops the
            // cylinder from pinching.
            arc((12.0, 8.0), 6.0, 180.0, 360.0, color);
            arc((12.0, 8.0), 6.0, 0.0, 180.0, color.gamma_multiply(0.55));
            line((6.0, 8.0), (6.0, 16.0));
            line((18.0, 8.0), (18.0, 16.0));
            arc((12.0, 16.0), 6.0, 0.0, 180.0, color);
            arc((12.0, 12.0), 6.0, 0.0, 180.0, color.gamma_multiply(0.55));
        }
        Icon::Nvme => {
            // M.2 module: long PCB, mounting eye, two packages and keyed connector.
            poly(
                &[
                    (2.5, 7.0),
                    (19.0, 7.0),
                    (19.0, 9.5),
                    (21.5, 9.5),
                    (21.5, 14.5),
                    (19.0, 14.5),
                    (19.0, 17.0),
                    (2.5, 17.0),
                ],
                true,
            );
            circle((5.5, 12.0), 1.4);
            poly(&[(9.0, 9.5), (12.5, 9.5), (12.5, 14.5), (9.0, 14.5)], true);
            poly(
                &[(14.0, 9.5), (17.0, 9.5), (17.0, 14.5), (14.0, 14.5)],
                true,
            );
        }
        Icon::Sata => {
            // 2.5-inch drive silhouette; the unequal connector segments distinguish SATA.
            poly(&[(4.0, 4.0), (20.0, 4.0), (20.0, 18.0), (4.0, 18.0)], true);
            circle((7.0, 8.0), 1.1);
            circle((17.0, 8.0), 1.1);
            line((4.0, 14.0), (20.0, 14.0));
            line((8.0, 18.0), (8.0, 21.0));
            line((10.0, 18.0), (10.0, 21.0));
            line((16.0, 18.0), (16.0, 21.0));
            line((20.0, 18.0), (20.0, 21.0));
        }
        Icon::Layers => {
            // Three plates seen edge-on. The top one is a closed rhombus (the face you
            // read); the two below are only their FRONT edges, so the stack reads as depth
            // rather than as three separate tiles.
            poly(&[(12.0, 3.0), (21.0, 8.0), (12.0, 13.0), (3.0, 8.0)], true);
            for dy in [4.5f32, 9.0] {
                poly(
                    &[(3.0, 8.0 + dy), (12.0, 13.0 + dy), (21.0, 8.0 + dy)],
                    false,
                );
            }
        }
        Icon::Sidebar => {
            // A window, its left third marked off by one rule, and two short
            // rows in that column so it reads as a list of places, not a split.
            p.rect_stroke(
                Rect::from_min_max(pt(3.5, 5.0), pt(20.5, 19.0)),
                2.0 * scale,
                stroke,
                egui::StrokeKind::Middle,
            );
            line((9.5, 5.0), (9.5, 19.0));
            line((5.5, 9.0), (7.5, 9.0));
            line((5.5, 12.0), (7.5, 12.0));
        }
        Icon::Gear => {
            // gear: tooth ticks around a ring, hub in the middle
            circle((12.0, 12.0), 6.0);
            circle((12.0, 12.0), 2.2);
            for k in 0..8 {
                #[allow(
                    clippy::cast_precision_loss,
                    reason = "k counts the gear's eight teeth; 0..8 is exactly representable in f32 and the product is an angle in radians, not a measurement"
                )]
                let a = (k as f32) * std::f32::consts::FRAC_PI_4;
                let (s, c) = a.sin_cos();
                line(
                    (12.0 + 6.0 * c, 12.0 + 6.0 * s),
                    (12.0 + 9.0 * c, 12.0 + 9.0 * s),
                );
            }
        }
        // The two source discs sit at ±2.8 about centre with r=5.2, so they cross at
        // x=12, y=12±4.38 — i.e. at ±57.4° on the left disc. Every arm below reuses that.
        Icon::Union => {
            ghost((9.2, 12.0), 5.2);
            ghost((14.8, 12.0), 5.2);
            arc((9.2, 12.0), 5.2, 57.4, 302.6, color);
            arc((14.8, 12.0), 5.2, -122.6, 122.6, color);
        }
        Icon::Difference => {
            ghost((14.8, 12.0), 5.2);
            // left disc, minus the bite the right one takes out of it
            arc((9.2, 12.0), 5.2, 57.4, 302.6, color);
            arc((14.8, 12.0), 5.2, 122.6, 237.4, color);
        }
        Icon::Intersect => {
            ghost((9.2, 12.0), 5.2);
            ghost((14.8, 12.0), 5.2);
            // the shared lens: the right arc of the left disc, the left arc of the right
            arc((9.2, 12.0), 5.2, -57.4, 57.4, color);
            arc((14.8, 12.0), 5.2, 122.6, 237.4, color);
        }
        Icon::SetOps => {
            // The shared Venn source language of Union/Difference/Intersect, plus an
            // ellipsis that says the result operation is chosen from a menu.
            circle((8.5, 9.5), 5.0);
            circle((15.5, 9.5), 5.0);
            for x in [8.0, 12.0, 16.0] {
                p.circle_filled(pt(x, 19.0), 0.9 * scale, color);
            }
        }
        Icon::Weld => {
            // Two polygon boundaries converge on one filled shared vertex. The three short
            // rays make the join read as a weld rather than an hourglass or boolean contour.
            poly(
                &[
                    (3.0, 5.0),
                    (7.0, 9.0),
                    (10.2, 12.0),
                    (7.0, 15.0),
                    (3.0, 19.0),
                ],
                false,
            );
            poly(
                &[
                    (21.0, 5.0),
                    (17.0, 9.0),
                    (13.8, 12.0),
                    (17.0, 15.0),
                    (21.0, 19.0),
                ],
                false,
            );
            line((10.2, 12.0), (13.8, 12.0));
            p.circle_filled(pt(12.0, 12.0), 2.0 * scale, color);
            line((12.0, 6.5), (12.0, 3.0));
            line((8.5, 7.5), (6.0, 5.0));
            line((15.5, 7.5), (18.0, 5.0));
        }
        Icon::Delete => {
            line((7.0, 7.0), (17.0, 7.0));
            line((9.5, 4.5), (14.5, 4.5));
            poly(&[(8.0, 7.0), (9.0, 20.0), (15.0, 20.0), (16.0, 7.0)], true);
            line((11.0, 10.0), (11.0, 17.0));
            line((13.0, 10.0), (13.0, 17.0));
        }
        Icon::MoveTo => {
            // A small polygon is the payload; the destination is the entity tag. Keeping
            // both endpoints visible makes this distinct from generic Forward navigation.
            poly(&[(2.5, 7.5), (8.0, 12.0), (2.5, 16.5)], true);
            line((8.0, 12.0), (14.0, 12.0));
            poly(&[(11.0, 9.0), (14.0, 12.0), (11.0, 15.0)], false);
            poly(
                &[
                    (14.0, 6.5),
                    (19.5, 6.5),
                    (22.0, 12.0),
                    (19.5, 17.5),
                    (14.0, 17.5),
                ],
                true,
            );
            p.circle_filled(pt(18.0, 12.0), 1.15 * scale, color);
        }
        Icon::Back => {
            line((20.0, 12.0), (5.0, 12.0));
            poly(&[(12.0, 19.0), (5.0, 12.0), (12.0, 5.0)], false);
        }
        Icon::Forward => {
            line((4.0, 12.0), (19.0, 12.0));
            poly(&[(12.0, 5.0), (19.0, 12.0), (12.0, 19.0)], false);
        }
        Icon::PanelExpand => {
            poly(&[(3.0, 4.5), (21.0, 4.5), (21.0, 19.5), (3.0, 19.5)], true);
            line((9.0, 4.5), (9.0, 19.5));
            // Mirrored: the edge travels right, so the chevron does too.
            poly(&[(13.0, 8.5), (16.5, 12.0), (13.0, 15.5)], false);
        }
        Icon::Complete => {
            poly(&[(4.5, 12.5), (9.5, 17.5), (19.5, 6.5)], false);
        }
        Icon::SortAsc | Icon::SortDesc => {
            // Three ranked rows carry "sort"; the arrow carries direction. Keeping both in
            // one 24-box avoids the old bare ↑/↓ button, whose meaning depended entirely
            // on remembering which neighboring menu happened to be active.
            line((4.0, 6.0), (13.0, 6.0));
            line((4.0, 12.0), (10.5, 12.0));
            line((4.0, 18.0), (8.0, 18.0));
            line((18.0, 5.0), (18.0, 19.0));
            match icon {
                Icon::SortAsc => poly(&[(14.5, 8.5), (18.0, 5.0), (21.5, 8.5)], false),
                Icon::SortDesc => poly(&[(14.5, 15.5), (18.0, 19.0), (21.5, 15.5)], false),
                _ => unreachable!(),
            };
        }
        Icon::ArrowUp => {
            line((12.0, 20.0), (12.0, 4.0));
            poly(&[(5.5, 10.5), (12.0, 4.0), (18.5, 10.5)], false);
        }
        Icon::ArrowDown => {
            line((12.0, 4.0), (12.0, 20.0));
            poly(&[(5.5, 13.5), (12.0, 20.0), (18.5, 13.5)], false);
        }
        Icon::Reset => {
            circle((12.0, 12.0), 9.0);
            poly(&[(3.0, 4.0), (3.0, 9.0), (8.0, 9.0)], false);
        }
        Icon::Close => {
            line((5.0, 5.0), (19.0, 19.0));
            line((19.0, 5.0), (5.0, 19.0));
        }
        Icon::Clear => {
            line((3.0, 6.0), (21.0, 6.0));
            poly(
                &[
                    (19.0, 6.0),
                    (18.0, 20.0),
                    (16.0, 22.0),
                    (8.0, 22.0),
                    (6.0, 20.0),
                    (5.0, 6.0),
                ],
                false,
            );
            line((10.0, 11.0), (10.0, 17.0));
            line((14.0, 11.0), (14.0, 17.0));
            poly(
                &[
                    (9.0, 6.0),
                    (9.0, 4.0),
                    (10.0, 3.0),
                    (14.0, 3.0),
                    (15.0, 4.0),
                    (15.0, 6.0),
                ],
                false,
            );
        }
        Icon::Queue => {
            // filled play triangle + a vertical bar (skip-to-next)
            let tri = [pt(6.0, 4.0), pt(16.0, 12.0), pt(6.0, 20.0)];
            p.add(egui::Shape::convex_polygon(
                tri.to_vec(),
                color,
                Stroke::NONE,
            ));
            line((19.0, 5.0), (19.0, 19.0));
        }
        Icon::Copy => {
            // two overlapping rounded sheets (the classic copy glyph)
            p.rect_stroke(
                Rect::from_min_max(pt(8.0, 8.0), pt(20.0, 20.0)),
                2.0 * scale,
                stroke,
                egui::StrokeKind::Middle,
            );
            p.rect_stroke(
                Rect::from_min_max(pt(4.0, 4.0), pt(16.0, 16.0)),
                2.0 * scale,
                stroke,
                egui::StrokeKind::Middle,
            );
        }
        Icon::Cut => {
            // scissors: two ring handles + crossing blades
            circle((6.0, 6.0), 3.0);
            circle((6.0, 18.0), 3.0);
            line((20.0, 4.0), (8.12, 15.88));
            line((14.47, 14.48), (20.0, 20.0));
            line((8.12, 8.12), (12.0, 12.0));
        }
        Icon::Paste => {
            // clipboard board + the clip tab
            p.rect_stroke(
                Rect::from_min_max(pt(4.0, 4.0), pt(20.0, 21.0)),
                2.0 * scale,
                stroke,
                egui::StrokeKind::Middle,
            );
            p.rect_stroke(
                Rect::from_min_max(pt(8.0, 2.0), pt(16.0, 5.5)),
                1.0 * scale,
                stroke,
                egui::StrokeKind::Middle,
            );
        }
        Icon::Swap => {
            // two opposed arrows (move-to-another-entity)
            line((4.0, 9.0), (20.0, 9.0));
            poly(&[(16.0, 5.0), (20.0, 9.0), (16.0, 13.0)], false);
            line((20.0, 15.0), (4.0, 15.0));
            poly(&[(8.0, 11.0), (4.0, 15.0), (8.0, 19.0)], false);
        }
        Icon::Polyline => {
            // an OPEN zigzag path with vertex dots (vs the closed Polygon pentagon)
            let v = [(3.0, 18.0), (9.0, 7.0), (15.0, 15.0), (21.0, 5.0)];
            poly(&v, false);
            for &(x, y) in &v {
                p.circle_filled(pt(x, y), 1.7 * scale, color);
            }
        }
        Icon::More => {
            // Three dots on the 24-box centre line, at the same rhythm as the other glyphs.
            for cx in [7.0f32, 12.0, 17.0] {
                p.circle_filled(pt(cx, 12.0), sw * 0.75, color);
            }
        }
        Icon::Language => {
            line((3.0, 6.0), (14.0, 6.0));
            line((8.5, 3.0), (8.5, 6.0));
            poly(&[(5.0, 8.0), (7.0, 12.0), (12.0, 16.0)], false);
            poly(&[(12.0, 6.0), (10.0, 12.0), (3.0, 18.0)], false);
            poly(&[(13.0, 21.0), (17.0, 10.0), (21.0, 21.0)], false);
            line((14.5, 17.0), (19.5, 17.0));
        }
        Icon::Search => {
            circle((10.5, 10.5), 6.5);
            line((15.2, 15.2), (21.0, 21.0));
        }
        Icon::Camera => {
            // Body 3..21 with a viewfinder bump over the left shoulder, lens on centre.
            poly(&[(9.0, 6.5), (10.5, 4.5), (13.5, 4.5), (15.0, 6.5)], false);
            p.rect_stroke(
                Rect::from_min_max(pt(3.5, 6.5), pt(20.5, 19.5)),
                2.5 * scale,
                stroke,
                egui::StrokeKind::Middle,
            );
            circle((12.0, 13.0), 3.6);
        }
        Icon::Speaker => {
            // Cone (rect throat + flared triangle), then two arcs of sound leaving it.
            poly(
                &[
                    (4.0, 9.5),
                    (7.5, 9.5),
                    (11.5, 5.5),
                    (11.5, 18.5),
                    (7.5, 14.5),
                    (4.0, 14.5),
                ],
                true,
            );
            arc((11.5, 12.0), 4.5, -52.0, 52.0, color);
            arc((11.5, 12.0), 7.5, -52.0, 52.0, color);
        }
        Icon::Mute => {
            // The Speaker's cone; a cross stands where its arcs of sound were.
            poly(
                &[
                    (4.0, 9.5),
                    (7.5, 9.5),
                    (11.5, 5.5),
                    (11.5, 18.5),
                    (7.5, 14.5),
                    (4.0, 14.5),
                ],
                true,
            );
            line((15.0, 9.5), (20.0, 14.5));
            line((20.0, 9.5), (15.0, 14.5));
        }
        Icon::Eye => {
            // Two lids, each an arc of the same circle mirrored, meeting at the corners;
            // the pupil in the middle.
            arc((12.0, 21.0), 13.0, -136.2, -43.8, color);
            arc((12.0, 3.0), 13.0, 43.8, 136.2, color);
            circle((12.0, 12.0), 2.6);
        }
        Icon::Microphone => {
            // A capsule head (two half-circles joined by its sides), the cradle under it,
            // and the stand on its foot.
            arc((12.0, 6.5), 3.0, 180.0, 360.0, color);
            arc((12.0, 10.5), 3.0, 0.0, 180.0, color);
            line((9.0, 6.5), (9.0, 10.5));
            line((15.0, 6.5), (15.0, 10.5));
            arc((12.0, 10.5), 5.5, 10.0, 170.0, color);
            line((12.0, 16.0), (12.0, 20.0));
            line((8.5, 20.0), (15.5, 20.0));
        }
        Icon::Cards => {
            // The front card, upright, and the corner of the one fanned behind
            // it showing past its top right; a line of text on the front.
            poly(&[(4.0, 8.0), (15.0, 8.0), (15.0, 20.0), (4.0, 20.0)], true);
            poly(
                &[
                    (8.0, 8.0),
                    (9.5, 4.0),
                    (20.0, 6.5),
                    (17.5, 17.0),
                    (15.0, 16.4),
                ],
                false,
            );
            line((7.0, 14.0), (12.0, 14.0));
        }
        Icon::Cloud => {
            // Three top-half lobes standing ON a flat base, tallest in the middle. Drawn as
            // half-arcs (180°→360° is the upper half, y growing downward) rather than a
            // free-hand contour: overlapping full circles read as a swirl at 24 px, which is
            // exactly what the first attempt looked like.
            arc((8.8, 16.0), 3.5, 180.0, 360.0, color);
            arc((15.2, 16.0), 3.0, 180.0, 360.0, color);
            arc((12.0, 16.0), 4.8, 195.0, 345.0, color);
            line((5.3, 16.0), (18.2, 16.0));
        }
        Icon::Pulse => {
            // A trace: flat, one tall spike, a rebound, flat again.
            poly(
                &[
                    (3.0, 12.0),
                    (8.0, 12.0),
                    (10.0, 6.0),
                    (13.0, 18.0),
                    (15.5, 12.0),
                    (21.0, 12.0),
                ],
                false,
            );
        }
        Icon::Gem => {
            poly(
                &[
                    (7.0, 4.0),
                    (17.0, 4.0),
                    (21.0, 10.0),
                    (12.0, 21.0),
                    (3.0, 10.0),
                ],
                true,
            );
            line((3.0, 10.0), (21.0, 10.0));
            line((7.0, 4.0), (9.0, 10.0));
            line((17.0, 4.0), (15.0, 10.0));
            line((9.0, 10.0), (12.0, 21.0));
            line((15.0, 10.0), (12.0, 21.0));
        }
        Icon::Dice => {
            // A rounded-ish square face with three pips on the leading diagonal.
            poly(&[(4.0, 4.0), (20.0, 4.0), (20.0, 20.0), (4.0, 20.0)], true);
            for c in [(8.0, 8.0), (12.0, 12.0), (16.0, 16.0)] {
                p.circle_filled(pt(c.0, c.1), sw * 0.85, color);
            }
        }
        Icon::Plus => {
            line((12.0, 5.0), (12.0, 19.0));
            line((5.0, 12.0), (19.0, 12.0));
        }
        Icon::Gauge => {
            // Tachometer: a swept dial (open at the bottom) with the needle past centre.
            arc((12.0, 13.5), 7.0, 180.0, 360.0, color);
            line((12.0, 13.5), (16.5, 8.5));
            p.circle_filled(pt(12.0, 13.5), sw * 0.9, color);
        }
        Icon::Nonogram => {
            // The grid, lower right: three columns at x 9..21, three rows at y 9..21.
            poly(&[(9.0, 9.0), (21.0, 9.0), (21.0, 21.0), (9.0, 21.0)], true);
            line((13.0, 9.0), (13.0, 21.0));
            line((17.0, 9.0), (17.0, 21.0));
            line((9.0, 13.0), (21.0, 13.0));
            line((9.0, 17.0), (21.0, 17.0));
            // The picture: a few cells filled.
            for (cx, cy) in [(9.0, 9.0), (13.0, 13.0), (17.0, 13.0), (13.0, 17.0)] {
                p.rect_filled(
                    Rect::from_min_max(pt(cx, cy), pt(cx + 4.0, cy + 4.0)),
                    0.0,
                    color,
                );
            }
            // The clues: a tick above each column, one left of each row.
            for x in [11.0, 15.0, 19.0] {
                line((x, 3.5), (x, 5.5));
            }
            for y in [11.0, 15.0, 19.0] {
                line((3.5, y), (5.5, y));
            }
        }
        Icon::Dots => {
            // Dots and Boxes: dots at 4, 12 and 20 each way. The upper-left box is
            // closed and filled; the box to its right has two more sides drawn.
            p.rect_filled(Rect::from_min_max(pt(4.0, 4.0), pt(12.0, 12.0)), 0.0, color);
            poly(&[(12.0, 4.0), (20.0, 4.0), (20.0, 12.0)], false);
            line((4.0, 12.0), (4.0, 20.0));
            for y in [4.0, 12.0, 20.0] {
                for x in [4.0, 12.0, 20.0] {
                    p.circle_filled(pt(x, y), 1.6 * scale, color);
                }
            }
        }
        Icon::Scale => {
            // Drift: a bathroom scale from above. The platform is a rounded square; near
            // its top edge a dial window, an upper arc, with the needle leaning right.
            p.rect_stroke(
                Rect::from_min_max(pt(4.0, 4.0), pt(20.0, 20.0)),
                3.0 * scale,
                stroke,
                egui::StrokeKind::Middle,
            );
            arc((12.0, 12.0), 4.5, 200.0, 340.0, color);
            line((12.0, 12.0), (14.2, 8.4));
            line((9.0, 16.5), (15.0, 16.5));
        }
        Icon::Sun => {
            // Brightness: a disc, and eight short rays standing clear of it.
            circle((12.0, 12.0), 4.0);
            for k in 0..8 {
                let a = std::f32::consts::FRAC_PI_4 * k as f32;
                let (c, s) = (a.cos(), a.sin());
                line(
                    (12.0 + 7.0 * c, 12.0 + 7.0 * s),
                    (12.0 + 9.5 * c, 12.0 + 9.5 * s),
                );
            }
        }
        Icon::Moon => {
            // A crescent: the outer arc most of the way round, closed by a smaller inner arc
            // bulging the same way, so the bite faces the upper right.
            arc((12.0, 12.0), 8.5, 20.0, 340.0, color);
            arc((15.5, 8.5), 6.0, 80.0, 190.0, color);
        }
        Icon::Power => {
            // The standby symbol: a ring broken at the top, the bar dropping into the gap.
            arc((12.0, 13.0), 7.5, 300.0, 600.0, color);
            line((12.0, 3.5), (12.0, 11.0));
        }
        Icon::Wifi => {
            // Three nested arcs fanning up from a dot at the bottom.
            for r in [4.0, 8.0, 12.0] {
                arc((12.0, 17.0), r * 0.85, 225.0, 315.0, color);
            }
            p.circle_filled(pt(12.0, 16.5), sw * 0.9, color);
        }
        Icon::Bluetooth => {
            // The rune: a stem, and from its ends two chevrons that cross it.
            poly(
                &[
                    (7.0, 8.0),
                    (16.5, 16.0),
                    (12.0, 20.0),
                    (12.0, 4.0),
                    (16.5, 8.0),
                    (7.0, 16.0),
                ],
                false,
            );
        }
        Icon::LogOut => {
            // A door frame open on its right, and an arrow walking out through the gap.
            poly(&[(10.0, 4.0), (4.0, 4.0), (4.0, 20.0), (10.0, 20.0)], false);
            line((9.0, 12.0), (20.0, 12.0));
            poly(&[(16.0, 8.0), (20.0, 12.0), (16.0, 16.0)], false);
        }
        Icon::Cue => {
            // The cue comes in from the upper left toward the cue ball (a ring);
            // the object ball it will strike sits beyond, filled.
            line((2.5, 2.5), (9.0, 9.0));
            p.circle_stroke(pt(12.0, 12.0), 3.6 * scale, stroke);
            p.circle_filled(pt(18.0, 18.0), 3.6 * scale, color);
        }
        Icon::Undescribed => {
            // A question mark: the hook's arc from upper-left round to the right and down to
            // the stem, then a detached dot. Drawn rather than typed so it sits on the same
            // 24-box and 2 pt stroke as every other glyph — a text "?" in an icon slot renders
            // at the font's weight and never matches the capsule beside it.
            // Angles run clockwise on screen (y grows downward): 180° is the hook's left
            // shoulder, 270° its top, 380° where the tail leaves the circle. The tail then
            // travels IN to the stem's centre line — an arc that simply stops leaves a hook
            // with a detached stub floating under it, which is what the first cut drew.
            arc((12.0, 8.5), 4.5, 180.0, 380.0, color);
            line((16.2, 10.0), (12.0, 14.5));
            p.circle_filled(pt(12.0, 18.0), sw * 0.9, color);
        }
        Icon::Keyboard => {
            // A rounded body, two rows of keycap pips, one wide spacebar underneath.
            poly(&[(3.0, 6.0), (21.0, 6.0), (21.0, 18.0), (3.0, 18.0)], true);
            for c in [(6.5, 9.5), (10.5, 9.5), (13.5, 9.5), (17.5, 9.5)] {
                p.circle_filled(pt(c.0, c.1), sw * 0.7, color);
            }
            line((7.0, 14.5), (17.0, 14.5));
        }
        Icon::Calculator => {
            // Portrait body, the display as one bar, then three rows of three keys.
            poly(&[(5.0, 3.0), (19.0, 3.0), (19.0, 21.0), (5.0, 21.0)], true);
            line((8.0, 7.5), (16.0, 7.5));
            for y in [12.0, 15.0, 18.0] {
                for x in [8.5, 12.0, 15.5] {
                    p.circle_filled(pt(x, y), sw * 0.7, color);
                }
            }
        }
        Icon::Person => {
            // Head, then the shoulders as the top half of a wide arc standing on the base.
            circle((12.0, 8.0), 3.5);
            arc((12.0, 20.5), 7.0, 180.0, 360.0, color);
        }
        Icon::Clock => {
            // The dial, then the hands at ten past twelve-ish: a short one up, a longer one right.
            circle((12.0, 12.0), 8.5);
            line((12.0, 12.0), (12.0, 7.0));
            line((12.0, 12.0), (15.5, 14.0));
        }
        Icon::Heart => {
            // Two lobes meet at the centre notch; their outer ends run down to the point.
            arc((8.25, 9.5), 3.75, 150.0, 360.0, color);
            arc((15.75, 9.5), 3.75, 180.0, 390.0, color);
            line((5.0, 11.4), (12.0, 19.0));
            line((19.0, 11.4), (12.0, 19.0));
        }
        Icon::Log => {
            // Three entries: a margin mark, then the entry's text, the middle one shorter.
            for (y, end) in [(7.0, 20.0), (12.0, 16.0), (17.0, 20.0)] {
                p.circle_filled(pt(5.0, y), sw * 0.8, color);
                line((8.5, y), (end, y));
            }
        }
        Icon::Play => {
            // A filled right-pointing triangle, optically centred (nudged right of 12).
            p.add(egui::Shape::convex_polygon(
                vec![pt(8.0, 5.0), pt(19.0, 12.0), pt(8.0, 19.0)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Pause => {
            for x in [7.5, 13.5] {
                // Square bars: a rounded corner tessellates differently per size.
                p.rect_filled(
                    Rect::from_min_max(pt(x, 5.5), pt(x + 3.0, 18.5)),
                    0.0,
                    color,
                );
            }
        }
        Icon::Keycap => {
            // The key's skirt, then its smaller top face set high, as a cap is seen from above.
            p.rect_stroke(
                Rect::from_min_max(pt(4.0, 4.0), pt(20.0, 20.0)),
                2.5 * scale,
                stroke,
                egui::StrokeKind::Middle,
            );
            p.rect_stroke(
                Rect::from_min_max(pt(7.5, 6.5), pt(16.5, 15.0)),
                1.5 * scale,
                stroke,
                egui::StrokeKind::Middle,
            );
        }
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
