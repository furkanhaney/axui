//! An image's own pixels, and the colour anywhere between them.
//!
//! What is opaque is mixed with whole numbers alone: that is nearly all of a
//! photograph and of a mask, and some machines have no fast fractions.
use super::raster::{Paint, View};
use std::sync::OnceLock;

/// An image, four bytes a pixel.
#[derive(Debug, Default)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
    /// Its pixels show as squares, not blended into each other.
    pub crisp: bool,
    /// It is shown much smaller than it is, so smaller copies are made of it
    /// for every pixel of it to count.
    pub reduced: bool,
    half: OnceLock<Option<Box<Picture>>>,
}

/// One, as parts of a pixel are counted.
const ONE: u64 = 1 << 24;
/// A mix this near to the middle of two colours is worked out in fractions,
/// so that it is rounded the same way everywhere.
const NEAR: u64 = 1 << 13;
/// Both halves of a number that holds two of them.
const TWICE: u64 = 1 << 32 | 1;
/// All a pixel that hides what is under it has at least.
const OPAQUE: u32 = 0xff00_0000;

/// A place between two pixels of a row, or of a column.
#[derive(Clone, Copy)]
struct Between {
    /// Where the two are in the picture.
    near: [usize; 2],
    /// How far it is on the way to the second one.
    share: f32,
    /// The same, in parts of [`ONE`].
    fine: u32,
}
impl Between {
    /// The place `at`, among `count` pixels that are `apart` in the picture.
    #[inline(always)]
    fn new(at: f32, count: usize, apart: usize) -> Self {
        let (before, share) = split(at - 0.5);
        let near = |i: i32| (i.max(0) as usize).min(count - 1) * apart;
        Self {
            near: [near(before), near(before.saturating_add(1))],
            share,
            fine: (share * ONE as f32) as i32 as u32,
        }
    }
    /// The pixel `at` is in.
    fn square(at: f32, count: usize, apart: usize) -> Self {
        let own = (split(at).0.max(0) as usize).min(count - 1) * apart;
        Self {
            near: [own; 2],
            share: 0.0,
            fine: 0,
        }
    }
}

/// The whole number at or below `v`, and the rest. As `floor`, which is a call
/// into a library for every pixel.
#[inline(always)]
fn split(v: f32) -> (i32, f32) {
    let toward_zero = v as i32;
    let whole = toward_zero.saturating_sub(i32::from(toward_zero as f32 > v));
    (whole, v - whole as f32)
}

/// Four pixels mixed, if all are opaque or all are the same. `right` and `down`
/// are the shares of the second column and the second row, in parts of [`ONE`].
#[inline(always)]
fn mix([a, b, c, d]: [u32; 4], right: u32, down: u32) -> Option<u32> {
    if a == b && c == d && a == c {
        return Some(a);
    }
    if a & b & c & d < OPAQUE {
        return None;
    }
    let (right, down) = (u64::from(right), u64::from(down));
    let both = right * down / ONE;
    // From the first pixel to each of the others, as far as their share goes.
    // What is below 0 on the way wraps, and is right again in the sum.
    let sum = |[a, b, c, d]: [u64; 4]| {
        let slope = |to: u64, share: u64| to.wrapping_sub(a).wrapping_mul(share);
        let bend = a.wrapping_add(d).wrapping_sub(b).wrapping_sub(c);
        (a * ONE)
            .wrapping_add(slope(b, right))
            .wrapping_add(slope(c, down))
            .wrapping_add(bend.wrapping_mul(both))
    };
    let near = [a, b, c, d].map(u64::from);
    // Red and blue lie far enough apart in one number to be mixed at once.
    let pair = sum(near.map(|own| own & 0xff | (own & 0xff_0000) << 16));
    let green = sum(near.map(|own| own >> 8 & 0xff));
    let low = (ONE / 2 - NEAR) * TWICE;
    let high = (ONE / 2 + NEAR) * TWICE;
    let (pair, over) = (pair + low, pair + high);
    let (green, above) = (green + low, green + high);
    const TOP: u64 = 0xff00_0000 * TWICE;
    if (pair ^ over | green ^ above) & TOP != 0 {
        return None;
    }
    let (red, green, blue) = (pair >> 24 & 0xff, green >> 24 & 0xff, pair >> 56);
    Some((red | green << 8 | blue << 16) as u32 | OPAQUE)
}

