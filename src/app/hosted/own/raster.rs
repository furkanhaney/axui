//! A software rasteriser: filled and stroked shapes and text masks, blended
//! into 32-bit pixels. It knows nothing of windows, points or themes, so the
//! same code can draw into any framebuffer.
//!
//! Coordinates are physical pixels, x right and y down. Edges are softened
//! over one pixel, and colours blend in sRGB as stored, which is how the
//! design system's translucent inks were chosen.

pub use super::picture::Picture;
use super::picture::Spread;
use super::spans::{Band, Convex, Span};

/// A straight-alpha colour: red, green, blue, opacity.
pub type Paint = [u8; 4];

/// Whole pixels, the right and bottom edges excluded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
impl Area {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }
    pub const fn is_empty(self) -> bool {
        self.left >= self.right || self.top >= self.bottom
    }
    /// How many pixels it has.
    pub fn size(self) -> i64 {
        let side = |from: i32, to: i32| i64::from(to.saturating_sub(from).max(0));
        side(self.left, self.right) * side(self.top, self.bottom)
    }
    pub fn and(self, other: Self) -> Self {
        Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }
    pub const fn across(self) -> Span {
        Span {
            from: self.left,
            to: self.right,
        }
    }
    /// One part of one of its rows.
    const fn row(self, y: i32, on: Span) -> Self {
        Self::new(on.from, y, on.to, y + 1)
    }
    /// The smallest area around both.
    pub fn around(self, other: Self) -> Self {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }
}

/// A rectangle with round corners. A disc is one whose radius is half its side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub radius: f32,
}
impl Round {
    /// Every side moved in by `by`, or out when negative.
    pub fn shrink(self, by: f32) -> Self {
        Self {
            left: self.left + by,
            top: self.top + by,
            right: self.right - by,
            bottom: self.bottom - by,
            radius: (self.radius - by).max(0.0),
        }
    }
    fn corner(self) -> f32 {
        let side = (self.right - self.left).min(self.bottom - self.top);
        self.radius.clamp(0.0, (side / 2.0).max(0.0))
    }
    /// How much of the pixel at `x`, `y` it covers, from 0 to 1.
    fn cover(self, x: i32, y: i32) -> f32 {
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        let r = self.corner();
        let dx = (self.left + r - x).max(x - self.right + r);
        let dy = (self.top + r - y).max(y - self.bottom + r);
        let outside = dx.max(0.0).hypot(dy.max(0.0));
        (0.5 - (outside + dx.max(dy).min(0.0) - r)).clamp(0.0, 1.0)
    }
    pub fn bounds(self) -> Area {
        around(&[(self.left, self.top), (self.right, self.bottom)], 0.5)
    }
}

/// What of a picture shows in its place, as fractions of the picture: the point
/// at the place's top left, and how far on it is at its top right and its
/// bottom left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub from: (f32, f32),
    pub across: (f32, f32),
    pub down: (f32, f32),
}
impl View {
    /// A part from its left and top to its right and bottom, lying straight.
    pub fn part([left, top, right, bottom]: [f32; 4]) -> Self {
        Self {
            from: (left, top),
            across: (right - left, 0.0),
            down: (0.0, bottom - top),
        }
    }
}

/// The pixels a set of points can touch when each is `reach` wide.
pub fn around(points: &[(f32, f32)], reach: f32) -> Area {
    let mut area = Area::default();
    for &(x, y) in points {
        area = area.around(Area {
            left: (x - reach).floor() as i32,
            top: (y - reach).floor() as i32,
            right: (x + reach).ceil() as i32,
            bottom: (y + reach).ceil() as i32,
        });
    }
    area
}

/// A picture of `0x00RRGGBB` pixels, row by row.
#[derive(Default)]
pub struct Pixels {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u32>,
}

impl Pixels {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            data: vec![0; width * height],
        }
    }
    pub fn area(&self) -> Area {
        Area::new(0, 0, self.width as i32, self.height as i32)
    }
    /// All its rows, to draw in.
    pub fn rows(&mut self) -> Rows<'_> {
        Rows {
            width: self.width,
            top: 0,
            data: &mut self.data,
        }
    }
    /// The same in parts of `high` rows, which can be drawn at the same time.
    pub fn parts(&mut self, high: usize) -> impl Iterator<Item = Rows<'_>> {
        let width = self.width;
        let parts = self.data.chunks_mut((width * high).max(1)).enumerate();
        parts.map(move |(i, data)| Rows {
            width,
            top: i * high,
            data,
        })
    }
}

