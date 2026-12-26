//! What of `drive` is drawn with egui, for apps written to egui itself.
use super::*;
use crate::components::painting::native;
use egui::{Key, Modifiers};

impl Screen {
    /// One frame's input: this screen, nothing else.
    pub fn raw_input(self) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(native(self.rect())),
            ..Default::default()
        }
    }
}

/// A context the way an app's tests need one: accesskit on, and what the runner installs
/// before an app's first frame — fonts, the default theme, the family's scrollbar style —
/// so a headless tree is built under the conditions the real binary paints under (World's
/// roster sweep found the scroll gutter missing from a fonts-only context). Without the
/// `app` feature there is no runner, and the fonts alone are installed.
pub fn context() -> egui::Context {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    #[cfg(feature = "app")]
    {
        // The runner follows the system's language; a test has chosen its own.
        let lang = crate::text::strings::lang();
        crate::app::runtime::install(&crate::app::runtime::AppSpec::default(), &ctx);
        crate::text::strings::set_lang(lang);
    }
    #[cfg(not(feature = "app"))]
    {
        crate::design::typography::install_fonts(&ctx);
        crate::components::scroll::install_style(&ctx);
    }
    ctx
}

/// Run `paint` for two frames at `screen` and hand back the accessibility tree egui
/// actually produced — never what the source merely intends to draw.
pub fn tree(screen: Screen, mut paint: impl FnMut(&egui::Context)) -> TreeUpdate {
    let ctx = context();
    let mut tree = None;
    for _ in 0..2 {
        tree = ctx
            .run(screen.raw_input(), |ctx| paint(ctx))
            .platform_output
            .accesskit_update;
    }
    tree.expect("egui produced no accessibility tree — is the `accesskit` feature on?")
}

/// [`tree`], with the family's phone-chrome override forced on for the duration — the
/// same seam `scripts/shoot.py --compact` forces on the real binary, so a headless "phone"
/// tree and a `--compact` screenshot answer the same question.
pub fn tree_compact(screen: Screen, paint: impl FnMut(&egui::Context)) -> TreeUpdate {
    crate::app::host::set_compact(true);
    let tree = tree(screen, paint);
    crate::app::host::set_compact(false);
    tree
}

/// [`tree`] for an eframe app: the runner's `update`, with the frame kittest hands out.
#[cfg(feature = "app")]
pub fn tree_of(screen: Screen, app: &mut impl eframe::App) -> TreeUpdate {
    let mut frame = eframe::Frame::_new_kittest();
    tree(screen, |ctx| app.update(ctx, &mut frame))
}

/// [`tree_of`] under the phone-chrome override, as [`tree_compact`] is to [`tree`].
#[cfg(feature = "app")]
pub fn tree_of_compact(screen: Screen, app: &mut impl eframe::App) -> TreeUpdate {
    let mut frame = eframe::Frame::_new_kittest();
    tree_compact(screen, |ctx| app.update(ctx, &mut frame))
}

