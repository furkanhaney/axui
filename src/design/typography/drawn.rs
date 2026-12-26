//! What of `typography` is drawn with egui, for apps written to egui itself.
use super::*;
use egui::{
    text::LayoutJob, Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect,
    RichText, TextFormat,
};
use std::sync::Arc;

pub fn font_definitions() -> FontDefinitions {
    let mut definitions = FontDefinitions::default();
    for (name, bytes) in [
        (INTER_REGULAR_DATA, INTER_REGULAR_BYTES),
        (INTER_MEDIUM_DATA, INTER_MEDIUM_BYTES),
        (INTER_SEMIBOLD_DATA, INTER_SEMIBOLD_BYTES),
        (INTER_BOLD_DATA, INTER_BOLD_BYTES),
        (JETBRAINS_MONO_REGULAR_DATA, JETBRAINS_MONO_REGULAR_BYTES),
        (NOTO_HEBREW_DATA, NOTO_HEBREW_BYTES),
        (MUSIC_SYMBOLS_DATA, MUSIC_SYMBOLS_BYTES),
    ] {
        definitions
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    }

    let emoji_fallbacks: Vec<String> = ["NotoEmoji-Regular", "emoji-icon-font"]
        .into_iter()
        .filter(|name| definitions.font_data.contains_key(*name))
        .map(str::to_owned)
        .collect();
    let family = |atlas_faces: &[&str]| {
        let mut names: Vec<String> = atlas_faces.iter().map(|name| (*name).to_owned()).collect();
        names.push(NOTO_HEBREW_DATA.to_owned());
        names.extend(emoji_fallbacks.iter().cloned());
        names.push(MUSIC_SYMBOLS_DATA.to_owned());
        names
    };

    definitions
        .families
        .insert(FontFamily::Proportional, family(&[INTER_REGULAR_DATA]));
    definitions.families.insert(
        FontFamily::Monospace,
        family(&[JETBRAINS_MONO_REGULAR_DATA, INTER_REGULAR_DATA]),
    );
    for (family_name, font_data) in [
        (ATLAS_PRIMARY_REGULAR, INTER_REGULAR_DATA),
        (ATLAS_PRIMARY_MEDIUM, INTER_MEDIUM_DATA),
        (ATLAS_PRIMARY_SEMIBOLD, INTER_SEMIBOLD_DATA),
        (ATLAS_PRIMARY_BOLD, INTER_BOLD_DATA),
    ] {
        definitions.families.insert(
            FontFamily::Name(Arc::<str>::from(family_name)),
            family(&[font_data]),
        );
    }
    definitions.families.insert(
        FontFamily::Name(Arc::<str>::from(ATLAS_MONO_REGULAR)),
        family(&[JETBRAINS_MONO_REGULAR_DATA, INTER_REGULAR_DATA]),
    );
    definitions
}

/// Install the bundled font map before the first Atlas frame is laid out.
///
/// With the `cjk` feature, a Simplified Chinese face is taken from the system
/// fonts (see [`system_cjk_font`]); none is bundled, which keeps the crate
/// within crates.io's size limit. Without one, Chinese renders as missing glyphs.
pub fn install_fonts(ctx: &egui::Context) {
    #[cfg(feature = "cjk")]
    install_indexed_fallbacks(ctx, system_cjk_font().into_iter().cloned().collect());
    #[cfg(not(feature = "cjk"))]
    install_fonts_with_fallbacks(ctx, std::iter::empty());
}

/// Install bundled fonts plus application-supplied CJK or emoji font bytes.
/// Call before the first frame. Reinstalling also invalidates Unicode layouts.
pub fn install_fonts_with_fallbacks(ctx: &egui::Context, fonts: impl IntoIterator<Item = Vec<u8>>) {
    install_indexed_fallbacks(ctx, fonts.into_iter().map(|bytes| (bytes, 0)).collect());
}

/// [`install_fonts_with_fallbacks`] with a face index for each font collection.
pub(super) fn install_indexed_fallbacks(ctx: &egui::Context, fonts: Vec<(Vec<u8>, u32)>) {
    let mut definitions = font_definitions();
    for (index, (bytes, face)) in fonts.iter().enumerate() {
        let name = format!("axui-fallback-{index}");
        let mut data = FontData::from_owned(bytes.clone());
        data.index = *face;
        definitions.font_data.insert(name.clone(), Arc::new(data));
        for family in definitions.families.values_mut() {
            family.insert(1.min(family.len()), name.clone());
        }
    }
    let fonts: Vec<Vec<u8>> = fonts.into_iter().map(|(bytes, _)| bytes).collect();
    ctx.set_fonts(definitions);
    crate::text::controls::set_fallback_fonts(ctx, fonts);
    ctx.data_mut(|data| data.insert_temp(egui::Id::new(FONT_INSTALL_MARKER), ()));
}

