//! The palettes' colour in a build without egui. With egui it is egui's own, so
//! that apps written to egui can use the palettes as they are. This one has the
//! parts Axui and its apps use, and a test holds the two equal.

/// Red, green, blue and opacity, the first three multiplied by the last.
#[derive(Clone, Copy, Default, Eq, Hash, PartialEq)]
pub struct Color32([u8; 4]);

impl std::fmt::Debug for Color32 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [r, g, b, a] = self.0;
        write!(f, "#{r:02X}_{g:02X}_{b:02X}_{a:02X}")
    }
}

/// The nearest whole number, for what is not negative.
const fn whole(value: f32) -> u8 {
    (value + 0.5) as u8
}

impl Color32 {
    pub const TRANSPARENT: Self = Self([0; 4]);
    pub const BLACK: Self = Self::from_gray(0);
    pub const DARK_GRAY: Self = Self::from_gray(96);
    pub const GRAY: Self = Self::from_gray(160);
    pub const LIGHT_GRAY: Self = Self::from_gray(220);
    pub const WHITE: Self = Self::from_gray(255);
    pub const RED: Self = Self::from_rgb(255, 0, 0);
    pub const GREEN: Self = Self::from_rgb(0, 255, 0);
    pub const BLUE: Self = Self::from_rgb(0, 0, 255);

    #[must_use]
    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self([r, g, b, 255])
    }
    #[must_use]
    pub const fn from_gray(level: u8) -> Self {
        Self::from_rgb(level, level, level)
    }
    #[must_use]
    pub const fn from_rgba_premultiplied(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self([r, g, b, a])
    }
    #[must_use]
    pub const fn from_rgba_unmultiplied(r: u8, g: u8, b: u8, a: u8) -> Self {
        match a {
            0 => Self::TRANSPARENT,
            255 => Self::from_rgb(r, g, b),
            _ => {
                let share = a as f32 / 255.0;
                Self([
                    whole(r as f32 * share),
                    whole(g as f32 * share),
                    whole(b as f32 * share),
                    a,
                ])
            }
        }
    }
    /// White, this opaque.
    #[must_use]
    pub const fn from_white_alpha(a: u8) -> Self {
        Self([a; 4])
    }
    /// Black, this opaque.
    #[must_use]
    pub const fn from_black_alpha(a: u8) -> Self {
        Self([0, 0, 0, a])
    }
    #[must_use]
    pub const fn r(&self) -> u8 {
        self.0[0]
    }
    #[must_use]
    pub const fn g(&self) -> u8 {
        self.0[1]
    }
    #[must_use]
    pub const fn b(&self) -> u8 {
        self.0[2]
    }
    #[must_use]
    pub const fn a(&self) -> u8 {
        self.0[3]
    }
    #[must_use]
    pub const fn to_array(&self) -> [u8; 4] {
        self.0
    }
    /// Its parts, the first three not multiplied by its opacity.
    #[must_use]
    pub fn to_srgba_unmultiplied(&self) -> [u8; 4] {
        let [r, g, b, a] = self.0;
        if a == 0 || a == 255 {
            return self.0;
        }
        let times = 255.0 / f32::from(a);
        let [r, g, b] = [r, g, b].map(|v| whole(times * f32::from(v)));
        [r, g, b, a]
    }
    /// All of it, this many times as strong.
    #[must_use]
    pub fn gamma_multiply(self, factor: f32) -> Self {
        Self(self.0.map(|v| whole(f32::from(v) * factor)))
    }
    /// `t` of the way to `other`.
    #[must_use]
    pub fn lerp_to_gamma(&self, other: Self, t: f32) -> Self {
        let mut mixed = [0; 4];
        for ((mixed, own), other) in mixed.iter_mut().zip(self.0).zip(other.0) {
            *mixed = whole((1.0 - t) * f32::from(own) + t * f32::from(other));
        }
        Self(mixed)
    }
}

#[cfg(all(test, feature = "egui"))]
mod tests {
    use super::Color32 as Own;
    use egui::Color32 as Theirs;

    #[test]
    fn the_greys_are_eguis() {
        let own = [Own::DARK_GRAY, Own::GRAY, Own::LIGHT_GRAY].map(|c| c.to_array());
        let theirs = [Theirs::DARK_GRAY, Theirs::GRAY, Theirs::LIGHT_GRAY].map(|c| c.to_array());
        assert_eq!(own, theirs);
    }

    #[test]
    fn it_is_the_colour_egui_would_make() {
        for v in (0..=255_u8).step_by(5) {
            for a in 0..=255_u8 {
                let (r, g, b) = (v, 255 - v, v / 2);
                let own = Own::from_rgba_unmultiplied(r, g, b, a);
                let theirs = Theirs::from_rgba_unmultiplied(r, g, b, a);
                assert_eq!(own.to_array(), theirs.to_array());
                assert_eq!(own.to_srgba_unmultiplied(), theirs.to_srgba_unmultiplied());
                let share = f32::from(a) / 255.0;
                assert_eq!(
                    own.gamma_multiply(share).to_array(),
                    theirs.gamma_multiply(share).to_array()
                );
                let (from, to) = (Own::from_gray(v), Theirs::from_gray(v));
                assert_eq!(
                    own.lerp_to_gamma(from, share).to_array(),
                    theirs.lerp_to_gamma(to, share).to_array()
                );
                assert_eq!(format!("{own:?}"), format!("{theirs:?}"));
            }
            assert_eq!(
                Own::from_white_alpha(v).to_array(),
                Theirs::from_white_alpha(v).to_array()
            );
        }
    }
}
