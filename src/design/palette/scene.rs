//! Explicit process-local chrome scenes for app galleries and installations.
use super::{Color32, Palette, DARK};
use std::sync::OnceLock;

pub(super) static RED: Palette = Palette {
    bg: Color32::from_rgb(204, 0, 0),
    panel: Color32::from_rgb(184, 0, 0),
    well: Color32::from_rgb(160, 0, 0),
    edge: Color32::from_rgb(255, 130, 130),
    fg: Color32::WHITE,
    fg_dim: Color32::from_rgb(255, 235, 235),
    fg_faint: Color32::from_rgb(255, 220, 220),
    accent: Color32::WHITE,
    accent_soft: Color32::from_rgb(128, 0, 0),
    on_accent: Color32::from_rgb(128, 0, 0),
    ..DARK
};

fn named(name: &str) -> Option<&'static Palette> {
    match name {
        "red" => Some(&RED),
        _ => None,
    }
}

pub(super) fn selected() -> Option<&'static Palette> {
    static SCENE: OnceLock<Option<&'static Palette>> = OnceLock::new();
    *SCENE.get_or_init(|| {
        std::env::var("RASAT_CHROME_SCENE")
            .ok()
            .and_then(|name| named(&name))
    })
}

#[cfg(feature = "egui")]
pub(super) fn apply(visuals: &mut egui::Visuals) {
    let Some(p) = selected() else { return };
    visuals.override_text_color = Some(p.fg);
    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = egui::Stroke::new(1.0, p.accent);
    visuals.hyperlink_color = p.accent;
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.bg_fill = p.panel;
        widget.weak_bg_fill = p.panel;
        widget.bg_stroke = egui::Stroke::new(1.0, p.edge);
        widget.fg_stroke = egui::Stroke::new(1.0, p.fg);
    }
    visuals.widgets.hovered.bg_fill = p.well;
    visuals.widgets.hovered.weak_bg_fill = p.well;
    visuals.widgets.active.bg_fill = p.accent_soft;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_names_are_explicit_and_unknown_names_do_not_override_the_host() {
        assert!(std::ptr::eq(named("red").unwrap(), &RED));
        assert!(named("").is_none());
        assert!(named("Red").is_none());
        assert!(named("unknown").is_none());
    }

    #[test]
    fn red_chrome_keeps_every_text_tier_readable_on_all_grounds() {
        for ink in [RED.fg, RED.fg_dim, RED.fg_faint] {
            for ground in [RED.bg, RED.panel, RED.well, RED.accent_soft] {
                assert!(super::super::contrast_ratio(ink, ground) >= 4.5);
            }
        }
        assert_eq!(RED.ok, DARK.ok);
        assert_eq!(RED.danger, DARK.danger);
        assert_eq!(RED.warn, DARK.warn);
    }
}
