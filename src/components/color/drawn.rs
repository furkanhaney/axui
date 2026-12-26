//! What of `color` is drawn with egui, for apps written to egui itself.
use super::*;
use crate::components::menu::kept::walked;
use crate::components::menu::kept::Kept;
use crate::components::menu::kept::Walk;
use crate::design::palette;
use crate::design::palette::lerp_color;
use crate::design::typography::Token;
use egui::{Color32, Rect, Sense, Stroke, StrokeKind, Vec2};

/// Edit a straight RGBA colour, including alpha, with a picture to pick from
/// and named channel fields.
///
/// Opening or drawing the picker preserves the original bytes, including RGB
/// behind zero alpha. Editing never passes through premultiplied colour storage.
/// The accessible value is the same hex representation as the field.
pub fn color_field(
    ui: &mut egui::Ui,
    rgba: &mut [u8; 4],
    name: crate::components::labels::A11y<'_>,
) -> egui::Response {
    field(ui, rgba, name, false)
}

/// [`color_field`] for a colour that cannot be seen through.
#[cfg(feature = "app")]
pub(crate) fn opaque_color_field(
    ui: &mut egui::Ui,
    rgb: &mut [u8; 3],
    name: crate::components::labels::A11y<'_>,
) -> egui::Response {
    let mut rgba = [rgb[0], rgb[1], rgb[2], 255];
    let response = field(ui, &mut rgba, name, true);
    rgb.copy_from_slice(&rgba[..3]);
    response
}

pub(super) fn field(
    ui: &mut egui::Ui,
    rgba: &mut [u8; 4],
    name: crate::components::labels::A11y<'_>,
    opaque: bool,
) -> egui::Response {
    let previous = *rgba;
    let mut response = swatch(ui, *rgba, SWATCH, false, name.0);
    let id = egui::Popup::default_response_id(&response);
    let kept = Kept::new(ui.ctx(), id, response.clicked());
    // Arrows are for the numbers and the square in it.
    let walk = Walk {
        arrows: false,
        enters: false,
    };
    let mut draw = |ui: &mut egui::Ui| {
        ui.label(to_hex(*rgba));
        use egui::widgets::color_picker::{color_picker_color32, Alpha};
        // It gets the colour as if it were solid: seen through, its bytes
        // would come back changed.
        let [r, g, b, _] = *rgba;
        let mut picked = Color32::from_rgb(r, g, b);
        if color_picker_color32(ui, &mut picked, Alpha::Opaque) {
            rgba[..3].copy_from_slice(&picked.to_array()[..3]);
        }
        let shown = if opaque { 3 } else { 4 };
        for (label, channel) in ["Red", "Green", "Blue", "Alpha"]
            .into_iter()
            .zip(rgba.iter_mut())
            .take(shown)
        {
            crate::components::inputs::number_field(
                channel,
                crate::components::labels::A11y(label),
            )
            .range(0.0..=255.0)
            .show(ui);
        }
    };
    let popup = egui::Popup::menu(&response)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            if walked(ui, id, walk, &mut draw) {
                ui.close();
            }
        });
    kept.leave(false);
    let changed = *rgba != previous;
    response.flags.set(egui::response::Flags::CHANGED, changed);
    response.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), name.0);
        info.current_text_value = Some(to_hex(*rgba));
        info
    });
    crate::components::told::a11y_opens(&response, popup.is_some());
    // What it says is told already, as the name and the value.
    response.on_hover_text(format!("{} {}", name.0, to_hex(*rgba)))
}

/// The checkerboard that says "this is see-through".
///
/// Without it a 50% black chip is a grey chip, and the user has no way to tell the
/// two apart until they print.
pub(super) fn checker(painter: &egui::Painter, rect: Rect) {
    let theme = palette::current();
    painter.rect_filled(rect, R, theme.panel);
    let dark = palette::at_alpha(theme.fg, 36);
    let mut y = rect.top();
    let mut row = 0;
    while y < rect.bottom() {
        let mut x = rect.left();
        let mut col = 0;
        while x < rect.right() {
            if (row + col) % 2 == 0 {
                let cell = Rect::from_min_max(
                    egui::pos2(x, y),
                    egui::pos2(
                        (x + CHECKER).min(rect.right()),
                        (y + CHECKER).min(rect.bottom()),
                    ),
                );
                painter.rect_filled(cell, 0.0, dark);
            }
            x += CHECKER;
            col += 1;
        }
        y += CHECKER;
        row += 1;
    }
}

