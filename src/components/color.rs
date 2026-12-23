//! Colour controls: the chip, the row, the "no paint" chip and the hex field.
//!
//! Every design tool needs these and the kit had none, so each consumer was
//! hand-painting a square — which is exactly how a design system stops being one.
//! The gap was found by building a vector editor against the kit
//! (`studio/docs/kit-consumer.md`, gap 1).
//!
//! Colours cross this boundary as STRAIGHT `[u8; 4]` RGBA, never as `Color32`.
//! `Color32` is premultiplied, so a colour that has been through it cannot be
//! edited: 25% red premultiplies to `(64, 0, 0, 64)` and reading the red channel
//! back gives 64, not 255. A picker that cannot recover the colour you put into it
//! is not a picker. The conversion happens once, here, at the moment of painting.
//!
//! Parsing stays with the caller. The kit owns the CONTROL — its shell, its focus
//! ring, its accessible name — and the app owns what a string means, which is the
//! same division the numeric fields will use.

use egui::{Color32, Rect, Sense, Stroke, StrokeKind, Vec2};

use crate::components::menu::kept::{walked, Kept, Walk};
use crate::design::palette;
use crate::design::palette::lerp_color;
use crate::design::typography::Token;

/// Swatch corner: a small fill inside a ring, so the inset tier.
const R: crate::design::geometry::Radius = crate::design::geometry::Radius::Inset;

/// The standard chip. Two of them plus the gap fit the same lane as one control.
pub const SWATCH: f32 = 20.0;
/// The gap between chips in a row.
pub const SWATCH_GAP: f32 = 4.0;
/// The checker square behind a translucent colour, in points.
const CHECKER: f32 = 4.0;

/// Straight RGBA to `Color32`, premultiplying exactly once and at the last moment.
#[must_use]
pub fn to_color32(rgba: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], rgba[3])
}

/// `#RRGGBB`, or `#RRGGBBAA` when the colour is not opaque.
///
/// Upper case, because a hex colour is read as a code rather than as a word and
/// mixed case makes two spellings of one value.
#[must_use]
pub fn to_hex(rgba: [u8; 4]) -> String {
    if rgba[3] == 255 {
        format!("#{:02X}{:02X}{:02X}", rgba[0], rgba[1], rgba[2])
    } else {
        format!(
            "#{:02X}{:02X}{:02X}{:02X}",
            rgba[0], rgba[1], rgba[2], rgba[3]
        )
    }
}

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

