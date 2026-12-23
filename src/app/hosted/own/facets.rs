//! A surface of many triangles with a colour at each corner, in pixels: what a
//! `Mesh` is prepared to once. Neighbours share an edge exactly, so none of
//! its pixels is drawn twice or left out, and its edges are not softened.
use super::raster::{blend, Area, Paint, Picture, Pixels};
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
        let bare = |facets: &Self| facets.picture.is_none();
        let alike = || a.triangles == b.triangles && a.corners == b.corners;
        Arc::ptr_eq(a, b) || bare(a) && bare(b) && alike()
    }

    pub fn draw(&self, pixels: &mut Pixels, clip: Area, strength: u8) {
        let clip = clip.and(self.bounds).and(pixels.area());
        if clip.is_empty() {
            return;
        }
        for triangle in &self.triangles {
            let corners = triangle.map(|i| self.corners[i as usize]);
            self.triangle(pixels, clip, corners, strength);
        }
    }

    fn triangle(&self, pixels: &mut Pixels, clip: Area, corners: [Corner; 3], strength: u8) {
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
        let least = [(pb, pc), (pc, pa), (pa, pb)].map(|(a, b)| i64::from(!keeps(a, b)));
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
        for y in area.top..area.bottom {
            let row = pixels.row(y, area.left, area.right);
            for (x, pixel) in (area.left..).zip(row) {
                let p = (middle(x), middle(y));
                let (wa, wb, wc) = (side(pb, pc, p), side(pc, pa, p), side(pa, pb, p));
                if wa < least[0] || wb < least[1] || wc < least[2] {
                    continue;
                }
                let share = [wa, wb, wc].map(|w| w as f32 / whole as f32);
                let mix = |f: &dyn Fn(&Corner) -> f32| {
                    share[0] * f(&a) + share[1] * f(&b) + share[2] * f(&c)
                };
                let mut paint = if flat {
                    a.paint
                } else {
                    // A corner nothing shows at lends the others none of its
                    // colour.
                    let strong = |c: &Corner| f32::from(c.paint[3]);
                    let whole = mix(&strong);
                    let part = |i: usize| mix(&|c| f32::from(c.paint[i]) * strong(c));
                    [0, 1, 2, 3].map(|i| match i {
                        3 => whole.round() as u8,
                        i => (part(i) / whole.max(f32::EPSILON)).round() as u8,
                    })
                };
                if let Some((picture, size, squares)) = worn {
                    let (u, v) = (mix(&|c| c.on.0) * size, mix(&|c| c.on.1) * size);
                    let own = picture.at(u, v, squares);
                    for (tint, own) in paint.iter_mut().zip(own) {
                        *tint = ((u16::from(*tint) * u16::from(own) + 127) / 255) as u8;
                    }
                }
                blend(pixel, paint, u32::from(strength));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::raster::around;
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
        facets.draw(&mut pixels, all, 255);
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
