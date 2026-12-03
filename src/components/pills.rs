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

/// A small stat pill anchored by its RIGHT-CENTER point: optional pictograph + a legible
/// control-sized value on a quiet well. Returns the pill rect (for hover regions).
pub fn count_pill(p: &egui::Painter, right_center: Pos2, glyph: &PillGlyph, text: &str) -> Rect {
    let ink = crate::design::palette::gray_tier(crate::design::palette::current(), 0xcf);
    pill_impl(p, right_center, glyph, &[(text, ink)], None)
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

/// A rounded progress bar with its reading painted INSIDE the bar rather than beside it,
/// so a row of meters costs one lane instead of two.
///
/// `fraction` is clamped to `0.0..=1.0`. Passing `None` means the quantity is unknown — the
/// well is painted empty and the text is drawn in the over-well ink, which is how an
/// unreadable sensor differs from one reporting zero. Those are not the same state and a
/// bar at 0% would tell the reader they were.
///
/// The two ink pairs in [`MeterInk`] exist because text crossing the fill boundary needs a
/// colour that survives both grounds.
pub fn info_meter(
    p: &egui::Painter,
    bar: Rect,
    fraction: Option<f32>,
    text: &str,
    token: Token,
    ink: MeterInk,
) {
    let MeterInk {
        fill: fill_color,
        well: well_color,
        over_fill,
        over_well,
    } = ink;
    const RADIUS: f32 = 5.0;
    p.rect_filled(bar, RADIUS, well_color);
    let Some(fraction) = fraction else {
        token.paint(p, bar.center(), Align2::CENTER_CENTER, text, over_well);
        return;
    };
    let fraction = fraction.clamp(0.0, 1.0);
    let mut fill = bar;
    fill.set_width(if fraction > 0.0 {
        (bar.width() * fraction).max(2.0)
    } else {
        0.0
    });
    if fill.width() > 0.0 {
        p.rect_filled(fill, RADIUS, fill_color);
    } else {
        p.rect_filled(
            Rect::from_min_size(bar.left_top(), egui::Vec2::new(2.0, bar.height())),
            1.0,
            fill_color,
        );
    }
    split_ink_label(p, bar, fill, token, text, over_fill, over_well);
}

/// Paint text across a meter's fill boundary, switching ink at the edge so each half sits
/// on a ground it contrasts with.
///
/// A single colour cannot do this: whatever reads on the fill disappears on the well, and
/// the reading is exactly what must stay legible. The text is painted twice and clipped to
/// either side of `fill` rather than colour-blended, so a glyph straddling the boundary
/// splits cleanly mid-stroke.
pub fn split_ink_label(
    p: &egui::Painter,
    bar: Rect,
    fill: Rect,
    token: Token,
    text: &str,
    over_fill: Color32,
    over_well: Color32,
) {
    let well = Rect::from_min_max(
        Pos2::new(fill.right().clamp(bar.left(), bar.right()), bar.top()),
        bar.right_bottom(),
    );
    // The two regions as data, so the clip is written ONCE. Spelling the passes out
    // separately needs a second exception for a second copy of the same argument, and the
    // waiver count is there precisely to make that cost visible.
    for (region, ink) in [(fill.intersect(bar), over_fill), (well, over_well)] {
        if region.width() > 0.0 {
            // Bound to its own name so the clip stays on the line after this waiver. Inlined
            // into the `paint` call it survived only because rustfmt happened to wrap the
            // arguments at three lines — the exact reach of the waiver lookback — and one more
            // argument would have silently un-waived it and reddened the gate.
            // RATCHET-OK(clip): a colour mask rather than a truncation — the two regions are
            // complementary and cover the whole track, so every glyph is painted in full.
            let masked = p.with_clip_rect(region);
            token.paint(&masked, bar.center(), Align2::CENTER_CENTER, text, ink);
        }
    }
}

/// The **completeness meter** variant of [`count_pill`]: the same pill, reading
/// `<done>/<total>`, with its well filled left-to-right by `done/total`.
///
/// One pill answers both questions a task card is asked — how big is this task, and how far
/// through it is the confirming pass — without spending a third badge or a second row on a
/// card that must stay legible four-across. `done` leads in bright ink because it is the
/// number that moves; the total stays quiet behind the slash. `done == 0` falls back to a
/// plain [`count_pill`] so untouched tasks carry no empty progress furniture.
pub fn meter_pill(
    p: &egui::Painter,
    right_center: Pos2,
    glyph: &PillGlyph,
    done: usize,
    total: usize,
) -> Rect {
    let pal = crate::design::palette::current();
    let dim = crate::design::palette::gray_tier(pal, 0xcf);
    if done == 0 || total == 0 {
        return pill_impl(p, right_center, glyph, &[(&total.to_string(), dim)], None);
    }
    #[allow(
        clippy::cast_precision_loss,
        reason = "done/total are item counts and the quotient is only ever a pill's fill fraction — f32 is exact past any count a roster can hold, and a sub-pixel error would not survive the round to pixels anyway"
    )]
    let frac = (done as f32 / total as f32).clamp(0.0, 1.0);
    let lead = if done >= total {
        pal.ok
    } else {
        crate::design::palette::fg()
    };
    let quiet = crate::design::palette::gray_tier(pal, 0x9a);
    pill_impl(
        p,
        right_center,
        glyph,
        &[(&done.to_string(), lead), (&format!("/{total}"), quiet)],
        Some(frac),
    )
}

