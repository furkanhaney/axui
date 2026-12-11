//! The closed set of legal corner radii and paddings.
//!
//! `palette.rs` closes the set of colours and `typography.rs` closes the set of type sizes.
//! Nothing closed this one, so the tree grew nine distinct corner radii — 5, 6, 7, 8, 9, 10,
//! 12, 14 and 20 — none of which any author chose against the others, because there was
//! nowhere to look them up. A surface radiused 9 pt beside one radiused 8 pt is not a design
//! decision, it is two people typing a number a week apart, and the reader cannot tell the
//! difference from an intentional contrast.
//!
//! The tiers below are the values the tree already converged on by weight of use, named for
//! the ROLE rather than the number, so a call site quotes a decision instead of authoring one.
//! `ad-hoc panel geometry` counts the literals that remain.
//!
//! **Snapping is not free.** Quoting a tier whose value differs from the literal it replaces
//! moves pixels, and the golden-image suite will say so. Convert exact matches freely; a call
//! site holding an off-tier value (5, 7, 9, 14, 20) is a judgement about whether that surface
//! is genuinely its own tier or was always a typo — make it deliberately, one site at a time,
//! and look at the result.

/// A corner radius, named for what it rounds.
///
/// Three classes, not five (owner, 2026-08-18: "same corner radius for everything, or 3
/// classes of same ratio"). Interactive one-line controls are not listed here at all —
/// they are PILLS, radius derived as half their own height ([`pill`]), so a lopsided or
/// off-tier control corner is unrepresentable. What remains for constants is the
/// containers, on one ×2 ladder:
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Radius {
    /// 5 pt — a micro-fill INSIDE another control: a progress bar's inner fill, a compact
    /// inline strip. Never the outer corner of anything a pointer targets.
    Inset,
    /// 10 pt — every contained surface: wells, tiles, cards, nav rows, grouped panels.
    Surface,
    /// 20 pt — modal dialogs and floating overlays, the outermost rounded thing on screen.
    Overlay,
}

impl Radius {
    /// Every constant radius class, in ascending order.
    pub const ALL: [Self; 3] = [Self::Inset, Self::Surface, Self::Overlay];

    /// The radius in logical points.
    #[must_use]
    pub const fn pt(self) -> f32 {
        match self {
            Self::Inset => 5.0,
            Self::Surface => 10.0,
            Self::Overlay => 20.0,
        }
    }
}

/// The pill class: an interactive one-line control's radius is half its height — a true
/// capsule, derived rather than quoted, so it cannot drift from the control it rounds.
#[must_use]
/// The corner radius that makes a shape of this height fully round.
///
/// Trivial arithmetic, named because open-coding `h / 2.0` is what produced the lopsided
/// caps the 2026-08-17 audit found. See [`PillGeometry::fully_round`].
pub fn pill(height: f32) -> f32 {
    height / 2.0
}

impl From<Radius> for egui::CornerRadius {
    fn from(radius: Radius) -> Self {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "every tier is a small positive whole number of points by construction"
        )]
        Self::same(radius.pt() as u8)
    }
}

/// One corner of a painted rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RectCorner {
    NorthWest,
    NorthEast,
    SouthWest,
    SouthEast,
}

/// One visible rectangle corner outside the kit's geometric vocabulary.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintedRadiusViolation {
    /// Top-level clipped-shape index followed by every nested `Shape::Vec` index.
    pub shape_path: Vec<usize>,
    pub rect: egui::Rect,
    pub corner: RectCorner,
    pub actual: u8,
    /// Square, the three constant tiers, and this rectangle's derived pill value.
    pub legal: [u8; 5],
}

/// A rectangle paint command whose coordinates cannot define a finite painted surface.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintedRectGeometryViolation {
    /// Top-level clipped-shape index followed by every nested `Shape::Vec` index.
    pub shape_path: Vec<usize>,
    pub rect: egui::Rect,
}

/// Exact findings from a visible `Shape::Rect` paint-command walk.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PaintedRadiusAudit {
    pub visible_rectangles: usize,
    pub rounded_rectangles: usize,
    pub invalid_rectangles: Vec<PaintedRectGeometryViolation>,
    pub violations: Vec<PaintedRadiusViolation>,
}