/// Ensure every Studio UI entry point has the bundled families before layout.
///
/// Native, headless tests, `--soak`, and kittest all drive the app's shared
/// `StudioApp::ui_update` path (`src/studio/studio_app.rs` in the `atlas` binary
/// crate). Keeping the invariant on that shared path makes every context use
/// exactly the same font map without rebuilding it on every frame.
pub fn ensure_fonts(ctx: &egui::Context) {
    let marker = egui::Id::new(FONT_INSTALL_MARKER);
    if !ctx.data(|data| data.get_temp::<()>(marker).is_some()) {
        install_fonts(ctx);
    }
}

impl Token {
    /// Build an egui request for the token's named family and size.
    ///
    /// This preserves weight intent in the family identifier; egui's generic
    /// `proportional`/`monospace` families cannot represent the gate's real
    /// weights. Callers must still apply [`TokenSpec::line_height`] and
    /// [`TokenSpec::tracking`] in their layout path. Until
    /// [`FONT_SUPPLY_STATE`] is `Installed`, rendering may fall back and is not
    /// valid typography-acceptance evidence.
    pub fn font_id(self) -> FontId {
        let spec = self.spec();
        FontId::new(
            spec.size,
            FontFamily::Name(Arc::<str>::from(spec.family_id)),
        )
    }

    /// Produce the complete egui format for layout jobs and painter-backed
    /// components. This is the preferred bridge because it carries explicit
    /// line height and tracking as well as the named weighted family.
    pub fn text_format(self, palette: &Palette) -> TextFormat {
        self.text_format_with_color(self.color(palette))
    }

    pub fn text_format_with_color(self, color: Color32) -> TextFormat {
        let spec = self.spec();
        TextFormat {
            font_id: self.font_id(),
            extra_letter_spacing: spec.tracking,
            line_height: Some(spec.line_height),
            color,
            ..Default::default()
        }
    }

    /// Produce widget text with the same complete metrics as painter text.
    pub fn rich(self, text: impl Into<String>, palette: &Palette) -> RichText {
        let spec = self.spec();
        RichText::new(veil(text.into()))
            .font(self.font_id())
            .extra_letter_spacing(spec.tracking)
            .line_height(Some(spec.line_height))
            .color(self.color(palette))
    }

    /// Measure a line with the independent platform engine. Paint this same run
    /// with `TextRun::paint` so allocation and visible glyphs share metrics.
    pub fn text_run(
        self,
        painter: &egui::Painter,
        text: impl Into<String>,
        color: Color32,
    ) -> crate::text::controls::TextRun {
        crate::text::controls::text_run(
            painter,
            veil(text.into()),
            self,
            color,
            1.0,
            None,
            usize::MAX,
            egui::Align::Min,
        )
    }

    /// Wrap and ellipsize on grapheme boundaries using the platform engine.
    pub fn wrapped_text_run(
        self,
        painter: &egui::Painter,
        text: impl Into<String>,
        color: Color32,
        max_width: f32,
        max_rows: usize,
    ) -> crate::text::controls::TextRun {
        crate::text::controls::text_run(
            painter,
            veil(text.into()),
            self,
            color,
            1.0,
            Some(max_width),
            max_rows,
            egui::Align::Min,
        )
    }

    /// [`Self::wrapped_text_run`] at `scale` times the token's size, for text the
    /// reader has asked to be larger (a study card's question). Tracking and line
    /// height scale with it. `side` is where each row stands in `max_width`; a run
    /// with a side other than the start is as wide as that.
    pub fn wrapped_text_run_scaled(
        self,
        painter: &egui::Painter,
        text: impl Into<String>,
        color: Color32,
        max_width: f32,
        max_rows: usize,
        scale: f32,
        side: egui::Align,
    ) -> crate::text::controls::TextRun {
        crate::text::controls::text_run(
            painter,
            veil(text.into()),
            self,
            color,
            scale.max(0.1),
            Some(max_width),
            max_rows,
            side,
        )
    }

    /// Lay out a single painter-backed line with the token's tracking and line
    /// height. `Painter::layout_no_wrap` accepts only a `FontId`, so using it
    /// directly would silently discard two required token properties.
    pub fn layout_no_wrap(
        self,
        painter: &egui::Painter,
        text: impl Into<String>,
        color: Color32,
    ) -> Arc<egui::Galley> {
        painter.layout_job(LayoutJob::single_section(
            veil(text.into()),
            self.text_format_with_color(color),
        ))
    }

