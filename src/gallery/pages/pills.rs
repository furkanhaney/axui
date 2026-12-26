use crate::app::hosted::Ui;
use crate::design::icons::Icon;
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};
use crate::surface::Ink;

pub(super) const PAGE: Page = Page {
    id: "pills",
    title: "Tags and bars",
    group: Group::Data,
    icon: Icon::Classify,
    summary: "Small readouts for cards and rows. A tag says how something stands, in a word \
              or a figure. Reach for a bar when a quantity has a total to be compared \
              against, and a tag when it does not.",
    api: &["Ui::tag", "Ui::progress"],
    egui: &[
        "components::count_pill",
        "components::count_pill_width",
        "components::meter_pill",
        "components::score_pill",
        "components::PillGlyph",
        "components::info_meter",
        "components::split_ink_label",
        "components::MeterInk",
        "components::badge_capsule",
        "components::badge_w",
        "components::PluginBadge",
        "components::BadgeTier",
        "components::metric::resource_header",
        "components::metric::dial_row",
    ],
    accessibility: &[
        "A tag is read as the text it shows; its ink says nothing by itself.",
        "A bar is announced as progress, with the reading in it.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "tags",
            title: "Tags",
            about: "In the ink of what they mean.",
            run: Part(tags),
        },
        Example {
            id: "bar",
            title: "A bar with its reading",
            about: "The words change ink where the bar ends, so they can always be read.",
            run: Part(bar),
        },
    ],
    source: include_str!("pills.rs"),
};

// example: tags
fn tags(ui: &mut Ui<'_>, _state: &mut State) {
    ui.row(|ui| {
        ui.tag("Private", Ink::DIM);
        ui.tag("12/12", Ink::GOOD);
        ui.tag("Old", Ink::WARN);
        ui.tag("Failing", Ink::DANGER);
    });
}
// end

// example: bar
fn bar(ui: &mut Ui<'_>, state: &mut State) {
    let used = state.whole("used", 40);
    ui.amount("Used", used, 0..=100, 1, |v| format!("{v}%"));
    let reading = format!("{used}% of 512 GB");
    ui.progress(320.0, *used as f32 / 100.0, &reading);
}
// end
