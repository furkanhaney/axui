//! What a page asks of the part being drawn: [`Parts`] over [`Pane`]. Each
//! part is drawn by the module named for it.
use super::brush::overlap;
use super::capture;
use super::cards::{self, BLEED};
use super::chart;
use super::choices;
use super::colors;
use super::controls::{self, Tool};
use super::core::{Kind, ShownAt};
use super::document;
use super::explorer;
use super::fields;
use super::figures;
use super::flow::{Way, ROW};
use super::icons;
use super::input;
use super::level;
use super::listing;
use super::lists::{self, Line};
use super::marks;
use super::numbers;
use super::pane::Pane;
use super::passages;
use super::pictures;
use super::prose;
use super::settings;
use super::sliders;
use super::swatch;
use super::table;
use super::text::Face;
use super::work;
use crate::app::hosted::backend::{
    Amount, Control, Draw, Field, Nest, Parts, Quantity, Reading, Said, Seek, Spot, Words,
};
use crate::app::hosted::parts::Hold;
use crate::app::hosted::{
    Captured, Caret, Charted, Chip, Choice, Colours, Cursor, Divider, Document, Embedded,
    FieldResponse, Ground, Handled, Image, Laid, Landing, Mesh, Opened, Passage, Piece, Row, Slid,
    Span, SplitPressed, SplitTool, Sweep, Touched, Trace, Waker, Work,
};
use crate::components::chart::{ChartSpec, Mode};
use crate::components::explorer::{Explorer, ExplorerResponse};
use crate::components::level::Level;
use crate::components::menu::Item;
use crate::components::stat::Stat;
use crate::components::table::{SortValue, Table, TableResponse};
use crate::components::{theme_thumbnail, DialogFooter, ToolbarActionKind};
use crate::design::icons::Icon;
use crate::design::{palette, theme::Theme, typography::Token};
use crate::surface::{Canvas, Ink, Point, Rect};
use std::time::Duration;

