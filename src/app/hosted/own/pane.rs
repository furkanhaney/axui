//! The part of a page being drawn: a place in it, and what every part needs.
//! `parts` makes it the interface pages are written to, `nests` lays parts out
//! inside each other.
use super::brush::Brush;
use super::core::{id, Core, Id, Kind, Region, Response};
use super::flow::Flow;
use super::text::Face;
use super::unbuilt::{unbuilt, HEIGHT};
use crate::app::hosted::backend::Draw;
use crate::design::palette::Color;
use crate::surface::{Point, Rect};

/// How opaque a part that is switched off is.
const OFF: f32 = 0.5;

pub struct Pane<'a> {
    pub core: &'a Core,
    pub id: Id,
    pub flow: Flow,
    pub clip: Rect,
    pub enabled: bool,
    /// The parts placed so far, which is how the next one gets its name: a
    /// label may change while its button keeps the focus.
    count: u32,
}

impl<'a> Pane<'a> {
    pub fn new(core: &'a Core, id: Id, flow: Flow, enabled: bool) -> Self {
        Self {
            core,
            id,
            clip: flow.room,
            flow,
            enabled,
            count: 0,
        }
    }
    /// Lets the parts be seen this far instead of only in the flow's room.
    pub fn clipped(self, clip: Rect) -> Self {
        Self { clip, ..self }
    }
    pub fn next_id(&mut self) -> Id {
        self.count += 1;
        id(self.id, self.count)
    }
    /// Draws parts that are named apart from the ones around them.
    pub fn keyed(&mut self, key: Id, draw: Draw<'_>) {
        let (own, count) = (self.id, self.count);
        (self.id, self.count) = (key, 0);
        draw(self);
        (self.id, self.count) = (own, count);
    }
    pub fn brush(&self) -> Brush<'a> {
        Brush {
            core: self.core,
            clip: self.clip,
            strength: if self.enabled { 1.0 } else { OFF },
        }
    }
    /// Puts a region here and says what is done to it.
    pub fn sense(&mut self, rect: Rect, kind: Kind, name: &str, clear: bool) -> (Id, Response) {
        let id = self.next_id();
        (id, self.sense_as(id, rect, kind, name, clear))
    }
    /// [`Pane::sense`] for a part that has an id of its own.
    pub fn sense_as(&self, id: Id, rect: Rect, kind: Kind, name: &str, clear: bool) -> Response {
        let region = Region {
            id,
            rect,
            layer: 0,
            kind,
            name: name.to_owned(),
            enabled: self.enabled,
            focusable: matches!(
                kind,
                Kind::Button | Kind::Field | Kind::Document | Kind::Bar
            ),
            clear,
        };
        self.core.with(|s| s.region(region, self.clip))
    }

    /// Marks a missing part in the flow.
    pub fn missing(&mut self, part: &str) {
        let width = self.flow.left().width.clamp(60.0, 260.0);
        let rect = self.flow.place(width, HEIGHT);
        unbuilt(&self.brush(), rect, part);
    }

    /// Lays `draw` out in a flow of its own and answers it as it ended.
    pub fn inner(&self, id: Id, flow: Flow, draw: Draw<'_>) -> Flow {
        let mut pane = Pane::new(self.core, id, flow, self.enabled).clipped(self.clip);
        draw(&mut pane);
        pane.flow
    }

    /// The sizes a part measured the last time.
    pub fn expected(&self, id: Id) -> Vec<f32> {
        let known = |sizes: Option<&[f32]>| sizes.map(<[f32]>::to_vec);
        self.core
            .with(|s| known(s.measured(id)))
            .unwrap_or_default()
    }

    /// Words in the flow: wrapped down a page, on one line in a row.
    pub fn write(&mut self, face: Face, words: &str, color: Color) {
        let brush = self.brush();
        let wrap = self
            .flow
            .wrap(|| brush.lay_out(face, words, None).width)
            .filter(|width| width.is_finite());
        let run = brush.lay_out(face, words, wrap);
        let rect = self.flow.place(run.width, run.height);
        self.sense(rect, Kind::Label, words, true);
        brush.put(&run, Point::new(rect.x, rect.y), color);
    }
}
