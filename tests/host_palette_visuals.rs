//! A separate binary keeps host registration independent of the kit unit fixture.
#![cfg(feature = "egui")]
use axui::design::palette;

#[test]
fn host_light_theme_uses_readable_stock_menu_ink() {
    palette::install_host_palette(42, &palette::LIGHT);
    let host = palette::visuals(42);
    let builtin = palette::visuals(1);
    assert!(!host.dark_mode);
    assert_eq!(host.text_color(), builtin.text_color());
    assert_eq!(
        host.widgets.inactive.bg_fill,
        builtin.widgets.inactive.bg_fill
    );
    assert_eq!(host.window_fill, palette::LIGHT.panel);
    assert!(palette::visuals(0).dark_mode);
}
