use egui::Ui;

use crate::components::stat::{self, Stat};
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "stats",
    title: "Stat strip",
    group: Group::Data,
    icon: Icon::Stats,
    summary: "A row of figures with short labels for a page's summary. It wraps to more \
              rows rather than squeezing numbers; a value that is not a measurement \
              (a dash, \"none\") is drawn quietly.",
    api: &[
        "components::stat::strip",
        "components::stat::strip_in",
        "components::stat::Stat",
        "components::stat::height",
    ],
    accessibility: &[
        "The whole strip is one accessible object, read once in order: \"Apps: 22, Failing: 0\".",
    ],
    playground: None,
    examples: &[
        Example {
            id: "summary",
            title: "Summary row",
            about: "Emphasis comes from the value itself.",
            run: summary,
        },
        Example {
            id: "forced",
            title: "Forced emphasis",
            about: "A best of zero is still a real reading; say so with active().",
            run: forced,
        },
    ],
    source: include_str!("stats.rs"),
};

// example: summary
fn summary(ui: &mut Ui, _state: &mut State) {
    stat::strip(
        ui,
        &[
            Stat::new("22", "Apps"),
            Stat::new("1,931", "Tests"),
            Stat::new("0", "Failing"),
            Stat::new("—", "Coverage"),
        ],
    );
}
// end

// example: forced
fn forced(ui: &mut Ui, _state: &mut State) {
    stat::strip(
        ui,
        &[
            Stat::new("0", "Best").active(true),
            Stat::new("12", "Played"),
        ],
    );
}
// end
