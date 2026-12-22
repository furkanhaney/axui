//! The portable drawing contract, `crate::surface`, over the brush.
use super::brush::{overlap, Anchor, Brush, END, MIDDLE, START};
use super::colors;
use super::core::{Kind, Response};
use super::input::Button;
use super::pane::Pane;
use super::text::Face;
use crate::design::{palette, typography::Token};
use crate::surface::{
    Canvas, Grab, Ink, Pictures, Point, Pointer, Press, Readout, Rect, Side, Stroke, Style,
    Surface, Tile, Tone,
};

impl Surface for Pane<'_> {
    fn bounds(&self) -> Rect {
        self.flow.room
    }
    fn readout(&mut self, rect: Rect, display: Readout<'_>) {
        /// How far the value stands from the well's bottom.
        const RISE: f32 = 18.0;
        let name = format!("{}: {}", display.name, display.value);
        self.sense(rect, Kind::Value, &name, true);
        let pal = palette::current();
        let brush = self.brush();
        brush.fill(rect, display.radius, pal.well);
        brush.outline(rect, display.radius, 1.0, pal.edge);
        let room = rect.width - 2.0 * display.inset;
        let mut size = display.font_size;
        let run = loop {
            let run = brush.lay_out(Face::plain(size), display.value, None);
            if run.width <= room || size <= display.min_font_size {
                break run;
            }
            size = (size - 2.0).max(display.min_font_size);
        };
        // Its end stays put, so past the smallest size its beginning goes.
        let well = Rect {
            x: rect.x + display.inset,
            width: room.max(0.0),
            ..rect
        };
        let corner = Point::new(well.right() - run.width, rect.bottom() - RISE - run.height);
        brush.within(well).put(&run, corner, pal.fg);
    }
    fn tile(&mut self, rect: Rect, tile: Tile<'_>) -> bool {
        let (_, response) = self.sense(rect, Kind::Button, tile.label, false);
        let pal = palette::current();
        let (fill, ink) = match tile.tone {
            Tone::Neutral => (pal.edge, pal.fg),
            Tone::Quiet => (pal.panel, pal.fg_dim),
            Tone::Accent => (pal.accent_soft, pal.accent),
            Tone::Primary => (pal.accent, pal.on_accent),
        };
        let fill = if response.held.is_some() {
            fill.gamma_multiply(0.75)
        } else if response.hover.is_some() || tile.selected {
            fill.gamma_multiply(1.25)
        } else {
            fill
        };
        let brush = self.brush();
        brush.fill(rect, tile.radius, fill);
        if response.focused {
            // 2 points clear of the tile and 2 wide, the most it may reach.
            let ring = rect.inset(-4.0);
            brush.outline(ring, tile.radius + 4.0, 2.0, pal.accent);
        }
        let face = Face::plain(tile.font_size);
        let inside = brush.within(rect);
        inside.text(rect.center(), MIDDLE, face, tile.label, ink);
        response.activated()
    }
}

impl Pictures for Pane<'_> {
    fn picture(&mut self, rect: Rect, name: &str, paint: &mut dyn FnMut(&mut dyn Canvas)) {
        self.sense(rect, Kind::Picture, name, true);
        self.paint(rect, paint);
    }
    fn target(&mut self, rect: Rect, name: &str) -> Pointer {
        let (_, response) = self.sense(rect, Kind::Picture, name, false);
        Pointer {
            hover: response.hover,
            click: response.click,
            other_click: response.other_click,
            held: response.held,
        }
    }
    fn stroke_target(&mut self, rect: Rect, name: &str) -> Stroke {
        let (_, response) = self.sense(rect, Kind::Picture, name, false);
        if !self.enabled {
            return Stroke::default();
        }
        let held = self.core.with(|s| s.stroke());
        Stroke {
            hover: response.hover,
            pressed: response.began.map(|(button, at)| Press {
                at,
                other: button != Button::Primary,
            }),
            held,
            wheel: self.wheel(&response),
        }
    }
    fn hovering(&self, rect: Rect) -> Option<Point> {
        let seen = overlap(rect, self.clip);
        self.core.with(|s| s.over(seen))
    }
    fn grab_target(&mut self, rect: Rect, name: &str) -> Grab {
        /// How far a press may go and still be a click.
        const STRAY: f32 = 6.0;
        let (id, response) = self.sense(rect, Kind::Picture, name, false);
        let wheel = self.wheel(&response);
        self.core.with(|s| {
            let began = s.pressed_now();
            let moved = response.drag.map_or((0.0, 0.0), |_| s.moved);
            let strayed = s.kept.entry(id).or_default();
            if began {
                *strayed = 0.0;
            }
            *strayed += moved.0.hypot(moved.1);
            Grab {
                hover: response.hover,
                click: response.click.filter(|_| *strayed <= STRAY),
                double_clicked: response.double && *strayed <= STRAY,
                moved,
                wheel,
                zoom: response.hover.map_or(1.0, |_| s.zoom),
            }
        })
    }
    fn part(&mut self, rect: Rect, name: &str) {
        self.sense(rect, Kind::Label, name, true);
        if self.enabled && self.hovering(rect).is_some() {
            self.core.with(|s| s.tip(rect, name));
        }
    }
    fn paint(&mut self, rect: Rect, paint: &mut dyn FnMut(&mut dyn Canvas)) {
        paint(&mut self.brush().within(rect));
    }
}