/// Some whole rows of a picture. What is drawn over others is left out.
pub struct Rows<'a> {
    width: usize,
    /// The first one.
    top: usize,
    data: &'a mut [u32],
}

impl Rows<'_> {
    pub fn area(&self) -> Area {
        let high = self.data.len().checked_div(self.width).unwrap_or(0);
        let (top, bottom) = (self.top as i32, (self.top + high) as i32);
        Area::new(0, top, self.width as i32, bottom)
    }
    pub fn row(&mut self, y: i32, left: i32, right: i32) -> &mut [u32] {
        let start = (y as usize - self.top) * self.width;
        &mut self.data[start + left as usize..start + right as usize]
    }
    fn span(&mut self, y: i32, left: i32, right: i32, paint: Paint) {
        if left >= right {
            return;
        }
        let row = self.row(y, left, right);
        if paint[3] == 255 {
            row.fill(pack(paint));
        } else {
            for pixel in row {
                blend(pixel, paint, 255);
            }
        }
    }
    /// Blends `paint` where `cover` says how much of each pixel is covered.
    fn cover(&mut self, area: Area, paint: Paint, cover: impl Fn(i32, i32) -> f32) {
        if area.is_empty() {
            return;
        }
        for y in area.top..area.bottom {
            for (x, pixel) in (area.left..).zip(self.row(y, area.left, area.right)) {
                blend(pixel, paint, amount(cover(x, y)));
            }
        }
    }

    pub fn fill(&mut self, clip: Area, shape: Round, paint: Paint) {
        let area = shape.bounds().and(clip).and(self.area());
        if area.is_empty() {
            return;
        }
        // Past the corners and the soft edge, a row is one solid span.
        let edge = shape.corner().ceil() + 1.0;
        let inner_left = ((shape.left + edge).ceil() as i32).clamp(area.left, area.right);
        let inner_right = ((shape.right - edge).floor() as i32).clamp(inner_left, area.right);
        let solid_top = (shape.top + 1.0).ceil() as i32;
        let solid_bottom = (shape.bottom - 1.0).floor() as i32;
        for y in area.top..area.bottom {
            let solid = (solid_top..solid_bottom).contains(&y);
            let (left, right) = if solid {
                (inner_left, inner_right)
            } else {
                (area.right, area.right)
            };
            self.span(y, left, right, paint);
            let ends = [(area.left, left), (right, area.right)];
            for (from, to) in ends {
                if from < to {
                    let end = Area::new(from, y, to, y + 1);
                    self.cover(end, paint, |x, y| shape.cover(x, y));
                }
            }
        }
    }

    /// The edge of `shape`, `width` thick and inside it.
    pub fn edge(&mut self, clip: Area, shape: Round, width: f32, paint: Paint) {
        let area = shape.bounds().and(clip).and(self.area());
        if area.is_empty() {
            return;
        }
        let inner = shape.shrink(width);
        let hollow = inner.right > inner.left && inner.bottom > inner.top;
        let cover = |x, y| shape.cover(x, y) - if hollow { inner.cover(x, y) } else { 0.0 };
        let band = shape.corner().max(width).ceil() + 1.0;
        let across = (shape.top + band).ceil() as i32..(shape.bottom - band).floor() as i32;
        let left = ((shape.left + band).ceil() as i32).clamp(area.left, area.right);
        let right = ((shape.right - band).floor() as i32).clamp(left, area.right);
        for y in area.top..area.bottom {
            if across.contains(&y) {
                self.cover(Area::new(area.left, y, left, y + 1), paint, cover);
                self.cover(Area::new(right, y, area.right, y + 1), paint, cover);
            } else {
                self.cover(Area::new(area.left, y, area.right, y + 1), paint, cover);
            }
        }
    }

    /// A straight line with square ends that stop at `from` and `to`.
    pub fn line(&mut self, clip: Area, from: (f32, f32), to: (f32, f32), width: f32, paint: Paint) {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let long = dx.hypot(dy);
        if long == 0.0 {
            return;
        }
        let (dx, dy) = (dx / long, dy / long);
        let area = around(&[from, to], width / 2.0 + 1.0)
            .and(clip)
            .and(self.area());
        let Some(band) = Band::new(from, to, width / 2.0 + 0.5) else {
            return;
        };
        for y in area.top..area.bottom {
            let on = band.on(y, area.across());
            self.cover(area.row(y, on), paint, |x, y| {
                let (px, py) = (x as f32 + 0.5 - from.0, y as f32 + 0.5 - from.1);
                let along = px * dx + py * dy - long / 2.0;
                let across = px * dy - py * dx;
                overlap(along, long / 2.0) * overlap(across, width / 2.0)
            });
        }
    }

    /// A line through `points` with round joints and ends. Where it crosses
    /// itself it is no darker.
    pub fn path(
        &mut self,
        clip: Area,
        points: &[(f32, f32)],
        closed: bool,
        width: f32,
        paint: Paint,
    ) {
        let area = around(points, width / 2.0 + 1.0).and(clip).and(self.area());
        let last = points.len().saturating_sub(usize::from(!closed));
        if area.is_empty() {
            return;
        }
        /// The fewest pixels across for which it pays to leave some out.
        const SHORT: i32 = 12;
        // Each piece is measured only where it can reach, so a line of many
        // pieces costs about as much as one.
        let wide = (area.right - area.left) as usize;
        let mut near = vec![f32::INFINITY; wide * (area.bottom - area.top) as usize];
        for i in 0..last {
            let (from, to) = (points[i], points[(i + 1) % points.len()]);
            let part = around(&[from, to], width / 2.0 + 1.0).and(area);
            // A short piece has hardly a pixel to spare.
            let band = Some(part).filter(|part| part.right - part.left > SHORT);
            let band = band.and_then(|_| Band::new(from, to, width / 2.0 + 0.5));
            for y in part.top..part.bottom {
                let row = part.across();
                let row = band.as_ref().map_or(row, |band| band.on(y, row));
                for x in row.from..row.to {
                    let p = (x as f32 + 0.5, y as f32 + 0.5);
                    let i = (y - area.top) as usize * wide + (x - area.left) as usize;
                    near[i] = near[i].min(distance(p, from, to));
                }
            }
        }
        self.cover(area, paint, |x, y| {
            let i = (y - area.top) as usize * wide + (x - area.left) as usize;
            overlap(near[i], width / 2.0)
        });
    }

    /// A filled shape with no dents, its corners in either order.
    pub fn convex(&mut self, clip: Area, corners: &[(f32, f32)], paint: Paint) {
        if corners.len() < 3 {
            return;
        }
        let area = around(corners, 1.0).and(clip).and(self.area());
        let turn = turn(corners);
        let (shape, sides) = (Convex::new(corners, turn), sides(corners, turn));
        for y in area.top..area.bottom {
            let (touched, covered) = shape.on(y, area.across());
            self.span(y, covered.from, covered.to, paint);
            for (from, to) in [(touched.from, covered.from), (covered.to, touched.to)] {
                self.cover(area.row(y, Span { from, to }), paint, |x, y| {
                    inside(&sides, (x as f32 + 0.5, y as f32 + 0.5))
                });
            }
        }
    }

    /// Filled triangles as one shape: pixels two of them share an edge in
    /// are covered by both together, so there is no seam.
    pub fn triangles(&mut self, clip: Area, corners: &[[(f32, f32); 3]], paint: Paint) {
        let area = around(corners.as_flattened(), 1.0)
            .and(clip)
            .and(self.area());
        if area.is_empty() {
            return;
        }
        let width = (area.right - area.left) as usize;
        let mut cover = vec![0.0; width * (area.bottom - area.top) as usize];
        for triangle in corners {
            let part = around(triangle, 1.0).and(area);
            if part.is_empty() {
                continue;
            }
            let turn = turn(triangle);
            let (shape, sides) = (Convex::new(triangle, turn), sides(triangle, turn));
            for y in part.top..part.bottom {
                let (touched, covered) = shape.on(y, part.across());
                let row = (y - area.top) as usize * width;
                let i = |x: i32| row + (x - area.left) as usize;
                for (from, to) in [(touched.from, covered.from), (covered.to, touched.to)] {
                    for x in from..to {
                        let at = (x as f32 + 0.5, y as f32 + 0.5);
                        cover[i(x)] += inside(&sides, at).max(0.0);
                    }
                }
                for own in &mut cover[i(covered.from)..i(covered.to)] {
                    *own += 1.0;
                }
            }
        }
        for (y, cover) in (area.top..).zip(cover.chunks_exact(width)) {
            for (pixel, &cover) in self.row(y, area.left, area.right).iter_mut().zip(cover) {
                if cover > 0.0 {
                    blend(pixel, paint, amount(cover));
                }
            }
        }
    }

    /// Stretches what `view` shows of a picture over `place`, `strength` opaque.
    pub fn picture(
        &mut self,
        clip: Area,
        place: Round,
        picture: &Picture,
        view: View,
        strength: u8,
    ) {
        let area = Area::new(
            place.left as i32,
            place.top as i32,
            place.right as i32,
            place.bottom as i32,
        );
        let area = area.and(clip).and(self.area());
        if area.is_empty() {
            return;
        }
        let corner = Area::new(place.left as i32, place.top as i32, 0, 0);
        let size = (place.right - place.left, place.bottom - place.top);
        let columns = area.left - corner.left..area.right - corner.left;
        let rows = area.top - corner.top..area.bottom - corner.top;
        let spread = Spread::new(picture, view, size, columns, rows);
        let mut line = vec![0; (area.right - area.left) as usize];
        // Past the round corners it covers its pixels whole.
        let round = place.corner().ceil() as i32;
        let straight = place.shrink(round as f32);
        for y in area.top..area.bottom {
            spread.read((y - area.top) as usize, &mut line);
            let row = self.row(y, area.left, area.right);
            let middle = y as f32 + 0.5;
            let whole = round == 0 || middle > straight.top && middle < straight.bottom;
            if whole {
                lay_line(row, &line, strength);
                continue;
            }
            for ((x, pixel), own) in (area.left..).zip(row).zip(&line) {
                let cover = amount(place.cover(x, y));
                let strength = by_255(u32::from(strength) * cover);
                blend(pixel, own.to_le_bytes(), strength);
            }
        }
    }

    /// Blends `paint` through a mask whose top left corner is at `x`, `y`.
    pub fn mask(&mut self, clip: Area, (x, y): (i32, i32), mask: &Mask, paint: Paint) {
        let area = mask.area(x, y).and(clip).and(self.area());
        if area.is_empty() {
            return;
        }
        for row in area.top..area.bottom {
            let start = (row - y) as usize * mask.width;
            let from = start + (area.left - x) as usize;
            let to = start + (area.right - x) as usize;
            let pixels = self.row(row, area.left, area.right);
            for (i, pixel) in (from..to).zip(pixels) {
                match &mask.own {
                    None => blend(pixel, paint, u32::from(mask.cover[i])),
                    Some(own) => blend(pixel, own[i], u32::from(paint[3])),
                }
            }
        }
    }
}

