//! A surface of many triangles, such as a map or a shaded picture.
use crate::surface::{Ink, Point};
use std::any::Any;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// A corner that triangles of a [`Mesh`] meet at. The colour runs smoothly
/// from corner to corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub at: Point,
    /// Its colour, or the tint of the image it wears: white for the image as
    /// it is.
    pub ink: Ink,
    /// The place in the image, as fractions of its width and height.
    pub on: Point,
}
impl Corner {
    pub fn new(at: Point, ink: Ink) -> Self {
        Self {
            at,
            ink,
            on: Point::new(0., 0.),
        }
    }
}

/// Triangles to show with [`Ui::mesh`]. Keep it between frames: the host
/// prepares it once, and again when the theme changes.
///
/// [`Ui::mesh`]: super::Ui::mesh
pub struct Mesh {
    corners: Vec<Corner>,
    triangles: Vec<[u32; 3]>,
    kept: Mutex<Option<Box<dyn Any + Send>>>,
}
impl Mesh {
    /// Each triangle names three of the corners. None if one names a corner
    /// that is not there.
    pub fn new(corners: Vec<Corner>, triangles: Vec<[u32; 3]>) -> Option<Self> {
        let there = |i: &u32| usize::try_from(*i).is_ok_and(|i| i < corners.len());
        let sound = triangles.iter().flatten().all(there);
        sound.then(|| Self {
            corners,
            triangles,
            kept: Mutex::new(None),
        })
    }
    pub fn corners(&self) -> &[Corner] {
        &self.corners
    }
    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.triangles
    }
    pub(super) fn kept(&self) -> MutexGuard<'_, Option<Box<dyn Any + Send>>> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
