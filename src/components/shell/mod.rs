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

use egui::{Align2, Pos2, Rect, Sense, Stroke, Vec2};

use crate::components::search::{Context, Federator, Hit, HitKind, Query};
use crate::design::geometry::{pill as pill_radius, Height, Pad, Radius};
use crate::design::icons::{draw_icon, Icon};
use crate::design::typography::Token;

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
const TAB: f32 = 34.0;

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

fn scope_sheet(
    ui: &mut egui::Ui,
    anchor: Rect,
    trigger_hovered: bool,
    facets: &[Facet],
    places: &[Place],
    state: &mut ShellState,
) -> ShellEvent {
    let pal = crate::design::palette::current();
    let mut event = ShellEvent::None;
    if state.scope_open {
        let area = egui::Area::new(ui.id().with("shell-scopes"))
            .sense(egui::Sense::hover())
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(anchor.left(), anchor.bottom() + 6.0));
        let inner = area.show(ui.ctx(), |ui| {
            egui::Frame::NONE
                .fill(pal.panel)
                .stroke(Stroke::new(1.0, pal.edge))
                .corner_radius(Radius::Overlay)
                .inner_margin(Pad::Card.all())
                .show(ui, |ui| {
                    ui.set_min_width(SHEET_MIN_W);
                    ui.set_max_width(SHEET_MAX_W);
                    if !places.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            for (i, place) in places.iter().enumerate() {
                                if crate::components::band_chip(ui, place.label, state.place == i) {
                                    state.place = i;
                                    event = ShellEvent::Place(i);
                                }
                            }
                        });
                        ui.add_space(10.0);
                    }
                    for (f, facet) in facets.iter().enumerate() {
                        if f > 0 {
                            ui.add_space(10.0);
                        }
                        ui.label(Token::Overline.rich(facet.label, pal).color(pal.fg_faint));
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                            for (i, opt) in facet.options.iter().enumerate() {
                                let on = state.pick(f) == i;
                                let clicked = match facet.counts.get(i) {
                                    Some(n) => {
                                        let n = crate::text::numerals::short_count(*n as f64);
                                        crate::components::band_chip_counted(
                                            ui,
                                            opt,
                                            crate::components::labels::Count(&n),
                                            on,
                                        )
                                    }
                                    None => crate::components::band_chip(ui, opt, on),
                                };
                                if clicked && !on {
                                    state.set_pick(f, i);
                                    event = ShellEvent::Facet(f, i);
                                }
                            }
                        });
                    }
                });
        });
        // a click anywhere else closes the sheet; a pick keeps it open, so
        // two facets can be set in one visit
        if ui.input(|i| {
            i.pointer.any_click()
                && i.pointer
                    .interact_pos()
                    .is_none_or(|pos| !inner.response.rect.contains(pos))
        }) && !trigger_hovered
        {
            state.scope_open = false;
        }
    }
    event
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

    /// The keyboard over the hits: Up/Down move the cursor (wrapping), Enter
    /// takes the row, Escape clears the well. Pure, so a test can drive it.
    pub fn key(&mut self, key: egui::Key) -> ShellEvent {
        match key {
            egui::Key::ArrowDown if !self.hits.is_empty() => {
                self.cursor = (self.cursor + 1) % self.hits.len();
                ShellEvent::None
            }
            egui::Key::ArrowUp if !self.hits.is_empty() => {
                self.cursor = (self.cursor + self.hits.len() - 1) % self.hits.len();
                ShellEvent::None
            }
            egui::Key::Enter => match self.hits.get(self.cursor).cloned() {
                Some(hit) => {
                    self.clear();
                    ShellEvent::Hit(hit)
                }
                None => ShellEvent::None,
            },
            egui::Key::Escape => {
                if self.query.is_empty() {
                    ShellEvent::None
                } else {
                    self.clear();
                    ShellEvent::Query
                }
            }
            _ => ShellEvent::None,
        }
    }

    /// Whether the well, holding the caret, has a use for `key` — and so
    /// should take it before the text edit does. Enter with no hit under the
    /// cursor, or Escape on an empty well, is egui's to handle.
    #[must_use]
    pub fn wants_key(&self, key: egui::Key) -> bool {
        match key {
            egui::Key::ArrowDown | egui::Key::ArrowUp => !self.hits.is_empty(),
            egui::Key::Enter => self.hits.get(self.cursor).is_some(),
            egui::Key::Escape => !self.query.is_empty(),
            _ => false,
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

/// The word at a row's right: for an action, its verb ("play", "open"),
/// which is what the row will do; for the other kinds, the kind. "ACTION"
/// on every row of a list of songs said nothing (owner, 2026-09-08).
fn kind_word(hit: &Hit) -> String {
    match hit.kind {
        HitKind::Action => hit.action.verb.to_lowercase(),
        HitKind::Setting => "setting".into(),
        HitKind::Document => "document".into(),
        HitKind::Tab => "tab".into(),
        HitKind::App => "app".into(),
    }
}

/// Hits far below the best are noise: a scattered subsequence match ("queen"
/// inside "Como Quien Pierde Una Estrella") next to a real one. Kept only
/// when they score at least this fraction of the top hit.
const HIT_FLOOR: f32 = 0.45;

/// Paint the band into `ui` (the caller gives it a top panel of [`HEIGHT`])
/// and report what the user did. `fed` answers the well; `ctx` is this app's
/// screen state for the seam, whose `app` field also names which hits are
/// this app's own (others show their app beside them).
#[allow(
    clippy::too_many_arguments,
    reason = "the band takes the app, its facets, places, state, federator and context: one call per frame, every argument a different owner"
)]
pub fn band(
    ui: &mut egui::Ui,
    app: (Icon, &str),
    facets: &[Facet],
    places: &[Place],
    state: &mut ShellState,
    fed: Option<&Federator>,
    ctx: &Context,
) -> ShellEvent {
    band_content(ui, app, facets, places, state, fed, ctx, true)
}