/// Text, ready to be tinted.
#[derive(Debug, Default)]
pub struct Mask {
    pub width: usize,
    pub height: usize,
    pub cover: Vec<u8>,
    /// Its own colours, for emoji and the like, which take no ink.
    pub own: Option<Vec<Paint>>,
}
impl Mask {
    /// As large as text that is not seen. It must not be drawn.
    pub fn blank(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            ..Self::default()
        }
    }
    pub fn area(&self, x: i32, y: i32) -> Area {
        Area::new(x, y, x + self.width as i32, y + self.height as i32)
    }
}

/// How much of a pixel `at` away from the middle of a band it covers, for a
/// band reaching `half` to each side. Right for bands thinner than a pixel.
fn overlap(at: f32, half: f32) -> f32 {
    ((at + 0.5).min(half) - (at - 0.5).max(-half)).clamp(0.0, 1.0)
}

/// The sides of a shape, without the ones that have no length.
fn ends(corners: &[(f32, f32)]) -> impl Iterator<Item = (&(f32, f32), &(f32, f32))> {
    let next = corners.iter().cycle().skip(1);
    corners.iter().zip(next).filter(|(a, b)| a != b)
}
/// Which way round the corners go: 1 or -1.
fn turn(corners: &[(f32, f32)]) -> f32 {
    let area: f32 = ends(corners).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum();
    area.signum()
}
/// A side of a shape with no dents, ready to measure many pixels from.
struct Edge {
    from: (f32, f32),
    way: (f32, f32),
    long: f32,
    turn: f32,
}
fn sides(corners: &[(f32, f32)], turn: f32) -> Vec<Edge> {
    let side = |(a, b): (&(f32, f32), &(f32, f32))| {
        let way = (b.0 - a.0, b.1 - a.1);
        Edge {
            from: *a,
            way,
            long: way.0.hypot(way.1),
            turn,
        }
    };
    ends(corners).map(side).collect()
}
/// How much of the pixel around a point a convex shape covers.
fn inside(sides: &[Edge], (x, y): (f32, f32)) -> f32 {
    let cover = |side: &Edge| {
        let ((ax, ay), (dx, dy)) = (side.from, side.way);
        let depth = (dx * (y - ay) - dy * (x - ax)) * side.turn;
        depth / side.long + 0.5
    };
    sides.iter().map(cover).fold(1.0, f32::min)
}