/// Four pixels mixed, whatever they are.
#[cold]
fn mix_any(near: [u32; 4], right: f32, down: f32) -> u32 {
    let shares = [
        (1.0 - right) * (1.0 - down),
        right * (1.0 - down),
        (1.0 - right) * down,
        right * down,
    ];
    // A clear pixel's colour must not show at the edge of a solid one.
    let mut sum = [0.0; 4];
    for (pixel, share) in near.into_iter().zip(shares) {
        let [r, g, b, a] = pixel.to_le_bytes().map(f32::from);
        for (sum, part) in sum.iter_mut().zip([r * a, g * a, b * a, a]) {
            *sum += part * share;
        }
    }
    let [r, g, b, a] = sum;
    let whole = a.max(0.001);
    let mixed = [r / whole, g / whole, b / whole, a].map(|v| v.round() as u8);
    u32::from_le_bytes(mixed)
}

impl Picture {
    pub fn new(width: usize, height: usize, pixels: Vec<u8>) -> Self {
        Self {
            width,
            height,
            pixels,
            ..Self::default()
        }
    }
    /// The copy to show when `by` of its pixels go in one, and how large it is
    /// beside this one.
    pub fn shrunk(&self, by: f32) -> (&Self, f32) {
        let (mut at, mut size) = (self, 1.0);
        while self.reduced && by * size > 1.5 {
            let Some(half) = at.half.get_or_init(|| at.halved()) else {
                break;
            };
            (at, size) = (half, size / 2.0);
        }
        (at, size)
    }
    fn halved(&self) -> Option<Box<Self>> {
        if self.width < 2 || self.height < 2 {
            return None;
        }
        let (width, height) = (self.width.div_ceil(2), self.height.div_ceil(2));
        let corners = (0..height).flat_map(|y| (0..width).map(move |x| (2 * x, 2 * y)));
        // The middle of four pixels is as much of each of them.
        let pixels = corners.flat_map(|(x, y)| self.at(x as f32 + 1.0, y as f32 + 1.0, false));
        Some(Box::new(Self {
            reduced: true,
            ..Self::new(width, height, pixels.collect())
        }))
    }

    /// The pixels as numbers: red lowest, then green, blue and opacity.
    fn whole(&self) -> &[[u8; 4]] {
        self.pixels.as_chunks().0
    }
    /// The colour at a point, in the picture's own pixels.
    #[inline]
    pub fn at(&self, x: f32, y: f32, squares: bool) -> Paint {
        if squares {
            let across = Between::square(x, self.width, 1);
            let down = Between::square(y, self.height, self.width);
            return self.whole()[across.near[0] + down.near[0]];
        }
        let across = Between::new(x, self.width, 1);
        let down = Between::new(y, self.height, self.width);
        mixed(self.whole(), across, down).to_le_bytes()
    }
}

#[inline(always)]
fn mixed(pixels: &[[u8; 4]], across: Between, down: Between) -> u32 {
    let own = |i: usize, j: usize| u32::from_le_bytes(pixels[across.near[i] + down.near[j]]);
    let near = [own(0, 0), own(1, 0), own(0, 1), own(1, 1)];
    mix(near, across.fine, down.fine).unwrap_or_else(|| mix_any(near, across.share, down.share))
}

