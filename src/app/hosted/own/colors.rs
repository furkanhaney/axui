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
