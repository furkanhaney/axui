//! What a page asks of the part being drawn: [`Parts`] over [`Pane`]. Each
//! part is drawn by the module named for it; one that is missing says so.
use super::brush::overlap;
use super::cards::{self, BLEED};
use super::choices;
use super::colors;
use super::controls::{self, Tool};
use super::core::Kind;
use super::document;
use super::fields;
use super::figures;
use super::flow::{Way, ROW};
use super::icons;
use super::input;
use super::lists::{self, Line};
use super::pane::Pane;
use super::raster::Picture;
use super::settings;
use super::table;
use super::text::Face;
use super::unbuilt::unbuilt;
use crate::app::hosted::backend::{Amount, Control, Draw, Field, Nest, Parts, Spot, Words};
use crate::app::hosted::{
    Captured, Caret, Charted, Cursor, Document, FieldResponse, Handled, Image, Row, Span, Trace,
};
use crate::components::chart::ChartSpec;
use crate::components::level::Level;
use crate::components::menu::Item;
use crate::components::stat::Stat;
use crate::components::table::{SortValue, Table, TableResponse};
use crate::components::{theme_thumbnail, DialogFooter, ToolbarActionKind};
use crate::design::icons::Icon;
use crate::design::{palette, theme::Theme, typography::Token};
use crate::surface::{Canvas, Ink, Point, Rect};
use std::sync::Arc;
use std::time::Duration;