fn legal_painted_radii(rect: egui::Rect) -> [u8; 5] {
    let [inset, surface, overlay] = Radius::ALL.map(egui::CornerRadius::from);
    let pill = egui::CornerRadius::from(pill(rect.height()));
    [0, inset.nw, surface.nw, overlay.nw, pill.nw]
}

/// Audit visible rectangle paint commands against the kit's radius vocabulary.
///
/// This consumes renderer facts after layout and before tessellation. It recursively inspects
/// [`egui::Shape::Vec`] and deliberately ignores every non-rectangle shape. A rectangle with no
/// fill or stroke, or whose visual bounds have no positive-area intersection with its clip, was
/// not visibly painted and does not count.
#[must_use]
/// Walk a frame's painted shapes and report every rectangle whose corner radius violates
/// the kit's contract — the design system linting itself against its own output.
///
/// This is why the kit can promise a shape rather than merely document one. A component
/// that hand-rolls a radius, or a caller that paints its own card, is caught here at test
/// time rather than in a screenshot diff months later. Non-finite rectangles are reported
/// separately: a NaN rect paints nothing and silently loses whatever it was meant to show.
///
/// Shapes clipped entirely out of view are skipped — an off-screen rectangle has no radius
/// anyone can see, and flagging it would train readers to ignore the report.
pub fn audit_painted_rect_radii(shapes: &[egui::epaint::ClippedShape]) -> PaintedRadiusAudit {
    fn walk(
        shape: &egui::Shape,
        clip: egui::Rect,
        path: &mut Vec<usize>,
        audit: &mut PaintedRadiusAudit,
    ) {
        match shape {
            egui::Shape::Rect(painted) => {
                if !painted.rect.is_finite() {
                    if painted.fill != egui::Color32::TRANSPARENT || !painted.stroke.is_empty() {
                        audit.invalid_rectangles.push(PaintedRectGeometryViolation {
                            shape_path: path.clone(),
                            rect: painted.rect,
                        });
                    }
                    return;
                }
                if !painted.rect.is_positive() {
                    return;
                }
                if !painted.visual_bounding_rect().intersect(clip).is_positive() {
                    return;
                }
                audit.visible_rectangles += 1;
                if painted.corner_radius != egui::CornerRadius::ZERO {
                    audit.rounded_rectangles += 1;
                }
                let legal = legal_painted_radii(painted.rect);
                for (corner, actual) in [
                    (RectCorner::NorthWest, painted.corner_radius.nw),
                    (RectCorner::NorthEast, painted.corner_radius.ne),
                    (RectCorner::SouthWest, painted.corner_radius.sw),
                    (RectCorner::SouthEast, painted.corner_radius.se),
                ] {
                    if !legal.contains(&actual) {
                        audit.violations.push(PaintedRadiusViolation {
                            shape_path: path.clone(),
                            rect: painted.rect,
                            corner,
                            actual,
                            legal,
                        });
                    }
                }
            }
            egui::Shape::Vec(children) => {
                for (index, child) in children.iter().enumerate() {
                    path.push(index);
                    walk(child, clip, path, audit);
                    path.pop();
                }
            }
            egui::Shape::Noop
            | egui::Shape::Circle(_)
            | egui::Shape::Ellipse(_)
            | egui::Shape::LineSegment { .. }
            | egui::Shape::Path(_)
            | egui::Shape::Text(_)
            | egui::Shape::Mesh(_)
            | egui::Shape::QuadraticBezier(_)
            | egui::Shape::CubicBezier(_)
            | egui::Shape::Callback(_) => {}
        }
    }

    let mut audit = PaintedRadiusAudit::default();
    for (index, clipped) in shapes.iter().enumerate() {
        let mut path = vec![index];
        walk(&clipped.shape, clipped.clip_rect, &mut path, &mut audit);
    }
    audit
}

/// The control height tiers. Every fixed-height control is one of these; a
/// component never declares its own `HEIGHT: f32 = 30.0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Height {
    /// Compact actions inside a dense surface: menu and toolbar chips, badges' row.
    Chip,
    /// The band and form tier: search fields, text fields, band chips, segmented tabs.
    Control,
    /// Navigation and list rows.
    Row,
    /// Dialog buttons and work-tab rails.
    Button,
}

