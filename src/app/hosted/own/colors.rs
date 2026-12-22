//! Colours, from the design system's palettes to the rasteriser's paint. The
//! palettes hold egui's `Color32`; past this file and the controls that mix
//! those colours, nothing knows the type.
use super::raster::Paint;
use crate::design::palette::{self, Palette};
use crate::surface::{Ink, Role};
use egui::Color32;

pub fn paint(color: Color32) -> Paint {
    color.to_srgba_unmultiplied()
}

pub fn of(ink: Ink) -> Color32 {
    let full = role(ink.role, palette::current());
    if ink.alpha == u8::MAX {
        full
    } else {
        palette::at_alpha(full, ink.alpha)
    }
}

fn role(role: Role, pal: &Palette) -> Color32 {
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
        Role::Own(r, g, b) => Color32::from_rgb(r, g, b),
    }
}
