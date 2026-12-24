//! Drawing contract for a readout, a grid of controls and a picture. A page written
//! against [`Surface`] runs on any host that implements it.
//!
//! This file compiles on its own with `core` alone and names no backend;
//! `tests/surface_contract.rs` holds it to that.
//!
//! What every host promises:
//!
//! - **Units.** Coordinates are logical points, x to the right and y down, in
//!   the same space as [`Surface::bounds`], whose origin need not be zero. The
//!   host applies the display scale; a page never sees pixels.
//! - **Order.** Later calls draw over earlier ones. Controls should not
//!   overlap: which one a press reaches is then unspecified.
//! - **Clipping.** A control's fill and text stay inside its rectangle. Only
//!   the focus ring may go outside, by at most 4 points, so leave a gap of 8
//!   between neighbours to keep rings clear of each other.
//! - **Overflow.** Text is one line and never wraps. [`Readout`] shrinks to
//!   fit and then loses its beginning; [`Tile`] keeps its size and is cut, so
//!   a page must choose labels that fit.
//! - **Activation.** [`Surface::tile`] answers `true` in one frame per press,
//!   on release of the primary button. A disabled page never activates.
//! - **Clicks.** A press is a click if it is let go on what it began on. The
//!   host may call it off when the pointer strayed or the press was very long,
//!   so a page must not count on either limit.
//! - **Frames.** A frame follows every input, and another follows that one, so
//!   what a page changes late in a frame shows without its asking. A page asks
//!   for frames only to show time passing.
//! - **Focus.** Where the host has keyboard focus, tiles take it in the order
//!   they are drawn, show it, and activate on Enter or Space. A readout never
//!   takes focus.
//! - **Pictures.** A picture is one named thing, however much is painted in
//!   it, and nothing painted leaves its rectangle. A picture takes no focus
//!   and no clicks: like a readout or a named part, it leaves them to what is
//!   under it. A target takes both, and its moves need keys as well.
//! - **Accessibility.** Where the host has an accessibility tree, a tile is a
//!   button named by its label, and a readout exposes its name and value.

/// A rectangle in logical points, from its top left corner.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn centered(center: Point, width: f32, height: f32) -> Rect {
        Rect {
            x: center.x - width / 2.0,
            y: center.y - height / 2.0,
            width,
            height,
        }
    }
    /// The rectangle with these for opposite corners, whichever two they are,
    /// such as where a drag began and where it is now.
    pub fn between(one: Point, other: Point) -> Rect {
        let (x, y) = (one.x.min(other.x), one.y.min(other.y));
        Rect {
            x,
            y,
            width: one.x.max(other.x) - x,
            height: one.y.max(other.y) - y,
        }
    }
    /// What both cover, if that is any more than an edge.
    pub fn overlap(&self, other: Rect) -> Option<Rect> {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let width = self.right().min(other.right()) - x;
        let height = self.bottom().min(other.bottom()) - y;
        (width > 0.0 && height > 0.0).then_some(Rect {
            x,
            y,
            width,
            height,
        })
    }
    pub fn right(&self) -> f32 {
        self.x + self.width
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }
    /// Whether `p` is inside, the edges included.
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x <= self.right() && p.y >= self.y && p.y <= self.bottom()
    }
    pub fn center(&self) -> Point {
        Point {
            x: self.x + self.width / 2.0,
            y: self.y + self.height / 2.0,
        }
    }
    /// The rectangle with every side moved in by `by`, or out when negative.
    /// One too small for that collapses to its centre.
    pub fn inset(&self, by: f32) -> Rect {
        let (dx, dy) = (by.min(self.width / 2.0), by.min(self.height / 2.0));
        Rect {
            x: self.x + dx,
            y: self.y + dy,
            width: self.width - 2.0 * dx,
            height: self.height - 2.0 * dy,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    /// The point `dx` to the right and `dy` down from this one.
    pub fn offset(self, dx: f32, dy: f32) -> Self {
        Self::new(self.x + dx, self.y + dy)
    }
}
/// The point one step on from another. A step is a [`Point`] too, as is the
/// difference of two points.
impl core::ops::Add for Point {
    type Output = Self;
    fn add(self, step: Self) -> Self {
        Self::new(self.x + step.x, self.y + step.y)
    }
}
impl core::ops::Sub for Point {
    type Output = Self;
    fn sub(self, from: Self) -> Self {
        Self::new(self.x - from.x, self.y - from.y)
    }
}
impl core::ops::Mul<f32> for Point {
    type Output = Self;
    fn mul(self, times: f32) -> Self {
        Self::new(self.x * times, self.y * times)
    }
}

/// What a mark in a picture means. The host's theme picks the colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    /// The page's own ground.
    Page,
    /// The sunken ground a picture sits on.
    Well,
    /// The raised ground of a panel or card.
    Panel,
    /// The hairline between two surfaces.
    Edge,
    /// Text, and the strongest mark.
    Strong,
    /// Secondary text.
    Dim,
    /// A hairline or a mark meant to recede.
    Faint,
    Accent,
    /// A ground that says a place is chosen, quieter than `Accent`.
    AccentSoft,
    /// Text on an `Accent` ground.
    OnAccent,
    Warn,
    Good,
    Danger,
    /// A ground that says something went wrong here.
    DangerSoft,
    /// The colour of stars and folders, for one more kind of thing.
    Gold,
    /// The ground of the thing the pointer is on.
    HoverGround,
    /// The ground of the chosen one among several, such as a list's row.
    ChosenGround,
    /// A colour that belongs to the thing drawn, such as a gem or a flag:
    /// red, green and blue, the same in every theme.
    Own(u8, u8, u8),
    /// One of the colours that tell a chart's series apart, by its place in
    /// their fixed order. Places past the eighth are one neutral grey.
    Series(u8),
}