impl Height {
    #[must_use]
    pub const fn pt(self) -> f32 {
        match self {
            Self::Chip => 26.0,
            Self::Control => 30.0,
            Self::Row => 38.0,
            Self::Button => 40.0,
        }
    }
}

/// Inner padding for a framed surface, named for what it wraps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pad {
    /// 4 pt — the gap inside a chip or a compact inline strip.
    Tight,
    /// 8 pt — a control-sized surface: a small well, a popover row.
    Snug,
    /// 10 pt — the standard panel inset.
    Panel,
    /// 14 pt — a card that holds a heading plus content.
    Card,
    /// 18 pt — a modal dialog's breathing room.
    Dialog,
}

impl Pad {
    /// The padding in logical points.
    #[must_use]
    pub const fn pt(self) -> i8 {
        match self {
            Self::Tight => 4,
            Self::Snug => 8,
            Self::Panel => 10,
            Self::Card => 14,
            Self::Dialog => 18,
        }
    }

    /// Equal padding on all four sides.
    #[must_use]
    pub fn all(self) -> egui::Margin {
        egui::Margin::same(self.pt())
    }

    /// Independent horizontal and vertical tiers, for the rows that genuinely need a wider
    /// gutter than leading — a toolbar strip, a single-line field.
    #[must_use]
    pub fn by(horizontal: Self, vertical: Self) -> egui::Margin {
        egui::Margin::symmetric(horizontal.pt(), vertical.pt())
    }
}

/// The modular scale the tree already runs on: three equal steps per octave.
///
/// `S(n) = S(0) * 2^(n/3)`, so THREE steps double and the ratio between neighbours is
/// 1.259921 — near the 1.25 a modular scale usually reaches for, but exact, which is the
/// whole point: 1.25 compounds to 1.953 after three steps and never closes the octave, so
/// "one step bigger" means something slightly different at every size. Here it does not.
///
/// This did not start in the kit. `SystemGaugeSize` in `compute_system_topology_ui.rs`
/// authored it for the Compute dials, and `docs/ui/kit.md` has carried it as kit POLICY
/// ("Ring and dial sizes follow the three-steps-per-octave modular scale ... Do not
/// introduce an almost-equivalent local ratio such as 1.2, 1.25, 1.35, or 1.5") while the
/// only implementation lived in a `src/studio` file the kit cannot see. A rule stated in
/// the kit's own contract and implemented outside it is a rule the next author reinvents.
///
/// # Three sizes, not the whole keyboard
///
/// A ratio ladder is infinite in both directions, which is a trap: publishing every step a
/// formula can reach invites a surface to pick the one nobody else uses, and the ladder
/// stops meaning anything — the same failure as ten ad-hoc radii, wearing a name. So this
/// enum is exactly as large as the tree's measured need, and no larger.
///
/// Every ring in Studio is `M`, `L`, or `Xl` — steps 0, +1, +2, a span of two thirds that
/// does not even close ONE octave. There is no `Xs` or `S`: the spoke published them as
/// policy and nothing ever painted one. Widening this enum is a change you justify with a
/// call site, not with symmetry.
///
/// [`Radius`] is the OTHER range, and it samples the same ladder every THIRD step: 5, 10,
/// 20 are the octave points. Two ranges, three sizes each — thirds within an octave for
/// the things that scale continuously, octaves for the things that nest. That is the whole
/// vocabulary, and `radius_classes_are_octave_points_of_the_scale` proves it is one ladder
/// rather than two systems that happen to share a formula.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scale {
    /// The component's own base size — 100%.
    M,
    /// One step up — 125.992%.
    L,
    /// Two steps up — 158.740%.
    Xl,
}

impl Scale {
    /// The integer step this size sits at, `M` being zero.
    #[must_use]
    pub const fn step(self) -> i32 {
        match self {
            Self::M => 0,
            Self::L => 1,
            Self::Xl => 2,
        }
    }

    /// The multiplier to apply to a component's base size.
    #[must_use]
    pub fn factor(self) -> f32 {
        step_factor(self.step())
    }

    /// `base` at this size. A component that scales must scale EVERY dimension through the
    /// same call — a ring whose diameter grows a step while its stroke does not is not a
    /// bigger ring, it is a different design.
    #[must_use]
    pub fn of(self, base: f32) -> f32 {
        base * self.factor()
    }
}

