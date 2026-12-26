//! Host registration lives in a separate binary from the built-in theme fixtures.
#![cfg(feature = "egui")]
use axui::{
    components::menu::{self, Item, Menu},
    design::palette::{self, Palette},
};
use egui::{Color32, Pos2, Rect, Vec2};

static BLUE: Palette = Palette {
    bg: Color32::from_rgb(8, 18, 31),
    panel: Color32::from_rgb(16, 32, 49),
    well: Color32::from_rgb(10, 24, 40),
    edge: Color32::from_rgb(38, 64, 88),
    fg: Color32::from_rgb(224, 239, 250),
    fg_dim: Color32::from_rgb(152, 196, 225),
    accent: Color32::from_rgb(67, 178, 237),
    accent_soft: Color32::from_rgb(22, 71, 102),
    ..palette::DARK
};

#[test]
fn opened_menu_paints_host_inks_and_a_connected_surface() {
    palette::install_host_palette(43, &BLUE);
    palette::set_current_theme(43);
    let ctx = egui::Context::default();
    axui::design::typography::install_fonts(&ctx);
    ctx.set_visuals(palette::visuals(43));
    let menus = [Menu::new(
        "View",
        vec![
            Item::toggle("explorer", "Explorer", true),
            Item::Separator,
            Item::keyed("zoom", "Zoom in", "Ctrl+="),
        ],
    )];
    let mut output = None;
    for frame in 0..8 {
        let pos = Pos2::new(20.0, 23.0);
        let events = if frame == 1 {
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        } else {
            vec![]
        };
        output = Some(ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 300.0))),
                time: Some(f64::from(frame) * 0.1),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    menu::bar(
                        ui,
                        Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 46.0)),
                        &menus,
                    );
                });
            },
        ));
    }
    let output = output.unwrap();
    for (label, ink) in [
        ("View", BLUE.fg_dim),
        ("Explorer", BLUE.fg),
        ("Zoom in", BLUE.fg),
        ("Ctrl+=", BLUE.fg_dim),
    ] {
        let text = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == label => Some(t),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing {label}"));
        assert!(
            text.galley
                .job
                .sections
                .iter()
                .all(|section| section.format.color == ink),
            "{label} must use host ink"
        );
    }
    assert!(
        output.shapes.iter().all(|s| !matches!(
            &s.shape, egui::Shape::Rect(r) if r.rect.width() > 30.0
                && r.rect.height() < 35.0 && r.stroke.width > 0.0
        )),
        "menu chips and action rows must not acquire individual outlines"
    );
    let surfaces: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Rect(r) if r.fill == BLUE.well => Some(r),
            _ => None,
        })
        .collect();
    let chip = surfaces
        .iter()
        .find(|r| r.rect.width() < 100.0)
        .expect("open chip");
    let popup = surfaces
        .iter()
        .find(|r| r.rect.width() > 150.0)
        .expect("popup");
    assert_eq!(chip.corner_radius.sw, 0);
    assert_eq!(chip.corner_radius.se, 0);
    assert_eq!(popup.corner_radius.nw, 0);
    assert_eq!(popup.corner_radius.ne, 0);
    assert!(
        (chip.rect.bottom() - popup.rect.top()).abs() <= 1.0,
        "chip and popup must touch"
    );
    assert_eq!(chip.stroke.width, 0.0);
    assert_eq!(popup.stroke.width, 0.0);
    assert!(output.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::LineSegment { stroke, .. } if stroke.color == BLUE.edge)), "separator uses host edge");
    assert!(output.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Path(p) if p.stroke.color == egui::epaint::ColorMode::Solid(BLUE.accent))), "check mark uses host accent");
}