/// A 0..=1 quality score as a pill whose well fills by that fraction — the same furniture
/// [`meter_pill`] gives a task's progress, for the same reason: a bare percentage is read,
/// a filled well is *seen*, and a column of them can be compared without reading any of
/// them. `glyph` names what the score belongs to, so the row survives No Text mode.
pub fn score_pill(
    p: &egui::Painter,
    right_center: Pos2,
    glyph: &PillGlyph,
    frac: f32,
    text: &str,
) -> Rect {
    let pal = crate::design::palette::current();
    let frac = frac.clamp(0.0, 1.0);
    pill_impl(p, right_center, glyph, &[(text, pal.ok)], Some(frac))
}

/// The width a [`count_pill`] would occupy for `text` — for callers that must decide
/// whether a badge still fits before committing it to the paint list.
pub fn count_pill_width(p: &egui::Painter, glyph: &PillGlyph, text: &str) -> f32 {
    let ink = crate::design::palette::gray_tier(crate::design::palette::current(), 0xcf);
    pill_width(p, glyph, &[(text, ink)])
}

fn pill_width(p: &egui::Painter, glyph: &PillGlyph, runs: &[(&str, Color32)]) -> f32 {
    let text_w: f32 = runs
        .iter()
        .map(|(text, color)| Token::Control.layout_no_wrap(p, *text, *color).size().x)
        .sum();
    let icon_w = match glyph {
        PillGlyph::Image | PillGlyph::Mode(_) | PillGlyph::Shapes => 19.0,
    };
    text_w + icon_w + 20.0
}

/// Shared pill body: quiet well, optional left-to-right fill, pictograph, then the text
/// runs laid end to end. `fill` is clipped to the pill's own rounded shape, so a partly
/// filled meter keeps the pill's silhouette instead of growing a square edge.
fn pill_impl(
    p: &egui::Painter,
    right_center: Pos2,
    glyph: &PillGlyph,
    runs: &[(&str, Color32)],
    fill: Option<f32>,
) -> Rect {
    let pal = crate::design::palette::current();
    let ink = crate::design::palette::gray_tier(pal, 0xcf);
    let pw = pill_width(p, glyph, runs);
    let pill = Rect::from_min_size(
        Pos2::new(right_center.x - pw, right_center.y - 12.0),
        Vec2::new(pw, 24.0),
    );
    p.rect_filled(pill, 12.0, crate::design::palette::gray_tier(pal, 0x22));
    if let Some(frac) = fill {
        let frac = frac.clamp(0.0, 1.0);
        if frac > 0.0 {
            let done_col = if frac >= 1.0 {
                pal.ok.gamma_multiply(0.30)
            } else {
                crate::design::palette::accent().gamma_multiply(0.30)
            };
            // A floor of 8 pt on the visible fill. Below it the rounded clip leaves a
            // one-pixel curved sliver at the pill's left edge that reads as a rendering
            // artifact rather than as "barely started" — 4 confirmed frames out of 256 is a
            // real state and deserves a legible mark, not a scratch.
            let window = Rect::from_min_max(
                pill.min,
                Pos2::new(
                    pill.left() + (pill.width() * frac).max(8.0).min(pill.width()),
                    pill.bottom(),
                ),
            );
            p.with_clip_rect(window).rect_filled(pill, 12.0, done_col);
        }
    }
    let mut x = pill.left() + 9.0;
    match glyph {
        PillGlyph::Image => {
            let icon =
                Rect::from_min_size(Pos2::new(x, pill.center().y - 5.5), Vec2::new(14.0, 11.0));
            image_glyph(p, icon, ink);
            x = icon.right() + 5.0;
        }
        PillGlyph::Mode(glyph) => {
            let icon = Rect::from_min_size(Pos2::new(x, pill.center().y - 6.0), Vec2::splat(12.0));
            crate::design::icons::draw_icon(p, icon, *glyph, ink);
            x = icon.right() + 5.0;
        }
        PillGlyph::Shapes => {
            let icon = Rect::from_min_size(Pos2::new(x, pill.center().y - 6.0), Vec2::splat(12.0));
            crate::design::icons::draw_icon(p, icon, crate::design::icons::Icon::Polygon, ink);
            x = icon.right() + 5.0;
        }
    }
    for (text, color) in runs {
        let painted = Token::Control.paint(
            p,
            Pos2::new(x, pill.center().y),
            Align2::LEFT_CENTER,
            *text,
            *color,
        );
        x = painted.right();
    }
    pill
}