    /// Lay a token out WRAPPED to `max_width`, capped at `max_rows` (the last row
    /// ellipsized). The no-wrap sibling above is right for a label that must never break;
    /// this is right for prose in a fixed-width cell — a card's description, where the text
    /// is the point and the column width is what it is.
    pub fn layout_wrapped(
        self,
        painter: &egui::Painter,
        text: impl Into<String>,
        color: Color32,
        max_width: f32,
        max_rows: usize,
    ) -> Arc<egui::Galley> {
        self.layout_wrapped_impl(painter, veil(text.into()), color, max_width, max_rows)
    }

    /// The wrapped layout used by a perturbation control's own escape-hatch copy. It keeps
    /// token metrics and wrapping but deliberately bypasses the text/number veil; otherwise
    /// turning No Text on would erase the control needed to turn it back off.
    pub fn layout_wrapped_unveiled(
        self,
        painter: &egui::Painter,
        text: impl Into<String>,
        color: Color32,
        max_width: f32,
        max_rows: usize,
    ) -> Arc<egui::Galley> {
        self.layout_wrapped_impl(painter, text.into(), color, max_width, max_rows)
    }

    pub(super) fn layout_wrapped_impl(
        self,
        painter: &egui::Painter,
        text: String,
        color: Color32,
        max_width: f32,
        max_rows: usize,
    ) -> Arc<egui::Galley> {
        let mut job = LayoutJob::single_section(text, self.text_format_with_color(color));
        job.wrap.max_width = max_width;
        job.wrap.max_rows = max_rows;
        // Ellipsize rather than hard-clip the final row: a cut glyph amputates mid-letter and
        // says nothing, "…" says the sentence continues (the `text clipped, not ellipsized`
        // ratchet exists for exactly this).
        // One line has no word to keep whole for the next, so it uses all its room.
        job.wrap.break_anywhere = max_rows == 1;
        painter.layout_job(job)
    }

    /// Paint a tokenized single line at an anchored position.
    ///
    /// Pixels only: this declares NOTHING to the accessibility tree, so the words it draws
    /// are invisible to a screen reader and to every label-driven test. That is correct for
    /// scene text and wrong for chrome — [`paint_declared`](Self::paint_declared) is the
    /// sibling that says which, and [`declare_painted_text`] states the rule.
    pub fn paint(
        self,
        painter: &egui::Painter,
        pos: Pos2,
        anchor: Align2,
        text: impl Into<String>,
        color: Color32,
    ) -> Rect {
        let galley = self.layout_no_wrap(painter, text, color);
        let rect = anchor.anchor_size(pos, galley.size());
        painter.galley(rect.min, galley, color);
        rect
    }

    /// [`paint`](Self::paint), and DECLARE the line to the accessibility tree.
    ///
    /// The independent Unicode core owns shaping, measurement and rasterization.
    /// A `Role::Label` node carries the painted words and their ink/advance bounds.
    /// Ordinary `paint` still uses the legacy galley until its callers migrate
    /// measurement and painting together.
    ///
    /// Use it for CHROME: a tile's name, a clock, a column header, a card title, a HUD
    /// readout a person reads as interface. Do NOT use it for SCENE text — a 3-D viewport's
    /// per-body annotations, a fluid field's thousand cell numbers — and see
    /// [`declare_painted_text`] for why that line is drawn where it is, and for what a
    /// consumer's sweep can promise once chrome goes through here.
    ///
    /// The declared string is the core's input, so the text/number veil and any transform
    /// installed by [`install_text_transform`] reach the tree exactly as they reached the
    /// screen: the tree says what the screen says, or it is a second source of truth.
    pub fn paint_declared(
        self,
        painter: &egui::Painter,
        pos: Pos2,
        anchor: Align2,
        text: impl Into<String>,
        color: Color32,
    ) -> Rect {
        let text = veil(text.into());
        let rect = crate::text::controls::paint_token(
            painter,
            pos,
            anchor,
            text.clone(),
            self,
            color,
            1.0,
        );
        declare_painted_text(painter, rect, &text);
        rect
    }

    /// Paint a component-specific size adjustment while retaining this token's family,
    /// weight, tracking, line-height, color, and text/number perturbation behavior.
    ///
    /// Pixels only, the same as [`paint`](Self::paint) —
    /// [`paint_scaled_declared`](Self::paint_scaled_declared) is the declaring sibling.
    pub fn paint_scaled(
        self,
        painter: &egui::Painter,
        pos: Pos2,
        anchor: Align2,
        text: impl Into<String>,
        color: Color32,
        scale: f32,
    ) -> Rect {
        let galley = self.scaled_galley(painter, text, color, scale);
        let rect = anchor.anchor_size(pos, galley.size());
        painter.galley(rect.min, galley, color);
        rect
    }