/// A role and how opaque it is, from 0 to 255.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub role: Role,
    pub alpha: u8,
}
impl Ink {
    pub const PAGE: Ink = Ink::of(Role::Page);
    pub const WELL: Ink = Ink::of(Role::Well);
    pub const PANEL: Ink = Ink::of(Role::Panel);
    pub const EDGE: Ink = Ink::of(Role::Edge);
    pub const STRONG: Ink = Ink::of(Role::Strong);
    pub const DIM: Ink = Ink::of(Role::Dim);
    pub const FAINT: Ink = Ink::of(Role::Faint);
    pub const ACCENT: Ink = Ink::of(Role::Accent);
    pub const ACCENT_SOFT: Ink = Ink::of(Role::AccentSoft);
    pub const ON_ACCENT: Ink = Ink::of(Role::OnAccent);
    pub const WARN: Ink = Ink::of(Role::Warn);
    pub const GOOD: Ink = Ink::of(Role::Good);
    pub const DANGER: Ink = Ink::of(Role::Danger);
    pub const DANGER_SOFT: Ink = Ink::of(Role::DangerSoft);
    pub const GOLD: Ink = Ink::of(Role::Gold);
    pub const HOVER_GROUND: Ink = Ink::of(Role::HoverGround);
    pub const CHOSEN_GROUND: Ink = Ink::of(Role::ChosenGround);

    pub const fn of(role: Role) -> Ink {
        Ink { role, alpha: 255 }
    }
    /// The same ink, let through to this opacity.
    pub const fn at(self, alpha: u8) -> Ink {
        Ink { alpha, ..self }
    }
}

/// What a tile is for. The host's theme picks the colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    /// The ordinary control.
    Neutral,
    /// A lesser control, such as an edit key.
    Quiet,
    /// A control that stands out, such as an operator.
    Accent,
    /// The one action the page exists for.
    Primary,
}