/// The one event shape a pressed key sends: physical and logical the same key, no repeat.
/// Every kit and app keyboard test sends exactly this (Settings' own `key_event`), so
/// [`Session::key`] is the shared copy rather than a fourth hand-rolled one.
pub fn key_event(key: Key, modifiers: Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// One context over one screen, kept across frames: focus, hover and memory carry over,
/// which is what a keyboard walk or a tap-then-read needs and [`tree`] cannot give (`tree`
/// builds a fresh context per call, so a second frame starts with no memory of the first).
pub struct Session {
    pub(super) ctx: egui::Context,
    pub(super) screen: Screen,
    pub(super) last: Option<Tree>,
}

impl Session {
    /// A fresh session at `screen`, on a context built the way [`context`] builds one.
    pub fn new(screen: Screen) -> Self {
        Self {
            ctx: context(),
            screen,
            last: None,
        }
    }

    /// The context this session keeps, for a caller that needs to reach it directly.
    pub fn ctx(&self) -> &egui::Context {
        &self.ctx
    }

    /// The screen this session paints at.
    pub fn screen(&self) -> Screen {
        self.screen
    }

    /// One frame with `events`, returning egui's whole output, not only the accessibility
    /// tree [`Session::frame`] reads from it — Viewer's tests read `FullOutput.shapes` for
    /// text-rect geometry, a question the tree alone cannot answer. Updates the stored last
    /// tree from `platform_output.accesskit_update` whenever that frame produced one.
    pub fn frame_output(
        &mut self,
        events: Vec<egui::Event>,
        mut paint: impl FnMut(&egui::Context),
    ) -> egui::FullOutput {
        let input = egui::RawInput {
            screen_rect: Some(native(self.screen.rect())),
            events,
            ..Default::default()
        };
        let output = self.ctx.run(input, |ctx| paint(ctx));
        if let Some(tree) = &output.platform_output.accesskit_update {
            self.last = Some(tree.clone());
        }
        output
    }

    /// [`Session::frame_output`], keeping only the tree. AccessKit reports the PREVIOUS
    /// frame's widgets, so a caller doing a first read calls [`Session::settle`] first, the
    /// same two-frame rule [`tree`] uses.
    pub fn frame(&mut self, events: Vec<egui::Event>, paint: impl FnMut(&egui::Context)) -> Tree {
        self.frame_output(events, paint)
            .platform_output
            .accesskit_update
            .expect("egui produced no accessibility tree — is the `accesskit` feature on?")
    }

    /// Two empty frames, so the tree after them is the surface's real first paint rather than
    /// the empty tree a single frame reports.
    pub fn settle(&mut self, mut paint: impl FnMut(&egui::Context)) -> Tree {
        self.frame(Vec::new(), &mut paint);
        self.frame(Vec::new(), &mut paint)
    }

    /// One frame: `key` pressed with `modifiers`. No release is sent; egui's own widgets act
    /// on the press alone, which is what every hand-rolled `key_frame` in the family already
    /// assumed.
    pub fn key(
        &mut self,
        key: Key,
        modifiers: Modifiers,
        paint: impl FnMut(&egui::Context),
    ) -> Tree {
        self.frame(vec![key_event(key, modifiers)], paint)
    }

    /// One frame with `s` typed as text.
    pub fn text(&mut self, s: &str, paint: impl FnMut(&egui::Context)) -> Tree {
        self.frame(vec![egui::Event::Text(s.to_owned())], paint)
    }

    /// Press and release the primary button at `pos`, across three frames (a move, then the
    /// press, then the release), the way a real tap lands — Settings' own `tap` test, matched
    /// exactly rather than compressed, since egui reads hover from the move before it reads
    /// the press.
    pub fn tap(&mut self, pos: egui::Pos2, mut paint: impl FnMut(&egui::Context)) -> Tree {
        self.frame(vec![egui::Event::PointerMoved(pos)], &mut paint);
        self.frame(
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            }],
            &mut paint,
        );
        self.frame(
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
            paint,
        )
    }

    /// [`Session::tap`] at the named control's center, read from the LAST tree this session
    /// produced ([`named_controls`]). Panics naming every control the tree actually has if
    /// `label` is not among them, so a typo reads as a roster, not a blank "not found".
    pub fn tap_named(&mut self, label: &str, paint: impl FnMut(&egui::Context)) -> Tree {
        let controls = named_controls(self.tree());
        let center = controls.iter().find(|(name, _)| name == label).map_or_else(
            || {
                let names: Vec<&str> = controls.iter().map(|(n, _)| n.as_str()).collect();
                panic!("Session::tap_named: no control named {label:?} — present: {names:?}")
            },
            |(_, rect)| rect.center(),
        );
        self.tap(crate::components::painting::at(center), paint)
    }

    /// The last tree a frame produced. Panics if no frame has run yet — a session that has
    /// never painted has no tree to read, and a silent empty one would hide that mistake.
    pub fn tree(&self) -> &Tree {
        self.last
            .as_ref()
            .expect("Session::tree: no frame has run yet")
    }

    /// The accessible name of the last tree's focused node, or `None` if nothing is focused.
    pub fn focused(&self) -> Option<String> {
        let tree = self.tree();
        tree.nodes
            .iter()
            .find(|(id, _)| *id == tree.focus)
            .and_then(|(_, node)| node.label())
            .map(str::to_string)
    }

    /// [`Session::focused`], reported as [`NOTHING_FOCUSED`] rather than `None` — the shape a
    /// keyboard walk's triples need, since `a11y::assert_wcag_2_1_2` reads an empty `from`/`to`
    /// as a malformed roster entry rather than "nothing was focused here".
    pub fn focused_name(&self) -> String {
        self.focused().unwrap_or_else(|| NOTHING_FOCUSED.to_owned())
    }
}

