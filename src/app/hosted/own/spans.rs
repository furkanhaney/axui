//! Which part of each row a shape with straight sides can touch, so that no
//! other pixel has to be measured.

/// A distance that grows evenly along a row.
#[derive(Clone, Copy)]
struct Slope {
    /// How much it grows for a pixel to the right, and for one down.
    step: (f64, f64),
    /// How many pixels to the right it takes to grow by one.
    per: f64,
    /// What it is at the corner everything is counted from.
    start: f64,
}

type At = (f32, f32);

/// The pixels `from` up to `to` of a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub from: i32,
    pub to: i32,
}
impl Slope {
    fn new(step: (f64, f64), start: f64) -> Self {
        Self {
            step,
            per: 1.0 / step.0,
            start,
        }
    }
}
impl Span {
    /// Empty rather than the wrong way round, and never past `row`.
    fn tidied(self, row: Self) -> Self {
        let from = self.from.clamp(row.from, row.to);
        Self {
            from,
            to: self.to.clamp(from, row.to),
        }
    }
    /// Only the pixels in whose middle, on the row `y`, `slope` is `least` or
    /// more.
    fn keep(&mut self, slope: Slope, y: i32, least: f64) {
        let here = slope.start + slope.step.1 * (f64::from(y) + 0.5);
        let step = slope.step.0;
        if step == 0.0 {
            if here < least {
                self.to = self.from;
            }
            return;
        }
        let edge = (least - here) * slope.per - 0.5;
        // A number too large for a pixel is cut to the largest there is.
        let whole = edge as i32;
        let below = whole.saturating_sub(i32::from(f64::from(whole) > edge));
        if step > 0.0 {
            let above = below.saturating_add(i32::from(f64::from(below) < edge));
            self.from = self.from.max(above);
        } else {
            self.to = self.to.min(below.saturating_add(1));
        }
    }
}

/// Fractions as narrow as the rasteriser's are off by this much, for points
/// this far out.
fn slack(points: &[At]) -> f64 {
    let far = points
        .iter()
        .fold(0.0_f32, |far, p| far.max(p.0.abs()).max(p.1.abs()));
    0.01 + f64::from(far) * 1e-6
}

/// How far a pixel is inside the line from `a` to `b`, for which `turn` says
/// which side that is.
fn inward(a: At, b: At, turn: f32) -> Option<Slope> {
    let [ax, ay, bx, by] = [a.0, a.1, b.0, b.1].map(f64::from);
    let (dx, dy) = (bx - ax, by - ay);
    let long = (dx * dx + dy * dy).sqrt();
    let (dx, dy) = (dx * f64::from(turn) / long, dy * f64::from(turn) / long);
    (long > 0.0).then(|| Slope::new((-dy, dx), dy * ax - dx * ay))
}

/// A shape with no dents, whose edge is softened over a pixel.
pub struct Convex {
    sides: Vec<Slope>,
    slack: f64,
}
impl Convex {
    pub fn new(corners: &[At], turn: f32) -> Self {
        let next = corners.iter().cycle().skip(1);
        let sides = corners.iter().zip(next);
        Self {
            sides: sides.filter_map(|(&a, &b)| inward(a, b, turn)).collect(),
            slack: slack(corners),
        }
    }
    /// The part of `row` it may touch, and the part of that it surely covers.
    pub fn on(&self, y: i32, row: Span) -> (Span, Span) {
        let mut touched = row;
        for &side in &self.sides {
            touched.keep(side, y, -0.5 - self.slack);
        }
        let touched = touched.tidied(row);
        // A few pixels are measured sooner than it is known which are covered.
        if touched.to - touched.from < 4 {
            let none = Span {
                from: touched.to,
                ..touched
            };
            return (touched, none);
        }
        let mut covered = touched;
        for &side in &self.sides {
            covered.keep(side, y, 0.5 + self.slack);
        }
        (touched, covered.tidied(touched))
    }
}

/// Everything within a reach of a straight line, and a little more.
pub struct Band {
    along: Slope,
    across: Slope,
    long: f64,
    reach: f64,
}
impl Band {
    pub fn new(from: At, to: At, reach: f32) -> Option<Self> {
        let across = inward(from, to, 1.0)?;
        let step = (across.step.1, -across.step.0);
        let start = step.0 * f64::from(from.0) + step.1 * f64::from(from.1);
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        Some(Self {
            along: Slope::new(step, -start),
            across,
            long: f64::from(dx).hypot(f64::from(dy)),
            reach: f64::from(reach) + slack(&[from, to]),
        })
    }
    /// The part of `row` it may touch.
    pub fn on(&self, y: i32, row: Span) -> Span {
        let mut on = row;
        let back = |slope: Slope| Slope {
            step: (-slope.step.0, -slope.step.1),
            per: -slope.per,
            start: -slope.start,
        };
        on.keep(self.across, y, -self.reach);
        on.keep(back(self.across), y, -self.reach);
        on.keep(self.along, y, -self.reach);
        on.keep(back(self.along), y, -self.reach - self.long);
        on.tidied(row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW: Span = Span { from: 0, to: 100 };

    #[test]
    fn a_square_touches_its_own_part_of_a_row() {
        let square = [(10.0, 10.0), (20.0, 10.0), (20.0, 20.0), (10.0, 20.0)];
        let square = Convex::new(&square, 1.0);
        let (touched, covered) = square.on(15, ROW);
        assert!((9..=10).contains(&touched.from) && (20..=21).contains(&touched.to));
        assert_eq!(covered, Span { from: 11, to: 19 });
        let (touched, covered) = square.on(40, ROW);
        assert!(touched.from == touched.to && covered.from == covered.to);
        // A level side below the row, reached only past the row's end.
        let far = [(100.0, 18.0), (320.0, 162.0), (350.0, 162.0)];
        let (touched, _) = Convex::new(&far, -1.0).on(163, ROW);
        assert_eq!(touched, Span { from: 100, to: 100 });
    }

    #[test]
    fn a_band_ends_where_its_line_does() {
        let band = Band::new((10.0, 50.5), (30.0, 50.5), 2.0).expect("a line");
        let on = band.on(50, ROW);
        assert!(
            (7..=8).contains(&on.from) && (32..=33).contains(&on.to),
            "{on:?}"
        );
        let off = band.on(60, ROW);
        assert_eq!(off.from, off.to);
        assert!(Band::new((1.0, 1.0), (1.0, 1.0), 2.0).is_none());
    }
}
