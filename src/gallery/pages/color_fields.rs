use crate::app::hosted::Ui;
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "color-fields",
    title: "Color fields",
    group: Group::Inputs,
    icon: Icon::Pen,
    summary: "A color the person chooses: a chip that opens a picker. Colors are plain red, \
              green and blue, with opacity beside them where it is asked for, so editing \
              never loses what a see-through color was.",
    api: &["Ui::color", "Ui::color_and_opacity"],
    egui: &[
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
    accessibility: &["The chip announces its name, with the color in hexadecimal as its value."],
    playground: None,
    examples: &[
        Example {
            id: "opaque",
            title: "A color",
            about: "Click the chip to change it.",
            run: Part(opaque),
        },
        Example {
            id: "alpha",
            title: "One that may be see-through",
            about: "A checkerboard shows through.",
            run: Part(alpha),
        },
    ],
    source: include_str!("color_fields.rs"),
};

// example: opaque
fn opaque(ui: &mut Ui<'_>, state: &mut State) {
    let kept = state.color("fill", [0x4C, 0x7B, 0xF4, 255]);
    let mut rgb = [kept[0], kept[1], kept[2]];
    if ui.color("Fill", &mut rgb) {
        kept[..3].copy_from_slice(&rgb);
    }
    let [r, g, b] = rgb;
    ui.text(Token::Mono, format!("#{r:02X}{g:02X}{b:02X}"));
}
// end

// example: alpha
fn alpha(ui: &mut Ui<'_>, state: &mut State) {
    let glass = state.color("glass", [0xE5, 0x48, 0x4D, 128]);
    ui.color_and_opacity("Glass", glass);
    ui.text(
        Token::Metadata,
        format!("{}% opaque", glass[3] as u32 * 100 / 255),
    );
}
// end
