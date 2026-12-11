use egui::Ui;

use crate::components as kit;
use crate::components::labels::A11y;
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "color-fields",
    title: "Color fields",
    group: Group::Inputs,
    icon: Icon::Pen,
    summary: "Controls for choosing colours: a picker chip with channel fields, swatch \
              rows, a \"no paint\" chip and a hex field. Colours cross the API as \
              straight `[u8; 4]` RGBA so editing never loses them to premultiplication.",
    api: &[
        "components::color::color_field",
        "components::color::hex_field",
        "components::color::none_swatch",
        "components::color::swatch",
        "components::color::swatch_row",
        "components::color::to_color32",
        "components::color::to_hex",
        "components::color::SWATCH",
        "components::color::SWATCH_GAP",
    ],
    accessibility: &[
        "`color_field` announces its name with the current hex as its value.",
        "Swatches are toggles; their label must say which colour they are, and `swatch_row` appends the hex to each name.",
        "A `none_swatch` is a separate control from a fully transparent swatch.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "field",
            title: "Color field",
            about: "Click the chip to edit red, green, blue and alpha.",
            run: field,
        },
        Example {
            id: "row",
            title: "Swatch row",
            about: "A palette with a no-paint chip; the row returns the colour clicked.",
            run: row,
        },
        Example {
            id: "hex",
            title: "Hex field",
            about: "The `#` sits outside the field; the caller parses the text.",
            run: hex,
        },
        Example {
            id: "alpha",
            title: "Translucent colours",
            about: "A checkerboard shows through; `to_hex` writes eight digits.",
            run: alpha,
        },
    ],
    source: include_str!("color_fields.rs"),
};

const PALETTE: [[u8; 4]; 5] = [
    [0x1A, 0x1A, 0x1A, 255],
    [0xE5, 0x48, 0x4D, 255],
    [0xF7, 0xB5, 0x3C, 255],
    [0x3E, 0xB4, 0x89, 255],
    [0x4C, 0x7B, 0xF4, 255],
];

// example: field
fn field(ui: &mut Ui, state: &mut State) {
    let hex = state.text("color-fields rgba").clone();
    let mut rgba = [0x4C, 0x7B, 0xF4, 255];
    if let Ok(v) = u32::from_str_radix(hex.trim_start_matches('#'), 16) {
        rgba = [(v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8, v as u8];
    }
    if kit::color::color_field(ui, &mut rgba, A11y("Accent")).changed() {
        *state.text("color-fields rgba") = format!("{:08X}", u32::from_be_bytes(rgba));
    }
    ui.label(kit::color::to_hex(rgba));
}
// end

// example: row
fn row(ui: &mut Ui, state: &mut State) {
    // Index 5 is "no fill"; 0..5 are palette entries.
    let picked = state.pick("color-fields picked");
    ui.horizontal(|ui| {
        if kit::color::none_swatch(ui, kit::color::SWATCH, *picked == PALETTE.len(), "No fill")
            .clicked()
        {
            *picked = PALETTE.len();
        }
        let selected = PALETTE.get(*picked).copied();
        if let Some(rgba) = kit::color::swatch_row(ui, &PALETTE, selected, "Fill") {
            *picked = PALETTE.iter().position(|c| *c == rgba).unwrap_or(0);
        }
    });
}
// end

// example: hex
fn hex(ui: &mut Ui, state: &mut State) {
    let text = state.text("color-fields hex");
    kit::color::hex_field(ui, text, 120.0, "Hex colour");
    if let (6, Ok(v)) = (text.len(), u32::from_str_radix(text, 16)) {
        let rgba = [(v >> 16) as u8, (v >> 8) as u8, v as u8, 255];
        kit::color::swatch(
            ui,
            rgba,
            40.0,
            false,
            &format!("Parsed {}", kit::color::to_hex(rgba)),
        );
    }
}
// end

// example: alpha
fn alpha(ui: &mut Ui, _state: &mut State) {
    let colors = [
        [0xE5, 0x48, 0x4D, 255],
        [0xE5, 0x48, 0x4D, 128],
        [0xE5, 0x48, 0x4D, 40],
    ];
    for rgba in colors {
        ui.horizontal(|ui| {
            kit::color::swatch(
                ui,
                rgba,
                kit::color::SWATCH,
                false,
                &kit::color::to_hex(rgba),
            );
            ui.label(kit::color::to_hex(rgba));
        });
    }
}
// end