impl Pane<'_> {
    /// A missing part that would have answered whether it changed.
    fn lacks(&mut self, part: &str) -> bool {
        self.missing(part);
        false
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
    fn visible(&self) -> Rect {
        self.clip
    }
    fn gap(&self) -> f32 {
        self.flow.gap.0
    }
    fn row_gap(&self) -> f32 {
        self.flow.gap.1
    }
    fn now(&self) -> f64 {
        self.core.with(|s| s.now)
    }
    fn repaint_after(&self, delay: Duration) {
        self.core.with(|s| s.again(delay));
    }
    fn copy_text(&self, value: String) {
        self.core.with(|s| s.clipboard.copy(value));
    }
    fn open_url(&self, url: &str) {
        self.core.with(|s| s.out.links.push(url.to_owned()));
    }
    fn capture_input(&mut self, rect: Rect, _name: &str) -> Captured {
        unbuilt(&self.brush(), rect, "capture_input");
        Captured::default()
    }
    fn document(&mut self, shown: Document<'_>, text: &mut String, caret: &mut Caret) -> bool {
        document::show(self, &shown, text, caret)
    }
    fn trail(&self) -> Vec<Trace> {
        self.core.with(|s| s.trail.clone())
    }
    fn show_cursor(&mut self, rect: Rect, cursor: Cursor) {
        let seen = overlap(rect, self.clip);
        self.core.with(|s| {
            if s.over(seen).is_some() {
                s.out.cursor = input::Cursor::Named(cursor);
            }
        });
    }

    fn nest(&mut self, how: Nest<'_>, draw: Draw<'_>) {
        self.lay(how, draw);
    }
    fn columns(&mut self, count: usize, draw: &mut dyn FnMut(&mut dyn Parts, usize)) {
        self.split(count, draw);
    }
    fn rows(
        &mut self,
        height: f32,
        gap: f32,
        count: usize,
        draw: &mut dyn FnMut(&mut dyn Parts, usize),
    ) {
        self.each_row(height, gap, count, draw);
    }
    fn next_row(&mut self) {
        self.flow.next_row();
    }
    fn space(&mut self, points: f32) {
        self.flow.space(points);
    }
    fn fill_width(&mut self) {
        self.flow.fill_width();
    }
    fn set_height(&mut self, height: f32) {
        self.flow.set_height(height);
    }

    fn words(&mut self, kind: Words, text: &str) {
        let pal = palette::current();
        let (token, color) = match kind {
            Words::Styled(token, None) => (token, token.color(pal)),
            Words::Styled(token, Some(ink)) => (token, colors::of(ink)),
            Words::Title => (Token::ScreenTitle, pal.fg),
            // The desktop sets these in its toolkit's own grey, on the font's
            // own lines, which are closer than a page's text.
            Words::Plain => {
                let face = Face::plain(Token::Body.spec().size);
                return self.write(face, text, pal.fg_dim);
            }
            Words::Written(token) => (token, pal.fg),
            Words::Heading | Words::GuideTitle => (Token::SectionTitle, pal.fg),
            Words::Warning => (Token::Body, pal.warn),
            Words::Section => return figures::section(self, text, false),
            Words::LongSection => return figures::section(self, text, true),
        };
        self.write(token.into(), text, color);
    }
    fn text_in_face(&mut self, face: &str, style: Token, text: &str) {
        figures::text_in_face(self, face, style, text);
    }
    fn text_at(&mut self, rect: Rect, style: Token, s: &str, ink: Ink, lines: usize, middle: bool) {
        figures::text_at(self, rect, style, s, colors::of(ink), (lines, middle));
    }
    fn separator(&mut self) {
        /// The room a rule takes, itself included.
        const ROOM: f32 = 6.0;
        let color = palette::current().edge;
        let brush = self.brush();
        let (from, to) = if self.flow.way == Way::Down {
            let rect = self.flow.place(self.flow.left().width, ROOM);
            let y = rect.center().y;
            (Point::new(rect.x, y), Point::new(rect.right(), y))
        } else {
            // Between parts side by side it is as tall as they are, but no
            // reason for them to be: they would never get lower again. In a
            // row that is centred it is as tall as a line of words.
            let tall = self.flow.is_hung().then(|| self.flow.row());
            let rect = self
                .flow
                .place(ROOM, if tall.is_some() { 0.0 } else { ROW });
            let (x, end) = (rect.center().x, rect.y + tall.unwrap_or(ROW));
            (Point::new(x, rect.y), Point::new(x, end))
        };
        brush.line(from, to, 1.0, color);
    }
    fn group_rule(&mut self) {
        controls::group_rule(self);
    }
    fn shortcuts(&mut self, rows: &[(&str, &str)]) {
        controls::shortcuts(self, rows);
    }
    fn prose(&mut self, _style: Token, _spans: &[Span<'_>], _reveal: bool) -> Option<usize> {
        self.missing("prose");
        None
    }
    fn output(&mut self, _scale: f32, _spans: &[Span<'_>]) {
        self.missing("output");
    }
    fn icon_at(&mut self, rect: Rect, icon: Icon, ink: Ink) {
        icons::draw(&self.brush(), rect, icon, colors::of(ink));
    }
    fn image_at(&mut self, rect: Rect, image: &Image, part: Rect) {
        let mut kept = image.kept();
        let known = kept.as_ref().and_then(|(version, picture)| {
            let picture = picture.downcast_ref::<Arc<Picture>>()?;
            (*version == image.version()).then(|| picture.clone())
        });
        let picture = known.unwrap_or_else(|| {
            let (width, height) = image.size();
            let picture = Arc::new(Picture {
                width,
                height,
                pixels: image.pixels().to_vec(),
                crisp: image.is_crisp(),
            });
            *kept = Some((image.version(), Box::new(picture.clone())));
            picture
        });
        self.brush().picture(rect, picture, part);
    }
    fn fact(&mut self, label: &str, value: &str) {
        figures::fact(self, label, value);
    }
    fn chart(&mut self, height: f32, _stacked: bool, _chart: &ChartSpec<'_>) -> Charted {
        let room = self.flow.place(self.flow.left().width, height);
        unbuilt(&self.brush(), room, "chart");
        Charted {
            room,
            sample: None,
            series: None,
            value: None,
        }
    }
    fn stats(&mut self, stats: &[Stat<'_>]) {
        figures::stats(self, stats);
    }

    fn press(&mut self, control: Control<'_>) -> Row {
        let kept = |on: bool| {
            if on {
                ToolbarActionKind::Selected
            } else {
                ToolbarActionKind::Neutral
            }
        };
        match control {
            Control::Tool {
                icon,
                label,
                name,
                tooltip,
                kind,
            } => {
                let label = Some(label);
                let tool = Tool {
                    icon,
                    label,
                    name,
                    tooltip,
                    kind,
                };
                controls::tool(self, &tool)
            }
            Control::ToolToggle {
                icon,
                label,
                name,
                tooltip,
                on,
            } => {
                let label = Some(label);
                let kind = kept(on);
                let tool = Tool {
                    icon,
                    label,
                    name,
                    tooltip,
                    kind,
                };
                controls::tool(self, &tool)
            }
            Control::Icon {
                icon,
                label,
                tooltip,
                on,
            } => {
                let tool = Tool {
                    icon,
                    label: None,
                    name: label,
                    tooltip,
                    kind: kept(on == Some(true)),
                };
                controls::tool(self, &tool)
            }
            Control::Over {
                at,
                icon,
                label,
                tooltip,
            } => controls::over(self, at, icon, label, tooltip),
            Control::Button {
                width,
                label,
                primary,
            } => controls::button(self, width, label, primary),
            Control::Chip { label, selected } | Control::Tab { label, selected } => {
                controls::chip(self, label, selected)
            }
            Control::ListRow {
                icon,
                label,
                note,
                selected,
            } => {
                let line = Line {
                    icon,
                    label,
                    note,
                    indent: 0.0,
                    selected,
                    folded: false,
                    fills: false,
                };
                controls::answer(&lists::row(self, &line).1)
            }
            Control::Place {
                icon,
                label,
                selected,
            } => {
                let line = Line {
                    icon: Some(icon),
                    label,
                    note: "",
                    indent: 0.0,
                    selected,
                    folded: false,
                    fills: true,
                };
                controls::answer(&lists::row(self, &line).1)
            }
            Control::Link { label, url } => controls::link(self, label, url),
            Control::Act { label, kind } => controls::act(self, label, kind),
            Control::Switch { label, tooltip, on } => settings::switch(self, label, tooltip, on),
            Control::SwitchLine { label, hint, on } => settings::switch_line(self, label, hint, on),
            Control::Setting {
                label,
                about,
                note,
                on,
            } => settings::setting(self, (label, about), note, on),
        }
    }
    fn handle(&mut self, height: f32, name: &str, menu: &[Item<'_>], draw: Draw<'_>) -> Handled {
        cards::handle(self, height, name, menu, draw)
    }
    fn footer(&mut self, secondary: &str, primary: &str) -> DialogFooter {
        controls::footer(self, secondary, primary)
    }
    fn segments(&mut self, options: &[(&str, bool)]) -> Option<usize> {
        controls::segments(self, options)
    }
    fn choice(
        &mut self,
        label: &str,
        options: &[&str],
        chosen: Option<usize>,
        missing: &str,
    ) -> Option<usize> {
        choices::choice(self, label, options, chosen, missing, choices::WIDEST)
    }
    fn choice_line(
        &mut self,
        id: &str,
        label: &str,
        hint: Option<&str>,
        options: &[(&str, bool)],
    ) -> Option<usize> {
        settings::choice_line(self, id, label, hint, options)
    }
    fn theme_thumbnail(&mut self, rect: Rect, theme: Theme) {
        // A point more, for the soft edges of what touches its sides.
        let mut brush = self.brush().within(rect.inset(-1.0));
        theme_thumbnail::paint_on(&mut brush, rect, palette::palette(theme.id()));
    }
    fn slider(&mut self, _label: &str, _at: &mut usize, _last: usize) -> bool {
        self.lacks("slider")
    }
    fn amount(&mut self, _amount: Amount<'_>, _value: &mut i32) -> bool {
        self.lacks("amount")
    }
    fn position(
        &mut self,
        _label: &str,
        _value: &mut f64,
        _most: f64,
        _shown: &dyn Fn(f64) -> String,
    ) -> bool {
        self.lacks("position")
    }
    fn number(&mut self, _: &str, _value: &mut i32, _ends: (i32, i32), _unit: &str) -> bool {
        self.lacks("number")
    }
    fn color(&mut self, _label: &str, _rgb: &mut [u8; 3]) -> bool {
        self.lacks("color")
    }
    fn stops(&mut self, _: &str, _stops: &[(f64, &str)], _chosen: usize) -> Option<usize> {
        self.missing("stops");
        None
    }
    fn field(&mut self, field: Field<'_>, text: &mut String) -> FieldResponse {
        fields::field(self, field, text)
    }
    fn level(&mut self, rect: Rect, _level: &Level<'_>) -> (Rect, Option<i32>) {
        unbuilt(&self.brush(), rect, "level");
        (rect, None)
    }
    fn table(
        &mut self,
        table: Table<'_>,
        rows: usize,
        key: &mut dyn FnMut(usize, usize) -> SortValue,
        cell: &mut dyn FnMut(&mut dyn Parts, usize, usize),
    ) -> TableResponse {
        table::show(self, &table, rows, key, cell)
    }

    fn claim(&mut self, width: f32, height: f32) -> Rect {
        self.flow.place(width, height)
    }
    fn drawing(
        &mut self,
        size: (f32, f32),
        name: Option<&str>,
        paint: &mut dyn FnMut(&mut dyn Canvas, Rect),
    ) {
        let rect = self.flow.place(size.0, size.1);
        if let Some(name) = name {
            self.sense(rect, Kind::Picture, name, true);
        }
        paint(&mut self.brush().within(rect.inset(-BLEED)), rect);
    }
    fn painted(
        &mut self,
        spot: Spot<'_>,
        name: &str,
        // Only an accessibility tree says it, and there is none yet.
        _chosen: Option<bool>,
        paint: &mut dyn FnMut(&mut dyn Canvas, Rect, Row),
    ) -> Row {
        cards::painted(self, &spot, name, paint)
    }
    fn picture_card(
        &mut self,
        size: (f32, f32),
        title: &str,
        about: &str,
        selected: bool,
        paint: &mut dyn FnMut(&mut dyn Canvas, Rect),
    ) -> bool {
        cards::picture(self, size, title, about, selected, paint)
    }
}