    /// [`paint_scaled`](Self::paint_scaled), and DECLARE the line to the accessibility tree.
    ///
    /// The scaled path needs its own declaring sibling rather than borrowing the unscaled
    /// one because the SIZE is what the sweep is judging: a dial's value at scale 2.4 is the
    /// string most likely to leave its container, and declaring the unscaled rect would
    /// report a fit that is not there.
    pub fn paint_scaled_declared(
        self,
        painter: &egui::Painter,
        pos: Pos2,
        anchor: Align2,
        text: impl Into<String>,
        color: Color32,
        scale: f32,
    ) -> Rect {
        let text = veil(text.into());
        let rect = crate::text::controls::paint_token(
            painter,
            pos,
            anchor,
            text.clone(),
            self,
            color,
            scale,
        );
        declare_painted_text(painter, rect, &text);
        rect
    }

    /// Legacy scene painting retains egui metrics until its callers migrate
    /// measurement and painting together. Declared labels already use the core.
    pub(crate) fn scaled_galley(
        self,
        painter: &egui::Painter,
        text: impl Into<String>,
        color: Color32,
        scale: f32,
    ) -> Arc<egui::Galley> {
        let mut format = self.text_format_with_color(color);
        format.font_id.size *= scale;
        format.extra_letter_spacing *= scale;
        format.line_height = format.line_height.map(|height| height * scale);
        painter.layout_job(LayoutJob::single_section(veil(text.into()), format))
    }
}

/// Declare a string this frame PAINTED to the accessibility tree: the words, and the rect
/// they occupy.
///
/// # The hole this closes
///
/// egui's accessibility tree is a record of widgets that REGISTERED themselves. A string
/// that reaches the screen through `Painter::galley` registers nothing, so it is invisible
/// to a screen reader and to every instrument built on the tree — including
/// [`a11y::assert_text_fits_screen`](crate::testing::accessibility::assert_text_fits_screen), the sweep built
/// for exactly the clipped-label defect painted text is most prone to.
///
/// The measured shape of that, September 2026: fifteen apps adopted the text sweep in one
/// round and two of the first five passed it VACUOUSLY. The launcher's whole surface yields
/// nine `Role::Button` nodes — its tile labels, its clock and its search field are painted,
/// and register nothing; the store's card names and blurbs go through `Token::CardTitle` and
/// raw galleys, so only its install-state switches were ever swept. A third app's adversary
/// had already exploited the same hole on purpose, painting a caption into an empty strip no
/// tree relation can see. The instrument was sound; its REACH was a fraction of "every app
/// now checks its text", and the gap was here, in the kit's own text helpers.
///
/// # Which text must be declared, and which may be painted
///
/// **Chrome is declared. Scene is painted.**
///
/// - **Chrome** — anything a person reads as INTERFACE: a tile's name, a clock, a column
///   header, a card title or blurb, a stat's value and its caption, a HUD readout, a menu
///   row, a breadcrumb. It goes through [`Token::paint_declared`],
///   [`Token::paint_scaled_declared`], or this function beside a hand-rolled
///   `painter.galley`. A consumer's `assert_text_fits_screen` then covers it.
/// - **Scene** — anything a person reads as CONTENT INSIDE a viewport: per-body annotations
///   in a 3-D scene, a fluid field's per-cell numbers, a waveform's thousand tick marks, a
///   map's every place name at every zoom. It stays on [`Token::paint`]. Declaring it would
///   put thousands of nodes into a tree egui rebuilds EVERY FRAME, and a screen reader
///   handed ten thousand sibling labels is not more accessible than one handed none — it is
///   a different way of being unusable. Such a surface owes a person a summary it declares
///   (what is selected, what is under the cursor, how many bodies there are), not a node per
///   glyph.
///
/// Why an opt-in sibling rather than teaching [`Token::paint`] itself: the token cannot tell
/// chrome from scene, the cost is not hypothetical (a node per painted string per frame,
/// plus a `Context` lock per call even when accessibility is switched off), and the two
/// alternatives are worse. A `Response`-returning variant needs a `&mut Ui` that most of
/// these call sites do not have — they are inside `&Painter`-only helpers by construction.
/// A debug-only ledger of painted strings would close the TEST half and leave the
/// SCREEN-READER half open, and would be a second instrument with its own blind spots to
/// keep in step with the first. So the rule is written down instead of guessed at, which is
/// the honest answer when the cost is real.
///
/// # What it promises, and what it does not
///
/// The node is exactly what egui builds for a plain `ui.label`: `Role::Label`, the string in
/// `value()`, bounds in screen points. A declared painted label is therefore
/// indistinguishable from a built one to every present and future tree-based instrument,
/// with no predicate anywhere needing to know this function exists.
///
/// Three limits, stated because silence about them would read as health:
///
/// - **The rect is the TEXT's, never the clip's.** A string amputated by a narrow clip rect
///   still declares where it wanted to be — intersecting with the clip would report the
///   amputation as a fit, which is the defect wearing the gate's own clothes.
/// - **The reading order is the window's, not the panel's.** A `Painter` does not know which
///   `Ui` it is inside, so the node parents to the accesskit ROOT. A screen reader announces
///   it at window level rather than in its panel's run. Correct order needs a built widget;
///   this is the honest ceiling of declaring from a painter.
/// - **It needs the kit's `accesskit` feature.** Without it this compiles to nothing, which
///   is what keeps the one-dependency standalone build standing. A consumer's a11y tests
///   have the feature by construction (the sweep is behind the same gate), so the test lane
///   always declares; the shipped binary declares only if the app turns the feature on.
///
/// Whitespace declares nothing. A veiled string ([`set_no_text`]) has no words to read, and a
/// `Role::Label` node with an empty value is noise a sweep would have to filter anyway.
///
/// ```ignore
/// // a hand-rolled galley, declared
/// let galley = Token::CardTitle.layout_wrapped(painter, name, color, 180.0, 2);
/// let rect = egui::Rect::from_min_size(pos, galley.size());
/// typography::declare_painted_text(painter, rect, galley.text());
/// painter.galley(rect.min, galley, color);
/// ```
#[allow(
    unused_variables,
    reason = "every argument is unused without `accesskit`"
)]
pub fn declare_painted_text(painter: &egui::Painter, rect: Rect, text: &str) {
    #[cfg(feature = "accesskit")]
    {
        if text.trim().is_empty() {
            return;
        }
        // Salted with this function's own name so a derived id can never collide with a real
        // widget's and stomp its node. Two identical strings anchored at the same point are
        // one node, which is the same node either would have built.
        let id = egui::Id::new((
            "axui::declare_painted_text",
            text,
            rect.min.x.to_bits(),
            rect.min.y.to_bits(),
        ));
        painter.ctx().accesskit_node_builder(id, |node| {
            node.set_role(egui::accesskit::Role::Label);
            node.set_value(text);
            node.set_bounds(egui::accesskit::Rect {
                x0: f64::from(rect.min.x),
                y0: f64::from(rect.min.y),
                x1: f64::from(rect.max.x),
                y1: f64::from(rect.max.y),
            });
        });
    }
}

