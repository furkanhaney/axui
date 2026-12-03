//! The Turing brand mark — the living orb `icons.rs` paints beside the dock glyphs.
//!
//! Split out of `icons.rs` so both files stay short (docs/conventions/naming.md). The drawing
//! is unchanged; the arc/ellipse helpers below are used by nothing else in the crate, which is
//! what made this the seam. `icons.rs` re-exports the public half, so every existing
//! `icons::draw_brandmark_anim` / `icons::STABLE_BRAND_ACCENT` path still resolves.

use egui::{Color32, Painter, Pos2, Rect, Stroke};

/// Stable and development channel colors for the vector brandmark. The desktop assets use
/// the same identities: stable is teal/blue, continuously updated development is green.
///
/// Defined in [`crate::design::palette`] and re-exported here, so `icons::STABLE_BRAND_ACCENT` and its
/// three siblings still resolve for every caller. The literals moved because two waivers were
/// being spent on one decision: the first covered the teal pair, and the green pair sat past
/// the waiver lookback and needed a second. Colour literals belong in `palette.rs` — the one
/// module the hardcoded-colour measure exempts — and putting them there costs no waiver at all.
pub use crate::design::palette::{
    DEVELOPMENT_BRAND_ACCENT, DEVELOPMENT_BRAND_BODY, STABLE_BRAND_ACCENT, STABLE_BRAND_BODY,
};

/// Per-frame animation parameters for the living orb (see the studio orb-alive piece).
/// All defaults are the resting stable globe: `wake=1.0` (fully awake), no spin, no pulse,
/// and no dirty tint. Development callers replace `accent` and `body` with the green pair.
pub struct OrbPaint {
    /// Channel identity color for the wireframe.
    pub accent: Color32,
    /// Channel identity color for the globe's filled body.
    pub body: Color32,
    /// Meridian rotation phase (radians) — spin + busy-turn + hover drift, summed.
    pub spin_phase: f32,
    /// Heartbeat brightness `0..1` — lifts the equator/meridians (brightness, never size).
    pub bright: f32,
    /// Expanding heartbeat ring: `(radius_multiple >= 1, alpha 0..1)` leaving the rim.
    pub ring: Option<(f32, f32)>,
    /// Wake sweep fraction `0..1`; `1.0` = fully awake (no sweep, parallels at full alpha).
    pub wake: f32,
    /// At-risk warm-tint amount `0..1` (STATIC hold — teal → amber).
    pub dirty: f32,
    /// One-shot rim-flash intensity `0..1` when data first goes at risk.
    pub dirty_flash: f32,
}

impl Default for OrbPaint {
    fn default() -> Self {
        Self {
            accent: STABLE_BRAND_ACCENT,
            body: STABLE_BRAND_BODY,
            spin_phase: 0.0,
            bright: 0.0,
            ring: None,
            wake: 1.0,
            dirty: 0.0,
            dirty_flash: 0.0,
        }
    }
}

pub(crate) fn lerp_col(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    // RATCHET-OK(hardcoded-color): a blend of the two colours handed in — it introduces
    // no colour of its own, and follows whatever `a` and `b` follow.
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Draw an open arc of `frac` of a full turn from `start` (radians), for the wake sweep.
fn draw_arc(p: &Painter, c: Pos2, r: f32, start: f32, frac: f32, stroke: Stroke) {
    let n = ((frac.abs() * 48.0).ceil() as usize).max(2);
    let mut pts = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let a = start + frac * std::f32::consts::TAU * (i as f32 / n as f32);
        pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
    }
    p.add(egui::Shape::line(pts, stroke));
}

