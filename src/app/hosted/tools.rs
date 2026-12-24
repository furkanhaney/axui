//! Toolbar parts that carry more than one word or more than one action.
use super::backend::Control;
use super::Ui;
use crate::components::controls::{SPLIT_GAP, SPLIT_ICON, SPLIT_PAD, SPLIT_SUFFIX_W};
use crate::components::labels::assert_visible_label_in_name;
use crate::components::{BAND_CHIP_COUNT_GAP, BAND_CHIP_PAD};
use crate::design::icons::Icon;
use crate::design::typography;
use crate::surface::Style;

/// A capsule that is one of several filters: see [`Ui::chip_with`].
#[derive(Clone, Copy, Debug)]
pub struct Chip<'a> {
    pub(super) label: &'a str,
    pub(super) name: Option<&'a str>,
    pub(super) count: Option<&'a str>,
}
impl<'a> Chip<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            name: None,
            count: None,
        }
    }
    /// What a screen reader says, where that is more than the label: "Show
    /// completed" for "Completed". The label must be part of it, so that it can
    /// be spoken to press the chip.
    #[must_use]
    pub fn named(self, name: &'a str) -> Self {
        Self {
            name: Some(name),
            ..self
        }
    }
    /// How many things it stands for, a step dimmer after the label.
    #[must_use]
    pub fn count(self, count: &'a str) -> Self {
        Self {
            count: Some(count),
            ..self
        }
    }
    /// What is heard: its name, and then its count.
    pub(super) fn heard(&self) -> String {
        let name = self.name.unwrap_or(self.label);
        match self.count {
            Some(count) => format!("{name} {count}"),
            None => name.to_owned(),
        }
    }
}

/// A choice from a list, for [`Ui::choose`].
#[derive(Clone, Copy, Debug)]
pub struct Choice<'a> {
    pub(super) label: &'a str,
    pub(super) options: &'a [&'a str],
    pub(super) chosen: Option<usize>,
    pub(super) missing: &'a str,
    pub(super) about: &'a [&'a str],
    pub(super) why: Option<&'a str>,
    pub(super) wide: bool,
}

impl<'a> Choice<'a> {
    /// `label` is what is chosen, for a screen reader; the closed control shows
    /// the option that is in effect.
    #[must_use]
    pub const fn new(label: &'a str, options: &'a [&'a str], chosen: Option<usize>) -> Self {
        Self {
            label,
            options,
            chosen,
            missing: "",
            about: &[],
            why: None,
            wide: false,
        }
    }
    /// It fills the width there is, as in a narrow panel. Otherwise it stops at
    /// 240 points.
    #[must_use]
    pub const fn wide(mut self) -> Self {
        self.wide = true;
        self
    }
    /// What stands in while none is chosen.
    #[must_use]
    pub const fn missing(mut self, missing: &'a str) -> Self {
        self.missing = missing;
        self
    }
    /// What each option does, in their order, to read before one is chosen.
    #[must_use]
    pub const fn about(mut self, about: &'a [&'a str]) -> Self {
        self.about = about;
        self
    }
    /// While there is a reason `why`, it refuses and says it. It can still be
    /// reached, so nobody has to guess.
    #[must_use]
    pub const fn unless(mut self, why: Option<&'a str>) -> Self {
        self.why = why;
        self
    }
}

/// Two actions in one capsule, as a sort key and its direction: see
/// [`Ui::split_tool`].
#[derive(Clone, Copy, Debug)]
pub struct SplitTool<'a> {
    pub icon: Icon,
    pub label: &'a str,
    /// What a screen reader says for the first; the label must be part of it.
    pub name: &'a str,
    pub tooltip: &'a str,
    /// The second one's picture, accessible name and tooltip.
    pub end: (Icon, &'a str, &'a str),
    /// The first one is at least this wide, so that nothing moves when its
    /// label changes.
    pub least: f32,
}

/// Which half of a [`SplitTool`] was pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SplitPressed {
    pub main: bool,
    pub end: bool,
}

impl Ui<'_> {
    /// [`Ui::chip`] with a count or a longer accessible name.
    pub fn chip_with(&mut self, chip: Chip<'_>, selected: bool) -> bool {
        if let Some(name) = chip.name {
            assert_visible_label_in_name(chip.label, name);
        }
        self.0.press(Control::Chip { chip, selected }).clicked
    }
    /// The width [`Ui::chip_with`] takes, for a toolbar that leaves out what has no
    /// room.
    pub fn chip_width(&mut self, chip: Chip<'_>) -> f32 {
        let words = self.measure(Style::Control, 1.0, chip.label).0;
        let count = chip.count.map_or(0.0, |count| {
            BAND_CHIP_COUNT_GAP + self.measure(Style::Note, 1.0, count).0
        });
        words + count + BAND_CHIP_PAD
    }
    /// Keeps the words `draw` shows as they are while
    /// [`typography::set_no_text`] or [`typography::set_no_numbers`] blanks the
    /// rest of the page: for the switch that turns them back on.
    pub fn unveiled(&mut self, draw: impl FnOnce(&mut Ui<'_>)) {
        let armed = (typography::no_text(), typography::no_numbers());
        typography::set_no_text(false);
        typography::set_no_numbers(false);
        draw(self);
        typography::set_no_text(armed.0);
        typography::set_no_numbers(armed.1);
    }
    /// Two joined buttons. Inside [`Ui::menu`], answer its `main` and the menu
    /// drops from the pair.
    pub fn split_tool(&mut self, tool: SplitTool<'_>) -> SplitPressed {
        assert_visible_label_in_name(tool.label, tool.name);
        self.0.split_tool(tool)
    }
    /// The width [`Ui::split_tool`] takes.
    pub fn split_tool_width(&mut self, tool: SplitTool<'_>) -> f32 {
        let words = self.measure(Style::Control, 1.0, tool.label).0;
        tool.least
            .max(2.0 * SPLIT_PAD + SPLIT_ICON + SPLIT_GAP + words)
            + SPLIT_SUFFIX_W
    }
}