fn field(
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
fn checker(painter: &egui::Painter, rect: Rect) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_opaque_colour_writes_six_digits_and_a_translucent_one_writes_eight() {
        assert_eq!(to_hex([0x1a, 0x2b, 0x3c, 0xff]), "#1A2B3C");
        assert_eq!(to_hex([0x1a, 0x2b, 0x3c, 0x80]), "#1A2B3C80");
    }

    #[test]
    fn a_translucent_colour_survives_the_trip_to_the_painter() {
        // The reason the boundary is straight RGBA: premultiplying LOSES the colour.
        // 25% red is (255,0,0,64) straight; premultiplied it is (64,0,0,64), and a
        // picker reading that back would show a dark red at full opacity.
        let straight = [255, 0, 0, 64];
        let painted = to_color32(straight);
        assert_eq!(painted.a(), 64);
        assert_eq!(to_hex(straight), "#FF000040");
    }

    #[test]
    fn every_swatch_in_a_row_gets_a_name_of_its_own() {
        // Two chips of the same colour would collide; two of different colours must
        // not. The name carries the hex for exactly that reason.
        let a = format!("Dolgu rengi {}", to_hex([0, 0, 0, 255]));
        let b = format!("Dolgu rengi {}", to_hex([255, 255, 255, 255]));
        assert_ne!(a, b);
    }

    /// The module's entire reason to exist (top doc comment): premultiplying LOSES the
    /// colour. `Color32::to_srgba_unmultiplied` is `Color32`'s own published inverse of
    /// `from_rgba_unmultiplied` (its rustdoc names the same "small rounding errors" epaint's
    /// own test tolerates up to 3-per-channel for) -- round-tripping through it is a
    /// closed-form check, not a literal pinned from today's output. A genuinely straight
    /// conversion recovers the input to within that noise; a counterfeit that swapped in
    /// `from_rgba_premultiplied` (storing the bytes as-is, doing no math at all) does not,
    /// by tens of levels, not rounding noise.
    #[test]
    fn to_color32_recovers_the_straight_value_a_picker_would_read_back() {
        let alphas = [40u8, 64, 100, 127, 150, 191, 200];
        let colours: [[u8; 3]; 6] = [
            [12, 200, 90],
            [128, 128, 128],
            [200, 150, 80],
            [180, 20, 220],
            [33, 66, 99],
            [90, 10, 40],
        ];
        for alpha in alphas {
            for [r, g, b] in colours {
                let rgba = [r, g, b, alpha];
                let recovered = to_color32(rgba).to_srgba_unmultiplied();
                for ch in 0..3 {
                    let diff = i16::from(recovered[ch]) - i16::from(rgba[ch]);
                    assert!(
                        diff.abs() <= 3,
                        "channel {ch} of {rgba:?} round-tripped to {recovered:?} (diff {diff}) \
                         -- to_color32 must store the STRAIGHT colour, not a premultiplied one"
                    );
                }
            }
        }
    }

    /// `checker`'s own contract (its doc comment): a translucent chip seats its fill on a
    /// panel-coloured backdrop, chequered in cells that alternate starting DARK at the
    /// rect's own top-left corner (row 0 + col 0 is even). A specimen that never calls
    /// `checker` for `alpha < 255`, that drops the backdrop fill, or that inverts the
    /// parity so the corner cell reads as background instead of dark, all paint a
    /// translucent chip that is visually just a solid fill -- exactly the "50% black chip
    /// reads as a grey chip" failure the checkerboard exists to prevent.
    #[test]
    fn a_translucent_swatch_paints_a_checkerboard_seated_on_its_own_backdrop_dark_in_the_corner() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let theme = palette::current();
        let backdrop = theme.panel;
        let dark = palette::at_alpha(theme.fg, 36);
        let input = || egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(200.0, 200.0),
            )),
            ..Default::default()
        };

        let opaque_output = ctx.run(input(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                swatch(ui, [10, 20, 30, 255], SWATCH, false, "Opaque");
            });
        });
        let chip_rect = std::cell::Cell::new(Rect::NOTHING);
        let translucent_output = ctx.run(input(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let resp = swatch(ui, [10, 20, 30, 128], SWATCH, false, "Translucent");
                chip_rect.set(resp.rect);
            });
        });

        assert!(
            translucent_output.shapes.len() > opaque_output.shapes.len(),
            "a translucent swatch must paint strictly more shapes than an opaque one (the \
             checkerboard) -- a specimen that never calls `checker` for alpha < 255 paints the \
             same count"
        );

        let rect = chip_rect.get();
        let has_backdrop = translucent_output.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Rect(r) if r.fill == backdrop
                && (r.rect.width() - rect.width()).abs() < 0.5
                && (r.rect.height() - rect.height()).abs() < 0.5)
        });
        assert!(
            has_backdrop,
            "no panel-coloured backdrop the size of the chip -- the checker's own seat is \
             missing"
        );

        let corner = Rect::from_min_size(rect.min, egui::vec2(CHECKER, CHECKER));
        let has_dark_corner = translucent_output.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Rect(r) if r.fill == dark
                && (r.rect.min - corner.min).length() < 0.5)
        });
        assert!(
            has_dark_corner,
            "the cell at the chip's own top-left corner must be the DARK cell (row 0 + col 0 \
             is even) -- a parity flip paints light there instead, indistinguishable from a \
             solid fill at a glance"
        );
    }

    /// A selected chip's accent ring is what tells the user their click landed, and it must
    /// keep winning once the pointer lingers there — the ring branch checks `selected`
    /// FIRST for exactly this reason (see `swatch`'s own comment on the ring). Swap the
    /// branch order and a chip you just clicked visually "unselects" itself the instant you
    /// don't move the mouse away.
    #[test]
    fn a_selected_chip_keeps_its_accent_ring_even_while_hovered() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let theme = palette::current();
        let input = |events: Vec<egui::Event>| egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(200.0, 200.0),
            )),
            events,
            ..Default::default()
        };
        let rect_cell = std::cell::Cell::new(Rect::NOTHING);
        let _ = ctx.run(input(vec![]), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let resp = swatch(ui, [10, 20, 30, 255], SWATCH, true, "Selected");
                rect_cell.set(resp.rect);
            });
        });
        let center = rect_cell.get().center();
        let hover_output = ctx.run(input(vec![egui::Event::PointerMoved(center)]), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                swatch(ui, [10, 20, 30, 255], SWATCH, true, "Selected");
            });
        });
        let has_accent_ring = hover_output.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Rect(r)
                if r.stroke.color == theme.accent && (r.stroke.width - 2.0).abs() < 0.01)
        });
        assert!(
            has_accent_ring,
            "a selected+hovered chip must still paint the 2pt accent ring, not the 1pt hover ring"
        );
    }

    /// `swatch` must allocate the SIZE it was given, not silently fall back to the shared
    /// [`SWATCH`] constant every call site happens to use today — the parameter exists so a
    /// caller can paint a bigger preview chip, and a specimen that ignores it looks correct
    /// in every screen that never asks for a non-default size.
    #[test]
    fn swatch_allocates_the_size_it_is_given_not_the_shared_constant() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let rect_cell = std::cell::Cell::new(Rect::NOTHING);
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(200.0, 200.0),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let resp = swatch(ui, [1, 2, 3, 255], 2.0 * SWATCH, false, "Big");
                    rect_cell.set(resp.rect);
                });
            },
        );
        let width = rect_cell.get().width();
        assert!(
            (width - 2.0 * SWATCH).abs() < 0.01,
            "swatch must allocate the caller's `size` ({}), not the SWATCH constant ({SWATCH}); \
             got {width}",
            2.0 * SWATCH
        );
    }

    /// The a11y sweep (`crate::testing::accessibility::assert_every_control_named`) only asks "is this control
    /// named at all" — it would pass a swatch that ignores its `label` argument and
    /// announces a constant, or one whose `selected` flag is silently inverted. Pin the
    /// CONTENT: the node's accessible name must be the caller's label verbatim, and its
    /// toggled state must track `selected`, not its opposite.
    #[cfg(feature = "accesskit")]
    #[test]
    fn swatch_reports_its_own_label_and_the_actual_selected_state() {
        let selected_tree = crate::testing::accessibility::tree_of(|ui| {
            swatch(ui, [10, 20, 30, 255], SWATCH, true, "Fill colour #0A141E");
        });
        let unselected_tree = crate::testing::accessibility::tree_of(|ui| {
            swatch(ui, [10, 20, 30, 255], SWATCH, false, "Fill colour #0A141E");
        });
        let toggled_of = |tree: &egui::accesskit::TreeUpdate| {
            tree.nodes
                .iter()
                .find(|(_, node)| node.label() == Some("Fill colour #0A141E"))
                .map(|(_, node)| node.toggled())
                .expect("a control labelled exactly \"Fill colour #0A141E\" must exist")
        };
        assert_eq!(
            toggled_of(&selected_tree),
            Some(egui::accesskit::Toggled::True),
            "a selected swatch must report toggled=true"
        );
        assert_eq!(
            toggled_of(&unselected_tree),
            Some(egui::accesskit::Toggled::False),
            "an unselected swatch must report toggled=false"
        );
    }

    /// Same contract as [`swatch_reports_its_own_label_and_the_actual_selected_state`], for
    /// the sibling control: `none_swatch`'s `selected` flag must reach the accessibility
    /// tree the right way round, not inverted.
    #[cfg(feature = "accesskit")]
    #[test]
    fn none_swatch_reports_the_actual_selected_state() {
        let selected_tree = crate::testing::accessibility::tree_of(|ui| {
            none_swatch(ui, SWATCH, true, "No fill");
        });
        let unselected_tree = crate::testing::accessibility::tree_of(|ui| {
            none_swatch(ui, SWATCH, false, "No fill");
        });
        let toggled_of = |tree: &egui::accesskit::TreeUpdate| {
            tree.nodes
                .iter()
                .find(|(_, node)| node.label() == Some("No fill"))
                .map(|(_, node)| node.toggled())
                .expect("a control labelled exactly \"No fill\" must exist")
        };
        assert_eq!(
            toggled_of(&selected_tree),
            Some(egui::accesskit::Toggled::True),
            "a selected none_swatch must report toggled=true"
        );
        assert_eq!(
            toggled_of(&unselected_tree),
            Some(egui::accesskit::Toggled::False),
            "an unselected none_swatch must report toggled=false"
        );
    }

    /// `swatch_row` returns `Some(colour)` only for the colour actually clicked, and `None`
    /// otherwise — not "whichever chip painted last", the cheapest counterfeit: drop the
    /// `.clicked()` check and unconditionally overwrite `picked` on every iteration.
    #[test]
    fn swatch_row_reports_only_the_colour_actually_clicked() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let colors = [[255u8, 0, 0, 255], [0u8, 255, 0, 255], [0u8, 0, 255, 255]];
        let raw = |events: Vec<egui::Event>| egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(300.0, 100.0),
            )),
            events,
            ..Default::default()
        };
        let top_left = std::cell::Cell::new(egui::Pos2::ZERO);

        let mut result = Some(colors[0]);
        let _ = ctx.run(raw(vec![]), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                top_left.set(ui.next_widget_position());
                result = swatch_row(ui, &colors, None, "Fill");
            });
        });
        assert_eq!(
            result, None,
            "an untouched row must report nothing picked, not the last colour iterated"
        );

        // The SECOND chip's centre: one SWATCH plus one gap in from the row's left edge.
        let second_center =
            top_left.get() + egui::vec2(SWATCH + SWATCH_GAP + SWATCH / 2.0, SWATCH / 2.0);
        let button = |pressed: bool| egui::Event::PointerButton {
            pos: second_center,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = ctx.run(raw(vec![button(true)]), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                result = swatch_row(ui, &colors, None, "Fill");
            });
        });
        let _ = ctx.run(raw(vec![button(false)]), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                result = swatch_row(ui, &colors, None, "Fill");
            });
        });

        assert_eq!(
            result,
            Some(colors[1]),
            "clicking the SECOND chip must report exactly that colour, not the last one \
             iterated nor a stale value from a dropped `.clicked()` check"
        );
    }

    /// `swatch_row`'s doc comment fixes the word order: `"{name} {hex}"`, not the reverse —
    /// every app's screen reader announces "Dolgu rengi #1A1A1A" consistently across the
    /// whole kit, and a swapped format string is invisible to the existing a11y sweep
    /// (which only checks a name is present, never its shape).
    #[cfg(feature = "accesskit")]
    #[test]
    fn swatch_row_names_each_chip_name_first_then_hex() {
        let tree = crate::testing::accessibility::tree_of(|ui| {
            let _ = swatch_row(ui, &[[0x1a, 0x1a, 0x1a, 0xff]], None, "Dolgu rengi");
        });
        let labels: Vec<&str> = tree.nodes.iter().filter_map(|(_, n)| n.label()).collect();
        assert!(
            labels.contains(&"Dolgu rengi #1A1A1A"),
            "expected a control labelled \"Dolgu rengi #1A1A1A\"; got {labels:?}"
        );
    }

    /// The chip matching `selected` must be the ONE toggled control in the row — not zero
    /// (a comparison silently replaced with `false`) and not more than one.
    #[cfg(feature = "accesskit")]
    #[test]
    fn swatch_row_marks_exactly_the_selected_chip_as_toggled() {
        let colors = [[10u8, 20, 30, 255], [40u8, 50, 60, 255]];
        let tree = crate::testing::accessibility::tree_of(|ui| {
            let _ = swatch_row(ui, &colors, Some(colors[1]), "Fill");
        });
        let toggled_true = tree
            .nodes
            .iter()
            .filter(|(_, n)| n.toggled() == Some(egui::accesskit::Toggled::True))
            .count();
        assert_eq!(
            toggled_true, 1,
            "exactly the chip matching the passed-in `selected` colour must report toggled=true"
        );
    }

    /// `(width - 12.0).max(40.0)` is a FLOOR: the field widens with its lane and is only
    /// ever clamped UP to 40, never down. Swap `.max` for `.min` (or ignore `width`
    /// entirely and hardcode the shell's own room) and a lane far wider than 52pt still
    /// gets a field crushed toward 40 — a regression no existing test could see, because
    /// nothing exercised `hex_field` at more than one width.
    #[test]
    fn hex_field_grows_with_its_lane_but_never_below_the_floor() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut text = String::new();
        let width_at = |ctx: &egui::Context, text: &mut String, width: f32| {
            let cell = std::cell::Cell::new(Rect::NOTHING);
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(400.0, 80.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let resp = hex_field(ui, text, width, "Fill hex");
                        cell.set(resp.rect);
                    });
                },
            );
            cell.get().width()
        };
        let narrow = width_at(&ctx, &mut text, 44.0);
        let wide = width_at(&ctx, &mut text, 300.0);
        assert!(
            wide > narrow + 100.0,
            "a hex field given a 300pt lane must be visibly wider than one given a 44pt lane \
             (narrow={narrow}, wide={wide}) -- a flipped or dropped clamp caps every field \
             near the 40pt floor regardless of the lane"
        );
    }

    /// `hex_field` owns the shell; the caller owns the accessible label (module doc). A
    /// specimen that hardcodes its own string instead of forwarding `accessible_label`
    /// would still pass the crate's a11y sweep (the control IS named, just not with what
    /// the caller asked for) — pin the actual content.
    #[cfg(feature = "accesskit")]
    #[test]
    fn hex_field_carries_the_callers_accessible_label() {
        let mut text = String::new();
        let tree = crate::testing::accessibility::tree_of(|ui| {
            let _ = hex_field(ui, &mut text, 120.0, "Dolgu hex kodu");
        });
        let labels: Vec<&str> = tree.nodes.iter().filter_map(|(_, n)| n.label()).collect();
        assert!(
            labels.contains(&"Dolgu hex kodu"),
            "expected the field's accessible name to be the caller's own label; got {labels:?}"
        );
    }
}
