use egui::Ui;

use crate::components::level::{self, Level, Step};
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "levels",
    title: "Level badge",
    group: Group::Data,
    icon: Icon::Gem,
    summary: "A game's level and how far it has come, in one capsule: the word, the \
              number, a hairline, then the level's steps as cells (a plain bar once they \
              are too many to tell apart) and as a count. Arrows either side of the \
              number go to the level before and after when levels can be revisited.",
    api: &[
        "components::level::capsule",
        "components::level::capsule_in",
        "components::level::width",
        "components::level::Level",
        "components::level::Step",
        "components::level::LevelResponse",
        "components::level::HEIGHT",
    ],
    accessibility: &[
        "The capsule is one progress indicator named by `accessible_name`, e.g. \"Level 3, 5 of 24\".",
        "Each arrow is a button named by its label; a shut one stays in place, faint, and says why in its tooltip.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "climb",
            title: "A level that only climbs",
            about: "No arrows: the number goes up as levels are finished.",
            run: climb,
        },
        Example {
            id: "revisit",
            title: "Levels to revisit",
            about: "Arrows to the level before and after; the one ahead stays shut until this level is finished.",
            run: revisit,
        },
        Example {
            id: "many",
            title: "Many steps",
            about: "Eighty steps are too thin to tell apart, so they draw as one bar.",
            run: many,
        },
    ],
    source: include_str!("levels.rs"),
};

// example: climb
fn climb(ui: &mut Ui, _state: &mut State) {
    level::capsule(
        ui,
        &Level {
            label: "LEVEL",
            level: 12,
            done: 9,
            total: 24,
            accessible_name: "Level 12, 9 of 24",
            steps: None,
        },
    );
}
// end

// example: revisit
fn revisit(ui: &mut Ui, state: &mut State) {
    let best = 4;
    let at = *state.count("level", 3) as u32;
    let done = if at < best { 8 } else { 3 };
    let name = format!("Level {at}, {done} of 8");
    let r = level::capsule(
        ui,
        &Level {
            label: "LEVEL",
            level: at,
            done,
            total: 8,
            accessible_name: &name,
            steps: Some([
                Step {
                    open: at > 1,
                    label: "Previous level",
                },
                Step {
                    open: at < best,
                    label: if at < best {
                        "Next level"
                    } else {
                        "Finish this level first"
                    },
                },
            ]),
        },
    );
    if let Some(step) = r.step {
        *state.count("level", 3) = (at as i32 + step) as usize;
    }
}
// end

// example: many
fn many(ui: &mut Ui, _state: &mut State) {
    level::capsule(
        ui,
        &Level {
            label: "LEVEL",
            level: 30,
            done: 52,
            total: 80,
            accessible_name: "Level 30, 52 of 80",
            steps: None,
        },
    );
}
// end