/// The living orb: a wireframe globe modulated by `o` so it can pulse (a landed save),
/// turn (going home / Atlas working), sweep awake
/// (launch), or hold a warm amber tint (data at risk). Every motion is brightness/phase,
/// never a size change of the body. Fills `rect`.
pub fn draw_brandmark_anim(p: &Painter, rect: Rect, o: &OrbPaint) {
    let s = rect.width().min(rect.height());
    let scale = s / 32.0;
    let origin = rect.left_top();
    let c = Pos2::new(origin.x + 16.0 * scale, origin.y + 16.0 * scale);

    // The brandmark's own two tones — Atlas teal at rest, warning amber when data is at
    // risk — and the state readout is the CROSSFADE between them, so the pair has to be
    // fixed for the fade to mean anything. A logo that changed colour with the app theme
    // would also stop being the logo.
    // RATCHET-OK(hardcoded-color): brandmark identity + the at-risk warning tone.
    let amber = Color32::from_rgb(0xf0, 0x9a, 0x3c);
    let accent = lerp_col(o.accent, amber, o.dirty);
    let hot = lerp_col(accent, Color32::WHITE, 0.6 * o.bright.clamp(0.0, 1.0));
    let wake = o.wake.clamp(0.0, 1.0);
    let dim_a =
        (((165.0 + 90.0 * o.bright.clamp(0.0, 1.0)) * wake).round()).clamp(0.0, 255.0) as u8;
    let accent_dim = crate::design::palette::at_alpha(accent, dim_a);
    // The globe's body is the fixed channel identity, chosen by the caller — it is carried
    // through, not authored here, so there is no colour decision at this line to waive.
    let body = o.body;

    let r = 11.0 * scale;
    fill_ellipse(p, c, r, r, body);
    let lw = 1.15 * scale;

    // parallels (latitude) — unaffected by longitude rotation; fade in with the wake sweep
    for k in [-0.66f32, -0.34, 0.0, 0.34, 0.66] {
        let dy = r * k;
        let w = (r * r - dy * dy).max(0.0).sqrt();
        if w < 1.0 {
            continue;
        }
        let (col, width) = if k == 0.0 {
            (hot, lw * 1.1)
        } else {
            (accent_dim, lw)
        };
        stroke_ellipse(
            p,
            Pos2::new(c.x, c.y + dy),
            w,
            (w * 0.16).max(0.4 * scale),
            Stroke::new(width, col),
        );
    }

    // meridians (longitude) — six evenly-spaced longitudes whose apparent width is
    // r*|cos(long+phase)|; at phase 0 this reproduces the resting |cos| = 1,.866,.5,0
    // picture, and it rotates smoothly as `spin_phase` advances.
    for i in 0..6 {
        let theta = i as f32 * std::f32::consts::FRAC_PI_6 + o.spin_phase;
        let ct = theta.cos().abs();
        if ct > 0.985 {
            continue; // the rim, drawn separately
        }
        if ct < 0.06 {
            p.line_segment(
                [Pos2::new(c.x, c.y - r), Pos2::new(c.x, c.y + r)],
                Stroke::new(lw, accent_dim),
            );
        } else {
            stroke_ellipse(p, c, r * ct, r, Stroke::new(lw, accent_dim));
        }
    }

    // globe rim (brightens slightly on a dirty flash)
    let rim_col = lerp_col(accent, Color32::WHITE, 0.5 * o.dirty_flash.clamp(0.0, 1.0));
    p.circle_stroke(
        c,
        r,
        Stroke::new(
            lw * 1.4 * (1.0 + 0.4 * o.dirty_flash.clamp(0.0, 1.0)),
            rim_col,
        ),
    );

    // wake sweep: a bright leading arc travelling once around the rim on launch
    if wake < 1.0 {
        draw_arc(
            p,
            c,
            r,
            -std::f32::consts::FRAC_PI_2,
            wake,
            Stroke::new(lw * 1.6, hot),
        );
    }

    // heartbeat ring: a faint ring leaving the rim and fading
    if let Some((rmul, alpha)) = o.ring {
        let a = (alpha.clamp(0.0, 1.0) * 150.0).round() as u8;
        let col = crate::design::palette::at_alpha(accent, a);
        p.circle_stroke(c, r * rmul.max(1.0), Stroke::new(lw, col));
    }

    // dirty flash: one loud amber ring pulse when data first goes at risk
    if o.dirty_flash > 0.0 {
        let a = (o.dirty_flash.clamp(0.0, 1.0) * 180.0).round() as u8;
        let col = crate::design::palette::at_alpha(amber, a);
        p.circle_stroke(
            c,
            r * (1.0 + 0.4 * o.dirty_flash.clamp(0.0, 1.0)),
            Stroke::new(lw * 1.2, col),
        );
    }
}

fn fill_ellipse(p: &Painter, c: Pos2, rx: f32, ry: f32, color: Color32) {
    const N: usize = 40;
    let mut pts = Vec::with_capacity(N);
    for i in 0..N {
        let a = i as f32 / N as f32 * std::f32::consts::TAU;
        pts.push(Pos2::new(c.x + rx * a.cos(), c.y + ry * a.sin()));
    }
    p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

fn stroke_ellipse(p: &Painter, c: Pos2, rx: f32, ry: f32, stroke: Stroke) {
    const N: usize = 48;
    let mut pts = Vec::with_capacity(N);
    for i in 0..N {
        let a = i as f32 / N as f32 * std::f32::consts::TAU;
        pts.push(Pos2::new(c.x + rx * a.cos(), c.y + ry * a.sin()));
    }
    p.add(egui::Shape::closed_line(pts, stroke));
}
