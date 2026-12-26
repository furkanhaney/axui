//! The shell: the one band every Rasat app can wear under its title bar.
//!
//! Owner, 2026-09-07, looking at Studio's rail beside Melody: "Can we not take
//! all of this for Melody. A search bar, language selector, and even settings
//! and plugins tab at the bottom. We can settle on something that's amazing
//! for both apps and even lets them cross search." The design canvas ("Rasat
//! Shell") settled on the BAR: no rail, the top band is the shell. Left to
//! right, the app's mark and name, a SCOPE (a project in Studio, a language in
//! Melody), the WELL, and the app's PLACES as icon tabs.
//!
//! The well is empty. Owner: "I don't want any default or 'Search' or
//! something. Let the user type the first word. Make it an empty canvas. It's
//! just a bet by me. Cuz it's not search as they know it." No placeholder, no
//! magnifier, no shortcut badge: a capsule with a resting caret. What it
//! reaches is the search seam ([`crate::components::search`]): the app's own providers,
//! hits that are verb invocations, a closed kind vocabulary, and a hit whose
//! app is another app is a deep link the caller delivers over the verb socket.
//! Ctrl/Cmd+K puts the caret in the well from anywhere; Esc clears it.
//!
//! The scope is FACETS (owner, 2026-09-08, at a ten-language list with no
//! AI filter: "We need a great filter design that we can replicate across all
//! of Rasat … Atlas needs it too"). An app declares its filters as data: a
//! [`Facet`] has a name and options, the first option meaning all. Melody has
//! Language and Voice; Fitness has Side; Atlas has Kind (paint, polygon) and
//! Status, the chips its task page already draws inline. One grammar, two
//! densities: inline chips where there is room, and in the band one pill that
//! reads the active picks ("TR · AI", or the first facet's "all" when nothing
//! is narrowed) and opens a sheet with one row per facet, its options as
//! wrapped chips with counts. Picking a facet's first option clears it.
//!
//! The band paints and reports; it never acts. The caller answers a
//! [`ShellEvent`]: a facet pick, a place change, a query change (the same
//! text the app may also use as a plain filter), or a chosen hit.
use crate::components::search::Context;
use crate::components::search::Federator;
use crate::components::search::Hit;
use crate::components::search::Query;
use crate::design::geometry::Height;
use crate::design::icons::Icon;
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

/// The band's height: 16 pt taller than the title bar's [`crate::components::titlebar::HEIGHT`]
/// (32), because it holds [`CONTROL_H`] controls with 8 pt above and below, where the
/// title bar's chips are inset by a hairline. The two are adjacent chrome rows, not one.
pub const HEIGHT: f32 = 46.0;
/// The well's height and the scope pill's: the band's control size, the shared
/// [`Height::Control`] tier.
pub const CONTROL_H: f32 = Height::Control.pt();
/// The most hits the overlay shows.
pub const MAX_HITS: usize = 8;
pub(crate) const WELL_MIN_W: f32 = 240.0;
/// The well on a tight band: room for the first word, which is the bet.
pub(crate) const WELL_TIGHT_MIN_W: f32 = 110.0;
/// Under this band width the band is tight (a phone upright is 412 pt).
pub const TIGHT_W: f32 = 560.0;
/// The facet sheet's width: wide enough that ten language chips make two
/// rows, not ten.
pub(crate) const SHEET_MIN_W: f32 = 360.0;
pub(crate) const SHEET_MAX_W: f32 = 520.0;
pub(crate) const WELL_MAX_W: f32 = 560.0;

/// One filter the app offers: a name, its options with the first meaning
/// "all", and optionally a count per option (how many things each would
/// show), painted on the chips when given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facet {
    pub label: &'static str,
    pub options: Vec<String>,
    pub counts: Vec<usize>,
}

impl Facet {
    #[must_use]
    pub fn new(label: &'static str, options: Vec<String>) -> Self {
        Self {
            label,
            options,
            counts: Vec::new(),
        }
    }

    #[must_use]
    pub fn counted(mut self, counts: Vec<usize>) -> Self {
        self.counts = counts;
        self
    }
}

/// Facets and destinations integrated into a semantic well.
#[derive(Clone, Copy)]
pub struct Scope<'a> {
    pub label: &'a str,
    /// App-owned meaning of the filter button, such as language or license.
    pub icon: Icon,
    pub facets: &'a [Facet],
    pub picks: &'a [usize],
    pub places: &'a [Place],
    pub place: usize,
}

/// One of the app's places: an icon tab at the band's right. `label` is the
/// accessible name and the hover help; the band draws only the icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub icon: Icon,
    pub label: &'static str,
}

