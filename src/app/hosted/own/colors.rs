//! Colours, from the design system's palettes to the rasteriser's paint. The
//! palettes' own type is `palette::Color`; only here is one taken apart.
use super::raster::Paint;
use crate::design::palette::{self, Color, Palette};
use crate::surface::{Ink, Role};

pub fn paint(color: Color) -> Paint {
    color.to_srgba_unmultiplied()
}

pub fn of(ink: Ink) -> Color {
    let full = role(ink.role, palette::current());
    if ink.alpha == u8::MAX {
        full
    } else {
        palette::at_alpha(full, ink.alpha)
    }
}

/// An ink as it looks on `ground`. Letters kept in their own colours have no
/// strength of their own, so a paler one is mixed with the page.
pub fn over(ground: Color, ink: Ink) -> Color {
    let strength = f32::from(ink.alpha) / 255.0;
    crate::components::lerp_color(ground, of(ink.at(u8::MAX)), strength)
}

fn role(role: Role, pal: &Palette) -> Color {
    match role {
        Role::Page => pal.bg,
        Role::Well => pal.well,
        Role::Panel => pal.panel,
        Role::Edge => pal.edge,
        Role::Strong => pal.fg,
        Role::Dim => pal.fg_dim,
        Role::Faint => pal.fg_faint,
        Role::Accent => pal.accent,
        Role::AccentSoft => pal.accent_soft,
        Role::OnAccent => pal.on_accent,
        Role::Gold => pal.star,
        Role::Warn => pal.warn,
        Role::Good => pal.ok,
        Role::Danger => pal.danger,
        Role::DangerSoft => pal.danger_wash,
        Role::HoverGround => pal.hover_ground(),
        Role::ChosenGround => pal.selected_ground(),
        Role::Series(place) => crate::components::chart::categorical(usize::from(place)),
        Role::Own(r, g, b) => palette::color([r, g, b]),
    }
}

/// Unmultiplied colours as the bytes of a picture.
pub fn pixels(colors: impl Iterator<Item = [u8; 4]>) -> Vec<u8> {
    colors.flatten().collect()
}

/// A colour by its hue, how much of it there is, and how bright: each from 0
/// to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hsv {
    pub hue: f32,
    pub saturation: f32,
    pub value: f32,
}
impl Hsv {
    pub fn of(rgb: [u8; 3]) -> Self {
        let [r, g, b] = rgb.map(|c| f32::from(c) / 255.0);
        let most = r.max(g).max(b);
        let span = most - r.min(g).min(b);
        let sixth = if span == 0.0 {
            0.0
        } else if most == r {
            ((g - b) / span).rem_euclid(6.0)
        } else if most == g {
            (b - r) / span + 2.0
        } else {
            (r - g) / span + 4.0
        };
        Self {
            hue: sixth / 6.0,
            saturation: if most == 0.0 { 0.0 } else { span / most },
            value: most,
        }
    }
    pub fn rgb(self) -> [u8; 3] {
        let part = |shift: f32| {
            let at = (shift + self.hue * 6.0).rem_euclid(6.0);
            let away = (at.min(4.0 - at)).clamp(0.0, 1.0);
            let level = self.value * (1.0 - self.saturation * away);
            (level * 255.0).round() as u8
        };
        [part(5.0), part(3.0), part(1.0)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_survives_being_taken_apart() {
        for r in (0..=255).step_by(17) {
            for g in (0..=255).step_by(51) {
                for b in (0..=255).step_by(15) {
                    let rgb = [r, g, b].map(|c: i32| c as u8);
                    assert_eq!(Hsv::of(rgb).rgb(), rgb);
                }
            }
        }
        let red = Hsv::of([255, 0, 0]);
        assert_eq!((red.hue, red.saturation, red.value), (0.0, 1.0, 1.0));
    }
}
