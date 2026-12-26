//! Pictures made of pixels, such as photographs and video.
use crate::surface::Rect;
use std::any::Any;
use std::borrow::Cow;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// What a backend keeps for an image, and the version it was made from.
type Kept = Option<(u64, Box<dyn Any + Send>)>;

/// Pixels to show with [`Ui::image_at`]. Keep it between frames: the host
/// prepares it once, and again only after [`Image::set`].
///
/// [`Ui::image_at`]: super::Ui::image_at
pub struct Image {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
    /// One that is handed over keeps its pixels in `given`, until they are.
    hands_over: bool,
    given: Mutex<Vec<u8>>,
    crisp: bool,
    reduced: bool,
    version: u64,
    kept: Mutex<Kept>,
}
/// How [`Ui::image_laid_at`] lays an image in its place: first the part is cut
/// out, then it is turned, then mirrored.
///
/// [`Ui::image_laid_at`]: super::Ui::image_laid_at
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laid {
    /// The part to show, as fractions of the image's width and height.
    pub part: Rect,
    /// Quarter turns to the right.
    pub turns: u8,
    /// Swaps left and right, and then top and bottom.
    pub mirrored: (bool, bool),
    /// 0 is clear and 255 as the image itself is.
    pub opacity: u8,
}
impl Default for Laid {
    fn default() -> Self {
        Self {
            part: Rect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
            turns: 0,
            mirrored: (false, false),
            opacity: u8::MAX,
        }
    }
}
impl Laid {
    /// The point of the image, as fractions of it, that shows `x` across and
    /// `y` down its place, as fractions of that.
    #[must_use]
    pub fn shows(&self, (mut x, mut y): (f32, f32)) -> (f32, f32) {
        if self.mirrored.0 {
            x = 1.0 - x;
        }
        if self.mirrored.1 {
            y = 1.0 - y;
        }
        for _ in 0..self.turns % 4 {
            (x, y) = (y, 1.0 - x);
        }
        let part = self.part;
        (part.x + x * part.width, part.y + y * part.height)
    }
}
impl Image {
    /// Rows from the top, four bytes a pixel: red, green, blue and opacity,
    /// each on its own scale (not multiplied by the opacity). None if `pixels`
    /// is not that long, or the image is empty.
    pub fn new(width: usize, height: usize, pixels: Vec<u8>) -> Option<Self> {
        fits(width, height, &pixels).then(|| Self {
            width,
            height,
            pixels,
            hands_over: false,
            given: Mutex::default(),
            crisp: false,
            reduced: false,
            version: 0,
            kept: Mutex::new(None),
        })
    }
    /// Shows its pixels as squares when enlarged, instead of blending them. It
    /// is still blended when shown smaller than it is.
    #[must_use]
    pub fn crisp(self) -> Self {
        Self {
            crisp: true,
            // One that was shown is given to the screen again, in the new way.
            kept: Mutex::new(None),
            ..self
        }
    }
    /// Stays clean when shown much smaller than it is, such as a flag drawn once
    /// for a whole country and also for an island.
    #[must_use]
    pub fn reduced(self) -> Self {
        Self {
            reduced: true,
            // One that was shown is given to the screen again, in the new way.
            kept: Mutex::new(None),
            ..self
        }
    }
    /// Gives its pixels to the host once it is shown, and keeps none of its
    /// own: for a photograph or a video, whose pixels are many. The host then
    /// need not copy them if they are opaque.
    ///
    /// [`Image::pixels`] is empty from here on, also after [`Image::set`], and
    /// [`Context::copy_image`] has nothing to copy.
    ///
    /// [`Context::copy_image`]: super::Context::copy_image
    #[must_use]
    pub fn handed_over(mut self) -> Self {
        self.hands_over = true;
        self.given = Mutex::new(std::mem::take(&mut self.pixels));
        self
    }
    /// The next frame of a video, or an edited picture. It may change size.
    /// Answers whether the pixels fit it; if not, the image stays as it was.
    pub fn set(&mut self, width: usize, height: usize, pixels: Vec<u8>) -> bool {
        let fits = fits(width, height, &pixels);
        if fits {
            (self.width, self.height) = (width, height);
            if self.hands_over {
                self.given = Mutex::new(pixels);
            } else {
                self.pixels = pixels;
            }
            self.version += 1;
        }
        fits
    }
    /// Its width and height, in pixels.
    pub fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }
    /// Its pixels as [`Image::new`] takes them, or none for one that is
    /// [`Image::handed_over`].
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
    /// The pixels for the host to keep. It asks once for each version.
    pub(super) fn hand_over(&self) -> Cow<'_, [u8]> {
        if !self.hands_over {
            return Cow::Borrowed(&self.pixels);
        }
        let mut given = self.given.lock().unwrap_or_else(PoisonError::into_inner);
        Cow::Owned(std::mem::take(&mut *given))
    }
    /// Its size and pixels for a graphics card that takes at most `side` across
    /// or down. A larger image comes smaller, each pixel the mean of a square.
    #[cfg(feature = "egui")]
    pub(super) fn within(&self, side: usize) -> ([usize; 2], Cow<'_, [u8]>) {
        let step = self.width.max(self.height).div_ceil(side.max(1));
        let whole = self.hand_over();
        if step <= 1 {
            return ([self.width, self.height], whole);
        }
        let (width, height) = (self.width.div_ceil(step), self.height.div_ceil(step));
        let mut pixels = Vec::with_capacity(width * height * 4);
        for top in (0..self.height).step_by(step) {
            for left in (0..self.width).step_by(step) {
                pixels.extend(self.mean(&whole, left, top, step));
            }
        }
        ([width, height], Cow::Owned(pixels))
    }
    /// The mean of a square of pixels, as far as the image goes. What is seen
    /// through counts for less.
    #[cfg(feature = "egui")]
    fn mean(&self, whole: &[u8], left: usize, top: usize, side: usize) -> [u8; 4] {
        let right = (left + side).min(self.width);
        let rows = top..(top + side).min(self.height);
        let count = rows.len() * (right - left);
        let mut sums = [0_usize; 4];
        for y in rows {
            let row = y * self.width;
            for pixel in whole[(row + left) * 4..(row + right) * 4].chunks_exact(4) {
                let opacity = usize::from(pixel[3]);
                for (sum, part) in sums.iter_mut().zip(&pixel[..3]) {
                    *sum += usize::from(*part) * opacity;
                }
                sums[3] += opacity;
            }
        }
        let [red, green, blue, opacity] = sums;
        // A mean of bytes is a byte.
        let mean = |sum: usize, over: usize| ((sum + over / 2) / over.max(1)) as u8;
        [
            mean(red, opacity),
            mean(green, opacity),
            mean(blue, opacity),
            mean(opacity, count),
        ]
    }
    pub(super) fn is_crisp(&self) -> bool {
        self.crisp
    }
    pub(super) fn is_reduced(&self) -> bool {
        self.reduced
    }
    pub(super) fn version(&self) -> u64 {
        self.version
    }
    pub(super) fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