/// What the band reports. Never more than one per frame.
#[derive(Clone, Debug, PartialEq)]
pub enum ShellEvent {
    None,
    /// A facet was picked: (which facet, which option); option 0 is "all".
    Facet(usize, usize),
    /// A place tab was chosen.
    Place(usize),
    /// The app's mark (drawn when the band carries the name) was tapped: the
    /// app's own front. A compact page uses it for the place its first tab
    /// would have been (Melody: the shelf), so the mark is not a second copy
    /// of that tab's icon.
    Mark,
    /// The well's text changed; `ShellState::query` holds it.
    Query,
    /// Enter, or a click, on a hit.
    Hit(Hit),
}

/// The band's own state, kept by the app between frames.
#[derive(Clone, Debug, Default)]
pub struct ShellState {
    pub query: String,
    /// The pick per facet, in the caller's facet order; 0 is "all".
    pub picks: Vec<usize>,
    pub place: usize,
    pub scope_open: bool,
    /// The seam's answer to the current query, and the row the cursor is on.
    pub hits: Vec<Hit>,
    pub cursor: usize,
    /// The query the hits answer, so the seam is asked once per change.
    asked: String,
    asked_context: Option<Context>,
    /// Set by Ctrl/Cmd+K; the next frame moves the caret into the well.
    pub(crate) focus_well: bool,
    /// Whether the well held the caret last frame. Escape takes focus away
    /// before the band runs, so last frame's answer is the one that says
    /// whose Escape it was.
    pub(crate) focused: bool,
}

impl ShellState {
    #[must_use]
    pub fn new(place: usize) -> Self {
        Self {
            place,
            ..Self::default()
        }
    }

    /// Put the caret in the well on the next frame. Ctrl/Cmd+K does this from
    /// inside the band; an app calls it for its own gesture — the Store's `/`,
    /// which it had before the band and should not lose to it.
    pub const fn focus(&mut self) {
        self.focus_well = true;
    }

    /// The pick on facet `f`, 0 when never picked.
    #[must_use]
    pub fn pick(&self, f: usize) -> usize {
        self.picks.get(f).copied().unwrap_or(0)
    }

    pub fn set_pick(&mut self, f: usize, i: usize) {
        if self.picks.len() <= f {
            self.picks.resize(f + 1, 0);
        }
        self.picks[f] = i;
    }

    /// What the pill reads: the picked options joined, or the first facet's
    /// "all" when nothing is narrowed. Pure, so a test can check it.
    #[must_use]
    pub fn facet_label(&self, facets: &[Facet]) -> String {
        let picked: Vec<&str> = facets
            .iter()
            .enumerate()
            .filter_map(|(f, fc)| match self.pick(f) {
                0 => None,
                i => fc.options.get(i).map(String::as_str),
            })
            .collect();
        if picked.is_empty() {
            facets
                .first()
                .and_then(|f| f.options.first())
                .cloned()
                .unwrap_or_default()
        } else {
            picked.join(" · ")
        }
    }

    /// Request the well once, for an app-specific shortcut such as Find.
    pub fn request_focus(&mut self) {
        self.focus_well = true;
    }

    /// Focus from the last rendered frame, useful for a plain-query submit.
    #[must_use]
    pub fn focused(&self) -> bool {
        self.focused
    }

    pub fn clear(&mut self) {
        self.query.clear();
        self.hits.clear();
        self.cursor = 0;
        self.asked.clear();
        self.asked_context = None;
    }

    /// Ask again when either the query or its search scope changes.
    pub fn refresh(&mut self, fed: Option<&Federator>, ctx: &Context) {
        if self.asked == self.query && self.asked_context.as_ref() == Some(ctx) {
            return;
        }
        self.asked = self.query.clone();
        self.asked_context = Some(ctx.clone());
        self.hits = match (fed, self.query.trim().is_empty()) {
            (Some(f), false) => f.search(&Query::new(self.query.clone(), ctx.clone()), MAX_HITS),
            _ => Vec::new(),
        };
        if let Some(top) = self
            .hits
            .iter()
            .map(|h| h.score)
            .fold(None, |m: Option<f32>, s| Some(m.map_or(s, |m| m.max(s))))
        {
            if top > 0.0 {
                self.hits.retain(|h| h.score >= top * HIT_FLOOR);
            }
        }
        self.cursor = 0;
    }
}

/// Hits far below the best are noise: a scattered subsequence match ("queen"
/// inside "Como Quien Pierde Una Estrella") next to a real one. Kept only
/// when they score at least this fraction of the top hit.
const HIT_FLOOR: f32 = 0.45;

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
