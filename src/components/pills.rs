// The pill/meter family (PillGlyph, count_pill, MeterInk, info_meter, split_ink_label,
// meter_pill, score_pill, pill widths, pill_impl) split out of `kit.rs` at its file-size
// ceiling. `include!`-spliced back into `crate::components`, so every existing `crate::components::*`
// path is unchanged.

/// The pictograph a [`count_pill`] can carry (extend as new stats need icons).
pub enum PillGlyph {
    Image,
    /// A task's fixed authoring contract (Class / Point / Box / Polygon / Paint).
    Mode(crate::design::icons::Icon),
    /// Annotation-shape instance count (box + point entries + polygon/line rings — see
    /// `atlas_labelstats::count_task_label_instances`). Reuses the dock's `Icon::Polygon`
    /// glyph (a closed ring with its vertices marked) rather than a bespoke pictograph —
    /// it's the existing icon closest to "a placed vector shape", and CLAUDE.md's own
    /// vocabulary already treats polygon-the-vector-tool as the stand-in for "a shape" (as
    /// opposed to raster paint, which this count explicitly excludes).
    Shapes,
}

/// A label centred on a filled bar, painted so it stays readable on BOTH sides of the fill
/// edge: the same glyphs go down twice through complementary clips, in `over_fill` ink where
/// the bar is filled and `over_well` ink where it is not.
///
/// **Why this cannot be one ink.** The obvious simplification — pick a colour that works
/// everywhere and paint once — does not survive the palette. A meter's fill is `fg_faint`,
/// which is a MID grey in both themes (`0x86` dark, `0x68` light), not a light tint. In the
/// light theme that fill is genuinely dark, so ordinary `fg` ink on top of it fails contrast;
/// in the dark theme the well is dark and `bg` ink fails there instead. Neither single ink
/// is readable across the whole bar, which is why the two-pass form exists.
///
/// **Why it lives in the kit.** Two call sites had grown their own copy of this, which is the
/// re-rolled component the UI rule forbids, and each copy spent its own clip exception. One
/// component, stated once, argued once.
///
/// `bar` is the whole track and `fill` the filled part of it; the caller has already painted
/// them. The text is centred on `bar`, so a caller whose label can outgrow the track should
/// [`ellipsize`] it first — the clip here is a colour mask, not a truncation mechanism, and it
/// will happily amputate a string that never fitted.
/// The **informative meter** — the bar form of the one progress grammar (owner doctrine,
/// 2026-08-17): everything a caption line would say about a meter belongs INSIDE the meter —
/// counts, identity, percentage — painted split-ink across the fill boundary. A bar with a
/// separate explanatory text line above or beside it is the re-rolled component this
/// replaces. [`meter_pill`] is the same philosophy in compact pill form; pick by the space,
/// never by re-rolling.
/// A known zero keeps a 2-point origin sliver so it cannot be read as unavailable; `None`
/// paints no fill at all and centres the text in well ink.
/// The four inks an [`info_meter`] paints with: the fill and well grounds, and the text
/// ink over each. One value object instead of four positional colours, so a call site
/// cannot transpose a ground with a text ink and the argument list stays readable.
#[derive(Clone, Copy)]
pub struct MeterInk {
    pub fill: Color32,
    pub well: Color32,
    pub over_fill: Color32,
    pub over_well: Color32,
}