fn fits(width: usize, height: usize, pixels: &[u8]) -> bool {
    let wanted = width.checked_mul(height).and_then(|n| n.checked_mul(4));
    wanted == Some(pixels.len()) && !pixels.is_empty()
}

#[cfg(all(test, feature = "egui"))]
mod tests {
    use super::*;

    #[test]
    fn an_image_too_large_for_the_card_comes_smaller_and_true() {
        // Two columns of red, two of blue that is half seen through, one clear.
        let row = [
            [200, 0, 0, 255],
            [200, 0, 0, 255],
            [0, 0, 90, 128],
            [0, 0, 90, 128],
            [9, 9, 9, 0],
        ];
        let image = Image::new(5, 3, row.concat().repeat(3)).expect("it fits");
        assert_eq!(image.within(5), ([5, 3], Cow::Borrowed(image.pixels())));
        let (size, pixels) = image.within(4);
        assert_eq!(size, [3, 2]);
        let small = [[200, 0, 0, 255], [0, 0, 90, 128], [0, 0, 0, 0]];
        assert_eq!(pixels, small.concat().repeat(2));
        // What is clear lends no colour to what it is mixed with.
        let mixed = Image::new(2, 1, vec![200, 0, 0, 255, 9, 9, 9, 0]).expect("it fits");
        assert_eq!(mixed.within(1).1.as_ref(), [200, 0, 0, 128]);
        assert_eq!(mixed.within(0).0, [1, 1]);
    }

    #[test]
    fn an_image_that_is_handed_over_keeps_no_pixels() {
        let bytes = vec![7; 24];
        let was = bytes.as_ptr();
        let mut image = Image::new(3, 2, bytes).expect("it fits").handed_over();
        assert!(image.pixels().is_empty());
        let (size, given) = image.within(8);
        // The very same, not a copy.
        assert_eq!((size, given.len(), given.as_ptr()), ([3, 2], 24, was));
        assert!(matches!(given, Cow::Owned(_)));
        assert!(image.set(1, 1, vec![9; 4]) && image.pixels().is_empty());
        assert_eq!(image.within(8), ([1, 1], Cow::Borrowed(&[9; 4][..])));
        assert!(!image.set(2, 1, vec![9; 4]));
    }

    #[test]
    fn an_image_is_cut_then_turned_then_mirrored() {
        let near = |a: (f32, f32), b: (f32, f32)| {
            assert!((a.0 - b.0).hypot(a.1 - b.1) < 1e-6, "{a:?} {b:?}");
        };
        let laid = Laid {
            part: Rect {
                x: 0.5,
                y: 0.0,
                width: 0.5,
                height: 0.25,
            },
            ..Laid::default()
        };
        near(laid.shows((0.0, 0.0)), (0.5, 0.0));
        near(laid.shows((1.0, 1.0)), (1.0, 0.25));
        // Turned to the right, its left bottom comes to the left top.
        let turned = Laid { turns: 1, ..laid };
        near(turned.shows((0.0, 0.0)), (0.5, 0.25));
        near(turned.shows((1.0, 0.0)), (0.5, 0.0));
        near(Laid { turns: 4, ..laid }.shows((0.2, 0.0)), (0.6, 0.0));
        let both = Laid {
            mirrored: (true, false),
            ..turned
        };
        near(both.shows((0.0, 0.0)), (0.5, 0.0));
        near(both.shows((0.0, 1.0)), (1.0, 0.0));
    }

    #[test]
    fn a_shown_image_made_crisp_is_given_to_the_screen_again() {
        let shown = || {
            let image = Image::new(1, 1, vec![0; 4]).expect("one pixel");
            *image.kept() = Some((0, Box::new(())));
            image
        };
        assert!(shown().kept().is_some());
        assert!(shown().crisp().kept().is_none());
        assert!(shown().reduced().kept().is_none());
    }
}
