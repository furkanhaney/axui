//! What each icon looks like, on a grid of 24 by 24 with lines 2 wide. It draws
//! with a [`Pen`], so any backend can show the same icons.
use super::Icon;
use crate::surface::{Point, Rect};

/// What an icon is drawn with. `strength` is how much of the icon's own colour
/// a mark has, from 0 to 1.
pub trait Pen {
    fn line(&self, from: Point, to: Point, width: f32, strength: f32);
    /// A line through `points`, bending without gaps.
    fn path(&self, points: &[Point], width: f32, strength: f32);
    /// A circle's edge, half of it on each side of `radius`.
    fn ring(&self, center: Point, radius: f32, width: f32, strength: f32);
    fn disc(&self, center: Point, radius: f32, strength: f32);
    /// A rectangle's edge, half of it on each side.
    fn frame(&self, rect: Rect, radius: f32, width: f32, strength: f32);
    fn block(&self, rect: Rect, strength: f32);
    /// A filled convex polygon.
    fn area(&self, corners: &[Point], strength: f32);
}

fn span(from: Point, to: Point) -> Rect {
    Rect {
        x: from.x,
        y: from.y,
        width: to.x - from.x,
        height: to.y - from.y,
    }
}

/// Draws `icon` in the largest square in the middle of `rect`, unless the
/// no-icons switch is on.
pub fn trace(pen: &dyn Pen, rect: Rect, icon: Icon) {
    if super::no_icons() {
        return;
    }
    let s = rect.width.min(rect.height);
    let scale = s / 24.0;
    // The top left corner of the 24 box.
    let o = rect.center().offset(-12.0 * scale, -12.0 * scale);
    let pt = |x: f32, y: f32| Point::new(o.x + x * scale, o.y + y * scale);
    let sw = 2.0 * scale;

    let line = |a: (f32, f32), b: (f32, f32)| pen.line(pt(a.0, a.1), pt(b.0, b.1), sw, 1.0);
    let poly = |pts: &[(f32, f32)], closed: bool| {
        let v: Vec<Point> = pts.iter().map(|&(x, y)| pt(x, y)).collect();
        for w in v.windows(2) {
            pen.line(w[0], w[1], sw, 1.0);
        }
        if closed && v.len() > 2 {
            pen.line(v[v.len() - 1], v[0], sw, 1.0);
        }
    };
    let circle = |c: (f32, f32), r: f32| {
        pen.ring(pt(c.0, c.1), r * scale, sw, 1.0);
    };
    // An oval, sampled. `circle_stroke` can only draw one radius, and an ellipse icon
    // that is round is an icon for a different tool.
    let ellipse = |c: (f32, f32), rx: f32, ry: f32| {
        const N: usize = 32;
        let mut prev: Option<Point> = None;
        for k in 0..=N {
            #[allow(
                clippy::cast_precision_loss,
                reason = "k walks 0..=N with N = 32; exact in f32 far below 2^24, and t is an angle, not a count"
            )]
            let t = std::f32::consts::TAU * (k as f32) / (N as f32);
            let here = pt(c.0 + rx * t.cos(), c.1 + ry * t.sin());
            if let Some(from) = prev {
                pen.line(from, here, sw, 1.0);
            }
            prev = Some(here);
        }
    };
    // An arc, sampled — the boolean-op icons are contours of overlapping discs, which no
    // combination of `line`/`circle` can express. Angles in degrees, `a0 -> a1` the short way
    // round, `strength` so a source disc can be ghosted behind a solid result.
    // A source disc, ghosted: present enough to say "these two shapes", quiet enough that
    // the solid result contour is what the eye lands on.
    let ghost = |c: (f32, f32), r: f32| {
        pen.ring(pt(c.0, c.1), r * scale, sw, 0.34);
    };
    let arc = |c: (f32, f32), r: f32, a0: f32, a1: f32, strength: f32| {
        const N: usize = 22;
        let mut prev: Option<Point> = None;
        for k in 0..=N {
            #[allow(
                clippy::cast_precision_loss,
                reason = "k walks 0..=N with N = 22 arc segments; both are exact in f32 many orders below 2^24, and t is an interpolation parameter, not a count"
            )]
            let t = a0 + (a1 - a0) * (k as f32) / (N as f32);
            let (sn, cs) = t.to_radians().sin_cos();
            let cur = pt(c.0 + r * cs, c.1 + r * sn);
            if let Some(pv) = prev {
                pen.line(pv, cur, sw, strength);
            }
            prev = Some(cur);
        }
    };

    match icon {
        Icon::Box => {
            pen.frame(span(pt(4.0, 6.0), pt(20.0, 18.0)), 2.0 * scale, sw, 1.0);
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
                pen.disc(pt(x, y), 1.7 * scale, 1.0);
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
            pen.disc(pt(12.0, 9.0), 1.5 * scale, 1.0);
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
            pen.disc(pt(11.0, 4.5), 1.2 * scale, 1.0); // stray mote, upper-left of tip
            pen.disc(pt(21.0, 11.5), 1.2 * scale, 1.0); // stray mote, lower-right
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
            arc((12.0, 9.0), 4.0, 180.0, 360.0, 1.0);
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
            pen.frame(span(pt(3.0, 5.0), pt(21.0, 19.0)), 1.0 * scale, sw, 1.0);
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
            pen.ring(pt(15.5, 8.5), 1.6 * scale, sw, 1.0);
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
            pen.line(pt(5.0, 21.0), pt(14.5, 7.0), 2.8 * scale, 1.0);
            pen.area(
                &[
                    (12.0, 4.0),
                    (16.0, 4.0),
                    (21.0, 5.0),
                    (21.0, 11.0),
                    (16.0, 12.0),
                    (12.0, 9.0),
                ]
                .into_iter()
                .map(|(x, y)| pt(x, y))
                .collect::<Vec<_>>(),
                1.0,
            );
        }
        Icon::Video => {
            // A frame with a play mark, not a film-strip: legible at 16-20px, where
            // perforation notches blur into the frame stroke.
            pen.frame(span(pt(3.0, 5.0), pt(21.0, 19.0)), 2.0 * scale, sw, 1.0);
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
            pen.frame(span(pt(3.0, 3.0), pt(21.0, 21.0)), 1.0 * scale, sw, 1.0);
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
            arc((12.0, 8.0), 6.0, 180.0, 360.0, 1.0);
            arc((12.0, 8.0), 6.0, 0.0, 180.0, 0.55);
            line((6.0, 8.0), (6.0, 16.0));
            line((18.0, 8.0), (18.0, 16.0));
            arc((12.0, 16.0), 6.0, 0.0, 180.0, 1.0);
            arc((12.0, 12.0), 6.0, 0.0, 180.0, 0.55);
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
            pen.frame(span(pt(3.5, 5.0), pt(20.5, 19.0)), 2.0 * scale, sw, 1.0);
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
            arc((9.2, 12.0), 5.2, 57.4, 302.6, 1.0);
            arc((14.8, 12.0), 5.2, -122.6, 122.6, 1.0);
        }
        Icon::Difference => {
            ghost((14.8, 12.0), 5.2);
            // left disc, minus the bite the right one takes out of it
            arc((9.2, 12.0), 5.2, 57.4, 302.6, 1.0);
            arc((14.8, 12.0), 5.2, 122.6, 237.4, 1.0);
        }
        Icon::Intersect => {
            ghost((9.2, 12.0), 5.2);
            ghost((14.8, 12.0), 5.2);
            // the shared lens: the right arc of the left disc, the left arc of the right
            arc((9.2, 12.0), 5.2, -57.4, 57.4, 1.0);
            arc((14.8, 12.0), 5.2, 122.6, 237.4, 1.0);
        }
        Icon::SetOps => {
            // The shared Venn source language of Union/Difference/Intersect, plus an
            // ellipsis that says the result operation is chosen from a menu.
            circle((8.5, 9.5), 5.0);
            circle((15.5, 9.5), 5.0);
            for x in [8.0, 12.0, 16.0] {
                pen.disc(pt(x, 19.0), 0.9 * scale, 1.0);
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
            pen.disc(pt(12.0, 12.0), 2.0 * scale, 1.0);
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
            pen.disc(pt(18.0, 12.0), 1.15 * scale, 1.0);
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
        Icon::ChevronDown => {
            poly(&[(5.0, 8.5), (12.0, 15.5), (19.0, 8.5)], false);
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
            pen.area(&tri, 1.0);
            line((19.0, 5.0), (19.0, 19.0));
        }
        Icon::Copy => {
            // two overlapping rounded sheets (the classic copy glyph)
            pen.frame(span(pt(8.0, 8.0), pt(20.0, 20.0)), 2.0 * scale, sw, 1.0);
            pen.frame(span(pt(4.0, 4.0), pt(16.0, 16.0)), 2.0 * scale, sw, 1.0);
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
            pen.frame(span(pt(4.0, 4.0), pt(20.0, 21.0)), 2.0 * scale, sw, 1.0);
            pen.frame(span(pt(8.0, 2.0), pt(16.0, 5.5)), 1.0 * scale, sw, 1.0);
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
                pen.disc(pt(x, y), 1.7 * scale, 1.0);
            }
        }
        Icon::More => {
            // Three dots on the 24-box centre line, at the same rhythm as the other glyphs.
            for cx in [7.0f32, 12.0, 17.0] {
                pen.disc(pt(cx, 12.0), sw * 0.75, 1.0);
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
            pen.frame(span(pt(3.5, 6.5), pt(20.5, 19.5)), 2.5 * scale, sw, 1.0);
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
            arc((11.5, 12.0), 4.5, -52.0, 52.0, 1.0);
            arc((11.5, 12.0), 7.5, -52.0, 52.0, 1.0);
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
            arc((12.0, 21.0), 13.0, -136.2, -43.8, 1.0);
            arc((12.0, 3.0), 13.0, 43.8, 136.2, 1.0);
            circle((12.0, 12.0), 2.6);
        }
        Icon::Microphone => {
            // A capsule head (two half-circles joined by its sides), the cradle under it,
            // and the stand on its foot.
            arc((12.0, 6.5), 3.0, 180.0, 360.0, 1.0);
            arc((12.0, 10.5), 3.0, 0.0, 180.0, 1.0);
            line((9.0, 6.5), (9.0, 10.5));
            line((15.0, 6.5), (15.0, 10.5));
            arc((12.0, 10.5), 5.5, 10.0, 170.0, 1.0);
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
            arc((8.8, 16.0), 3.5, 180.0, 360.0, 1.0);
            arc((15.2, 16.0), 3.0, 180.0, 360.0, 1.0);
            arc((12.0, 16.0), 4.8, 195.0, 345.0, 1.0);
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
                pen.disc(pt(c.0, c.1), sw * 0.85, 1.0);
            }
        }
        Icon::Minus => line((5.0, 12.0), (19.0, 12.0)),
        Icon::Plus => {
            line((12.0, 5.0), (12.0, 19.0));
            line((5.0, 12.0), (19.0, 12.0));
        }
        Icon::Gauge => {
            // Tachometer: a swept dial (open at the bottom) with the needle past centre.
            arc((12.0, 13.5), 7.0, 180.0, 360.0, 1.0);
            line((12.0, 13.5), (16.5, 8.5));
            pen.disc(pt(12.0, 13.5), sw * 0.9, 1.0);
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
                pen.block(span(pt(cx, cy), pt(cx + 4.0, cy + 4.0)), 1.0);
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
            pen.block(span(pt(4.0, 4.0), pt(12.0, 12.0)), 1.0);
            poly(&[(12.0, 4.0), (20.0, 4.0), (20.0, 12.0)], false);
            line((4.0, 12.0), (4.0, 20.0));
            for y in [4.0, 12.0, 20.0] {
                for x in [4.0, 12.0, 20.0] {
                    pen.disc(pt(x, y), 1.6 * scale, 1.0);
                }
            }
        }
        Icon::Scale => {
            // Drift: a bathroom scale from above. The platform is a rounded square; near
            // its top edge a dial window, an upper arc, with the needle leaning right.
            pen.frame(span(pt(4.0, 4.0), pt(20.0, 20.0)), 3.0 * scale, sw, 1.0);
            arc((12.0, 12.0), 4.5, 200.0, 340.0, 1.0);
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
            arc((12.0, 12.0), 8.5, 20.0, 340.0, 1.0);
            arc((15.5, 8.5), 6.0, 80.0, 190.0, 1.0);
        }
        Icon::Power => {
            // The standby symbol: a ring broken at the top, the bar dropping into the gap.
            arc((12.0, 13.0), 7.5, 300.0, 600.0, 1.0);
            line((12.0, 3.5), (12.0, 11.0));
        }
        Icon::Wifi => {
            // Three nested arcs fanning up from a dot at the bottom.
            for r in [4.0, 8.0, 12.0] {
                arc((12.0, 17.0), r * 0.85, 225.0, 315.0, 1.0);
            }
            pen.disc(pt(12.0, 16.5), sw * 0.9, 1.0);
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
            pen.ring(pt(12.0, 12.0), 3.6 * scale, sw, 1.0);
            pen.disc(pt(18.0, 18.0), 3.6 * scale, 1.0);
        }
        Icon::Spade => {
            // Two lobes under a point, and a foot that widens to the ground.
            pen.disc(pt(7.6, 13.2), 4.4 * scale, 1.0);
            pen.disc(pt(16.4, 13.2), 4.4 * scale, 1.0);
            let blade = [pt(12.0, 2.5), pt(19.8, 10.3), pt(12.0, 16.0), pt(4.2, 10.3)];
            pen.area(&blade, 1.0);
            pen.area(&[pt(12.0, 12.0), pt(15.2, 21.5), pt(8.8, 21.5)], 1.0);
        }
        Icon::Club => {
            // Three lobes that meet, and a foot that widens to the ground.
            for lobe in [(12.0, 7.0), (7.0, 14.0), (17.0, 14.0)] {
                pen.disc(pt(lobe.0, lobe.1), 4.4 * scale, 1.0);
            }
            pen.disc(pt(12.0, 12.0), 2.6 * scale, 1.0);
            pen.area(&[pt(12.0, 12.0), pt(15.2, 21.5), pt(8.8, 21.5)], 1.0);
        }
        Icon::Diamond => {
            // Taller than wide, as on a card.
            let sides = [pt(12.0, 2.0), pt(19.5, 12.0), pt(12.0, 22.0), pt(4.5, 12.0)];
            pen.area(&sides, 1.0);
        }
        Icon::Draughts => {
            // Four squares of a board, a piece on each light one.
            pen.block(span(pt(3.0, 3.0), pt(12.0, 12.0)), 1.0);
            pen.block(span(pt(12.0, 12.0), pt(21.0, 21.0)), 1.0);
            pen.disc(pt(16.5, 7.5), 3.4 * scale, 1.0);
            pen.disc(pt(7.5, 16.5), 3.4 * scale, 1.0);
        }
        Icon::Backgammon => {
            pen.area(&[pt(2.5, 3.0), pt(10.5, 3.0), pt(6.5, 17.0)], 1.0);
            pen.area(&[pt(13.5, 21.0), pt(21.5, 21.0), pt(17.5, 11.0)], 1.0);
            pen.disc(pt(17.5, 5.6), 3.2 * scale, 1.0);
        }
        Icon::Tile => {
            // A tile that shows a 1, and the edge of the one behind it.
            pen.frame(span(pt(3.0, 6.0), pt(14.0, 22.0)), 2.0 * scale, sw, 1.0);
            line((7.5, 2.0), (20.0, 2.0));
            line((20.0, 2.0), (20.0, 17.0));
            line((7.0, 11.5), (9.0, 10.0));
            line((9.0, 10.0), (9.0, 17.5));
        }
        Icon::HeartCard => {
            pen.frame(span(pt(4.0, 2.0), pt(20.0, 22.0)), 2.0 * scale, sw, 1.0);
            pen.disc(pt(10.0, 10.4), 2.3 * scale, 1.0);
            pen.disc(pt(14.0, 10.4), 2.3 * scale, 1.0);
            pen.area(&[pt(7.9, 11.4), pt(16.1, 11.4), pt(12.0, 16.4)], 1.0);
        }
        Icon::Trick => {
            // The cards of two players filled, of the other two in outline.
            pen.block(span(pt(9.0, 2.0), pt(15.0, 10.5)), 1.0);
            pen.block(span(pt(9.0, 13.5), pt(15.0, 22.0)), 1.0);
            pen.frame(span(pt(2.0, 7.5), pt(7.0, 16.5)), 0.5 * scale, sw, 1.0);
            pen.frame(span(pt(17.0, 7.5), pt(22.0, 16.5)), 0.5 * scale, sw, 1.0);
        }
        Icon::Spreadsheet => {
            pen.frame(span(pt(3.0, 4.0), pt(21.0, 20.0)), 1.0 * scale, sw, 1.0);
            pen.block(span(pt(3.0, 4.0), pt(21.0, 9.0)), 1.0);
            line((9.5, 9.0), (9.5, 20.0));
            line((3.0, 14.5), (21.0, 14.5));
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
            arc((12.0, 8.5), 4.5, 180.0, 380.0, 1.0);
            line((16.2, 10.0), (12.0, 14.5));
            pen.disc(pt(12.0, 18.0), sw * 0.9, 1.0);
        }
        Icon::Keyboard => {
            // A rounded body, two rows of keycap pips, one wide spacebar underneath.
            poly(&[(3.0, 6.0), (21.0, 6.0), (21.0, 18.0), (3.0, 18.0)], true);
            for c in [(6.5, 9.5), (10.5, 9.5), (13.5, 9.5), (17.5, 9.5)] {
                pen.disc(pt(c.0, c.1), sw * 0.7, 1.0);
            }
            line((7.0, 14.5), (17.0, 14.5));
        }
        Icon::Calculator => {
            // Portrait body, the display as one bar, then three rows of three keys.
            poly(&[(5.0, 3.0), (19.0, 3.0), (19.0, 21.0), (5.0, 21.0)], true);
            line((8.0, 7.5), (16.0, 7.5));
            for y in [12.0, 15.0, 18.0] {
                for x in [8.5, 12.0, 15.5] {
                    pen.disc(pt(x, y), sw * 0.7, 1.0);
                }
            }
        }
        Icon::Person => {
            // Head, then the shoulders as the top half of a wide arc standing on the base.
            circle((12.0, 8.0), 3.5);
            arc((12.0, 20.5), 7.0, 180.0, 360.0, 1.0);
        }
        Icon::Clock => {
            // The dial, then the hands at ten past twelve-ish: a short one up, a longer one right.
            circle((12.0, 12.0), 8.5);
            line((12.0, 12.0), (12.0, 7.0));
            line((12.0, 12.0), (15.5, 14.0));
        }
        Icon::Heart => {
            // Two lobes meet at the centre notch; their outer ends run down to the point.
            arc((8.25, 9.5), 3.75, 150.0, 360.0, 1.0);
            arc((15.75, 9.5), 3.75, 180.0, 390.0, 1.0);
            line((5.0, 11.4), (12.0, 19.0));
            line((19.0, 11.4), (12.0, 19.0));
        }
        Icon::Log => {
            // Three entries: a margin mark, then the entry's text, the middle one shorter.
            for (y, end) in [(7.0, 20.0), (12.0, 16.0), (17.0, 20.0)] {
                pen.disc(pt(5.0, y), sw * 0.8, 1.0);
                line((8.5, y), (end, y));
            }
        }
        Icon::Play => {
            // A filled right-pointing triangle, optically centred (nudged right of 12).
            pen.area(&[pt(8.0, 5.0), pt(19.0, 12.0), pt(8.0, 19.0)], 1.0);
        }
        Icon::Pause => {
            for x in [7.5, 13.5] {
                // Square bars: a rounded corner tessellates differently per size.
                pen.block(span(pt(x, 5.5), pt(x + 3.0, 18.5)), 1.0);
            }
        }
        Icon::Keycap => {
            // The key's skirt, then its smaller top face set high, as a cap is seen from above.
            pen.frame(span(pt(4.0, 4.0), pt(20.0, 20.0)), 2.5 * scale, sw, 1.0);
            pen.frame(span(pt(7.5, 6.5), pt(16.5, 15.0)), 1.5 * scale, sw, 1.0);
        }
    }
}

