//! What one frame draws, in order. Keeping the list rather than drawing at
//! once lets a frame be compared with the one before it, so only the pixels
//! that changed are drawn again, and lets tests read what was drawn.
use super::facets::Facets;
use super::raster::{around, Area, Mask, Paint, Picture, Pixels, Round, Rows, View};
use std::sync::{Arc, Mutex, PoisonError};

/// Shapes in physical pixels.
#[derive(Clone, Debug)]
pub enum Shape {
    Fill(Round),
    Edge(Round, f32),
    Line((f32, f32), (f32, f32), f32),
    Path(Vec<(f32, f32)>, bool, f32),
    Convex(Vec<(f32, f32)>),
    Triangles(Vec<[(f32, f32); 3]>),
    /// A picture, its place, and what of it is shown there.
    Picture(Arc<Picture>, Round, View),
    /// What the app drew on the graphics device, by its name, and its place.
    /// It is fetched, and a picture, before anything is drawn.
    #[cfg(feature = "wgpu")]
    Scene(u64, Round),
    /// Triangles with a colour at each corner, or wearing a picture.
    Facets(Arc<Facets>),
    /// A mask and its top left corner. The words are for a bench.
    Text(
        Arc<Mask>,
        (i32, i32),
        #[cfg_attr(
            not(any(test, feature = "accesskit")),
            allow(dead_code, reason = "read by a bench")
        )]
        Arc<str>,
    ),
}
impl PartialEq for Shape {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Fill(a), Self::Fill(b)) => a == b,
            (Self::Edge(a, v), Self::Edge(b, w)) => a == b && v == w,
            (Self::Line(a, b, v), Self::Line(c, d, w)) => a == c && b == d && v == w,
            (Self::Path(a, c, v), Self::Path(b, d, w)) => a == b && c == d && v == w,
            (Self::Convex(a), Self::Convex(b)) => a == b,
            (Self::Triangles(a), Self::Triangles(b)) => a == b,
            (Self::Picture(a, p, c), Self::Picture(b, q, d)) => {
                Arc::ptr_eq(a, b) && p == q && c == d
            }
            #[cfg(feature = "wgpu")]
            (Self::Scene(a, p), Self::Scene(b, q)) => a == b && p == q,
            (Self::Facets(a), Self::Facets(b)) => Facets::same(a, b),
            // Masks are cached, so the same text is the same mask.
            (Self::Text(a, p, _), Self::Text(b, q, _)) => Arc::ptr_eq(a, b) && p == q,
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// Higher layers are drawn over lower ones, whichever came first.
    pub layer: u8,
    pub clip: Area,
    pub paint: Paint,
    pub shape: Shape,
}
impl Item {
    pub fn bounds(&self) -> Area {
        let shape = match &self.shape {
            Shape::Fill(round) | Shape::Edge(round, _) => round.bounds(),
            Shape::Line(a, b, width) => around(&[*a, *b], width / 2.0 + 1.0),
            Shape::Path(points, _, width) => around(points, width / 2.0 + 1.0),
            Shape::Convex(points) => around(points, 1.0),
            Shape::Triangles(corners) => around(corners.as_flattened(), 1.0),
            Shape::Picture(_, place, _) => place.bounds(),
            #[cfg(feature = "wgpu")]
            Shape::Scene(_, place) => place.bounds(),
            Shape::Facets(facets) => facets.bounds,
            Shape::Text(mask, (x, y), _) => mask.area(*x, *y),
        };
        shape.and(self.clip)
    }
    fn draw(&self, pixels: &mut Rows<'_>, area: Area) {
        let (clip, paint) = (self.clip.and(area), self.paint);
        match &self.shape {
            Shape::Fill(round) => pixels.fill(clip, *round, paint),
            Shape::Edge(round, width) => pixels.edge(clip, *round, *width, paint),
            Shape::Line(a, b, width) => pixels.line(clip, *a, *b, *width, paint),
            Shape::Path(points, closed, width) => {
                pixels.path(clip, points, *closed, *width, paint);
            }
            Shape::Convex(points) => pixels.convex(clip, points, paint),
            Shape::Triangles(corners) => pixels.triangles(clip, corners, paint),
            Shape::Picture(picture, place, view) => {
                pixels.picture(clip, *place, picture, *view, paint[3]);
            }
            #[cfg(feature = "wgpu")]
            Shape::Scene(..) => {}
            Shape::Facets(facets) => facets.draw(pixels, clip, paint[3]),
            Shape::Text(mask, at, _) => pixels.mask(clip, *at, mask, paint),
        }
    }
}

