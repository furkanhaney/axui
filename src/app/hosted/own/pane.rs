//! The part of a page being drawn: [`Parts`] over a [`Flow`].
use super::brush::{overlap, Brush};
use super::controls;
use super::core::{id, Core, Id, Kind, Region, Response};
use super::flow::{Flow, Way, GAP};
use super::text::Face;
use super::unbuilt::{unbuilt, HEIGHT};
use crate::app::hosted::backend::{Control, Draw, Field, Nest, Parts, Words};
use crate::app::hosted::{FieldResponse, Row};
use crate::components::level::Level;
use crate::components::stat::Stat;
use crate::components::table::{SortValue, Table, TableResponse};
use crate::components::DialogFooter;
use crate::design::{palette, typography::Token};
use crate::surface::{Canvas, Ink, Point, Rect};
use egui::Color32;
use std::time::Duration;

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
        let region = Region {
            id,
            rect: overlap(rect, self.clip),
            layer: 0,
            kind,
            name: name.to_owned(),
            enabled: self.enabled,
            focusable: kind == Kind::Button,
            clear,
        };
        (id, self.core.with(|s| s.region(region)))
    }

    /// Marks a missing part in the flow.
    fn missing(&mut self, part: &str) {
        let width = self.flow.left().width.clamp(60.0, 260.0);
        let rect = self.flow.place(width, HEIGHT);
        unbuilt(&self.brush(), rect, part);
    }

    /// Lays `draw` out in a flow of its own and answers it as it ended.
    fn inner(&mut self, id: Id, flow: Flow, draw: Draw<'_>) -> Flow {
        let mut pane = Pane::new(self.core, id, flow, self.enabled).clipped(self.clip);
        draw(&mut pane);
        pane.flow
    }

    fn row(&mut self, wraps: bool, draw: Draw<'_>) {
        let id = self.next_id();
        let expected = self.expected(id);
        let flow = Flow::new(self.flow.left(), Way::Across, wraps, &expected);
        let flow = self.inner(id, flow, draw);
        self.core.with(|s| s.measure(id, flow.rows().to_vec()));
        let (width, height) = flow.used();
        self.flow.place(width, height);
    }

    /// Lays `draw` out from the far end of what is left of the row.
    fn trailing(&mut self, draw: Draw<'_>) {
        let id = self.next_id();
        // Its width and height the last time.
        let before = self.expected(id);
        self.flow.make_room(before.first().copied().unwrap_or(0.0));
        let mut room = self.flow.left();
        let row = if self.flow.way == Way::Down {
            before.get(1).copied().unwrap_or(0.0)
        } else {
            self.flow.row()
        };
        room.height = row;
        let flow = self.inner(id, Flow::new(room, Way::Back, false, &[row]), draw);
        let (width, height) = flow.used();
        self.core.with(|s| s.measure(id, vec![width, height]));
        self.flow.place(room.width, height);
    }

    fn expected(&self, id: Id) -> Vec<f32> {
        let known = |sizes: Option<&[f32]>| sizes.map(<[f32]>::to_vec);
        self.core
            .with(|s| known(s.measured(id)))
            .unwrap_or_default()
    }

    /// Words in the flow: wrapped down a page, on one line in a row.
    pub fn write(&mut self, face: Face, words: &str, color: Color32) {
        let wrap = (self.flow.way == Way::Down).then(|| self.flow.left().width);
        let brush = self.brush();
        let run = brush.lay_out(face, words, wrap);
        let rect = self.flow.place(run.width, run.height);
        self.sense(rect, Kind::Label, words, true);
        brush.put(&run, Point::new(rect.x, rect.y), color);
    }
}

