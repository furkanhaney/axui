//! Pictures made of pixels, such as photographs and video.
use std::any::Any;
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