/// The multiplier for an arbitrary integer number of steps, for the ratios that run further
/// than the five named sizes — a ring's stroke sits ten steps below its diameter.
#[must_use]
/// The scale multiplier `steps` rungs along the kit's size ladder, where three steps
/// double.
///
/// A geometric ladder rather than fixed increments, because perceived size is
/// multiplicative: +4pt is dramatic on a 12pt control and invisible on a 96pt one. Three
/// steps per doubling gives roughly 26% per rung — the smallest change that reads as
/// deliberate rather than as a rendering artefact.
pub fn step_factor(steps: i32) -> f32 {
    #[allow(
        clippy::cast_precision_loss,
        reason = "step counts are small integers; the ladder is never walked far enough for f32 mantissa loss to reach a paintable point"
    )]
    2.0_f32.powf(steps as f32 / 3.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The three answers `dormant_opacity` owes, on the palette pair that produced it.
    /// The middle one is the bug that shipped for an hour: `well` sits DARKER than the
    /// panel and `edge` sits lighter, so a signed difference answers zero — a scrollbar
    /// trough turned off by the function written to turn it on.
    #[test]
    fn a_dormant_mark_is_measured_by_distance_not_by_direction() {
        let dark = &crate::design::palette::DARK;
        let handle = dormant_opacity(egui::Color32::from_gray(140), dark.panel, dark.fg_faint);
        assert!(
            (0.1..=1.0).contains(&handle),
            "a handle in egui's own resting ink must reach the faint tier: {handle}"
        );
        let trough = dormant_opacity(dark.well, dark.panel, dark.edge);
        assert!(
            trough > 0.0,
            "the well is darker than the panel and the edge is lighter; \
             a signed difference calls that mark invisible"
        );
        assert_eq!(
            dormant_opacity(dark.panel, dark.panel, dark.fg_faint),
            1.0,
            "ink that IS the ground reaches nothing: the loudest honest answer, never a \
             division by zero"
        );
    }

    /// `dormant_loudness` is `dormant_opacity` read backwards, and the pair has to agree or
    /// one of them is lying: the alpha that reaches a target must reach exactly that
    /// target's distance from the ground. Asserted wherever the clamp does not bite — and
    /// on the palette pair where it DOES, the point is the other one: the answer is 1.0 and
    /// the mark still falls short of `edge`, which is why an opacity of 1.0 is not evidence
    /// of a loud mark.
    #[test]
    fn what_an_alpha_reaches_is_what_the_alpha_was_solved_for() {
        let dark = &crate::design::palette::DARK;
        let ink = egui::Color32::from_gray(140);
        let alpha = dormant_opacity(ink, dark.panel, dark.fg_faint);
        assert!(alpha < 1.0, "the clamp must not bite on this pair: {alpha}");
        let reached = dormant_loudness(ink, dark.panel, alpha);
        let wanted = dormant_loudness(dark.fg_faint, dark.panel, 1.0);
        assert!(
            (reached - wanted).abs() < 1e-4,
            "the solved alpha must land exactly on its target's loudness: reached \
             {reached}, wanted {wanted}"
        );
        let trough = dormant_opacity(dark.well, dark.panel, dark.edge);
        assert_eq!(trough, 1.0, "this is the pair where the clamp bites");
        assert!(
            dormant_loudness(dark.well, dark.panel, trough)
                < dormant_loudness(dark.edge, dark.panel, 1.0),
            "full strength and still quieter than a hairline — so 1.0 is not a loud mark, \
             and two marks cannot be ranked by their alphas"
        );
    }

    /// The tiers are strictly increasing. A vocabulary whose "larger" tier is not larger is
    /// worse than the literals it replaced, because a reader now trusts the name.
    /// The audit walks real paint output, where degenerate rectangles are ordinary: a
    /// zero-width divider, a collapsed row. They carry no visible corner, so they are
    /// skipped rather than judged — a radius violation reported against a rectangle
    /// nobody can see would be a false finding the reader has to dismiss every run.
    #[test]
    fn the_radius_audit_skips_rectangles_with_no_visible_area() {
        let clip = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(100.0));
        let degenerate = egui::epaint::RectShape::filled(
            egui::Rect::from_min_size(egui::Pos2::new(10.0, 10.0), egui::Vec2::new(0.0, 20.0)),
            egui::CornerRadius::from(7.0),
            egui::Color32::RED,
        );
        let audit = audit_painted_rect_radii(&[egui::epaint::ClippedShape {
            clip_rect: clip,
            shape: egui::Shape::Rect(degenerate),
        }]);
        assert_eq!(
            audit.visible_rectangles, 0,
            "a zero-area rectangle is not a visible rectangle"
        );
        assert!(
            audit.violations.is_empty(),
            "and it cannot violate a radius rule"
        );
    }

    #[test]
    fn radius_tiers_increase_and_pad_tiers_increase() {
        let radii = [Radius::Inset, Radius::Surface, Radius::Overlay];
        for pair in radii.windows(2) {
            assert!(
                pair[0].pt() < pair[1].pt(),
                "{:?} must be smaller than {:?}",
                pair[0],
                pair[1]
            );
        }
        let pads = [Pad::Tight, Pad::Snug, Pad::Panel, Pad::Card, Pad::Dialog];
        for pair in pads.windows(2) {
            assert!(
                pair[0].pt() < pair[1].pt(),
                "{:?} must be smaller than {:?}",
                pair[0],
                pair[1]
            );
        }
    }

    /// `Radius::Control` is the value the kit's own painted controls already use. If someone
    /// retunes the kit's chips and toolbar actions without moving the tier, a bespoke surface
    /// quoting the tier silently stops matching the stock control beside it — which is the
    /// exact drift a shared vocabulary exists to prevent.
    #[test]
    fn tiers_hold_the_ladder() {
        assert!(
            (Radius::Surface.pt() - 10.0).abs() < f32::EPSILON,
            "kit cards, wells, tiles and nav rows paint at 10 pt"
        );
        assert!(
            (Radius::Surface.pt() - Radius::Inset.pt() * 2.0).abs() < f32::EPSILON
                && (Radius::Overlay.pt() - Radius::Surface.pt() * 2.0).abs() < f32::EPSILON,
            "the three classes sit on one x2 ladder"
        );
        assert!(
            (pill(30.0) - 15.0).abs() < f32::EPSILON,
            "a 30 pt control is a true capsule"
        );
    }

    /// The named sizes are the percentages `docs/ui/kit.md` publishes as kit policy. The
    /// doc quotes them to three decimals; if the ladder ever drifts, the doc becomes a lie
    /// about the code rather than a description of it.
    #[test]
    fn named_sizes_match_the_published_percentages() {
        for (size, published) in [(Scale::M, 1.0), (Scale::L, 1.259_92), (Scale::Xl, 1.587_40)] {
            assert!(
                (size.factor() - published).abs() < 1e-5,
                "{size:?} is {}, docs/ui/kit.md publishes {published}",
                size.factor()
            );
        }
    }

    /// The vocabulary is no larger than its use. Three sizes spanning two steps do not close
    /// an octave — the moment a fourth appears, the ladder is wider than anything paints and
    /// has started inviting call sites to pick a step nobody else shares, which is the ten
    /// ad-hoc radii problem wearing a name.
    #[test]
    fn the_scale_stays_inside_one_octave() {
        let steps = [Scale::M, Scale::L, Scale::Xl].map(Scale::step);
        assert_eq!(
            steps,
            [0, 1, 2],
            "the three sizes are adjacent from the base"
        );
        let span = f32::from(i8::try_from(steps[2] - steps[0]).expect("small span"));
        assert!(
            span < 3.0,
            "the whole vocabulary spans {span} steps; three steps is an octave"
        );
        assert!(
            Scale::Xl.factor() < 2.0,
            "the largest size must not reach the octave the ladder reserves for Radius"
        );
    }

    /// The invariant the whole scheme buys: THREE steps double, exactly, at every anchor.
    /// A 1.25 ladder reaches 1.953 here and the octave never closes, which is why "one step
    /// bigger" drifts in meaning as a surface grows.
    #[test]
    fn three_steps_double_at_any_anchor() {
        for anchor in [4.0_f32, 8.8, 10.0, 90.0, 137.5] {
            let three_up = step_factor(3) * anchor;
            assert!(
                (three_up - anchor * 2.0).abs() < 1e-3,
                "three steps from {anchor} reached {three_up}, not {}",
                anchor * 2.0
            );
        }
        assert!((step_factor(0) - 1.0).abs() < f32::EPSILON);
        assert!(
            (step_factor(-3) - 0.5).abs() < 1e-6,
            "three steps down halves"
        );
    }

    /// `Radius` is not a second system. Its three classes are this ladder sampled at every
    /// third step, so the x2 ladder asserted in `tiers_hold_the_ladder` and the x2^(1/3)
    /// ladder here are one ladder, and a future tier cannot be added to one without landing
    /// on the other.
    #[test]
    fn radius_classes_are_octave_points_of_the_scale() {
        let surface = Radius::Surface.pt();
        assert!(
            (Radius::Inset.pt() - surface * step_factor(-3)).abs() < 1e-3,
            "Inset must be Surface three steps down"
        );
        assert!(
            (Radius::Overlay.pt() - surface * step_factor(3)).abs() < 1e-3,
            "Overlay must be Surface three steps up"
        );
    }

    /// The `Pad` tiers that ALREADY sit on the ladder, anchored at `Panel` (10 pt). Tight is
    /// four steps down (3.97 -> 4) and Snug is one (7.94 -> 8) — authored months apart by
    /// people who could not see each other, which is the evidence the ladder describes this
    /// tree rather than being imposed on it.
    ///
    /// `Card` (14) and `Dialog` (18) are NOT on it — nearest are 12.60/15.87 and 15.87/20 —
    /// and are deliberately left, counted, and moved one at a time under an owner's eye.
    /// Snapping them here would move pixels inside every card and dialog in the app.
    #[test]
    fn pad_tiers_on_the_ladder_are_exactly_on_it() {
        let panel = f32::from(Pad::Panel.pt());
        for (pad, steps) in [(Pad::Tight, -4), (Pad::Snug, -1), (Pad::Panel, 0)] {
            let ideal = panel * step_factor(steps);
            assert!(
                (f32::from(pad.pt()) - ideal).abs() < 0.5,
                "{pad:?} is {} pt; step {steps} from Panel is {ideal}",
                pad.pt()
            );
        }
    }

    /// The egui conversions round-trip the tier's own number, so quoting a tier and writing
    /// its literal cannot disagree.
    #[test]
    fn conversions_carry_the_tier_value() {
        assert_eq!(
            egui::CornerRadius::from(Radius::Surface),
            egui::CornerRadius::same(10)
        );
        assert_eq!(Pad::Card.all(), egui::Margin::same(14));
        assert_eq!(
            Pad::by(Pad::Panel, Pad::Tight),
            egui::Margin::symmetric(10, 4)
        );
    }

    fn clipped(shape: egui::Shape, clip_rect: egui::Rect) -> egui::epaint::ClippedShape {
        egui::epaint::ClippedShape { clip_rect, shape }
    }

    fn painted_rect(rect: egui::Rect, radius: egui::CornerRadius) -> egui::Shape {
        egui::Shape::Rect(egui::epaint::RectShape::filled(
            rect,
            radius,
            egui::Color32::WHITE,
        ))
    }

    #[test]
    fn paint_audit_accepts_square_and_every_constant_tier() {
        let clip = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 200.0));
        let shapes = [clipped(
            egui::Shape::Vec(
                [
                    egui::CornerRadius::ZERO,
                    egui::CornerRadius::from(Radius::Inset),
                    egui::CornerRadius::from(Radius::Surface),
                    egui::CornerRadius::from(Radius::Overlay),
                ]
                .into_iter()
                .zip([0.0, 48.0, 96.0, 144.0])
                .map(|(radius, y)| {
                    painted_rect(
                        egui::Rect::from_min_size(egui::pos2(0.0, y), egui::vec2(44.0, 44.0)),
                        radius,
                    )
                })
                .collect(),
            ),
            clip,
        )];

        let audit = audit_painted_rect_radii(&shapes);
        assert_eq!(audit.visible_rectangles, 4);
        assert_eq!(audit.rounded_rectangles, 3);
        assert!(audit.violations.is_empty(), "{:#?}", audit.violations);
    }

    #[test]
    fn paint_audit_accepts_height_derived_pill_and_mixed_square_corners() {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(80.0, 30.0));
        let mixed = egui::CornerRadius {
            nw: 0,
            ne: 15,
            sw: 0,
            se: 15,
        };
        let shapes = [clipped(painted_rect(rect, mixed), egui::Rect::EVERYTHING)];

        let audit = audit_painted_rect_radii(&shapes);
        assert_eq!(audit.visible_rectangles, 1);
        assert_eq!(audit.rounded_rectangles, 1);
        assert!(audit.violations.is_empty(), "{:#?}", audit.violations);
    }

    #[test]
    fn paint_audit_reports_each_illegal_corner_with_its_nested_shape_path() {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(80.0, 30.0));
        let shapes = [clipped(
            egui::Shape::Vec(vec![
                egui::Shape::Noop,
                painted_rect(rect, egui::CornerRadius::same(7)),
            ]),
            egui::Rect::EVERYTHING,
        )];

        let audit = audit_painted_rect_radii(&shapes);
        assert_eq!(audit.visible_rectangles, 1);
        assert_eq!(audit.rounded_rectangles, 1);
        assert_eq!(audit.violations.len(), 4);
        assert!(audit.violations.iter().all(|violation| {
            violation.shape_path == [0, 1]
                && violation.rect == rect
                && violation.actual == 7
                && violation.legal == [0, 5, 10, 20, 15]
        }));
    }

    #[test]
    fn paint_audit_skips_fully_clipped_and_invisible_rectangles() {
        let clip = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(20.0, 20.0));
        let outside = egui::Rect::from_min_size(egui::pos2(30.0, 30.0), egui::vec2(10.0, 10.0));
        let empty = egui::Shape::Rect(egui::epaint::RectShape::filled(
            clip,
            egui::CornerRadius::same(7),
            egui::Color32::TRANSPARENT,
        ));
        let shapes = [
            clipped(painted_rect(outside, egui::CornerRadius::same(7)), clip),
            clipped(empty, clip),
        ];

        let audit = audit_painted_rect_radii(&shapes);
        assert_eq!(audit, PaintedRadiusAudit::default());
    }

    #[test]
    fn paint_audit_reports_nonfinite_painted_geometry_before_deriving_a_pill() {
        let rect = egui::Rect::from_min_max(egui::pos2(f32::NAN, 0.0), egui::pos2(40.0, 40.0));
        let shapes = [clipped(
            painted_rect(rect, egui::CornerRadius::same(7)),
            egui::Rect::EVERYTHING,
        )];

        let audit = audit_painted_rect_radii(&shapes);
        assert_eq!(audit.visible_rectangles, 0);
        assert_eq!(audit.rounded_rectangles, 0);
        assert_eq!(audit.invalid_rectangles.len(), 1);
        assert_eq!(audit.invalid_rectangles[0].shape_path, [0]);
        assert!(audit.violations.is_empty(), "{:#?}", audit.violations);
    }
}