/// One key pressed repeatedly through `frame`, recording one `(from, to, escaped)` triple per
/// press — the roster shape `a11y::KeyboardExit` takes. `frame` is the whole notion of "one
/// step": it takes the events to send and hands back the tree they produced, so this loop
/// never names `egui::Context` or `Session` itself and can run over a synthetic, non-egui
/// frame source in a test as readily as over a real one. Identity for "already visited" and
/// for "did focus move" is the AccessKit `NodeId` the returned tree's `focus` reports, never
/// the accessible name (two different real controls can share a name). A press that leaves
/// focus on the same node is a dead key: pushed once with `escaped: false`, then the walk
/// stops rather than repeating it. A press that reaches a node already seen earlier in this
/// walk means the walk has come full circle (egui's own wraparound, not a trap), and stops
/// too. `max_steps` is a hard safety bound against a focus that keeps finding new ids forever.
pub fn walk_frames(
    mut frame: impl FnMut(Vec<egui::Event>) -> Tree,
    key: Key,
    modifiers: Modifiers,
    max_steps: usize,
) -> Vec<(String, String, bool)> {
    // Two settle frames before the first key, the same two-frame rule every other real-frame
    // caller uses: AccessKit reports the LAST frame's tree, so reading after only one frame
    // risks an empty tree rather than the surface's actual first paint.
    let _ = frame(Vec::new());
    let start = frame(Vec::new());
    let mut current_id = start.focus;
    let mut current_name = focused_name_of(&start);
    let mut seen = std::collections::HashSet::from([current_id]);
    let mut triples = Vec::new();
    while triples.len() < max_steps {
        let tree = frame(vec![key_event(key, modifiers)]);
        let next_id = tree.focus;
        let next_name = focused_name_of(&tree);
        let escaped = next_id != current_id;
        triples.push((current_name.clone(), next_name.clone(), escaped));
        if !escaped || !seen.insert(next_id) {
            break;
        }
        current_id = next_id;
        current_name = next_name;
    }
    triples
}

/// [`walk_frames`] over a real [`Session`]: each step is one `session.frame` at `key`, painted
/// by `paint`. The thin half of the walk; [`walk_frames`] holds the whole algorithm so a test
/// can drive it over a synthetic frame source `Session` cannot provide.
pub fn walk(
    session: &mut Session,
    key: Key,
    modifiers: Modifiers,
    max_steps: usize,
    mut paint: impl FnMut(&egui::Context),
) -> Vec<(String, String, bool)> {
    walk_frames(
        |events| session.frame(events, &mut paint),
        key,
        modifiers,
        max_steps,
    )
}

/// [`walk_frames`]'s own name lookup: the accessible name of whichever node `tree.focus`
/// names, or [`NOTHING_FOCUSED`] when nothing is.
pub(super) fn focused_name_of(tree: &Tree) -> String {
    tree.nodes
        .iter()
        .find(|(id, _)| *id == tree.focus)
        .and_then(|(_, node)| node.label())
        .map_or_else(|| NOTHING_FOCUSED.to_owned(), str::to_string)
}