fn distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let long = dx * dx + dy * dy;
    let t = if long == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / long).clamp(0.0, 1.0)
    };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

fn amount(cover: f32) -> u32 {
    (cover.clamp(0.0, 1.0) * 255.0 + 0.5) as u32
}

pub const fn pack(paint: Paint) -> u32 {
    (paint[0] as u32) << 16 | (paint[1] as u32) << 8 | paint[2] as u32
}

/// `v / 255`, rounded, for the product of two bytes.
pub const fn by_255(v: u32) -> u32 {
    let v = v + 127;
    (v + 1 + (v >> 8)) >> 8
}

#[inline]
pub fn blend(pixel: &mut u32, paint: Paint, cover: u32) {
    match by_255(paint[3] as u32 * cover) {
        0 => {}
        255 => *pixel = pack(paint),
        alpha => lay(pixel, pack(paint), alpha),
    }
}
/// Mixes a pixel with another, `alpha` of 255 parts of it.
#[inline]
fn lay(pixel: &mut u32, new: u32, alpha: u32) {
    /// Red and blue, which lie far enough apart to be mixed at once.
    const PAIR: u32 = 0xff_00ff;
    let (old, rest) = (*pixel, 255 - alpha);
    // Divides as `by_255` does, both at once.
    let pair = (new & PAIR) * alpha + (old & PAIR) * rest + 0x7f_007f;
    let pair = (pair + 0x1_0001 + (pair >> 8 & PAIR)) >> 8 & PAIR;
    let green = by_255((new >> 8 & 0xff) * alpha + (old >> 8 & 0xff) * rest);
    *pixel = pair | green << 8;
}
/// Lays a row of a picture's pixels on as many others.
fn lay_line(row: &mut [u32], line: &[u32], strength: u8) {
    // A photograph hides all that is under it, so it is only copied.
    let opaque = line.iter().fold(u32::MAX, |all, own| all & own) >> 24 == 255;
    if opaque && strength == 255 {
        for (pixel, own) in row.iter_mut().zip(line) {
            *pixel = own.swap_bytes() >> 8;
        }
        return;
    }
    for (pixel, own) in row.iter_mut().zip(line) {
        // Most of a mask is clear.
        if own >> 24 != 0 {
            blend(pixel, own.to_le_bytes(), u32::from(strength));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: Paint = [255; 4];
    const WHOLE: View = View {
        from: (0.0, 0.0),
        across: (1.0, 0.0),
        down: (0.0, 1.0),
    };

    fn round(left: f32, top: f32, right: f32, bottom: f32, radius: f32) -> Round {
        Round {
            left,
            top,
            right,
            bottom,
            radius,
        }
    }
    fn drawn(draw: impl FnOnce(&mut Pixels, Area)) -> Pixels {
        let mut pixels = Pixels::new(40, 30);
        let all = pixels.area();
        draw(&mut pixels, all);
        pixels
    }
    /// The covered area in pixels, as white on black.
    fn ink(pixels: &Pixels) -> f32 {
        pixels.data.iter().map(|p| (p & 0xff) as f32 / 255.0).sum()
    }
    fn at(pixels: &Pixels, x: usize, y: usize) -> u32 {
        pixels.data[y * pixels.width + x] & 0xff
    }

    #[test]
    fn a_rectangle_on_whole_pixels_has_hard_edges() {
        let p = drawn(|p, all| p.rows().fill(all, round(3., 4., 13., 9., 0.), WHITE));
        assert_eq!(ink(&p), 50.0);
        assert_eq!((at(&p, 3, 4), at(&p, 2, 4), at(&p, 13, 8)), (255, 0, 0));
    }

    #[test]
    fn shapes_cover_about_their_true_area() {
        let near = |got: f32, want: f32| assert!((got - want).abs() < want * 0.03, "{got} {want}");
        let pi = std::f32::consts::PI;
        let disc = round(5.3, 5.3, 25.3, 25.3, 10.);
        near(ink(&drawn(|p, a| p.rows().fill(a, disc, WHITE))), pi * 100.);
        let ring = pi * (100. - 64.);
        near(ink(&drawn(|p, a| p.rows().edge(a, disc, 2., WHITE))), ring);
        let edge = round(2., 2., 38., 28., 6.);
        let outline = 2. * (36. + 26.) - 8. * 6. + 2. * pi * 5.5;
        near(
            ink(&drawn(|p, a| p.rows().edge(a, edge, 1., WHITE))),
            outline,
        );
        let (from, to) = ((4., 5.), (30., 22.));
        let long = 26_f32.hypot(17.);
        near(
            ink(&drawn(|p, a| p.rows().line(a, from, to, 3., WHITE))),
            long * 3.,
        );
        near(
            ink(&drawn(|p, a| p.rows().line(a, from, to, 0.5, WHITE))),
            long * 0.5,
        );
        for corners in [
            [(5., 5.), (35., 5.), (5., 25.)],
            [(5., 25.), (35., 5.), (5., 5.)],
        ] {
            near(
                ink(&drawn(|p, a| p.rows().convex(a, &corners, WHITE))),
                300.,
            );
        }
    }

    #[test]
    fn a_path_is_no_darker_where_its_parts_meet() {
        let corner = [(5., 5.), (20., 5.), (20., 20.)];
        let p = drawn(|p, a| p.rows().path(a, &corner, false, 4., [255, 255, 255, 128]));
        assert!(p.data.iter().all(|&pixel| pixel & 0xff <= 128));
        assert_eq!(at(&p, 12, 12), 0, "an open path does not close");
        let p = drawn(|p, a| p.rows().path(a, &corner, true, 4., WHITE));
        assert!(at(&p, 12, 12) > 0);
    }

    #[test]
    fn triangles_that_share_an_edge_show_no_seam() {
        let (a, b, c, d) = ((10.0, 10.0), (40.0, 10.0), (40.0, 40.0), (10.0, 40.0));
        let pixels = drawn(|pixels, all| {
            pixels
                .rows()
                .triangles(all, &[[a, b, c], [a, c, d]], [255, 255, 255, 128]);
        });
        let inner = at(&pixels, 25, 12);
        for i in 11..29 {
            let seam = at(&pixels, i, i);
            assert!(
                (seam & 255).abs_diff(inner & 255) <= 1,
                "{i}: {seam:x} {inner:x}"
            );
        }
    }

    #[test]
    fn a_picture_is_stretched_over_its_place_and_a_crisp_one_stays_square() {
        let picture = |crisp| {
            let mut picture = Picture::new(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255]);
            picture.crisp = crisp;
            picture
        };
        let place = round(10.0, 10.0, 30.0, 20.0, 0.0);
        let show =
            |crisp| drawn(|p, all| p.rows().picture(all, place, &picture(crisp), WHOLE, 255));
        let at = |pixels: &Pixels, x: usize, y: usize| pixels.data[y * pixels.width + x];
        let crisp = show(true);
        assert_eq!((at(&crisp, 19, 12), at(&crisp, 20, 12)), (0xff_0000, 0xff));
        assert_eq!((at(&crisp, 9, 12), at(&crisp, 30, 12)), (0, 0));
        let soft = show(false);
        let middle = at(&soft, 20, 12);
        assert!((middle >> 16).abs_diff(middle & 255) < 30, "{middle:x}");
        assert_eq!(at(&soft, 10, 12), 0xff_0000);
    }

    #[test]
    fn a_picture_turned_to_the_right_has_its_left_on_top() {
        // Red beside blue, over green beside white.
        let bytes = [
            [255, 0, 0, 255],
            [0, 0, 255, 255],
            [0, 255, 0, 255],
            [255; 4],
        ];
        let mut picture = Picture::new(2, 2, bytes.concat());
        picture.crisp = true;
        let view = View {
            from: (0.0, 1.0),
            across: (0.0, -1.0),
            down: (1.0, 0.0),
        };
        let place = round(10.0, 10.0, 30.0, 20.0, 0.0);
        let p = drawn(|p, all| p.rows().picture(all, place, &picture, view, 255));
        let at = |x: usize, y: usize| p.data[y * p.width + x];
        assert_eq!((at(11, 11), at(29, 11)), (0xff00, 0xff_0000));
        assert_eq!((at(11, 19), at(29, 19)), (0xff_ffff, 0xff));
    }

    #[test]
    fn nothing_leaves_the_clip_and_the_edge_of_the_picture_is_safe() {
        let clip = Area::new(10, 10, 20, 20);
        let huge = round(-50., -50., 90., 90., 30.);
        let mask = Mask {
            width: 60,
            height: 60,
            cover: vec![255; 3600],
            own: None,
        };
        let p = drawn(|p, _| {
            p.rows().fill(clip, huge, WHITE);
            p.rows().edge(clip, huge, 200., WHITE);
            p.rows().line(clip, (-9., 15.), (99., 15.), 9., WHITE);
            p.rows()
                .path(clip, &[(-9., 15.), (99., 15.)], false, 9., WHITE);
            p.rows()
                .convex(clip, &[(-9., -9.), (99., -9.), (15., 99.)], WHITE);
            p.rows().mask(clip, (-10, -10), &mask, WHITE);
        });
        assert_eq!(ink(&p), 100.0);
        let everywhere = Area::new(-99, -99, 999, 999);
        let p = drawn(|p, _| {
            p.rows().fill(everywhere, huge, WHITE);
            p.rows().mask(everywhere, (30, 20), &mask, WHITE);
        });
        assert_eq!(ink(&p), 1200.0);
    }

    #[test]
    fn a_product_of_bytes_is_divided_as_it_should_be() {
        for v in 0..=255 * 255 {
            assert_eq!(by_255(v), (v + 127) / 255);
        }
        for alpha in 0..=255 {
            for old in 0..=255 {
                let new = (old * 7 + alpha) & 255;
                let mut pixel = old << 16 | (255 - old) << 8 | old;
                lay(&mut pixel, new << 16 | new << 8 | (255 - new), alpha);
                let mixed = |new, old| (new * alpha + old * (255 - alpha) + 127) / 255;
                let green = mixed(new, 255 - old);
                let want = mixed(new, old) << 16 | green << 8 | mixed(255 - new, old);
                assert_eq!(pixel, want, "{old} {new} {alpha}");
            }
        }
    }

    #[test]
    fn a_translucent_paint_mixes_with_what_is_under_it() {
        let p = drawn(|p, a| {
            p.rows()
                .fill(a, round(0., 0., 40., 30., 0.), [200, 100, 0, 255]);
            p.rows()
                .fill(a, round(0., 0., 40., 30., 0.), [0, 100, 200, 128]);
        });
        assert_eq!(p.data[0], pack([100, 100, 100, 0]));
    }

    #[test]
    fn a_picture_shown_smaller_counts_every_pixel_and_can_have_round_corners() {
        // One bright column in eight: nothing or too much without care.
        let row = (0..64).flat_map(|x| {
            [if x % 8 == 0 { 255 } else { 0 }; 3]
                .into_iter()
                .chain([255])
        });
        let row: Vec<u8> = row.collect();
        let mut picture = Picture::new(64, 64, row.repeat(64));
        picture.reduced = true;
        let pixels = drawn(|p, all| {
            let place = round(10.0, 10.0, 18.0, 18.0, 4.0);
            p.rows().picture(all, place, &picture, WHOLE, 255);
        });
        for x in 11..17 {
            let value = at(&pixels, x, 14) & 255;
            assert!((20..46).contains(&value), "{x}: {value}");
        }
        assert_eq!(at(&pixels, 10, 10), 0, "the corner is cut");
    }
}