/// The three dimensions a [`choice_pill`](crate::components::choice_pill) needs, which used to
/// arrive as three bare `f32` in a row — any permutation compiled and produced a pill of
/// the wrong shape. Unlike a swapped label the mistake is at least visible in the first
/// frame, but it is still a mistake the types can refuse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PillGeometry {
    /// Corner radius.
    pub rounding: f32,
    /// Total pill height; the width comes from the laid-out label plus `hpad`.
    pub height: f32,
    /// Horizontal padding added to the label's measured width.
    pub hpad: f32,
}

impl PillGeometry {
    /// The two shapes that exist. `band_chip`'s own doc comment records why this is a
    /// closed set: the 2026-08-17 audit found lopsided caps and 2-point height drift, and
    /// they came from call sites picking their own numbers. A constructor that takes a
    /// height and derives a fully-round cap from it cannot drift.
    #[must_use]
    pub const fn fully_round(height: f32, hpad: f32) -> Self {
        Self {
            rounding: height / 2.0,
            height,
            hpad,
        }
    }

    /// The band control shape — see [`band_chip`](crate::components::band_chip).
    #[must_use]
    pub const fn band() -> Self {
        Self::fully_round(crate::components::controls::BAND_CONTROL_H, 26.0)
    }

    /// The segmented-tab shape used by dashboard pages and dialogs.
    #[must_use]
    pub const fn tab() -> Self {
        Self::fully_round(30.0, 26.0)
    }
}