impl Parts for Pane<'_> {
    fn room(&self) -> Rect {
        self.flow.left()
    }
    fn left(&self) -> (f32, f32) {
        let left = self.flow.left();
        (left.width, left.height)
    }
    fn gap(&self) -> f32 {
        GAP.0
    }
    fn now(&self) -> f64 {
        self.core.with(|s| s.now)
    }
    fn repaint_after(&self, delay: Duration) {
        self.core.with(|s| s.again(delay));
    }
    fn copy_text(&self, _value: String) {
        self.core.with(|s| s.missing.push("copy_text"));
    }

    fn nest(&mut self, how: Nest<'_>, draw: Draw<'_>) {
        let part = match how {
            Nest::Row => return self.row(false, draw),
            Nest::Wrapped(None) => return self.row(true, draw),
            Nest::Trailing => return self.trailing(draw),
            // The parts stay in this flow; only their use changes.
            Nest::Enabled(on) => {
                let enabled = self.enabled;
                self.enabled = enabled && on;
                draw(self);
                self.enabled = enabled;
                return;
            }
            Nest::RowTop => "row_top",
            Nest::Wrapped(Some(_)) => "wrapped",
            Nest::Beside => "beside",
            Nest::Line(..) => "line",
            Nest::Region(..) => "region",
            Nest::Stack => "stack",
            Nest::Column(_) => "column",
            Nest::Centered => "centered",
            Nest::Inset { .. } => "inset",
            Nest::Card => "card",
            Nest::Popup(_) => "popup",
            Nest::Tip(_) => "tip",
            Nest::Sliding(_) => "sliding",
            Nest::Scroll { .. } => "scroll",
            Nest::Grid { .. } => "grid",
        };
        self.missing(part);
    }
    fn columns(&mut self, _count: usize, _draw: &mut dyn FnMut(&mut dyn Parts, usize)) {
        self.missing("columns");
    }
    fn next_row(&mut self) {
        self.missing("next_row");
    }
    fn space(&mut self, points: f32) {
        self.flow.space(points);
    }
    fn fill_width(&mut self) {
        self.missing("fill_width");
    }
    fn set_height(&mut self, _height: f32) {
        self.missing("set_height");
    }

    fn words(&mut self, kind: Words, text: &str) {
        let pal = palette::current();
        let (token, color) = match kind {
            Words::Styled(token, None) => (token, token.color(pal)),
            Words::Styled(token, Some(ink)) => (token, super::colors::of(ink)),
            Words::Title => (Token::ScreenTitle, pal.fg),
            Words::Plain => return self.missing("label"),
            Words::Heading => return self.missing("heading"),
            Words::GuideTitle => return self.missing("guide_title"),
            Words::Warning => return self.missing("warning"),
            Words::Section => return self.missing("section"),
            Words::LongSection => return self.missing("section_long"),
        };
        self.write(token.into(), text, color);
    }
    fn text_at(&mut self, rect: Rect, _: Token, _: &str, _: Ink, _: usize, _: bool) {
        unbuilt(&self.brush(), rect, "text_at");
    }
    fn separator(&mut self) {
        /// The room a rule takes, itself included.
        const ROOM: f32 = 6.0;
        let color = palette::current().edge;
        let brush = self.brush();
        if self.flow.way == Way::Down {
            let rect = self.flow.place(self.flow.left().width, ROOM);
            let y = rect.center().y;
            brush.line(
                Point::new(rect.x, y),
                Point::new(rect.right(), y),
                1.0,
                color,
            );
        } else {
            let rect = self.flow.place(ROOM, 18.0);
            let x = rect.center().x;
            brush.line(
                Point::new(x, rect.y),
                Point::new(x, rect.bottom()),
                1.0,
                color,
            );
        }
    }
    fn group_rule(&mut self) {
        self.missing("group_rule");
    }
    fn shortcuts(&mut self, rows: &[(&str, &str)]) {
        controls::shortcuts(self, rows);
    }
    fn stats(&mut self, _stats: &[Stat<'_>]) {
        self.missing("stats");
    }

    fn press(&mut self, control: Control<'_>) -> Row {
        let part = match control {
            Control::Tool {
                icon,
                label,
                tooltip,
            } => return controls::tool(self, icon, label, tooltip),
            Control::Button {
                width,
                label,
                primary,
            } => return controls::button(self, width, label, primary),
            Control::Icon { .. } => "icon_button",
            Control::Chip { .. } => "chip",
            Control::Switch { .. } => "switch",
            Control::ListRow { .. } => "list_row",
        };
        self.missing(part);
        Row::default()
    }
    fn footer(&mut self, secondary: &str, primary: &str) -> DialogFooter {
        controls::footer(self, secondary, primary)
    }
    fn segments(&mut self, _options: &[(&str, bool)]) -> Option<usize> {
        self.missing("segments");
        None
    }
    fn slider(&mut self, _label: &str, _at: &mut usize, _last: usize) -> bool {
        self.missing("slider");
        false
    }
    fn field(&mut self, _field: Field<'_>, _text: &mut String) -> FieldResponse {
        self.missing("field");
        FieldResponse {
            changed: false,
            submitted: false,
        }
    }
    fn level(&mut self, rect: Rect, _level: &Level<'_>) -> (Rect, Option<i32>) {
        unbuilt(&self.brush(), rect, "level");
        (rect, None)
    }
    fn table(
        &mut self,
        _table: Table<'_>,
        _rows: usize,
        _key: &mut dyn FnMut(usize, usize) -> SortValue,
        _cell: &mut dyn FnMut(&mut dyn Parts, usize, usize),
    ) -> TableResponse {
        self.missing("table");
        TableResponse::default()
    }

    fn claim(&mut self, width: f32, height: f32) -> Rect {
        self.flow.place(width, height)
    }
    fn drawing(
        &mut self,
        size: (f32, f32),
        _name: Option<&str>,
        _paint: &mut dyn FnMut(&mut dyn Canvas, Rect),
    ) {
        let rect = self.flow.place(size.0, size.1);
        unbuilt(&self.brush(), rect, "drawing");
    }
    fn picture_card(
        &mut self,
        size: (f32, f32),
        _title: &str,
        _about: &str,
        _selected: bool,
        _paint: &mut dyn FnMut(&mut dyn Canvas, Rect),
    ) -> bool {
        let rect = self.flow.place(size.0, size.1);
        unbuilt(&self.brush(), rect, "picture_card");
        false
    }
}