/// One colour chip.
///
/// `label` is the accessible name and must say WHICH colour this is in the row —
/// "Dolgu rengi #1A1A1A" and not "renk", or a screen reader hears a row of
/// identical controls and the a11y sweep rejects it.
pub fn swatch(
    ui: &mut egui::Ui,
    rgba: [u8; 4],
    size: f32,
    selected: bool,
    label: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let theme = palette::current();
    let hover = crate::components::hover_t(ui, &response);
    let painter = ui.painter();
    if rgba[3] < 255 {
        checker(painter, rect);
    }
    painter.rect_filled(rect, R, to_color32(rgba));
    // The ring is OUTSIDE the fill, so a chip of the accent colour is still legible
    // as selected — an inner ring in the same colour would vanish.
    let ring = if selected {
        Stroke::new(2.0_f32, theme.accent)
    } else {
        Stroke::new(1.0_f32, lerp_color(theme.edge, theme.fg_dim, hover))
    };
    painter.rect_stroke(rect, R, ring, StrokeKind::Outside);
    crate::components::focus_ring(painter, &response, R);
    crate::components::a11y_toggle(&response, label, selected);
    response
}

/// The "no paint" chip: an empty well with one diagonal through it.
///
/// A distinct control rather than a transparent [`swatch`], because "no fill" and
/// "a fill that happens to be fully transparent" are different intentions and a
/// user must be able to say which they meant.
pub fn none_swatch(ui: &mut egui::Ui, size: f32, selected: bool, label: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let theme = palette::current();
    let hover = crate::components::hover_t(ui, &response);
    let painter = ui.painter();
    painter.rect_filled(rect, R, theme.well);
    painter.line_segment(
        [rect.right_top(), rect.left_bottom()],
        Stroke::new(1.5_f32, theme.danger),
    );
    let ring = if selected {
        Stroke::new(2.0_f32, theme.accent)
    } else {
        Stroke::new(1.0_f32, lerp_color(theme.edge, theme.fg_dim, hover))
    };
    painter.rect_stroke(rect, R, ring, StrokeKind::Outside);
    crate::components::focus_ring(painter, &response, R);
    crate::components::a11y_toggle(&response, label, selected);
    response
}

/// A row of chips, wrapping if the lane is too narrow. Returns the colour clicked.
///
/// `name` becomes each chip's accessible name together with its hex, so the row
/// reads as "Dolgu rengi #1A1A1A", "Dolgu rengi #FFFFFF" — one control per colour,
/// each distinguishable.
pub fn swatch_row(
    ui: &mut egui::Ui,
    colors: &[[u8; 4]],
    selected: Option<[u8; 4]>,
    name: &str,
) -> Option<[u8; 4]> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(SWATCH_GAP, SWATCH_GAP);
        for rgba in colors {
            let label = format!("{name} {}", to_hex(*rgba));
            if swatch(ui, *rgba, SWATCH, selected == Some(*rgba), &label).clicked() {
                picked = Some(*rgba);
            }
        }
    });
    picked
}

/// A hex field. The kit owns the shell; the caller owns what the string means.
///
/// Shown with the `#` as a prefix label rather than inside the field, so a user who
/// selects-all and types six characters does not have to remember it.
pub fn hex_field(
    ui: &mut egui::Ui,
    text: &mut String,
    width: f32,
    accessible_label: &str,
) -> egui::Response {
    let theme = palette::current();
    let mut response = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        ui.label(Token::Metadata.rich("#", theme));
        response = Some(crate::components::controls::text_field(
            ui,
            text,
            (width - 12.0).max(40.0),
            crate::components::labels::A11y(accessible_label),
            crate::components::labels::Placeholder("RRGGBB"),
        ));
    });
    response.expect("the row ran")
}

/// Swatch corner: a small fill inside a ring, so the inset tier.
pub(super) const R: crate::design::geometry::Radius = crate::design::geometry::Radius::Inset;
/// The checker square behind a translucent colour, in points.
pub(super) const CHECKER: f32 = 4.0;