/// An equally spaced grid inside a logical rectangle.
pub struct Grid {
    pub bounds: Rect,
    pub columns: usize,
    pub rows: usize,
    pub gap: f32,
}
impl Grid {
    /// The cell at a zero-based column and row. `gap` lies between cells, not
    /// around them. A grid too small for its gaps gives cells of size zero.
    ///
    /// # Panics
    /// When the column or row is outside the grid.
    pub fn cell(&self, column: usize, row: usize) -> Rect {
        assert!(column < self.columns && row < self.rows);
        let dx = (self.bounds.width + self.gap) / self.columns as f32;
        let dy = (self.bounds.height + self.gap) / self.rows as f32;
        Rect {
            x: self.bounds.x + column as f32 * dx,
            y: self.bounds.y + row as f32 * dy,
            width: (dx - self.gap).max(0.0),
            height: (dy - self.gap).max(0.0),
        }
    }
}

/// A button with a centred label.
pub struct Tile<'a> {
    /// The visible text and the accessible name.
    pub label: &'a str,
    pub tone: Tone,
    pub font_size: f32,
    /// The corner radius.
    pub radius: f32,
    /// Drawn highlighted, for the choice in effect.
    pub selected: bool,
}
/// A right-aligned value in a well.
pub struct Readout<'a> {
    /// The accessible name. It is not drawn.
    pub name: &'a str,
    pub value: &'a str,
    /// The space kept clear left and right of the value.
    pub inset: f32,
    /// The corner radius.
    pub radius: f32,
    /// The size for a value that fits.
    pub font_size: f32,
    /// The smallest size a long value shrinks to before it is cut.
    pub min_font_size: f32,
}
/// What a host draws and reports. The module docs hold the rules.
pub trait Surface {
    /// The room the page has this frame.
    fn bounds(&self) -> Rect;
    /// Draws a value that cannot be activated. It takes its place in the
    /// layout, as [`Surface::tile`] does. Assistive technology has it as a
    /// status with a name and a value, so that a change is read out once what
    /// is being said ends; it is no Tab stop.
    fn readout(&mut self, rect: Rect, display: Readout<'_>);
    /// Draws a button. Returns true once per activation, including keyboard activation.
    /// What the page lays out next goes below or beside `rect`, as after any
    /// other part, so a page that places its own claims the room only once.
    fn tile(&mut self, rect: Rect, tile: Tile<'_>) -> bool;
}

/// The host's text styles, for [`Canvas::styled`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// A digit or letter that is the picture's own subject.
    Display,
    Title,
    /// The name of a part of the page, or the figure on a tile.
    Section,
    /// A short heading inside a picture.
    Heading,
    /// Small spaced capitals, for a tag or the name over a group.
    Overline,
    /// The words on a button.
    Control,
    /// Ordinary reading text.
    Body,
    /// Fixed-width text, for codes and columns of figures.
    Code,
    Note,
    /// The smallest text, such as an axis label or a pencil mark.
    Caption,
}

/// Which part of a text lies on the point given for it, one way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Its left or top edge.
    Start,
    Middle,
    /// Its right or bottom edge.
    End,
}

/// Letters of a size and a face of their own, for [`Canvas::letter`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letters<'a> {
    /// In points.
    pub size: f32,
    /// A face the app brought, by its name. An empty name, or one the host does
    /// not have, is the host's usual face.
    pub face: &'a str,
}

