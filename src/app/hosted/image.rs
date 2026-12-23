//! Pictures made of pixels, such as photographs and video.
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
    crisp: bool,
    reduced: bool,
    version: u64,
    kept: Mutex<Kept>,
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
            ..self
        }
    }
    /// Stays clean when shown much smaller than it is, such as a flag drawn once
    /// for a whole country and also for an island.
    #[must_use]
    pub fn reduced(self) -> Self {
        Self {
            reduced: true,
            ..self
        }
    }
    /// The next frame of a video, or an edited picture. It may change size.
    /// Answers whether the pixels fit it; if not, the image stays as it was.
    pub fn set(&mut self, width: usize, height: usize, pixels: Vec<u8>) -> bool {
        let fits = fits(width, height, &pixels);
        if fits {
            (self.width, self.height, self.pixels) = (width, height, pixels);
            self.version += 1;
        }
        fits
    }
    /// Its width and height, in pixels.
    pub fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
    /// Its size and pixels for a graphics card that takes at most `side` across
    /// or down. A larger image comes smaller, each pixel the mean of a square.
    pub(super) fn within(&self, side: usize) -> ([usize; 2], Cow<'_, [u8]>) {
        let step = self.width.max(self.height).div_ceil(side.max(1));
        if step <= 1 {
            return ([self.width, self.height], Cow::Borrowed(&self.pixels));
        }
        let (width, height) = (self.width.div_ceil(step), self.height.div_ceil(step));
        let mut pixels = Vec::with_capacity(width * height * 4);
        for top in (0..self.height).step_by(step) {
            for left in (0..self.width).step_by(step) {
                pixels.extend(self.mean(left, top, step));
            }
        }
        ([width, height], Cow::Owned(pixels))
    }
    /// The mean of a square of pixels, as far as the image goes. What is seen
    /// through counts for less.
    fn mean(&self, left: usize, top: usize, side: usize) -> [u8; 4] {
        let right = (left + side).min(self.width);
        let rows = top..(top + side).min(self.height);
        let count = rows.len() * (right - left);
        let mut sums = [0_usize; 4];
        for y in rows {
            let row = y * self.width;
            for pixel in self.pixels[(row + left) * 4..(row + right) * 4].chunks_exact(4) {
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

#[cfg(test)]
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
}