/// The pixels from which on it pays to draw on several cores.
const MANY: i64 = 150_000;
/// The rows one core draws before it takes the next ones. A page is not
/// equally full everywhere, so they are far fewer than its share.
const HIGH: usize = 32;
/// The most cores a page is drawn on; the memory they share is no faster.
const CORES: usize = 8;

/// Draws the parts of `items` inside `areas`. Where two areas overlap it is
/// drawn twice, which shows only if nothing opaque lies under it all.
pub fn draw(items: &[Item], pixels: &mut Pixels, areas: &[Area]) {
    // Some items have many points to look at, and each area asks again.
    let bounds: Vec<Area> = items.iter().map(Item::bounds).collect();
    let part = |rows: &mut Rows<'_>| {
        let own = rows.area();
        for area in areas.iter().map(|area| area.and(own)) {
            if area.is_empty() {
                continue;
            }
            for (item, bounds) in items.iter().zip(&bounds) {
                if !bounds.and(area).is_empty() {
                    item.draw(rows, area);
                }
            }
        }
    };
    let many = areas.iter().map(|area| area.size()).sum::<i64>() >= MANY;
    let cores = if many { cores() } else { 1 };
    if cores == 1 {
        return part(&mut pixels.rows());
    }
    let parts = Mutex::new(pixels.parts(HIGH));
    let work = || loop {
        let next = parts.lock().unwrap_or_else(PoisonError::into_inner).next();
        let Some(mut rows) = next else { return };
        part(&mut rows);
    };
    std::thread::scope(|threads| {
        for _ in 1..cores {
            // Without another one, this one draws it all.
            let _ = std::thread::Builder::new().spawn_scoped(threads, work);
        }
        work();
    });
}
fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, |cores| cores.get().min(CORES))
}

/// How far the two lists are searched for where they are the same again.
const AHEAD: usize = 24;

/// The areas that look different once `new` replaces `old`; none when nothing
/// does. What both lists have in the same order is left out.
pub fn changed(old: &[Item], new: &[Item]) -> Vec<Area> {
    let start = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let (old, new) = (&old[start..], &new[start..]);
    let ends = old.iter().rev().zip(new.iter().rev());
    let end = ends.take_while(|(a, b)| a == b).count();
    let (mut old, mut new) = (&old[..old.len() - end], &new[..new.len() - end]);
    let mut areas = Areas::default();
    while !old.is_empty() || !new.is_empty() {
        let (gone, come) = apart(old, new);
        for item in old[..gone].iter().chain(&new[..come]) {
            areas.add(item.bounds());
        }
        (old, new) = (&old[gone..], &new[come..]);
        let same = old.iter().zip(new).take_while(|(a, b)| a == b).count();
        (old, new) = (&old[same..], &new[same..]);
    }
    areas.0
}

/// How many items of each list to pass until both go on with the same one:
/// the fewest found, or one of each if that is not near.
fn apart(old: &[Item], new: &[Item]) -> (usize, usize) {
    for all in 1..=AHEAD {
        for gone in 0..=all {
            let come = all - gone;
            let after = (old.get(gone..), new.get(come..));
            let (Some(after_old), Some(after_new)) = after else {
                continue;
            };
            let same = match (after_old.first(), after_new.first()) {
                (Some(a), Some(b)) => a == b,
                (None, None) => true,
                _ => false,
            };
            if same {
                return (gone, come);
            }
        }
    }
    (old.len().min(1), new.len().min(1))
}

/// A few areas that together hold all that were added.
#[derive(Default)]
struct Areas(Vec<Area>);
impl Areas {
    /// The most there are; every one goes through the whole list.
    const MOST: usize = 8;
    /// The pixels that may be drawn needlessly to save an area.
    const SPARE: i64 = 4096;