/// A picture as it lies in its place, ready to be read row by row.
pub struct Spread<'a> {
    pixels: &'a [[u8; 4]],
    /// For each pixel of a row, where that is along the picture.
    along: Vec<Between>,
    /// The same for each row, from the first.
    rows: Vec<Between>,
    squares: bool,
    /// Each pixel of a row is one of the picture's, and they lie side by side.
    own_size: bool,
}
impl<'a> Spread<'a> {
    /// `view` of `picture` over a place `size` large, of which only `columns`
    /// and `rows` are wanted, counted from the place's own corner.
    pub fn new(
        picture: &'a Picture,
        view: View,
        size: (f32, f32),
        columns: std::ops::Range<i32>,
        rows: std::ops::Range<i32>,
    ) -> Self {
        // A step to the right and one down, in the picture's own pixels.
        let own = |(x, y): (f32, f32), over: f32| {
            let (width, height) = (picture.width as f32, picture.height as f32);
            (x * width / over, y * height / over)
        };
        let (across, down) = (own(view.across, size.0), own(view.down, size.1));
        let from = own(view.from, 1.0);
        // One of the two is 0: a picture lies along its place or across it.
        let step = |(x, y): (f32, f32)| x.abs().max(y.abs());
        let (picture, half) = picture.shrunk(step(across).max(step(down)));
        let [across, down, from] = [across, down, from].map(|(x, y)| (x * half, y * half));
        let squares = picture.crisp && step(across) <= 1.0 && step(down) <= 1.0;
        let place = if squares {
            Between::square
        } else {
            Between::new
        };
        let over = |from: f32, step: f32, at: std::ops::Range<i32>, count, apart| {
            let at = at.map(|i| from + (i as f32 + 0.5) * step);
            at.map(|at| place(at, count, apart)).collect()
        };
        let (width, height) = (picture.width, picture.height);
        let inside = from.0 >= 0.0 && from.0 as usize + columns.end.max(0) as usize <= width;
        let own_size =
            across == (1.0, 0.0) && from.0.fract() == 0.0 && inside && columns.start >= 0;
        // On its side, a row of the place goes down the picture.
        let (along, rows) = if across.1 == 0.0 {
            (
                over(from.0, across.0, columns, width, 1),
                over(from.1, down.1, rows, height, width),
            )
        } else {
            (
                over(from.1, across.1, columns, height, width),
                over(from.0, down.0, rows, width, 1),
            )
        };
        Self {
            pixels: picture.whole(),
            along,
            rows,
            squares,
            own_size,
        }
    }
    /// Reads a row, each pixel as in [`Picture::whole`].
    pub fn read(&self, row: usize, line: &mut [u32]) {
        let down = self.rows[row];
        let sides = self.along.first().zip(self.along.last());
        if let Some((first, last)) = sides.filter(|_| self.own_size && down.fine == 0) {
            let row = &self.pixels[down.near[0]..];
            for (own, pixel) in line.iter_mut().zip(&row[first.near[0]..=last.near[0]]) {
                *own = u32::from_le_bytes(*pixel);
            }
            return;
        }
        if self.squares {
            for (own, across) in line.iter_mut().zip(&self.along) {
                *own = u32::from_le_bytes(self.pixels[across.near[0] + down.near[0]]);
            }
            return;
        }
        // From here on the two rows begin where the picture's do.
        let [above, below] = down.near.map(|row| &self.pixels[row..]);
        for (own, across) in line.iter_mut().zip(&self.along) {
            let [left, right] = across.near;
            let near = [above[left], above[right], below[left], below[right]];
            let near = near.map(u32::from_le_bytes);
            *own = mix(near, across.fine, down.fine)
                .unwrap_or_else(|| mix_any(near, across.share, down.share));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The colours whole numbers give are the ones fractions do.
    #[test]
    fn whole_numbers_and_fractions_mix_the_same() {
        let mut seed = 7_u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed >> 8
        };
        let mut answered = 0;
        for _ in 0..200_000 {
            let near = [0; 4].map(|_: u32| next() | OPAQUE);
            let share = |v: u32| (v & 0xffff) as f32 / 65_536.0;
            let (right, down) = (share(next()), share(next()));
            let fine = |v: f32| (v * ONE as f32) as u32;
            if let Some(whole) = mix(near, fine(right), fine(down)) {
                assert_eq!(
                    whole,
                    mix_any(near, right, down),
                    "{near:x?} {right} {down}"
                );
                answered += 1;
            }
        }
        assert!(answered > 198_000, "{answered}");
        let mask = [0x80_1020_30; 4];
        assert_eq!(mix(mask, 9, 99), Some(mask[0]));
        assert_eq!(mix_any(mask, 0.3, 0.7), mask[0]);
    }

    #[test]
    fn a_part_shown_in_its_own_size_is_its_own_pixels() {
        let pixels: Vec<u8> = (0..16 * 8 * 4).map(|i| (i % 253) as u8).collect();
        let picture = Picture::new(16, 8, pixels);
        // 8 by 4 pixels from the one at 4, 2 on, less the first column and row.
        let view = View::part([0.25, 0.25, 0.75, 0.75]);
        let spread = Spread::new(&picture, view, (8.0, 4.0), 1..8, 1..4);
        assert!(spread.own_size);
        let mut line = [0; 7];
        for y in 0..3 {
            spread.read(y, &mut line);
            let start = (3 + y) * 16 + 5;
            let own = picture.whole()[start..start + 7].iter();
            assert_eq!(
                line,
                *own.map(|p| u32::from_le_bytes(*p)).collect::<Vec<_>>()
            );
        }
        // Half a pixel on, or in another size, it is mixed.
        let between = View::part([0.28125, 0.25, 0.78125, 0.75]);
        assert!(!Spread::new(&picture, between, (8.0, 4.0), 0..8, 0..4).own_size);
        assert!(!Spread::new(&picture, view, (9.0, 4.0), 0..9, 0..4).own_size);
    }

    #[test]
    fn a_number_is_split_as_floor_splits_it() {
        for v in [-3.0, -2.5, -0.1, 0.0, 0.1, 2.0, 7.9, 1e7, -1e7, 3e9, -3e9] {
            let (whole, rest) = split(v);
            if v.abs() < 1e9 {
                assert_eq!((whole as f32, rest), (v.floor(), v - v.floor()));
            }
        }
    }
}