/// Paints one picture. Coordinates are the page's own, as in [`Surface`].
pub trait Canvas {
    /// Where painting shows. What falls outside is cut.
    fn bounds(&self) -> Rect;
    /// Paints with everything outside `rect` cut as well.
    fn within(&mut self, rect: Rect, paint: &mut dyn FnMut(&mut dyn Canvas));
    fn fill(&mut self, rect: Rect, radius: f32, ink: Ink);
    /// A border of `width` points, drawn inside `rect`.
    fn outline(&mut self, rect: Rect, radius: f32, width: f32, ink: Ink);
    fn disc(&mut self, center: Point, radius: f32, ink: Ink);
    /// A circle's edge, `width` thick, half of it on each side of `radius`.
    fn ring(&mut self, center: Point, radius: f32, width: f32, ink: Ink);
    fn line(&mut self, from: Point, to: Point, width: f32, ink: Ink);
    /// A filled shape with no dents: its corners in order, either way round.
    fn shape(&mut self, corners: &[Point], ink: Ink);
    /// The edge of a shape, `width` thick, half of it outside. The shape may
    /// have dents, unlike a [`Canvas::shape`].
    fn shape_edge(&mut self, corners: &[Point], width: f32, ink: Ink);
    /// One line of plain text, `size` points tall, centred on a point.
    fn text(&mut self, center: Point, size: f32, text: &str, ink: Ink);
    /// [`Canvas::text`] whose right edge's middle is at `end`.
    fn text_before(&mut self, end: Point, size: f32, text: &str, ink: Ink);
    /// [`Canvas::text`] whose left edge's middle is at `start`.
    fn text_after(&mut self, start: Point, size: f32, text: &str, ink: Ink);
    /// One line in one of the host's styles, `scale` times its usual size,
    /// centred on a point.
    fn styled(&mut self, center: Point, style: Style, scale: f32, text: &str, ink: Ink);
    /// [`Canvas::styled`] with a chosen part of the text on `at`: `sides` says
    /// which, across and then down.
    fn write(
        &mut self,
        at: Point,
        sides: (Side, Side),
        style: Style,
        scale: f32,
        text: &str,
        ink: Ink,
    );
    /// [`Canvas::write`] at the usual size, cut with an ellipsis if it is wider
    /// than `width`. A host that cannot do that cuts it off where `width` ends.
    fn write_cut(
        &mut self,
        at: Point,
        sides: (Side, Side),
        style: Style,
        width: f32,
        text: &str,
        ink: Ink,
    ) {
        let (wide, _) = self.measure(style, text);
        if wide <= width {
            return self.write(at, sides, style, 1.0, text, ink);
        }
        let left = match sides.0 {
            Side::Start => at.x,
            Side::Middle => at.x - width / 2.0,
            Side::End => at.x - width,
        };
        let room = Rect {
            x: left,
            width,
            ..self.bounds()
        };
        let start = Point::new(left, at.y);
        self.within(room, &mut |canvas| {
            canvas.write(start, (Side::Start, sides.1), style, 1.0, text, ink);
        });
    }
    /// The width and height one line takes in a style at its usual size.
    fn measure(&mut self, style: Style, text: &str) -> (f32, f32) {
        self.measure_scaled(style, 1.0, text)
    }
    /// [`Canvas::measure`] at `scale` times the usual size. Letters are fitted
    /// to pixels, so this is not quite `scale` times the usual measure.
    fn measure_scaled(&mut self, style: Style, scale: f32, text: &str) -> (f32, f32);
    /// A line through `points` in order, `width` thick and bending without gaps.
    fn path(&mut self, points: &[Point], width: f32, ink: Ink);
    /// Filled triangles, for any area that is not a [`Canvas::shape`]. Ones
    /// that share an edge show no seam, even in a translucent ink.
    fn triangles(&mut self, corners: &[[Point; 3]], ink: Ink);
    /// Filled triangles whose colour runs smoothly from corner to corner. Each
    /// names three of `corners`; one that names a missing corner is left out.
    fn blend(&mut self, corners: &[(Point, Ink)], triangles: &[[u32; 3]]);
    /// One line in letters of its own, in any script, with a chosen part of it
    /// on `at` as in [`Canvas::write`]. Answers the room it took.
    fn letter(
        &mut self,
        at: Point,
        sides: (Side, Side),
        letters: Letters<'_>,
        text: &str,
        ink: Ink,
    ) -> Rect;
    /// The width and height [`Canvas::letter`] takes.
    fn measure_letters(&mut self, letters: Letters<'_>, text: &str) -> (f32, f32);
    /// One line of text in the host's title style, centred on a point.
    fn title(&mut self, center: Point, text: &str, ink: Ink);
}

/// What the pointer does over a [`Pictures::target`] this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pointer {
    pub hover: Option<Point>,
    /// Where the primary button clicked.
    pub click: Option<Point>,
    /// Where the secondary button clicked.
    pub other_click: Option<Point>,
    /// Where the pointer is while a button that went down here may still
    /// become a click. Use a [`Pictures::stroke_target`] to follow a drag.
    pub held: Option<Point>,
}