/// The vertical metrics of a full-width instrument row — see
/// [`dial_row`](crate::components::metric::dial_row).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowMetrics {
    /// Height allocated for the whole row.
    pub height: f32,
    /// Amount the row's contents are inset from the top and bottom of that height.
    pub vertical_inset: f32,
}

/// The layout width a scroll area reserves for its live scrollbar style.
///
/// Rasat uses a non-floating 20 pt rail, so this is 20 while a bar is visible and zero
/// while no bar is needed. Reading the style keeps consumers such as Store's grid math in
/// step with the component instead of duplicating the number.
#[must_use]
pub fn scroll_reserve(scroll: &egui::style::ScrollStyle) -> f32 {
    scroll.allocated_width()
}

/// The opacity a DORMANT scrollbar mark wears, so that a bar nobody is hovering still
/// reads: the alpha at which `ink` over `ground` lands exactly as loud as `target`.
///
/// egui's floating scroll style rests at zero — the bar exists only under a pointer. A
/// phone has no pointer and a screenshot has no pointer, so four apps (reader,
/// git-workbench, world, store) each pixel-checked their own scrollbar strip, found flat
/// background, and each typed a different number into their own `ScrollStyle`. The number
/// is not theirs to choose: the family already decided how loud a quiet mark is, and it
/// said so in the palette. So the opacity is SOLVED rather than typed — a mark painted in
/// `ink` and composited over `ground` at alpha `a` has luminance `a·ink + (1-a)·ground`
/// (epaint blends in linear light), and this returns the `a` that puts that as far from
/// the ground as `target` is. Loudness is a DISTANCE, not a signed difference: a trough
/// painted in the family's `well` sits darker than the panel while the `edge` it should
/// match sits lighter, and a version of this that subtracted rather than measured
/// answered zero for exactly that pair — an invisible bar, from the function written to
/// end invisible bars. Pass the palette's own tokens as the target and the answer moves
/// with the theme instead of drifting from it.
///
/// Clamped to `0.0..=1.0`: a target the ink cannot reach (a handle asked to read louder
/// than its own colour) becomes fully opaque rather than a value egui would paint as
/// nonsense. An `ink` that IS the ground can reach nothing, so it returns 1.0 — the
/// loudest honest answer, and never a division by zero.
///
/// [`crate::app::runtime::install`] sets the two dormant opacities from this, beside the gutter
/// above, so every kit app's bars are visible from its first frame.
#[must_use]
pub fn dormant_opacity(ink: egui::Color32, ground: egui::Color32, target: egui::Color32) -> f32 {
    let reach = (luminance(ink) - luminance(ground)).abs();
    if reach < f32::EPSILON {
        return 1.0;
    }
    ((luminance(target) - luminance(ground)).abs() / reach).clamp(0.0, 1.0)
}

