#[cfg(not(all()))]
pub use libm::{floorf, roundf, truncf};

#[cfg(all())]
#[inline]
pub fn floorf(x: f32) -> f32 {
    x.floor()
}

#[cfg(all())]
#[inline]
pub fn roundf(x: f32) -> f32 {
    x.round()
}

#[cfg(all())]
#[inline]
pub fn truncf(x: f32) -> f32 {
    x.trunc()
}