/// What the pointer does over a [`Pictures::stroke_target`] this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stroke {
    pub hover: Option<Point>,
    /// A button went down here, on the target.
    pub pressed: Option<Press>,
    /// Where the pointer is while a button is held, wherever it was pressed
    /// and even once it has left the target. None ends the stroke.
    pub held: Option<Point>,
    /// How far the wheel turned over the target, in points: down is negative.
    /// What the target stands on may scroll by it too.
    pub wheel: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Press {
    /// Where the button went down, though the pointer may have moved on since.
    pub at: Point,
    /// Whether it was a button other than the primary one.
    pub other: bool,
}

/// What the pointer does over a [`Pictures::grab_target`] this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grab {
    pub hover: Option<Point>,
    /// Where the primary button clicked, if it was not a drag.
    pub click: Option<Point>,
    /// The click was the second of two in quick succession. The first was also
    /// a click of its own.
    pub double_clicked: bool,
    /// A drag that began here is going on, though it may be resting.
    pub dragged: bool,
    /// How far that drag moved since the last frame, across and then down.
    pub moved: (f32, f32),
    /// How far the wheel turned over the target, in points: down is negative.
    /// A host may ease a notch over several frames in
    /// `axui::app::hosted::Context::wheel`; here it comes at once.
    pub wheel: f32,
    /// The factor a pinch, or the wheel with Ctrl, asks to zoom by; 1 is none.
    pub zoom: f32,
}

/// A host that can show pictures as well as controls.
pub trait Pictures: Surface {
    /// Shows a picture named `name` for assistive technology, clipped to
    /// `rect`. `paint` is called once.
    fn picture(&mut self, rect: Rect, name: &str, paint: &mut dyn FnMut(&mut dyn Canvas));
    /// Where the pointer rests over `rect`, if nothing covers it. This claims
    /// nothing: use it for a picture that says more where it is pointed at,
    /// such as a chart, and only for what is also said elsewhere.
    fn hovering(&self, rect: Rect) -> Option<Point>;
    /// A picture that takes clicks, such as a game board. This claims its
    /// place and name and draws nothing, so the page can act on a click and
    /// then [`Pictures::paint`] the outcome in the same frame. What is laid out
    /// next goes below or beside `rect`, as after any other part.
    ///
    /// It is a Tab stop while it can be pressed, and not while it is disabled.
    /// The host draws a ring inside it, over what the page paints there. A key
    /// points at no place in a picture, so none of them clicks: the page hears
    /// them all, Enter and the arrows too, and must offer the same moves on the
    /// keyboard.
    fn target(&mut self, rect: Rect, name: &str) -> Pointer;
    /// A [`Pictures::target`] for strokes that begin on the press and follow
    /// the pointer, such as filling squares in a grid.
    fn stroke_target(&mut self, rect: Rect, name: &str) -> Stroke;
    /// A [`Pictures::target`] for a picture larger than its room, such as a
    /// map, that is dragged and zoomed. It has the wheel to itself while the
    /// pointer is on it: what it stands on does not scroll.
    fn grab_target(&mut self, rect: Rect, name: &str) -> Grab;
    /// Names one part of a picture, such as a board's cell, for assistive
    /// technology and for whoever rests the pointer on it. It draws nothing
    /// and leaves clicks to the target it lies on.
    fn part(&mut self, rect: Rect, name: &str);
    /// Paints, clipped to `rect`, without claiming a place or a name.
    fn paint(&mut self, rect: Rect, paint: &mut dyn FnMut(&mut dyn Canvas));
}
