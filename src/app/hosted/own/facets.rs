//! A surface of many triangles with a colour at each corner, in pixels: what a
//! `Mesh` is prepared to once. Neighbours share an edge exactly, so none of
//! its pixels is drawn twice or left out, and its edges are not softened.
use super::raster::{blend, by_255, Area, Paint, Picture, Rows};
use std::sync::Arc;

/// How finely corners are placed within a pixel.
const FINE: f32 = 256.0;
/// Corners further away than this are brought nearer, to keep sums in range.
const FAR: f32 = 1_000_000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub at: (f32, f32),
    pub paint: Paint,
    /// Its place in the picture, in the picture's pixels.
    pub on: (f32, f32),
}

#[derive(Debug)]
pub struct Facets {
    pub corners: Vec<Corner>,
    pub triangles: Vec<[u32; 3]>,
    pub picture: Option<Arc<Picture>>,
    pub bounds: Area,
}

type Fixed = (i64, i64);
fn fixed((x, y): (f32, f32)) -> Fixed {
    let fine = |v: f32| (v.clamp(-FAR, FAR) * FINE).round() as i64;
    (fine(x), fine(y))
}
/// Twice the area to one side of the line from `a` to `b`, as far as `p`.
fn side(a: Fixed, b: Fixed, p: Fixed) -> i64 {
    (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
}
/// Whether the pixels right on an edge are this triangle's and not its
/// neighbour's, which goes along it the other way.
fn keeps(a: Fixed, b: Fixed) -> bool {
    a.1 > b.1 || a.1 == b.1 && a.0 < b.0
}

impl Facets {
    /// Whether both draw the same. One a page keeps is known at once; one it
    /// makes anew each frame is compared.
    pub fn same(a: &Arc<Self>, b: &Arc<Self>) -> bool {
        let worn = |facets: &Self| facets.picture.as_ref().map(Arc::as_ptr);
        let alike = || a.triangles == b.triangles && a.corners == b.corners;
        Arc::ptr_eq(a, b) || worn(a) == worn(b) && alike()
    }

    pub fn draw(&self, pixels: &mut Rows<'_>, clip: Area, strength: u8) {
        let clip = clip.and(self.bounds).and(pixels.area());
        if clip.is_empty() {
            return;
        }
        for triangle in &self.triangles {
            let corners = triangle.map(|i| self.corners[i as usize]);
            self.triangle(pixels, clip, corners, strength);
        }
    }

    fn triangle(&self, pixels: &mut Rows<'_>, clip: Area, corners: [Corner; 3], strength: u8) {
        let [mut a, b, mut c] = corners;
        let whole = side(fixed(a.at), fixed(b.at), fixed(c.at));
        if whole == 0 {
            return;
        }
        if whole < 0 {
            std::mem::swap(&mut a, &mut c);
        }
        let (pa, pb, pc) = (fixed(a.at), fixed(b.at), fixed(c.at));
        let whole = whole.abs();
        let pixel = |v: i64| i32::try_from(v.div_euclid(FINE as i64)).unwrap_or(0);
        let area = Area::new(
            pixel(pa.0.min(pb.0).min(pc.0)),
            pixel(pa.1.min(pb.1).min(pc.1)),
            pixel(pa.0.max(pb.0).max(pc.0)) + 1,
            pixel(pa.1.max(pb.1).max(pc.1)) + 1,
        )
        .and(clip);
        if area.is_empty() {
            return;
        }
        let flat = a.paint == b.paint && b.paint == c.paint;
        let worn = self.picture.as_deref().map(|picture| {
            let ((ax, ay), (bx, by), (cx, cy)) = (a.on, b.on, c.on);
            let there = ((bx - ax) * (cy - ay) - (by - ay) * (cx - ax)).abs();
            // How many of its pixels go in one, along a side.
            let by = (there * FINE * FINE / whole as f32).sqrt();
            let (picture, size) = picture.shrunk(by);
            (picture, size, picture.crisp && by <= 1.0)
        });
        let middle = |v: i32| i64::from(v) * FINE as i64 + FINE as i64 / 2;
        let corner = (middle(area.left), middle(area.top));
        let whole = whole as f32;
        let mut edges = [(pb, pc), (pc, pa), (pa, pb)].map(|(a, b)| Edge::new(a, b, corner));
        for y in area.top..area.bottom {
            // The part of the row that is within all three edges.
            let (mut from, mut to) = (0, i64::from(area.right - area.left));
            for edge in &edges {
                (from, to) = edge.keep(from, to);
            }
            let mut inside = edges.each_ref().map(|edge| edge.start + edge.along * from);
            let along = edges.each_ref().map(|edge| edge.along);
            edges.iter_mut().for_each(Edge::down);
            if from >= to {
                continue;
            }
            let row = pixels.row(y, area.left + from as i32, area.left + to as i32);
            if flat && worn.is_none() {
                for pixel in row {
                    blend(pixel, a.paint, u32::from(strength));
                }
                continue;
            }
            for pixel in row {
                let share = inside.map(|w| w as f32 / whole);
                for (inside, along) in inside.iter_mut().zip(along) {
                    *inside += along;
                }
                let mix = |a: f32, b: f32, c: f32| share[0] * a + share[1] * b + share[2] * c;
                let own = worn.map(|(picture, size, squares)| {
                    let u = mix(a.on.0, b.on.0, c.on.0) * size;
                    let v = mix(a.on.1, b.on.1, c.on.1) * size;
                    picture.at(u, v, squares)
                });
                // Most of a mask is clear.
                if own.is_some_and(|own| own[3] == 0) {
                    continue;
                }
                let mut paint = if flat {
                    a.paint
                } else {
                    // A corner nothing shows at lends the others none of its
                    // colour.
                    let strong = |c: &Corner| f32::from(c.paint[3]);
                    let whole = mix(strong(&a), strong(&b), strong(&c));
                    let part = |c: &Corner, i: usize| f32::from(c.paint[i]) * strong(c);
                    [0, 1, 2, 3].map(|i| match i {
                        3 => whole.round() as u8,
                        i => {
                            let mixed = mix(part(&a, i), part(&b, i), part(&c, i));
                            (mixed / whole.max(f32::EPSILON)).round() as u8
                        }
                    })
                };
                if let Some(own) = own {
                    for (tint, own) in paint.iter_mut().zip(own) {
                        *tint = by_255(u32::from(*tint) * u32::from(own)) as u8;
                    }
                }
                blend(pixel, paint, u32::from(strength));
            }
        }
    }
}

/// An edge as the rows go down it: from which pixel of a row on, or up to which,
/// that row is on the triangle's side. It takes one division for all of them.
struct Edge {
    /// How far the first pixel of the row is on that side.
    start: i64,
    /// What that grows by for a pixel to the right, and for a row.
    along: i64,
    step: i64,
    /// `n / |along|` and what is left of it, where the edge is `n` away.
    turns: i64,
    rest: i64,
    turns_step: i64,
    rest_step: i64,
    keeps: bool,
}
impl Edge {
    /// The side the edge from `a` to `b` has the triangle on, with rows that
    /// begin at `corner`.
    fn new(a: Fixed, b: Fixed, corner: Fixed) -> Self {
        let one = FINE as i64;
        let start = side(a, b, corner);
        let along = -(b.1 - a.1) * one;
        let step = (b.0 - a.0) * one;
        let keeps = keeps(a, b);
        let least = i64::from(!keeps);
        // To the right it gets nearer the edge or farther from it.
        let (away, away_step) = if along > 0 {
            (least - start + along - 1, -step)
        } else {
            (start - least, step)
        };
        let by = along.abs().max(1);
        Self {
            start,
            along,
            step,
            turns: away.div_euclid(by),
            rest: away.rem_euclid(by),
            turns_step: away_step.div_euclid(by),
            rest_step: away_step.rem_euclid(by),
            keeps,
        }
    }
    /// What it leaves of the pixels `from` up to `to` of the row.
    fn keep(&self, from: i64, to: i64) -> (i64, i64) {
        match self.along {
            0 if self.start < i64::from(!self.keeps) => (from, from),
            0 => (from, to),
            1.. => (from.max(self.turns), to),
            _ => (from, to.min(self.turns + 1)),
        }
    }
    /// Goes on to the next row.
    fn down(&mut self) {
        self.start += self.step;
        self.turns += self.turns_step;
        self.rest += self.rest_step;
        let by = self.along.abs().max(1);
        if self.rest >= by {
            self.rest -= by;
            self.turns += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::raster::around;
    use super::super::raster::Pixels;
    use super::*;

    fn drawn(corners: Vec<Corner>, triangles: Vec<[u32; 3]>, worn: Option<Picture>) -> Pixels {
        let points: Vec<_> = corners.iter().map(|c| c.at).collect();
        let mut pixels = Pixels::new(40, 40);
        let facets = Facets {
            corners,
            triangles,
            picture: worn.map(Arc::new),
            bounds: around(&points, 1.0),
        };
        let all = pixels.area();
        facets.draw(&mut pixels.rows(), all, 255);
        pixels
    }
    fn corner(x: f32, y: f32, paint: Paint) -> Corner {
        Corner {
            at: (x, y),
            paint,
            on: (x - 5.0, y - 5.0),
        }
    }

    #[test]
    fn triangles_round_a_corner_cover_every_pixel_once() {
        let half = [255, 255, 255, 128];
        // A fan round a point that lies on no pixel's middle, in both turns.
        let corners = [
            (5.0, 5.0),
            (35.0, 5.0),
            (35.0, 35.0),
            (5.0, 35.0),
            (17.3, 21.9),
        ];
        let corners = corners.map(|(x, y)| corner(x, y, half)).to_vec();
        let fan = vec![[0, 1, 4], [4, 2, 1], [2, 3, 4], [0, 4, 3]];
        let pixels = drawn(corners, fan, None);
        for y in 0..40 {
            for x in 0..40 {
                let inside = (5..35).contains(&x) && (5..35).contains(&y);
                let value = pixels.data[y * 40 + x] & 255;
                assert_eq!(value, if inside { 128 } else { 0 }, "{x} {y}");
            }
        }
    }

    #[test]
    fn colours_run_from_corner_to_corner_and_a_picture_lies_on_it() {
        let (red, blue) = ([255, 0, 0, 255], [0, 0, 255, 255]);
        let corners = vec![
            corner(5.0, 5.0, red),
            corner(35.0, 5.0, blue),
            corner(5.0, 35.0, red),
        ];
        let pixels = drawn(corners.clone(), vec![[0, 1, 2]], None);
        let at = |x: usize| pixels.data[6 * 40 + x];
        assert!(at(6) >> 16 > 230 && at(30) & 255 > 200, "{:x}", at(30));
        let dots = (0..900).flat_map(|i| {
            [if i % 30 < 15 { 255 } else { 0 }; 3]
                .into_iter()
                .chain([255])
        });
        let worn = Picture::new(30, 30, dots.collect());
        let pixels = drawn(corners, vec![[0, 1, 2]], Some(worn));
        assert!(pixels.data[6 * 40 + 8] >> 16 > 200);
        assert_eq!(pixels.data[6 * 40 + 28], 0);
    }
}