    fn add(&mut self, mut area: Area) {
        if area.is_empty() {
            return;
        }
        // Two that are near each other become one, which may be near a third.
        let near = |a: Area, b: Area| wasted(a, b) <= Self::SPARE;
        while let Some(i) = self.0.iter().position(|&own| near(own, area)) {
            area = area.around(self.0.swap_remove(i));
        }
        self.0.push(area);
        if self.0.len() > Self::MOST {
            self.join_nearest();
        }
    }
    fn join_nearest(&mut self) {
        let pairs = (1..self.0.len()).flat_map(|j| (0..j).map(move |i| (i, j)));
        let nearest = pairs.min_by_key(|&(i, j)| wasted(self.0[i], self.0[j]));
        if let Some((i, j)) = nearest {
            let joined = self.0[i].around(self.0.swap_remove(j));
            self.0.swap_remove(i);
            // It may lie over others by now.
            self.add(joined);
        }
    }
}
/// The pixels one area around both has more than the two of them.
fn wasted(a: Area, b: Area) -> i64 {
    a.around(b).size() - a.size() - b.size()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(left: f32, paint: Paint) -> Item {
        Item {
            layer: 0,
            clip: Area::new(0, 0, 60, 40),
            paint,
            shape: Shape::Fill(Round {
                left,
                top: 5.0,
                right: left + 10.0,
                bottom: 15.0,
                radius: 3.0,
            }),
        }
    }

    #[test]
    fn redrawing_only_what_changed_gives_the_same_picture() {
        let ground = |paint| Item {
            shape: Shape::Fill(Round {
                left: 0.0,
                top: 0.0,
                right: 60.0,
                bottom: 40.0,
                radius: 0.0,
            }),
            ..square(0.0, paint)
        };
        let veil = square(18.0, [0, 0, 255, 90]);
        let base = ground([9, 9, 9, 255]);
        let old = [base.clone(), square(10.0, [255, 0, 0, 255]), veil.clone()];
        let new = [
            base,
            square(14.0, [255, 0, 0, 255]),
            square(30.0, [0, 255, 0, 255]),
            veil,
        ];
        let areas = changed(&old, &new);
        let area = areas.iter().fold(Area::default(), |all, a| all.around(*a));
        assert!(area.left >= 9 && area.right <= 41 && area.bottom <= 16);
        let mut patched = Pixels::new(60, 40);
        let all = patched.area();
        draw(&old, &mut patched, &[all]);
        draw(&new, &mut patched, &areas);
        let mut fresh = Pixels::new(60, 40);
        draw(&new, &mut fresh, &[all]);
        assert!(patched.data == fresh.data);
    }

    #[test]
    fn the_same_list_changes_nothing() {
        let list = [square(1.0, [1; 4]), square(20.0, [2; 4])];
        assert!(changed(&list, &list.clone()).is_empty());
        assert!(!changed(&list, &list[..1]).is_empty());
        assert!(!changed(&[], &list).is_empty());
    }

    /// Lists that differ in many ways, over a ground as a page has.
    #[test]
    fn whatever_changes_the_patched_picture_is_the_fresh_one() {
        let mut seed = 5_u32;
        let mut next = |most: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 9) % most
        };
        let whole = Area::new(0, 0, 600, 400);
        let mut some = |ground: bool| {
            let (width, height) = if ground {
                (600, 400)
            } else {
                (next(90), next(60))
            };
            let (left, top) = if ground {
                (0, 0)
            } else {
                (next(560), next(380))
            };
            Item {
                layer: 0,
                clip: whole,
                paint: [
                    next(256),
                    next(256),
                    next(256),
                    if ground { 255 } else { next(256) },
                ]
                .map(|v| v as u8),
                shape: Shape::Fill(Round {
                    left: left as f32,
                    top: top as f32,
                    right: (left + width + 1) as f32,
                    bottom: (top + height + 1) as f32,
                    radius: 0.0,
                }),
            }
        };
        let mut old = vec![some(true)];
        old.extend((0..60).map(|_| some(false)));
        let mut patched = Pixels::new(600, 400);
        draw(&old, &mut patched, &[whole]);
        let mut seed = 77_usize;
        for step in 0..200 {
            let mut new = old.clone();
            for _ in 0..1 + step % 7 {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                let at = 1 + (seed >> 8) % (new.len() - 1);
                match (seed >> 24) % 4 {
                    0 if new.len() > 20 => _ = new.remove(at),
                    1 => new.insert(at, some(false)),
                    2 => new.swap(1, at),
                    _ => new[at] = some(false),
                }
            }
            let areas = changed(&old, &new);
            assert!(areas.len() <= Areas::MOST);
            draw(&new, &mut patched, &areas);
            let mut fresh = Pixels::new(600, 400);
            draw(&new, &mut fresh, &[whole]);
            assert!(patched.data == fresh.data, "step {step}");
            old = new;
        }
    }

    #[test]
    fn a_page_drawn_on_several_cores_is_the_page_drawn_on_one() {
        let round = |left, top, right, bottom, radius| Round {
            left,
            top,
            right,
            bottom,
            radius,
        };
        let photo = |width: usize, height: usize, least: u8| {
            let pixels = (0..width * height * 4).map(|i| {
                let value = (i * 31 % 251) as u8;
                value.max(if i % 4 == 3 { least } else { 0 })
            });
            Arc::new(Picture::new(width, height, pixels.collect()))
        };
        let part = View::part;
        let all = part([0.0, 0.0, 1.0, 1.0]);
        let turned = View {
            from: (0.0, 1.0),
            across: (0.0, -1.0),
            down: (1.0, 0.0),
        };
        let corner = |x, y, on| super::super::facets::Corner {
            at: (x, y),
            paint: [200, y as u8, 90, 255],
            on: (on, on),
        };
        let facets = |picture| {
            Shape::Facets(Arc::new(Facets {
                corners: vec![
                    corner(300.0, 20.0, 1.0),
                    corner(590.0, 180.0, 40.0),
                    corner(310.0, 390.0, 9.0),
                ],
                triangles: vec![[0, 1, 2]],
                picture,
                bounds: Area::new(299, 19, 591, 391),
            }))
        };
        let words = Mask {
            width: 90,
            height: 70,
            cover: (0..90 * 70).map(|i| (i % 256) as u8).collect(),
            own: None,
        };
        let zigzag: Vec<_> = (0..40)
            .map(|i| (15.0 * i as f32, if i % 2 == 0 { 30.5 } else { 370.0 }))
            .collect();
        let shapes = vec![
            Shape::Fill(round(0.0, 0.0, 600.0, 400.0, 0.0)),
            Shape::Fill(round(10.3, 12.7, 580.2, 390.1, 60.0)),
            Shape::Picture(
                photo(300, 200, 255),
                round(20.0, 30.0, 320.0, 230.0, 0.0),
                all,
            ),
            Shape::Picture(photo(97, 61, 0), round(200.0, 9.0, 590.0, 399.0, 50.0), all),
            Shape::Picture(
                photo(97, 61, 255),
                round(9.0, 90.0, 390.0, 399.0, 0.0),
                turned,
            ),
            Shape::Picture(
                photo(400, 300, 255),
                round(150.0, 60.0, 350.0, 210.0, 0.0),
                part([0.25, 0.25, 0.75, 0.75]),
            ),
            Shape::Edge(round(5.5, 6.5, 595.0, 395.0, 40.0), 3.0),
            Shape::Line((3.0, 390.0), (597.0, 8.0), 5.5),
            Shape::Path(zigzag, true, 2.5),
            Shape::Convex(vec![
                (300.0, 5.0),
                (420.0, 200.0),
                (280.0, 398.0),
                (100.0, 150.0),
            ]),
            Shape::Triangles(vec![
                [(50.0, 40.0), (550.0, 100.0), (60.0, 380.0)],
                [(550.0, 100.0), (60.0, 380.0), (540.0, 370.0)],
            ]),
            facets(None),
            facets(Some(photo(64, 64, 100))),
            Shape::Text(Arc::new(words), (111, 77), "".into()),
        ];
        let whole = Area::new(0, 0, 600, 400);
        assert!(whole.size() >= MANY);
        let items = shapes.into_iter().zip(0_u8..).map(|(shape, i)| Item {
            layer: 0,
            clip: whole,
            paint: [i * 17, 255 - i * 9, i * 5, if i == 0 { 255 } else { 180 }],
            shape,
        });
        let items: Vec<Item> = items.collect();
        for count in 1..=items.len() {
            let page = &items[..count];
            let (mut one, mut several) = (Pixels::new(600, 400), Pixels::new(600, 400));
            for item in page {
                item.draw(&mut one.rows(), whole);
            }
            draw(page, &mut several, &[whole]);
            let shape = &page[count - 1].shape;
            assert!(one.data == several.data, "item {count}: {shape:?}");
        }
    }

    #[test]
    fn two_small_things_far_apart_are_two_small_areas() {
        let at = |x, y, paint| Item {
            clip: Area::new(0, 0, 1600, 1000),
            shape: Shape::Fill(Round {
                left: x,
                top: y,
                right: x + 10.0,
                bottom: y + 10.0,
                radius: 0.0,
            }),
            ..square(0.0, paint)
        };
        let middle = at(700.0, 500.0, [4; 4]);
        let old = [
            at(5.0, 5.0, [1; 4]),
            middle.clone(),
            at(1500.0, 900.0, [2; 4]),
        ];
        let new = [
            at(9.0, 5.0, [1; 4]),
            middle.clone(),
            at(1500.0, 900.0, [3; 4]),
        ];
        let areas = changed(&old, &new);
        assert_eq!(areas.len(), 2);
        assert!(areas.iter().map(|area| area.size()).sum::<i64>() < 400);
        // One more in front of the rest changes nothing of it.
        let more = [
            at(300.0, 5.0, [1; 4]),
            old[0].clone(),
            middle,
            old[2].clone(),
        ];
        assert_eq!(changed(&old, &more).len(), 1);
        // Marks all over are a few areas, whatever they are.
        let marks = |paint| -> Vec<Item> {
            let place = |i: u32| ((i * 397 % 1500) as f32, (i * 211 % 900) as f32);
            (0..40).map(|i| at(place(i).0, place(i).1, paint)).collect()
        };
        assert!(changed(&marks([1; 4]), &marks([2; 4])).len() <= Areas::MOST);
    }
}
