//! What the inks of the interface look like in the palette in use.
use super::{at_alpha, color, current, Color, Palette};
use crate::surface::{Ink, Role};

pub(crate) fn of(ink: Ink) -> Color {
    let full = role(ink.role, current());
    if ink.alpha == u8::MAX {
        full
    } else {
        at_alpha(full, ink.alpha)
    }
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
        Role::Own(r, g, b) => color([r, g, b]),
    }
}

/// A part of a colour as linear light, from 0 to 1.
pub(crate) fn linear(level: u8) -> f32 {
    let level = f32::from(level);
    if level <= 10.0 {
        level / 3294.6
    } else {
        ((level + 14.025) / 269.025).powf(2.4)
    }
}
/// Linear light as a part of a colour.
pub(crate) fn encoded(light: f32) -> u8 {
    let level = if light <= 0.003_130_8 {
        3294.6 * light
    } else {
        269.025 * light.powf(1.0 / 2.4) - 14.025
    };
    level.round() as u8
}
