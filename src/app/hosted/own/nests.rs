//! Parts inside parts: rows, columns, cards and what scrolls. Each lays its
//! content out first and then takes the room that needed; where it had to know
//! the size before, it uses the last frame's.
use super::brush::Brush;
use super::core::{id, Id};
use super::flow::{Flow, Way};
use super::pane::Pane;
use super::scroll::{self, Bar, Ways};
use crate::app::hosted::backend::{Draw, Nest, Parts, Words};
use crate::components::scroll::BAR_WIDTH;
use crate::design::geometry::{Pad, Radius};
use crate::design::{palette, typography::Token};
use crate::surface::{Ink, Point, Rect};

/// How a part's flow is made from the room it gets and its rows' heights.
type Shape<'f> = &'f dyn Fn(Rect, &[f32]) -> Flow;

impl Pane<'_> {
    /// Lays `draw` out in a part of its own, `pad` inside its edges, and
    /// answers the place it took.
    fn part(&mut self, pad: (f32, f32), shape: Shape<'_>, draw: Draw<'_>) -> Rect {
        let id = self.next_id();
        self.part_as(id, pad, shape, draw)
    }
    fn part_as(&mut self, id: Id, pad: (f32, f32), shape: Shape<'_>, draw: Draw<'_>) -> Rect {
        let before = self.expected(id);
        let (size, rows) = before.split_at(before.len().min(2));
        let known = (
            size.first().copied().unwrap_or(0.0),
            size.get(1).copied().unwrap_or(0.0),
        );
        let room = self.flow.open(known);
        let inside = Rect {
            x: room.x + pad.0,
            y: room.y + pad.1,
            width: (room.width - 2.0 * pad.0).max(0.0),
            height: (room.height - 2.0 * pad.1).max(0.0),
        };
        let mut flow = shape(inside, rows);
        if flow.way == Way::Back {
            // It fills from where the row it is in has got to.
            flow = flow.ending_at(self.flow.left().right() - pad.0);
        }
        let flow = self.padded(id, pad, flow, draw);
        let (width, height) = flow.used();
        let (width, height) = (width + 2.0 * pad.0, height + 2.0 * pad.1);
        let mut sizes = vec![width, height];
        sizes.extend(flow.rows());
        self.core.with(|s| s.measure(id, sizes));
        self.flow.place(width, height)
    }

    /// A row, which goes on from the far end inside one that does.
    fn along(&mut self, wraps: bool, hung: bool, draw: Draw<'_>) -> Rect {
        let way = if self.flow.way == Way::Back {
            Way::Back
        } else {
            Way::Across
        };
        let gap = self.flow.gap;
        let shape = move |room, rows: &[f32]| {
            let flow = Flow::new(room, way, wraps, rows).spaced(gap);
            if hung {
                flow.hung()
            } else {
                flow
            }
        };
        self.part((0.0, 0.0), &shape, draw)
    }

    /// Places a part at the top of the row it is in, whatever its height: a
    /// column's first line then stands beside the row's.
    fn hanging(&mut self, place: impl FnOnce(&mut Self) -> Rect) {
        let level = self.flow.hang();
        place(self);
        self.flow.level = level;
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
        let flow = Flow::new(room, Way::Back, false, &[row]).spaced(self.flow.gap);
        let flow = self.inner(id, flow, draw);
        let (width, height) = flow.used();
        self.core.with(|s| s.measure(id, vec![width, height]));
        let whole = !self.core.with(|s| s.sizing);
        self.flow
            .place(if whole { room.width } else { width }, height);
    }

    /// A part of a set size; content that needs more makes it larger.
    fn sized(&mut self, (width, height): (f32, f32), across: bool, draw: Draw<'_>) {
        let id = self.next_id();
        let room = Rect {
            width,
            height,
            ..self.flow.open((width, height))
        };
        let flow = if across {
            Flow::new(room, Way::Across, false, &[height])
        } else {
            Flow::down(room)
        };
        let used = self.inner(id, flow.spaced(self.flow.gap), draw).used();
        // A line ends where its last part does, a region where it was told to.
        let wide = if across { used.0 } else { width.max(used.0) };
        self.flow.place(wide, height.max(used.1));
    }

    /// A part on a ground of its own, which `paint` draws under it.
    pub fn grounded(
        &mut self,
        pad: (f32, f32),
        fills: bool,
        paint: &dyn Fn(&Brush<'_>, Rect),
        draw: Draw<'_>,
    ) -> Rect {
        let brush = self.brush();
        let mark = brush.mark();
        let whole = &mut |parts: &mut dyn Parts| {
            if fills {
                parts.fill_width();
            }
            draw(parts);
        };
        let gap = self.flow.gap;
        let rect = self.part(pad, &|room, _| Flow::down(room).spaced(gap), whole);
        brush.behind(mark, || paint(&brush, rect));
        rect
    }

    fn sliding(&mut self, name: &str, bar: bool, draw: Draw<'_>) {
        let own = id(self.id, ("sliding", name));
        // As tall as its content was the last time, and the bar under it.
        let known = self.expected(own);
        let [wide, tall] = [0, 1].map(|i| known.get(i).copied().unwrap_or(0.0));
        let room = self.flow.open((0.0, tall));
        let under = if bar && wide > room.width + 0.5 {
            BAR_WIDTH
        } else {
            0.0
        };
        let room = Rect {
            height: tall + under,
            ..room
        };
        let ways = Ways {
            across: true,
            down: false,
            bar: if bar { Bar::Plain } else { Bar::Hidden },
            sticks: false,
        };
        // In a row its content goes on as one, and in a page as a page.
        let in_row = self.flow.way != Way::Down;
        let (width, height) = scroll::show(self, own, room, ways, &mut |pane| {
            if in_row {
                pane.along(false, false, draw);
            } else {
                draw(pane);
            }
        });
        self.flow.place(width.min(room.width), height + under);
    }

    /// A part `height` tall that scrolls down; less when `shrink` and its
    /// content needs less.
    fn scrolling(&mut self, name: &str, height: f32, ways: Ways, shrink: bool, draw: Draw<'_>) {
        let own = id(self.id, ("scroll", name));
        let known = self.expected(own);
        let mut room = self.flow.left();
        room.height = height.min(room.height);
        if shrink {
            room.height = room.height.min(known.get(1).copied().unwrap_or(0.0));
        }
        let (width, tall) = scroll::show(self, own, room, ways, &mut |pane| draw(pane));
        let bar = if tall > room.height + 0.5 {
            BAR_WIDTH
        } else {
            0.0
        };
        let width = if shrink {
            (width + bar).min(room.width)
        } else {
            room.width
        };
        self.flow.place(width, room.height);
    }

    pub fn lay(&mut self, how: Nest<'_>, draw: Draw<'_>) {
        const NONE: (f32, f32) = (0.0, 0.0);
        let gap = self.flow.gap;
        let down: Shape<'_> = &|room, _| Flow::down(room).spaced(gap);
        match how {
            Nest::Row => {
                self.along(false, false, draw);
            }
            // Beside promises the whole height left, which a row has here.
            Nest::RowTop | Nest::Beside => {
                self.along(false, true, draw);
            }
            Nest::Wrapped(None) => {
                self.along(true, false, draw);
            }
            Nest::Wrapped(Some(apart)) => {
                let spaced = &|room: Rect, rows: &[f32]| {
                    Flow::new(room, Way::Across, true, rows).spaced((apart, apart))
                };
                self.part(NONE, spaced, draw);
            }
            Nest::Trailing => self.trailing(draw),
            Nest::Line(width, height) => self.sized((width, height), true, draw),
            Nest::Region(width, height) => self.sized((width, height), false, draw),
            Nest::Stack => {
                self.hanging(|pane| pane.part(NONE, down, draw));
            }
            Nest::Column(width, apart) => {
                let gap = apart.map_or(gap, |apart| (gap.0, apart));
                let column =
                    &|room: Rect, _: &[f32]| Flow::down(Rect { width, ..room }).spaced(gap);
                self.hanging(|pane| {
                    pane.part(NONE, column, &mut |parts| {
                        parts.fill_width();
                        draw(parts);
                    })
                });
            }
            Nest::Centered => {
                self.part(
                    NONE,
                    &|room, _| Flow::centred(room).spaced(gap),
                    &mut |parts| {
                        parts.fill_width();
                        draw(parts);
                    },
                );
            }
            // The parts stay in this flow; only their use changes.
            Nest::Enabled(on) => {
                let enabled = self.enabled;
                self.enabled = enabled && on;
                draw(self);
                self.enabled = enabled;
            }
            Nest::Keyed(key) => self.keyed(id(self.id, ("keyed", key)), draw),
            Nest::Inset { x, y, ground } => {
                let paint = |brush: &Brush<'_>, rect| {
                    if let Some(ink) = ground {
                        brush.fill(rect, 6.0, super::colors::of(ink));
                    }
                };
                self.grounded((x, y), false, &paint, draw);
            }
            Nest::Ruled(x, y) => {
                let core = self.core;
                let paint = |brush: &Brush<'_>, rect: Rect| {
                    let pal = palette::current();
                    if core.with(|s| s.over(rect)).is_some() {
                        brush.fill(rect, Radius::Inset.pt(), pal.hover_ground());
                    }
                };
                let rect = self.grounded((x, y), true, &paint, draw);
                let (from, to) = (
                    Point::new(rect.x, rect.bottom()),
                    Point::new(rect.right(), rect.bottom()),
                );
                self.brush().line(from, to, 1.0, palette::current().edge);
            }
            Nest::Card => {
                // The edge is outside the padding.
                let pad = |pad: Pad| f32::from(pad.pt()) + 1.0;
                self.grounded(
                    (pad(Pad::Card), pad(Pad::Panel)),
                    true,
                    &raised(Radius::Surface.pt()),
                    draw,
                );
            }
            Nest::Popup(pad) => {
                // As in a card.
                let pad = pad + 1.0;
                self.grounded((pad, pad), false, &raised(10.0), draw);
            }
            Nest::Tip(tip) => {
                // Laid out the way the parts around it are.
                let (way, wraps) = (self.flow.way, self.flow.wraps);
                let along =
                    &|room: Rect, rows: &[f32]| Flow::new(room, way, wraps, rows).spaced(gap);
                let shape: Shape<'_> = if way == Way::Down { down } else { along };
                let met = self.core.with(|s| s.regions.len());
                let own = id(self.id, ("tip", self.next_id()));
                let rect = if wraps {
                    // Its parts go on to the next line by themselves, which
                    // they would not do in a part of their own.
                    draw(self);
                    self.core.with(|s| s.room_since(met))
                } else {
                    self.part(NONE, shape, draw)
                };
                self.core.with(|s| {
                    s.about_all(met, own, rect, tip);
                    if s.over(rect).is_some() {
                        s.tip(rect, tip);
                    }
                });
            }
            Nest::Sliding { id, bar } => self.sliding(id, bar, draw),
            Nest::Scroll { id, height, shrink } => {
                let bar = if shrink { Bar::Full } else { Bar::Plain };
                self.scrolling(id, height, Ways::down(bar), shrink, draw);
            }
            Nest::Log { id, height } => {
                let ways = Ways {
                    sticks: true,
                    ..Ways::down(Bar::Plain)
                };
                self.scrolling(id, height, ways, false, draw);
            }
            Nest::Pan(name) => {
                let own = id(self.id, ("pan", name));
                let room = Pane::left(self);
                let ways = Ways {
                    across: true,
                    ..Ways::down(Bar::Full)
                };
                scroll::show(self, own, room, ways, &mut |pane| draw(pane));
                self.flow.place(room.width, room.height);
            }
            Nest::Setting { label, hint } => super::settings::line(self, label, hint, draw),
            Nest::Grid {
                id,
                columns,
                gap,
                striped,
            } => super::grid::show(self, id, columns, gap, striped, draw),
            Nest::Section { icon, title } => {
                let pad = f32::from(Pad::Card.pt()) + 1.0;
                let mut draw = |parts: &mut dyn Parts| {
                    parts.nest(Nest::Row, &mut |parts| {
                        if let Some(icon) = icon {
                            let place = parts.claim(15.0, 15.0);
                            parts.icon_at(place, icon, Ink::FAINT);
                            parts.space(7.0);
                        }
                        let faint = Words::Styled(Token::Overline, Some(Ink::FAINT));
                        parts.words(faint, title);
                    });
                    parts.space(10.0);
                    draw(parts);
                };
                let ground = raised(Radius::Surface.pt());
                self.grounded((pad, pad), true, &ground, &mut draw);
            }
            Nest::Themed(theme) => {
                let outer = palette::current_theme();
                palette::set_current_theme(theme);
                draw(self);
                palette::set_current_theme(outer);
            }
            Nest::Framed(frame) => {
                // As in a card.
                let pad = frame.padding + if frame.edge.is_some() { 1.0 } else { 0.0 };
                let paint = |brush: &Brush<'_>, rect| {
                    brush.fill(rect, frame.radius, super::colors::of(frame.ground));
                    if let Some(edge) = frame.edge {
                        brush.outline(rect, frame.radius, 1.0, super::colors::of(edge));
                    }
                };
                self.grounded((pad, pad), true, &paint, draw);
            }
        }
    }

    pub fn side_by_side(&mut self, count: usize, draw: &mut dyn FnMut(&mut dyn Parts, usize)) {
        let own = self.next_id();
        let room = self.flow.left();
        let count = count.max(1);
        let gaps = self.flow.gap.0 * (count - 1) as f32;
        let width = ((room.width - gaps) / count as f32).max(0.0);
        let mut tallest: f32 = 0.0;
        for i in 0..count {
            let column = Rect {
                x: room.x + i as f32 * (width + self.flow.gap.0),
                width,
                ..room
            };
            let flow = Flow::down(column).spaced(self.flow.gap);
            let flow = self.inner(id(own, i), flow, &mut |parts| draw(parts, i));
            tallest = tallest.max(flow.used().1);
        }
        self.flow.place(room.width, tallest);
    }

    /// Rows of one height, of which only the ones in sight are drawn.
    pub fn each_row(
        &mut self,
        height: f32,
        gap: f32,
        count: usize,
        draw: &mut dyn FnMut(&mut dyn Parts, usize),
    ) {
        let own = self.next_id();
        let width = self.flow.breadth();
        let total = (count as f32 * (height + gap) - gap).max(0.0);
        let rect = self.flow.place(width, total);
        for i in in_sight(rect.y, height + gap, count, self.clip) {
            let room = Rect {
                y: rect.y + i as f32 * (height + gap),
                height,
                ..rect
            };
            self.inner(
                id(own, i),
                Flow::down(room).spaced(self.flow.gap),
                &mut |parts| draw(parts, i),
            );
        }
    }
}

/// The rows from `top`, each `step` below the one before, that `clip` shows.
pub fn in_sight(top: f32, step: f32, count: usize, clip: Rect) -> std::ops::Range<usize> {
    if step <= 0.0 {
        return 0..count;
    }
    let first = ((clip.y - top) / step).floor().max(0.0) as usize;
    let last = ((clip.bottom() - top) / step).ceil().max(0.0) as usize;
    first.min(count)..last.min(count)
}

/// A panel's ground and edge.
fn raised(radius: f32) -> impl Fn(&Brush<'_>, Rect) {
    move |brush, rect| {
        let pal = palette::current();
        brush.fill(rect, radius, pal.panel);
        brush.outline(rect, radius, 1.0, pal.edge);
    }
}