/// Facets and places for a page whose semantic well lives in the titlebar.
pub fn navigation_band(
    ui: &mut egui::Ui,
    app: (Icon, &str),
    facets: &[Facet],
    places: &[Place],
    state: &mut ShellState,
) -> ShellEvent {
    band_content(
        ui,
        app,
        facets,
        places,
        state,
        None,
        &Context::default(),
        false,
    )
}

#[allow(clippy::too_many_arguments)]
fn band_content(
    ui: &mut egui::Ui,
    app: (Icon, &str),
    facets: &[Facet],
    places: &[Place],
    state: &mut ShellState,
    fed: Option<&Federator>,
    ctx: &Context,
    show_well: bool,
) -> ShellEvent {
    let pal = crate::design::palette::current();
    let rect = ui.max_rect();
    let mut event = ShellEvent::None;
    let control_top = rect.center().y - CONTROL_H / 2.0;
    // A tight band (a phone upright, at full zoom: `host::narrow` pages keep
    // their size and fold instead) shows the mark without the name, the scope
    // as its chevron alone, and a shorter well; the places stay, they are the
    // navigation.
    let tight = rect.width() < TIGHT_W;

    // the mark and the name — unless the app's title bar already says it: an
    // empty name means the band starts at the scope (Melody, under the kit's
    // titlebar, would otherwise read "Melody" twice, one above the other)
    let mut x = rect.left() + 16.0;
    if !app.1.is_empty() {
        let mark = Rect::from_min_size(Pos2::new(x, rect.center().y - 10.0), Vec2::splat(20.0));
        let hit = mark.expand2(Vec2::new(8.0, 10.0));
        let resp = ui.interact(hit, ui.id().with("shell-mark"), Sense::click());
        crate::components::a11y_label(&resp, app.1);
        let t = crate::components::hover_t(ui, &resp);
        if t > 0.0 {
            ui.painter()
                .rect_filled(hit, Radius::Surface, pal.well.gamma_multiply(t));
        }
        crate::components::focus_ring(ui.painter(), &resp, Radius::Surface);
        draw_icon(ui.painter(), mark, app.0, pal.fg);
        if resp.clicked() {
            event = ShellEvent::Mark;
        }
        x += 30.0;
    }
    if !app.1.is_empty() && !tight {
        let name = Token::Control.layout_no_wrap(ui.painter(), app.1, pal.fg);
        ui.painter().galley(
            Align2::LEFT_CENTER
                .anchor_size(Pos2::new(x, rect.center().y), name.size())
                .min,
            name.clone(),
            pal.fg,
        );
        x += name.size().x + 18.0;
    }

    // the facets: a pill reading the picks, with a chevron; a click opens the
    // sheet, one row of chips per facet
    if !facets.is_empty() {
        let label = state.facet_label(facets);
        let narrowed = (0..facets.len()).any(|f| state.pick(f) != 0);
        let g =
            Token::Control.layout_no_wrap(ui.painter(), if tight { "" } else { &label }, pal.fg);
        let w = if tight {
            CONTROL_H + 8.0
        } else {
            g.size().x + 14.0 + 16.0 + 10.0 + 12.0
        };
        let pill = Rect::from_min_size(Pos2::new(x, control_top), Vec2::new(w, CONTROL_H));
        let resp = ui.interact(pill, ui.id().with("shell-scope"), Sense::click());
        crate::components::a11y_label(&resp, &format!("Filters: {label}"));
        let t = crate::components::hover_t(ui, &resp);
        let rest = if narrowed { pal.accent_soft } else { pal.panel };
        ui.painter().rect(
            pill,
            pill_radius(CONTROL_H),
            crate::components::lerp_color(rest, pal.well, t),
            Stroke::new(1.0, if narrowed { pal.accent } else { pal.edge }),
            egui::StrokeKind::Inside,
        );
        crate::components::focus_ring(ui.painter(), &resp, pill_radius(CONTROL_H));
        ui.painter().galley(
            Pos2::new(pill.left() + 14.0, pill.center().y - g.size().y / 2.0),
            g,
            pal.fg,
        );
        draw_icon(
            ui.painter(),
            Rect::from_center_size(
                Pos2::new(pill.right() - 18.0, pill.center().y),
                Vec2::splat(14.0),
            ),
            Icon::ArrowDown,
            pal.fg_dim,
        );
        if resp.clicked() {
            state.scope_open = !state.scope_open;
        }
        let scope_event = scope_sheet(ui, pill, resp.hovered(), facets, &[], state);
        if scope_event != ShellEvent::None {
            event = scope_event;
        }
        x = pill.right() + 14.0;
    }

    // the places, right-aligned: the tabs decide how much room the well has
    let tabs_w = places.len() as f32 * (TAB + 4.0);
    let tabs_left = rect.right() - 12.0 - tabs_w;
    for (i, p) in places.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(
                tabs_left + i as f32 * (TAB + 4.0),
                rect.center().y - TAB / 2.0,
            ),
            Vec2::splat(TAB),
        );
        let resp = ui.interact(r, ui.id().with(("shell-place", i)), Sense::click());
        let on = i == state.place;
        crate::components::a11y_toggle(&resp, p.label, on);
        let t = crate::components::hover_t(ui, &resp);
        if on {
            ui.painter().rect(
                r,
                Radius::Surface,
                pal.panel,
                Stroke::new(1.0, pal.edge),
                egui::StrokeKind::Inside,
            );
        } else if t > 0.0 {
            ui.painter()
                .rect_filled(r, Radius::Surface, pal.well.gamma_multiply(t));
        }
        crate::components::focus_ring(ui.painter(), &resp, Radius::Surface);
        draw_icon(
            ui.painter(),
            r.shrink(7.0),
            p.icon,
            if on { pal.fg } else { pal.fg_dim },
        );
        let resp = crate::components::tooltip(resp, p.label);
        if resp.clicked() {
            state.place = i;
            event = ShellEvent::Place(i);
        }
    }

    if !show_well {
        return event;
    }
    // the well: empty on purpose (see the module doc)
    let well_min = if tight { WELL_TIGHT_MIN_W } else { WELL_MIN_W };
    let well_w = (tabs_left - 20.0 - x).clamp(well_min, WELL_MAX_W);
    let well = Rect::from_min_size(Pos2::new(x, control_top), Vec2::new(well_w, CONTROL_H));
    let well_event = self::well(ui, well, state, fed, ctx).event;
    if !matches!(well_event, ShellEvent::None) {
        event = well_event;
    }
    event
}