/// What a dormant mark at `alpha` ACTUALLY reaches: how far its composite over `ground`
/// lands from that ground. The inverse of [`dormant_opacity`], and the half that was
/// missing.
///
/// `dormant_opacity` answers *what alpha reaches this target*, and clamps — so it can
/// answer 1.0 for a mark that, at full strength, still falls short. Two marks solved that
/// way are each honest and together unranked: the trough's ink (`well`) sits so near the
/// panel on every family palette that it cannot reach even a hairline's loudness and its
/// answer is 1.0, the most OPAQUE value in the gutter, while the handle rests near a half.
/// Opacity is therefore not the order these two marks are in; this is. Measured
/// 2026-09-17, on the rects egui really emits: the handle out-reads the trough by twenty
/// times on Dark, Light and Deep alike, which an alpha comparison reads backwards.
///
/// Loudness is linear in `alpha` because a composite is, so this is the distance the mark
/// would reach at full strength, scaled — the same DISTANCE, never a signed difference,
/// for the same reason `dormant_opacity` measures one.
#[must_use]
pub fn dormant_loudness(ink: egui::Color32, ground: egui::Color32, alpha: f32) -> f32 {
    alpha * (luminance(ink) - luminance(ground)).abs()
}

/// Relative luminance, sRGB's own definition (WCAG's), which is the space a composite
/// actually happens in.
fn luminance(color: egui::Color32) -> f32 {
    let linear = |channel: u8| {
        let v = f32::from(channel) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
}
