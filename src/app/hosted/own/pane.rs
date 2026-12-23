//! The part of a page being drawn: a place in it, and what every part needs.
//! `parts` makes it the interface pages are written to, `nests` lays parts out
//! inside each other.
use super::brush::Brush;
use super::core::{id, Core, Id, Kind, Region, Response};
use super::flow::Flow;
use super::prose::{self, Piece};
use super::said::{Said, Script};
use super::text::{Face, Run};
use crate::app::hosted::backend::Draw;
use crate::design::palette::Color;
use crate::surface::{Point, Rect, Side};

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
    /// The room left. A scrolled part has no end, so there it is what is left
    /// of what can be seen before it is scrolled: something to fill.
    pub fn left(&self) -> Rect {
        let left = self.flow.left();
        let end = self
            .core
            .with(|s| s.port.unwrap_or(Point::new(s.size.0, s.size.1)));
        let to = |size: f32, end: f32| if size.is_finite() { size } else { end.max(0.0) };
        Rect {
            width: to(left.width, end.x - left.x),
            height: to(left.height, end.y - left.y),
            ..left
        }
    }
    /// [`Pane::inner`] for a part that keeps `pad` free at its far edges too.
    pub fn padded(&self, id: Id, pad: (f32, f32), flow: Flow, draw: Draw<'_>) -> Flow {
        let port = self.core.with(|s| {
            let port = s.port;
            s.port = port.map(|p| p.offset(-pad.0, -pad.1));
            port
        });
        let flow = self.inner(id, flow, draw);
        self.core.with(|s| s.port = port);
        flow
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
            strength: if self.enabled { 1.0 } else { OFF },
            ..Brush::new(self.core, self.clip)
        }
    }
    /// Puts a region here and says what is done to it.
    pub fn sense(&mut self, rect: Rect, kind: Kind, name: &str, clear: bool) -> (Id, Response) {
        let id = self.next_id();
        (id, self.sense_as(id, rect, kind, name, clear))
    }
    /// [`Pane::sense`] for a part that the page put at `rect` itself, which
    /// takes that place.
    pub fn stand(&mut self, rect: Rect, kind: Kind, name: &str, clear: bool) -> (Id, Response) {
        self.flow.stand(rect);
        self.sense(rect, kind, name, clear)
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
            focusable: kind.stops(),
            clear,
            chosen: None,
            whole: rect,
            parent: 0,
            place: 0,
            said: Said::default(),
        };
        self.core.with(|s| s.region(region, self.clip))
    }

    /// Words on the page, which are heard row by row. The run starts at `x`.
    pub fn label(&mut self, rect: Rect, words: &str, run: &Run, x: f32) {
        let (own, _) = self.sense(rect, Kind::Label, words, true);
        // What was shortened is heard whole, and then its rows say too little.
        if let Some(rows) = run.rows.as_ref().filter(|_| *run.words == *words) {
            let script = Script {
                rows: rows.clone(),
                corner: (x, rect.y),
                chosen: None,
                chooses: false,
            };
            self.tell(own, |said| said.script = Some(script));
        }
    }

    /// Says more of a part that is on the page.
    pub fn tell(&self, id: Id, add: impl FnOnce(&mut Said)) {
        self.core.with(|s| s.say(id, add));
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
        if run.cut {
            prose::show(self, face, &[Piece::plain(words, color)], false);
            return;
        }
        let line = brush.lay_out(face, "", None).height;
        let run = if self.flow.centres() && run.height > 1.5 * line {
            let brush = Brush {
                side: Side::Middle,
                ..self.brush()
            };
            brush.lay_out(face, words, Some(run.width))
        } else {
            run
        };
        let rect = self.flow.place(run.width, run.height);
        self.label(rect, words, &run, rect.x);
        brush.put(&run, Point::new(rect.x, rect.y), color);
    }
}