/// The semantic well's text-edit response and its query or selected-hit event.
/// A host with a plain-query action can use `response.lost_focus()` plus Enter
/// to submit when there was no semantic hit to consume that key.
pub struct WellResponse {
    pub response: egui::Response,
    pub event: ShellEvent,
}

/// Paint the shell's semantic well directly into an existing chrome row.
///
/// This is the same well used by [`band`], without identity, facets, or places.
/// The host supplies its rectangle and persistent state; Ctrl/Cmd+K focuses it,
/// Escape clears it, and the hit list handles arrows and Enter. No placeholder,
/// magnifier, or shortcut badge is painted. Use [`CONTROL_H`] for band sizing.
pub fn well(
    ui: &mut egui::Ui,
    well: Rect,
    state: &mut ShellState,
    fed: Option<&Federator>,
    ctx: &Context,
) -> WellResponse {
    well_scoped(ui, well, state, fed, ctx, None)
}

/// The shared semantic well with an optional language/filter accessory.
pub fn well_scoped(
    ui: &mut egui::Ui,
    well: Rect,
    state: &mut ShellState,
    fed: Option<&Federator>,
    ctx: &Context,
    scope: Option<Scope<'_>>,
) -> WellResponse {
    let pal = crate::design::palette::current();
    let mut event = ShellEvent::None;
    // Ctrl/Cmd+K: the caret into the well, from anywhere in the app.
    let k = ui.input_mut(|i| {
        i.consume_key(egui::Modifiers::COMMAND, egui::Key::K)
            || i.consume_key(egui::Modifiers::CTRL, egui::Key::K)
    });
    if k {
        state.focus_well = true;
    }

    ui.painter().rect(
        well,
        pill_radius(CONTROL_H),
        pal.panel,
        Stroke::new(1.0, pal.edge),
        egui::StrokeKind::Inside,
    );
    let mut inset = 14.0;
    if let Some(scope) = scope {
        state.picks = scope.picks.to_vec();
        state.place = scope.place;
        let target = Rect::from_min_size(well.min, Vec2::new(CONTROL_H + 6.0, well.height()));
        let response = ui.interact(target, ui.id().with("well-language"), Sense::click());
        crate::components::a11y_label(&response, scope.label);
        let hover = crate::components::hover_t(ui, &response);
        let ink = if hover > 0.0 || state.picks.iter().any(|&p| p != 0) {
            pal.accent
        } else {
            pal.fg_dim
        };
        draw_icon(
            ui.painter(),
            Rect::from_center_size(target.center(), Vec2::splat(20.0)),
            scope.icon,
            ink,
        );
        crate::components::focus_ring(ui.painter(), &response, pill_radius(target.height()));
        if response.clicked() {
            state.scope_open = !state.scope_open;
        }
        event = scope_sheet(
            ui,
            well,
            response.hovered(),
            scope.facets,
            scope.places,
            state,
        );
        inset = target.width() + 4.0;
    }
    let lane = Rect::from_min_max(
        Pos2::new(well.left() + inset, well.top()),
        Pos2::new(well.right() - 14.0, well.bottom()),
    );
    let edit_id = ui.id().with("shell-well");

    // The keys over the hits are taken BEFORE the text edit runs, because by
    // the time it returns the well no longer has focus: a singleline
    // The single-line editor surrenders focus on Enter ("end input with enter"), and egui
    // drops focus on Escape at the start of the pass, so a block gated on
    // `resp.has_focus()` never sees either. Enter on a chosen song did
    // nothing (owner, 2026-09-13: "when I search a song I can't press enter
    // to start playing"). Only the keys the well will actually use are
    // consumed, so a plain Enter in an empty well still ends input and the
    // arrows still move the caret when there is nothing to walk.
    let well_focused = state.focused;
    if well_focused {
        let taken = ui.input_mut(|i| {
            [
                egui::Key::ArrowDown,
                egui::Key::ArrowUp,
                egui::Key::Enter,
                egui::Key::Escape,
            ]
            .into_iter()
            .filter(|&k| state.wants_key(k))
            .filter(|&k| i.consume_key(egui::Modifiers::NONE, k))
            .collect::<Vec<_>>()
        });
        for k in taken {
            match state.key(k) {
                ShellEvent::None => {}
                e => event = e,
            }
        }
    }

    // after the keys: Enter clears the well itself, and that is a Hit, not a
    // Query
    let before = state.query.clone();
    let mut lane_ui = ui.new_child(
        egui::UiBuilder::new()
            .id(edit_id)
            .max_rect(lane)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let resp = crate::text::controls::single_line(
        &mut lane_ui,
        &mut state.query,
        lane,
        Token::Control,
        crate::components::labels::A11y(crate::text::strings::word(
            crate::text::strings::Word::Search,
        )),
        "",
        false,
    );
    if state.focus_well {
        state.focus_well = false;
        resp.request_focus();
    }
    let focused = resp.has_focus();
    state.focused = focused;
    // The well's own keyboard-focus indicator — idle and mid-query alike, this is the one
    // place a Tab-reached well tells a sighted keyboard user it is the target, same ring
    // every other Kit control paints.
    crate::components::focus_ring_at(ui.painter(), well, focused, pill_radius(CONTROL_H));
    // WCAG 2.2 SC 2.4.11: see `kit::focus_ring`'s identical comment — a host that puts the
    // well inside a `ScrollArea` (Melody's desk) must not leave a Tab-focused well below the
    // fold, invisible under its own ring.
    if resp.gained_focus() {
        resp.scroll_to_me(Some(egui::Align::Center));
    }
    if state.query != before {
        event = ShellEvent::Query;
    }
    // the resting caret when the well is empty and unfocused: the only mark it wears
    if state.query.is_empty() && !focused {
        let phase = ui.input(|input| input.time).rem_euclid(5.0);
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(500));
        if phase < 2.5 {
            ui.painter().vline(
                lane.left() + 1.0,
                (well.center().y - 8.0)..=(well.center().y + 8.0),
                Stroke::new(1.5, pal.fg_dim.gamma_multiply(0.55)),
            );
        }
    }

    // the seam: asked once per change, after this frame's keys
    state.refresh(fed, ctx);

    // the overlay: the hits under the well, while there are any
    if !state.scope_open
        && !state.hits.is_empty()
        && (focused || ui.ctx().memory(|m| m.focused().is_none()))
    {
        let area = egui::Area::new(ui.id().with("shell-hits"))
            .sense(egui::Sense::hover())
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(well.left() - 8.0, well.bottom() + 8.0));
        let width = (well.width() + 16.0).max(420.0);
        let own = ctx.app.as_str();
        let mut clicked: Option<usize> = None;
        area.show(ui.ctx(), |ui| {
            egui::Frame::NONE
                .fill(pal.panel)
                .stroke(Stroke::new(1.0, pal.edge))
                .corner_radius(Radius::Overlay)
                .inner_margin(Pad::Snug.all())
                .show(ui, |ui| {
                    ui.set_width(width - 16.0);
                    for (i, h) in state.hits.iter().enumerate() {
                        let on = i == state.cursor;
                        let (r, rr) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 50.0),
                            Sense::click(),
                        );
                        if on || rr.hovered() {
                            ui.painter().rect_filled(
                                r,
                                Radius::Surface,
                                if on { pal.accent_soft } else { pal.well },
                            );
                        }
                        let tx = r.left() + 14.0;
                        ui.painter().text(
                            Pos2::new(tx, r.top() + 15.0),
                            Align2::LEFT_CENTER,
                            &h.title,
                            Token::Control.font_id(),
                            pal.fg,
                        );
                        if let Some(s) = &h.subtitle {
                            ui.painter().text(
                                Pos2::new(tx, r.bottom() - 14.0),
                                Align2::LEFT_CENTER,
                                s,
                                Token::Caption.font_id(),
                                pal.fg_dim,
                            );
                        }
                        let mut rx = r.right() - 12.0;
                        if h.action.app != own {
                            let g = Token::Caption.layout_no_wrap(
                                ui.painter(),
                                &h.action.app,
                                pal.fg_dim,
                            );
                            let pill = Rect::from_min_size(
                                Pos2::new(rx - g.size().x - 16.0, r.center().y - 11.0),
                                Vec2::new(g.size().x + 16.0, 22.0),
                            );
                            ui.painter().rect_stroke(
                                pill,
                                Radius::Inset,
                                Stroke::new(1.0, pal.edge),
                                egui::StrokeKind::Inside,
                            );
                            ui.painter().galley(
                                Pos2::new(pill.left() + 8.0, pill.center().y - g.size().y / 2.0),
                                g,
                                pal.fg_dim,
                            );
                            rx = pill.left() - 10.0;
                        }
                        ui.painter().text(
                            Pos2::new(rx, r.center().y),
                            Align2::RIGHT_CENTER,
                            kind_word(h),
                            Token::Mono.font_id(),
                            pal.fg_faint,
                        );
                        if rr.clicked() {
                            clicked = Some(i);
                        }
                    }
                });
        });
        if let Some(i) = clicked {
            state.cursor = i;
            if let ShellEvent::Hit(h) = state.key(egui::Key::Enter) {
                event = ShellEvent::Hit(h);
            }
        }
    }
    WellResponse {
        response: resp,
        event,
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