pub(super) const INTER_REGULAR_DATA: &str = "atlas-inter-400-data";
pub(super) const INTER_MEDIUM_DATA: &str = "atlas-inter-500-data";
pub(super) const INTER_SEMIBOLD_DATA: &str = "atlas-inter-600-data";
pub(super) const INTER_BOLD_DATA: &str = "atlas-inter-700-data";
pub(super) const JETBRAINS_MONO_REGULAR_DATA: &str = "atlas-jetbrains-mono-400-data";

// Staged into OUT_DIR by `build.rs` from `AXUI_FONT_DIR` (default: the repository's
// `assets/fonts`). The indirection is what makes this crate relocatable — see build.rs.
pub(super) const INTER_REGULAR_BYTES: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/inter-regular"));
pub(super) const INTER_MEDIUM_BYTES: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/inter-medium"));
pub(super) const INTER_SEMIBOLD_BYTES: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/inter-semibold"));
pub(super) const INTER_BOLD_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/inter-bold"));
pub(super) const JETBRAINS_MONO_REGULAR_BYTES: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/jetbrains-mono-regular"));

pub(super) const FONT_INSTALL_MARKER: &str = "atlas-studio-fonts-installed";

/// Build the bundled interface font map, retaining egui's small emoji fallbacks.
/// Hebrew is unshaped by egui but needs no shaping beyond bidi, which callers
/// own; bundling it as a fallback lets every app render Hebrew text.
pub(super) const NOTO_HEBREW_DATA: &str = "noto-sans-hebrew";
pub(super) const NOTO_HEBREW_BYTES: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/noto-hebrew"));
/// The flat, natural and sharp signs (♭ ♮ ♯), which Inter lacks: a 2 KB subset
/// of DejaVu Sans, last in every family. Melody's key names need them.
pub(super) const MUSIC_SYMBOLS_DATA: &str = "music-symbols";