impl Pane<'_> {
    /// How far the wheel turned over a part, which then has it to itself.
    fn wheel(&self, response: &Response) -> f32 {
        if response.hover.is_none() {
            return 0.0;
        }
        self.core.with(|s| std::mem::take(&mut s.wheel.1))
    }
}

fn token(style: Style) -> Token {
    match style {
        Style::Display => Token::Display,
        Style::Title => Token::ScreenTitle,
        Style::Heading => Token::CardTitle,
        Style::Overline => Token::Overline,
        Style::Control => Token::Control,
        Style::Body => Token::Body,
        Style::Code => Token::Mono,
        Style::Note => Token::Metadata,
        Style::Caption => Token::Caption,
    }
}

impl Brush<'_> {
    fn words(&self, at: Point, anchor: Anchor, size: f32, text: &str, ink: Ink) {
        self.text(at, anchor, Face::plain(size), text, colors::of(ink));
    }
}

impl Canvas for Brush<'_> {
    fn fill(&mut self, rect: Rect, radius: f32, ink: Ink) {
        Brush::fill(self, rect, radius, colors::of(ink));
    }
    fn outline(&mut self, rect: Rect, radius: f32, width: f32, ink: Ink) {
        Brush::outline(self, rect, radius, width, colors::of(ink));
    }
    fn disc(&mut self, center: Point, radius: f32, ink: Ink) {
        Brush::disc(self, center, radius, colors::of(ink));
    }
    fn ring(&mut self, center: Point, radius: f32, width: f32, ink: Ink) {
        Brush::ring(self, center, radius, width, colors::of(ink));
    }
    fn line(&mut self, from: Point, to: Point, width: f32, ink: Ink) {
        Brush::line(self, from, to, width, colors::of(ink));
    }
    fn shape(&mut self, corners: &[Point], ink: Ink) {
        Brush::shape(self, corners, colors::of(ink));
    }
    fn shape_edge(&mut self, corners: &[Point], width: f32, ink: Ink) {
        Brush::path(self, corners, true, width, colors::of(ink));
    }
    fn text(&mut self, center: Point, size: f32, text: &str, ink: Ink) {
        self.words(center, MIDDLE, size, text, ink);
    }
    fn text_before(&mut self, end: Point, size: f32, text: &str, ink: Ink) {
        self.words(end, END, size, text, ink);
    }
    fn text_after(&mut self, start: Point, size: f32, text: &str, ink: Ink) {
        self.words(start, START, size, text, ink);
    }
    fn styled(&mut self, center: Point, style: Style, scale: f32, text: &str, ink: Ink) {
        let middle = (Side::Middle, Side::Middle);
        self.write(center, middle, style, scale, text, ink);
    }
    fn write(
        &mut self,
        at: Point,
        sides: (Side, Side),
        style: Style,
        scale: f32,
        text: &str,
        ink: Ink,
    ) {
        let part = |side| match side {
            Side::Start => 0.0,
            Side::Middle => 0.5,
            Side::End => 1.0,
        };
        let face = Face::scaled(token(style), scale);
        let anchor = (part(sides.0), part(sides.1));
        Brush::text(self, at, anchor, face, text, colors::of(ink));
    }
    fn measure_scaled(&mut self, style: Style, scale: f32, text: &str) -> (f32, f32) {
        let run = self.lay_out(Face::scaled(token(style), scale), text, None);
        (run.width, run.height)
    }
    fn path(&mut self, points: &[Point], width: f32, ink: Ink) {
        Brush::path(self, points, false, width, colors::of(ink));
    }
    fn triangles(&mut self, corners: &[[Point; 3]], ink: Ink) {
        Brush::triangles(self, corners, colors::of(ink));
    }
    fn title(&mut self, center: Point, text: &str, ink: Ink) {
        self.styled(center, Style::Title, 1.0, text, ink);
    }
}