/// Rasat's observation mark, in the largest square in the middle of `rect`.
/// `cutout` draws in the colour of the ground, for the opening of the eye.
pub fn trace_mark(ink: &dyn Pen, cutout: &dyn Pen, rect: Rect) {
    let scale = rect.width.min(rect.height) / 24.0;
    let corner = rect.center().offset(-12.0 * scale, -12.0 * scale);
    let point = |x: f32, y: f32| corner.offset(x * scale, y * scale);
    let lid = |points: [(f32, f32); 4], i: u8| {
        let [a, b, c, d] = points.map(|(x, y)| point(x, y));
        cubic(a, b, c, d, f32::from(i) / 16.0)
    };
    let upper = [(3.7, 12.0), (7.4, 5.5), (16.6, 5.5), (20.3, 12.0)];
    let lower = [(20.3, 12.0), (16.6, 18.5), (7.4, 18.5), (3.7, 12.0)];
    let mut eye: Vec<Point> = (0..=16).map(|i| lid(upper, i)).collect();
    eye.extend((1..=16).map(|i| lid(lower, i)));
    ink.path(&eye, 1.65 * scale, 1.0);
    ink.disc(point(11.4, 12.0), 3.75 * scale, 1.0);
    cutout.disc(point(13.25, 10.85), 3.45 * scale, 1.0);
    ink.disc(point(14.45, 12.9), 0.95 * scale, 1.0);
}

/// The point `t` of the way, from 0 to 1, along a curve from `a` to `d`.
pub(crate) fn cubic(a: Point, b: Point, c: Point, d: Point, t: f32) -> Point {
    let u = 1.0 - t;
    let weights = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
    Point::new(
        a.x * weights[0] + b.x * weights[1] + c.x * weights[2] + d.x * weights[3],
        a.y * weights[0] + b.y * weights[1] + c.y * weights[2] + d.y * weights[3],
    )
}
