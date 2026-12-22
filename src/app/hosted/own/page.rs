//! One window's page: [`Page`] over [`Core`], and what an app asks while it
//! starts.
use super::brush::Brush;
use super::core::{id, layer, Core, Shot};
use super::flow::Flow;
use super::pane::Pane;
use super::sheet;
use super::unbuilt::{unbuilt, HEIGHT};
use crate::app::hosted::backend::{Draw, Page, Panel, Start};
use crate::app::hosted::{Edge, Input, Key, Shortcut, Waker};
use crate::app::runtime::{shot_is_due, Harness};
use crate::design::geometry::Pad;
use crate::design::icons::Icon;
use crate::design::{palette, theme::Theme};
use crate::surface::{Point, Rect};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

impl Core {
    /// Takes a strip `height` tall from the part of the window that is left.
    fn strip(&self, edge: Edge, height: f32) -> Rect {
        self.with(|s| {
            let height = height.min(s.free.height);
            let mut strip = Rect { height, ..s.free };
            s.free.height -= height;
            match edge {
                Edge::Top => s.free.y += height,
                Edge::Bottom => strip.y = s.free.bottom(),
            }
            strip
        })
    }

    fn band(&self, name: &str, edge: Edge, draw: Draw<'_>) {
        const ACROSS: f32 = Pad::Panel.pt() as f32;
        const DOWN: f32 = Pad::Snug.pt() as f32;
        let own = id(0, ("band", name));
        let known = self.with(|s| s.measured(own).map(|sizes| sizes[0]));
        let rect = self.strip(edge, known.unwrap_or(0.0));
        let pal = palette::current();
        let brush = Brush::new(self, rect);
        brush.fill(rect, 0.0, palette::gray_tier(pal, 0x0f));
        let line = match edge {
            Edge::Top => rect.bottom() - 0.5,
            Edge::Bottom => rect.y + 0.5,
        };
        let (from, to) = (Point::new(rect.x, line), Point::new(rect.right(), line));
        brush.line(from, to, 1.0, pal.edge);
        let room = Rect {
            x: rect.x + ACROSS,
            y: rect.y + DOWN,
            width: (rect.width - 2.0 * ACROSS).max(0.0),
            height: (rect.height - 2.0 * DOWN).max(0.0),
        };
        let mut pane = Pane::new(self, own, Flow::down(room), true).clipped(rect);
        draw(&mut pane);
        let height = pane.flow.used().1 + 2.0 * DOWN;
        self.with(|s| s.measure(own, vec![height]));
    }

    /// Marks a part of the window that is missing, across what is left of it.
    fn missing(&self, part: &str) {
        let rect = self.strip(Edge::Top, HEIGHT);
        unbuilt(&Brush::new(self, rect), rect, part);
    }
}

impl Page for Core {
    fn width(&self) -> f32 {
        self.with(|s| s.size.0)
    }
    fn focused(&self) -> bool {
        self.with(|s| s.front)
    }
    /// There are no text fields yet.
    fn typing(&self) -> bool {
        false
    }
    fn consume(&self, modifier: Shortcut, key: Key) -> bool {
        key != Key::Other && self.with(|s| s.take_key(&modifier, key))
    }
    fn input(&self) -> Vec<Input> {
        self.with(|s| s.typed())
    }
    fn repaint_after(&self, delay: Duration) {
        self.with(|s| s.again(delay));
    }
    fn waker(&self) -> Waker {
        self.waker.clone()
    }
    fn set_theme(&self, theme: Theme) {
        palette::set_current_theme(theme.id());
        self.with(|s| s.again(Duration::ZERO));
    }
    fn close(&self) {
        self.with(|s| s.out.close = true);
    }
    /// Counts the frames a page needs to settle, then leaves the picture to
    /// the window, which has the pixels.
    fn capture(&self, harness: &mut Harness, ready: bool) -> bool {
        let Some(path) = &harness.shot else {
            return false;
        };
        self.with(|s| {
            let next = match std::mem::take(&mut s.shot) {
                Shot::Written => {
                    s.out.close = true;
                    return true;
                }
                Shot::Waiting { frames, unready } => {
                    let unready = if ready {
                        unready
                    } else {
                        unready.or_else(|| Some(Instant::now()))
                    };
                    let since = unready.filter(|_| !ready);
                    let waited = since.map_or(Duration::ZERO, |since| since.elapsed());
                    if shot_is_due(frames + 1, ready, waited) {
                        Shot::Due(path.clone())
                    } else {
                        let frames = frames + 1;
                        Shot::Waiting { frames, unready }
                    }
                }
                Shot::None => Shot::Waiting {
                    frames: 1,
                    unready: None,
                },
                due @ Shot::Due(_) => due,
            };
            s.shot = next;
            s.again(Duration::ZERO);
            false
        })
    }

    fn panel(&self, panel: Panel<'_>, draw: Draw<'_>) {
        let part = match panel {
            Panel::Band { id, edge } => return self.band(id, edge, draw),
            Panel::Body { disabled } => {
                let rect = self.with(|s| s.free);
                let ground = palette::current().bg;
                Brush::new(self, rect).fill(rect, 0.0, ground);
                let own = id(0, "body");
                draw(&mut Pane::new(self, own, Flow::down(rect), !disabled));
                return;
            }
            Panel::Scroll { .. } => "scroll",
            Panel::Actions { .. } => "action_bar",
            Panel::Side { .. } => "side_panel",
            Panel::Bottom { .. } => "bottom_panel",
            Panel::Floating { .. } => {
                return self.on_layer(layer::FLOATING, || self.missing("floating"));
            }
        };
        self.missing(part);
    }
    fn sheet(&self, id: &str, title: &str, open: &mut bool, draw: Draw<'_>) {
        sheet::show(self, id, title, open, draw);
    }
    fn search_bar(&self, _id: &str, _query: &mut String, _label: &str) {
        self.missing("search_bar");
    }
    fn sidebar(&self, _: &str, _: Option<usize>, _: &[(&str, Icon)]) -> Option<usize> {
        self.missing("sidebar");
        None
    }
}

/// What the app saved the last time it ran.
pub struct Starting<'a>(pub &'a BTreeMap<String, String>);
impl Start for Starting<'_> {
    fn saved(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set_theme(&self, theme: Theme) {
        palette::set_current_theme(theme.id());
    }
}