impl Parts for Pane<'_> {
    fn room(&self) -> Rect {
        Pane::left(self)
    }
    fn left(&self) -> (f32, f32) {
        let left = Pane::left(self);
        let width = if self.flow.wraps {
            self.flow.breadth()
        } else {
            left.width
        };
        (width, left.height)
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
    fn density(&self) -> f32 {
        self.core.with(|s| s.scale)
    }
    fn now(&self) -> f64 {
        self.core.with(|s| s.now)
    }
    fn repaint_after(&self, delay: Duration) {
        self.core.with(|s| s.again(delay));
    }
    fn waker(&self) -> Waker {
        self.core.waker.clone()
    }
    fn copy_text(&self, value: String) {
        self.core.with(|s| s.clipboard.copy(value));
    }
    fn open_url(&self, url: &str) {
        self.core.with(|s| s.out.links.push(url.to_owned()));
    }
    fn capture_input(&mut self, rect: Rect, name: &str) -> Captured {
        capture::capture(self, rect, name)
    }
    fn document(
        &mut self,
        shown: Document<'_>,
        text: &mut String,
        caret: &mut Caret,
        colours: Option<Colours<'_>>,
    ) -> bool {
        document::show(self, &shown, text, caret, colours)
    }
    fn work_target(&mut self, rect: Rect, name: &str) -> Work {
        work::target(self, rect, name)
    }
    fn embed(&mut self, rect: Rect, name: &str, hold: Hold) -> Embedded {
        capture::embed(self, rect, name, hold)
    }
    fn wheel_sizes(&mut self, points: &mut f32) {
        fields::wheel_sizes(self, points);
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
        self.side_by_side(count, draw);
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
        if !self.core.with(|s| s.sizing) {
            self.flow.fill_width();
        }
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
            // On the font's own lines, which are closer than a page's text.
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
            let whole = !self.core.with(|s| s.sizing);
            let width = if whole { self.flow.left().width } else { 0.0 };
            let rect = self.flow.place(width, ROOM);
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
    fn prose(&mut self, style: Token, spans: &[Span<'_>], reveal: bool) -> Option<usize> {
        prose::prose(self, style, spans, reveal)
    }
    fn prose_width(&mut self, style: Token, spans: &[Span<'_>]) -> f32 {
        prose::width(self, style, spans)
    }
    fn output(&mut self, scale: f32, spans: &[Span<'_>]) {
        prose::output(self, scale, spans);
    }
    fn icon_at(&mut self, rect: Rect, icon: Icon, ink: Ink) {
        icons::draw(&self.brush(), rect, icon, colors::of(ink));
    }
    fn image_at(&mut self, rect: Rect, image: &Image, part: Rect, radius: f32) {
        pictures::image(self, rect, image, part, radius);
    }
    fn image_laid_at(&mut self, rect: Rect, image: &Image, laid: Laid) {
        pictures::laid(self, rect, image, laid);
    }
    fn mesh(&mut self, within: Rect, mesh: &Mesh, wearing: Option<&Image>) {
        pictures::mesh(self, within, mesh, wearing);
    }
    fn thumbnail(&mut self, rect: Rect, name: &str, image: Option<&Image>, initial: char) -> bool {
        pictures::thumbnail(self, rect, name, image, initial)
    }
    fn reveal(&mut self, rect: Rect) {
        self.core
            .with(|s| (s.reveal, s.shown_at) = (Some(rect), ShownAt::Middle));
    }
    fn reveal_first(&mut self, rect: Rect) {
        self.core
            .with(|s| (s.reveal, s.shown_at) = (Some(rect), ShownAt::Top));
    }
    fn checkbox(&mut self, label: &str, why: Option<&str>, on: &mut bool) -> bool {
        marks::checkbox(self, label, why, on)
    }
    fn spinner(&mut self, label: &str) {
        marks::spinner(self, label);
    }
    fn fold(&mut self, title: &str, status: Option<&str>, open: &mut bool) -> bool {
        marks::fold(self, title, status, open)
    }
    fn read_out(&mut self, reading: &Reading<'_>) {
        marks::read_out(self, reading);
    }
    fn tip_picture(&mut self, rect: Rect, title: &str, image: &Image, side: f32) {
        pictures::tip(self, rect, title, image, side);
    }
    fn tip_at(&mut self, rect: Rect, tip: &str) {
        marks::tip_at(self, rect, tip);
    }
    fn text_height(&self, style: Token, text: &str, width: f32) -> f32 {
        prose::height(self, style.into(), text, width)
    }
    fn text_size(&self, points: f32, text: &str) -> (f32, f32) {
        let run = self.brush().lay_out(Face::plain(points), text, None);
        (run.width, run.height)
    }
    fn passage(&mut self, passage: &Passage<'_>) {
        passages::passage(self, passage);
    }
    fn passage_at(&mut self, rect: Rect, passage: &Passage<'_>) -> bool {
        passages::passage_at(self, rect, passage)
    }
    fn fact(&mut self, label: &str, value: &str) {
        figures::fact(self, label, value);
    }
    fn chart(&mut self, height: f32, stacked: bool, chart: &ChartSpec<'_>) -> Charted {
        let mode = if stacked { Mode::Stacked } else { Mode::Lines };
        chart::show(self, height, mode, chart)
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
                    on: None,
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
                    on: Some(on),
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
                    on,
                };
                controls::tool(self, &tool)
            }
            Control::IconAct {
                icon,
                label,
                tooltip,
                kind,
            } => {
                let tool = Tool {
                    icon,
                    label: None,
                    name: label,
                    tooltip,
                    kind,
                    on: None,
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
            Control::Chip { chip, selected } => controls::chip(self, chip, selected),
            Control::Tab { label, selected } => controls::chip(self, Chip::new(label), selected),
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
                folded,
            } => {
                let line = Line {
                    icon: Some(icon),
                    label,
                    note: "",
                    indent: 0.0,
                    selected,
                    folded,
                    fills: true,
                };
                controls::answer(&lists::row(self, &line).1)
            }
            Control::Link { label, url } => controls::link(self, label, url),
            Control::Refusing { look, label, why } => controls::refusing(self, look, label, why),
            Control::Act { label, name, kind } => controls::act(self, label, name, kind),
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
    fn handle(
        &mut self,
        height: f32,
        name: &str,
        said: Said,
        menu: &[Item<'_>],
        draw: Draw<'_>,
    ) -> Handled {
        cards::handle(self, height, (name, said), menu, draw)
    }
    fn menu(
        &mut self,
        id: &str,
        items: &[Item<'_>],
        draw: &mut dyn FnMut(&mut dyn Parts) -> bool,
    ) -> Option<String> {
        let own = super::core::id(self.id, ("menu", id));
        let known = self.core.with(|s| s.regions.len());
        let pressed = draw(self);
        let opener = super::menu::opener(self.core, known);
        super::menu::dropped(self.core, own, pressed, opener, items)
    }
    fn menu_at(&mut self, name: &str, at: Option<Point>, items: &[Item<'_>]) -> Opened {
        let own = super::core::id(self.id, ("menu at", name));
        super::menu::dropped_at(self.core, own, at, items)
    }
    fn drop_down(
        &mut self,
        name: &str,
        width: f32,
        button: &mut dyn FnMut(&mut dyn Parts) -> bool,
        draw: &mut dyn FnMut(&mut dyn Parts) -> bool,
    ) -> bool {
        let own = super::core::id(self.id, ("drop down", name));
        let known = self.core.with(|s| s.regions.len());
        let pressed = button(self);
        let opener = super::menu::opener(self.core, known);
        super::menu::dropped_box(self.core, own, pressed, opener, width, draw)
    }
    fn piece(
        &mut self,
        piece: Piece<'_>,
        menu: &[Item<'_>],
        draw: &mut dyn FnMut(&mut dyn Parts, Row),
    ) -> Touched {
        listing::piece(self, &piece, menu, draw)
    }
    fn landing(&mut self, rect: Rect) -> Landing {
        listing::landing(self, rect)
    }
    fn ground(
        &mut self,
        id: &str,
        menu: &[Item<'_>],
        draw: &mut dyn FnMut(&mut dyn Parts, Option<Sweep>),
    ) -> Ground {
        listing::ground(self, id, menu, draw)
    }
    fn split(
        &mut self,
        divider: Divider<'_>,
        size: &mut f32,
        draw: &mut dyn FnMut(&mut dyn Parts, bool),
    ) -> bool {
        listing::split(self, divider, size, draw)
    }
    fn divider(&mut self, part: Rect, divider: Divider<'_>, size: &mut f32) -> bool {
        listing::divider(self, part, divider, size)
    }
    fn scroll_from(&mut self, id: &str, offset: &mut f32, draw: Draw<'_>) {
        listing::scroll_from(self, id, offset, draw);
    }
    fn scroll_across(&mut self, id: &str, draw: Draw<'_>) {
        listing::scroll_across(self, id, draw);
    }
    fn explorer_tree(&mut self, explorer: &mut Explorer) -> ExplorerResponse {
        explorer::tree(self, explorer)
    }
    fn footer(&mut self, secondary: &str, primary: &str) -> DialogFooter {
        controls::footer(self, secondary, primary)
    }
    fn segments(&mut self, options: &[(&str, bool)]) -> Option<usize> {
        controls::segments(self, options)
    }
    fn choice(&mut self, choice: &Choice<'_>) -> Option<usize> {
        let widest = if choice.wide {
            f32::INFINITY
        } else {
            choices::WIDEST
        };
        choices::choice(self, choice, widest)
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
    fn slider(&mut self, label: &str, at: &mut usize, last: usize) -> bool {
        sliders::places(self, label, at, last)
    }
    fn amount(&mut self, amount: Amount<'_>, value: &mut i32) -> bool {
        sliders::amount(self, &amount, value)
    }
    fn amount_slid(&mut self, amount: Amount<'_>, value: i32) -> Option<Slid> {
        sliders::amount_slid(self, &amount, value)
    }
    fn radio_line(&mut self, label: &str, hint: Option<&str>, chosen: bool) -> bool {
        settings::radio_line(self, label, hint, chosen)
    }
    fn slider_line(&mut self, label: &str, stops: &[(f64, &str)], chosen: usize) -> Option<usize> {
        settings::slider_line(self, label, stops, chosen)
    }
    fn split_tool(&mut self, tool: SplitTool<'_>) -> SplitPressed {
        controls::split(self, tool)
    }
    fn toggle_chip(&mut self, label: &str, on: bool) -> bool {
        settings::toggle_chip(self, label, on)
    }
    fn position(
        &mut self,
        label: &str,
        value: &mut f64,
        most: f64,
        shown: &dyn Fn(f64) -> String,
    ) -> bool {
        sliders::position(self, label, value, most, shown)
    }
    fn number(&mut self, label: &str, value: &mut i32, ends: (i32, i32), unit: &str) -> bool {
        numbers::number(self, label, value, ends, unit)
    }
    fn color(&mut self, label: &str, rgb: &mut [u8; 3]) -> bool {
        swatch::color(self, label, rgb)
    }
    fn color_and_opacity(&mut self, label: &str, rgba: &mut [u8; 4]) -> bool {
        swatch::see_through(self, label, rgba)
    }
    fn quantity(&mut self, quantity: Quantity<'_>, value: &mut f64) -> bool {
        numbers::quantity(self, &quantity, value)
    }
    /// It has no graphics device to show one from: [`Start::gpu`] answers None,
    /// so an app never has such a picture to give.
    ///
    /// [`Start::gpu`]: crate::app::hosted::backend::Start::gpu
    #[cfg(feature = "wgpu")]
    fn gpu_image_at(&mut self, rect: Rect, _: &crate::app::hosted::GpuImage) {
        let words = "This picture needs a graphics device.";
        figures::text_at(
            self,
            rect,
            Token::Caption,
            words,
            palette::current().fg_dim,
            (2, true),
        );
    }
    fn stops(&mut self, label: &str, stops: &[(f64, &str)], chosen: usize) -> Option<usize> {
        sliders::stops(self, label, stops, chosen)
    }
    fn field(&mut self, field: Field<'_>, text: &mut String) -> FieldResponse {
        fields::field(self, field, text)
    }
    fn level(&mut self, rect: Rect, level: &Level<'_>) -> (Rect, Option<i32>) {
        level::capsule(self, rect, level)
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
    fn seek_bar(
        &mut self,
        seek: &Seek<'_>,
        paint: &mut dyn FnMut(&mut dyn Canvas, Rect, usize),
    ) -> Option<usize> {
        sliders::seek_bar(self, seek, paint)
    }
    fn painted(
        &mut self,
        spot: Spot<'_>,
        name: &str,
        said: Said,
        paint: &mut dyn FnMut(&mut dyn Canvas, Rect, Row),
    ) -> Row {
        cards::painted(self, &spot, name, said, paint)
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
