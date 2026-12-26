//! What of `geometry` is drawn with egui, for apps written to egui itself.
use super::*;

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

pub(super) fn legal_painted_radii(rect: egui::Rect) -> [u8; 5] {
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
                    if painted.fill != Color32::TRANSPARENT || !painted.stroke.is_empty() {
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

impl Pad {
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

/// The layout width a scroll area reserves for its live scrollbar style.
///
/// Rasat uses a non-floating 20 pt rail, so this is 20 while a bar is visible and zero
/// while no bar is needed. Reading the style keeps consumers such as Store's grid math in
/// step with the component instead of duplicating the number.
#[must_use]
pub fn scroll_reserve(scroll: &egui::style::ScrollStyle) -> f32 {
    scroll.allocated_width()
}
