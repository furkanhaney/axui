//! Axui's own documentation pages: one [`Page`] per component or design
//! foundation, each with live [`Example`]s whose shown source IS the code that
//! runs. The Components app draws these; they live here so a component and its
//! page change in the same commit.
//!
//! An example is a plain function in its page's file, fenced by marker comments:
//!
//! ```text
//! // example: primary
//! fn primary(ui: &mut Ui<'_>, state: &mut State) { … }
//! // end
//! ```
//!
//! The examples are written as apps are: against [`Ui`] and [`Context`], with
//! no toolkit in sight. A page's `egui` list names the same parts for an app
//! that draws with egui itself.
//!
//! [`Page::source_of`] cuts that fence out of the page file's own text
//! (`include_str!`), so the snippet a reader copies cannot drift from the
//! demo they just clicked. A test fails when an example has no fence.

use std::collections::HashMap;

use crate::app::hosted::{Caret, Context, Ui};
use crate::components::shell::ShellState;
use crate::design::icons::Icon;

mod pages;

/// Where a page sits in the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    Foundations,
    Layout,
    Navigation,
    Actions,
    Inputs,
    Selection,
    Overlays,
    Data,
}

impl Group {
    pub const ALL: [Self; 8] = [
        Self::Foundations,
        Self::Layout,
        Self::Navigation,
        Self::Actions,
        Self::Inputs,
        Self::Selection,
        Self::Overlays,
        Self::Data,
    ];

    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Foundations => "Foundations",
            Self::Layout => "Layout",
            Self::Navigation => "Navigation",
            Self::Actions => "Actions",
            Self::Inputs => "Inputs",
            Self::Selection => "Selection",
            Self::Overlays => "Overlays",
            Self::Data => "Data",
        }
    }
}

/// How an example is shown.
#[derive(Clone, Copy)]
pub enum Run {
    /// A part of a page, drawn where the reader is.
    Part(fn(&mut Ui<'_>, &mut State)),
    /// What a whole window is made of, such as a sidebar: it needs the window
    /// to itself.
    Window(fn(&Context<'_>, &mut State)),
}

/// One live demonstration on a page.
pub struct Example {
    /// The fence name in the page file: `// example: <id>`.
    pub id: &'static str,
    pub title: &'static str,
    /// One or two sentences: when to reach for this configuration.
    pub about: &'static str,
    pub run: Run,
}

/// One documentation page.
pub struct Page {
    /// Stable id, for links and saved selection.
    pub id: &'static str,
    pub title: &'static str,
    pub group: Group,
    pub icon: Icon,
    /// What it is and when to use it.
    pub summary: &'static str,
    /// The public items this page documents: methods of `Ui` and `Context`, and
    /// paths under `axui::`. The coverage tests count what no page names.
    pub api: &'static [&'static str],
    /// The same for an app that draws with egui, as paths under `axui::`.
    pub egui: &'static [&'static str],
    /// What a screen reader or keyboard user gets.
    pub accessibility: &'static [&'static str],
    /// Knobs and the component they drive; its code is not shown.
    pub playground: Option<fn(&mut Ui<'_>, &mut State)>,
    pub examples: &'static [Example],
    /// The page file's own text, for [`Page::source_of`].
    pub source: &'static str,
}

impl Page {
    /// The example's function, exactly as written in the page file, without
    /// the fence comments. `None` when the fence is missing (a test forbids it).
    #[must_use]
    pub fn source_of(&self, example: &Example) -> Option<&'static str> {
        fenced(self.source, example.id)
    }
}

fn fenced(source: &'static str, id: &str) -> Option<&'static str> {
    let open = format!("// example: {id}\n");
    let start = source.find(&open)? + open.len();
    let len = source[start..].find("// end")?;
    Some(source[start..start + len].trim_end())
}

/// Every page, in sidebar order (grouped, then as listed).
#[must_use]
pub fn pages() -> &'static [Page] {
    pages::ALL
}

/// The page with this id.
#[must_use]
pub fn page(id: &str) -> Option<&'static Page> {
    pages().iter().find(|page| page.id == id)
}

/// The values examples edit, kept by the app between frames. Named by the
/// example so the shown code reads like an app's own fields
/// (`state.text("name")` is "your `name: String`").
#[derive(Default)]
pub struct State {
    texts: HashMap<&'static str, String>,
    flags: HashMap<&'static str, bool>,
    numbers: HashMap<&'static str, f64>,
    picks: HashMap<&'static str, usize>,
    wholes: HashMap<&'static str, i32>,
    colors: HashMap<&'static str, [u8; 4]>,
    documents: HashMap<&'static str, (String, Caret)>,
    filters: Option<ShellState>,
}

impl State {
    pub fn text(&mut self, key: &'static str) -> &mut String {
        self.texts.entry(key).or_default()
    }

    pub fn flag(&mut self, key: &'static str) -> &mut bool {
        self.flags.entry(key).or_default()
    }

    pub fn number(&mut self, key: &'static str, start: f64) -> &mut f64 {
        self.numbers.entry(key).or_insert(start)
    }

    pub fn pick(&mut self, key: &'static str) -> &mut usize {
        self.picks.entry(key).or_default()
    }

    /// A whole-number value that starts at `start` (a count, a step).
    pub fn count(&mut self, key: &'static str, start: usize) -> &mut usize {
        self.picks.entry(key).or_insert(start)
    }

    pub fn whole(&mut self, key: &'static str, start: i32) -> &mut i32 {
        self.wholes.entry(key).or_insert(start)
    }

    /// Red, green, blue and opacity.
    pub fn color(&mut self, key: &'static str, start: [u8; 4]) -> &mut [u8; 4] {
        self.colors.entry(key).or_insert(start)
    }

    /// A long text and where the person is in it.
    pub fn document(&mut self, key: &'static str, start: &str) -> &mut (String, Caret) {
        self.documents
            .entry(key)
            .or_insert_with(|| (start.to_owned(), Caret::default()))
    }

    /// What is typed and picked in a band of filters.
    pub fn filters(&mut self) -> &mut ShellState {
        self.filters.get_or_insert_with(|| ShellState::new(0))
    }
}

#[cfg(test)]
pub(crate) mod tests;
