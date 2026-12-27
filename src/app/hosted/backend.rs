//! What a window's toolkit gives a hosted app: the only way out of [`Ui`],
//! [`Context`] and [`Host`]. `desktop` implements it over today's toolkit; a
//! second backend implements the same traits and no app changes.
//!
//! Apps never see these names. Their friendlier methods are in the parent
//! module and in `parts`, which turn each call into one of these.
//!
//! [`Ui`]: super::Ui
//! [`Context`]: super::Context
//! [`Host`]: super::Host
use super::{
    Captured, Caret, Charted, Choice, Colours, Cursor, Divider, Document, Edge, Embedded, Entry,
    FieldResponse, Find, Frame, Ground, Handled, Held, Image, Input, Key, KeyMove, Laid, Landing,
    Mesh, Notice, OpenTab, Opened, Passage, Piece, Place, Registration, Row, Saved, Shortcut, Span,
    Strip, Sweep, Thing, Touched, Trace, Typed, Waker, Wording, Work,
};
use crate::app::close_guard::{CloseChoice, ClosePrompt};
use crate::app::hosted::parts::Hold;
use crate::app::runtime::Harness;
use crate::components::chart::ChartSpec;
use crate::components::explorer::{Explorer, ExplorerResponse};
use crate::components::level::Level;
use crate::components::menu::{Item, Menu};
use crate::components::search;
use crate::components::shell::{Facet, ShellEvent, ShellState};
use crate::components::stat::Stat;
use crate::components::table::{SortValue, Table, TableResponse};
use crate::components::tabs::{TabMenu, TabRailResponse};
use crate::components::{ChipKind, DialogFooter, ToolbarActionKind};
use crate::design::icons::Icon;
use crate::design::{theme::Theme, typography::Token};
use crate::surface::{Canvas, Ink, Pictures, Point, Rect};
use crate::text::strings::Lang;
use std::any::Any;
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

/// Draws the content of a part. A backend calls it at most once each time the
/// page is described.
pub type Draw<'d> = &'d mut dyn FnMut(&mut dyn Parts);

/// What a starting app may ask, before there is a page.
pub trait Start {
    fn saved(&self, key: &str) -> Option<String>;
    #[cfg(feature = "wgpu")]
    fn gpu(&self) -> Option<super::Gpu> {
        None
    }
    fn set_theme(&self, theme: Theme);
    fn admit(
        &self,
        _registration: Registration,
        _harness: Harness,
        _args: Vec<OsString>,
    ) -> Result<Box<dyn Resident>, String> {
        Err("this window takes no guests".to_owned())
    }
}

/// Where an app's values are kept.
pub trait Keep {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&mut self, key: &str, value: String);
}

/// The window being drawn, for a page that shows a guest in it.
pub trait Window {
    /// Gives `show` the backend's own window, which [`Resident::show`] knows.
    fn lend(&self, show: &mut dyn FnMut(&mut dyn Any));
}

/// An app inside another one's window: the inside of [`super::Guest`].
pub trait Resident {
    fn show(&mut self, window: &mut dyn Any);
    fn dirty(&self) -> bool;
    fn shows_dirty(&self) -> bool;
    fn language(&self) -> Option<Lang>;
    fn menus(&self) -> Vec<Menu<'_>>;
    fn on_menu(&mut self, id: &str);
    fn on_activate(&mut self);
    fn on_close(&mut self);
    fn background(&mut self);
    fn open_args(&mut self, args: Vec<OsString>);
    fn save(&mut self, saved: &mut Saved<'_>);
    fn on_exit(&mut self);
}

/// A part of the window, for [`Page::panel`].
pub enum Panel<'a> {
    Band {
        id: &'a str,
        edge: Edge,
    },
    Body {
        disabled: bool,
    },
    Scroll {
        id: &'a str,
        /// The most the content may take.
        width: Option<f32>,
        disabled: bool,
    },
    Actions {
        id: &'a str,
    },
    Side {
        id: &'a str,
        width: f32,
    },
    /// Places to go, beside everything else.
    Nav {
        id: &'a str,
        width: f32,
    },
    /// A narrow strip of tools on the left.
    Rail {
        id: &'a str,
        width: f32,
    },
    Bottom {
        id: &'a str,
        /// Its height, and the two it can be dragged between. None is as high
        /// as its content.
        height: Option<(f32, (f32, f32))>,
    },
    /// Scrolls. The person can drag its edge between the two widths.
    List {
        id: &'a str,
        width: f32,
        between: (f32, f32),
    },
    /// Scrolls. Its edge can be dragged unless the two widths are the same.
    Detail {
        id: &'a str,
        width: f32,
        between: (f32, f32),
    },
    /// Where the Explorer stands, holding something else.
    Explorer(&'a Explorer),
}

/// One window's page.
pub trait Page {
    fn width(&self) -> f32;
    fn height(&self) -> f32;
    /// How many pixels an image may have across or down to be shown whole.
    fn image_side(&self) -> usize;
    fn prepare_image(&self, image: &Image);
    fn focused(&self) -> bool;
    fn menu_open(&self) -> bool;
    fn modal_open(&self) -> bool;
    fn copy_text(&self, value: String);
    fn copy_image(&self, image: &Image);
    /// Whether a text field is taking what is typed.
    fn typing(&self) -> bool;
    /// Whether the keyboard's focus is on a control that has a use for Enter
    /// and Space and is not a text field.
    fn control_focused(&self) -> bool;
    fn focus_within(&self, rect: Rect) -> bool;
    fn release_keyboard(&self);
    fn consume(&self, modifier: Shortcut, key: Key) -> bool;
    fn input(&self) -> Vec<Input>;
    fn typed(&self) -> Vec<Typed>;
    fn key_moves(&self) -> Vec<KeyMove>;
    fn repaint_after(&self, delay: Duration);
    fn waker(&self) -> Waker;
    fn set_theme(&self, theme: Theme);
    fn set_palette(&self, id: u8);
    fn zoom(&self) -> f32;
    fn set_zoom(&self, times: f32);
    fn density(&self) -> f32;
    fn paint_over(&self, id: &str, paint: &mut dyn FnMut(&mut dyn Canvas));
    fn close(&self);
    /// Answers the index of the one sent away. `id` is of the whole stack.
    fn notices(&self, id: &str, notices: &[Notice<'_>]) -> Option<usize>;
    fn filter_band(
        &self,
        mark: Icon,
        facets: &[Facet],
        state: &mut ShellState,
        search: &search::Context,
    ) -> ShellEvent;
    fn set_fullscreen(&self, on: bool);
    fn fullscreen(&self) -> bool;
    fn add_face(&self, name: &str, bytes: Vec<u8>) -> bool;
    fn set_window_size(&self, width: f32, height: f32);
    fn now(&self) -> f64;
    fn held(&self) -> Held;
    fn key_held(&self, key: Key) -> bool;
    fn wheel(&self) -> f32;
    fn pointer_down(&self) -> bool;
    fn touched(&self) -> bool;
    fn set_title(&self, title: &str);
    fn dropped_files(&self) -> Vec<PathBuf>;
    fn files_over(&self) -> usize;
    fn close_question(&self, prompt: &ClosePrompt<'_>) -> Option<CloseChoice>;
    fn capture(&self, harness: &mut Harness, ready: bool) -> bool;
    fn record(&self, harness: &mut Harness, seek: &mut dyn FnMut(f64)) -> bool;
    fn panel(&self, panel: Panel<'_>, draw: Draw<'_>);
    /// Answers where it stands.
    fn floating(&self, id: &str, place: Place, draw: Draw<'_>) -> Rect;
    /// Answers the size its edge is being pulled to.
    fn strip(&self, id: &str, strip: Strip, draw: Draw<'_>) -> Option<f32>;
    fn sheet(&self, id: &str, title: &str, open: &mut bool, draw: Draw<'_>);
    /// Answers whether the person asked to leave.
    fn dialog(&self, id: &str, title: &str, width: f32, draw: Draw<'_>) -> bool;
    fn search_bar(&self, id: &str, query: &mut String, label: &str);
    /// Answers the index of a clicked place.
    fn sidebar(
        &self,
        app_id: &str,
        current: Option<usize>,
        places: &[(&str, Icon)],
    ) -> Option<usize>;
    /// Answers the index of a thing that was touched, and how.
    fn sidebar_touched(
        &self,
        app_id: &str,
        current: Option<usize>,
        things: &[Thing<'_>],
        menus: &[&[Item<'_>]],
        empty: &str,
    ) -> Option<(usize, Touched)>;
    fn toggle_sidebar(&self, app_id: &str) -> bool;
    fn sidebar_file(&self, path: &std::path::Path);
    fn document_tabs(
        &self,
        id: &str,
        tabs: &[OpenTab<'_>],
        add: Option<&str>,
        menu: TabMenu,
    ) -> TabRailResponse;
    fn explorer(&self, explorer: &mut Explorer) -> ExplorerResponse;
}

/// How [`Parts::nest`] lays its content out. Each is the [`super::Ui`] method
/// of the same name.
pub enum Nest<'a> {
    Row,
    RowTop,
    Trailing,
    /// With the gap between parts, or the page's own.
    Wrapped(Option<f32>),
    Beside,
    Line(f32, f32),
    Region(f32, f32),
    Stack,
    /// How wide, and with what between two parts, or the page's own.
    Column(f32, Option<f32>),
    Centered,
    Enabled(bool),
    Inset {
        x: f32,
        y: f32,
        ground: Option<Ink>,
    },
    /// A line of a plain list, padded across and down: its ground shows while
    /// the pointer is on it, and a hairline closes it.
    Ruled(f32, f32),
    Card,
    /// A raised card under a title.
    Section {
        icon: Option<Icon>,
        title: &'a str,
    },
    /// The control of a setting's line.
    Setting {
        label: &'a str,
        hint: Option<&'a str>,
    },
    /// Drawn in the theme with this palette id, not the page's.
    Themed(u8),
    Framed(Frame),
    Popup(f32),
    Tip(&'a str),
    /// Scrolls across, as high as its content.
    Sliding {
        id: &'a str,
        bar: bool,
    },
    Scroll {
        id: &'a str,
        height: f32,
        /// Shorter content takes only what it needs.
        shrink: bool,
    },
    /// Scrolls, and stays at its end while more is added there.
    Log {
        id: &'a str,
        height: f32,
    },
    /// Scrolls both ways, filling its room.
    Pan(&'a str),
    /// Keeps the state of what is inside apart from its neighbours'.
    Keyed(&'a str),
    Grid {
        id: &'a str,
        columns: usize,
        gap: (f32, f32),
        /// Every other row lies on a ground of its own.
        striped: bool,
    },
}

/// Something drawn, as assistive technology reads it.
pub struct Reading<'a> {
    pub rect: Rect,
    pub name: &'a str,
    /// A meter's value, what a full one is, and what it means.
    pub measured: Option<(f64, f64, &'a str)>,
}

/// What [`Parts::words`] writes.
pub enum Words {
    Plain,
    Heading,
    /// A heading read out as a plain label.
    GuideTitle,
    Title,
    Warning,
    /// Shaped for any script.
    Written(Token),
    Styled(Token, Option<Ink>),
    Section,
    LongSection,
}

/// Something to press.
pub enum Control<'a> {
    /// A button that cannot act now. It keeps its place in the order of the
    /// keyboard, is heard as unavailable, and says `why`, also when pressed.
    Refusing {
        look: Look,
        label: &'a str,
        why: &'a str,
    },
    /// `name` is what a screen reader says, and has `label` in it.
    Tool {
        icon: Icon,
        label: &'a str,
        name: &'a str,
        tooltip: &'a str,
        kind: ToolbarActionKind,
    },
    ToolToggle {
        icon: Icon,
        label: &'a str,
        name: &'a str,
        tooltip: &'a str,
        on: bool,
    },
    /// A round icon button over a picture, its top left corner at `at`.
    Over {
        at: Point,
        icon: Icon,
        label: &'a str,
        tooltip: &'a str,
    },
    Tab {
        label: &'a str,
        selected: bool,
    },
    Link {
        label: &'a str,
        url: &'a str,
    },
    IconAct {
        icon: Icon,
        label: &'a str,
        tooltip: &'a str,
        kind: ToolbarActionKind,
    },
    /// `on` is None for a button that does not stay pressed.
    Icon {
        icon: Icon,
        label: &'a str,
        tooltip: &'a str,
        on: Option<bool>,
    },
    Button {
        width: f32,
        label: &'a str,
        primary: bool,
    },
    Chip {
        chip: super::Chip<'a>,
        selected: bool,
    },
    Switch {
        label: &'a str,
        tooltip: &'a str,
        on: bool,
    },
    /// A settings line with a switch at its end.
    SwitchLine {
        label: &'a str,
        hint: Option<&'a str>,
        on: bool,
    },
    /// A small button that says how grave it is.
    Act {
        label: &'a str,
        /// What a screen reader says.
        name: &'a str,
        kind: ChipKind,
    },
    /// A place in a [`Panel::Nav`], or on a strip.
    Place {
        icon: Icon,
        label: &'a str,
        selected: bool,
        /// Only its icon shows.
        folded: bool,
    },
    ListRow {
        icon: Option<Icon>,
        label: &'a str,
        /// At the row's far end; empty for none.
        note: &'a str,
        selected: bool,
    },
    /// A setting's switch, as wide as its room. The flag says the note is a
    /// warning.
    Setting {
        label: &'a str,
        about: &'a str,
        note: Option<(&'a str, bool)>,
        on: bool,
    },
}

/// Which button a [`Control::Refusing`] one would be.
pub enum Look {
    Primary(f32),
    Act(ChipKind),
}

/// A field for a measured number.
pub struct Quantity<'a> {
    pub label: &'a str,
    pub least: f64,
    pub most: f64,
    /// How far an arrow key, or a point of dragging, moves it.
    pub step: f64,
    pub unit: &'a str,
    /// How it is shown and read, if not as a plain number.
    pub wording: Option<Wording<'a>>,
    /// The page has written the label elsewhere.
    pub alone: bool,
}

/// A slider that shows its value, as wide as its room.
pub struct Amount<'a> {
    pub label: &'a str,
    pub least: i32,
    pub most: i32,
    pub step: i32,
    pub shown: &'a dyn Fn(i32) -> String,
}

/// A text field.
pub enum Field<'a> {
    /// Its label is drawn before it.
    Labelled { label: &'a str, limit: usize },
    /// It shows its hint while empty; its label is only its accessible name.
    Plain(Entry<'a>),
    /// A search, as wide as an action bar gives one when no width is said.
    Search {
        find: Find<'a>,
        width: Option<f32>,
        /// By itself on a page, not in a bar.
        large: bool,
    },
}

/// A line of `of` equal cells, one of which it is `at`, counted from 0.
pub struct Seek<'a> {
    pub height: f32,
    pub name: &'a str,
    pub at: usize,
    pub of: usize,
    /// A cell in words, for the tip over it and for who hears where it is.
    pub shown: &'a dyn Fn(usize) -> String,
}

impl Seek<'_> {
    /// The cell under `x` in `room`.
    pub fn under(&self, x: f32, room: Rect) -> usize {
        let part = ((x - room.x) / room.width.max(1.0)).clamp(0.0, 1.0);
        ((f64::from(part) * self.of as f64) as usize).min(self.of.saturating_sub(1))
    }
}

/// What a [`Parts::painted`] button is said to be, and whether it is on.
#[derive(Clone, Copy)]
pub enum Said {
    Button,
    /// One of a choice.
    Choice(bool),
    /// On or off by itself.
    Toggle(bool),
}

/// Where a [`Parts::painted`] button goes, and what the host adds to it.
pub enum Spot<'a> {
    /// In the page's flow.
    Next(f32, f32),
    /// In the page's flow, on a raised card that lifts when pointed at.
    Card(f32, f32),
    /// In the page's flow, for one that cannot act now and says why, as
    /// [`Control::Refusing`].
    Refusing {
        width: f32,
        height: f32,
        why: &'a str,
    },
    /// Over what is drawn there already, taking no room of its own.
    Over { rect: Rect, tooltip: &'a str },
}

/// The part of a page being drawn.
pub trait Parts: Pictures {
    /// The room left, both ways, before a wrapping row wraps.
    fn room(&self) -> Rect;
    /// The room left for the next part: across, then down.
    fn left(&self) -> (f32, f32);
    fn visible(&self) -> Rect;
    fn gap(&self) -> f32;
    fn row_gap(&self) -> f32;
    fn density(&self) -> f32;
    fn now(&self) -> f64;
    fn repaint_after(&self, delay: Duration);
    fn waker(&self) -> Waker;
    fn copy_text(&self, value: String);
    fn open_url(&self, url: &str);
    fn capture_input(&mut self, rect: Rect, name: &str) -> Captured;
    fn embed(&mut self, rect: Rect, name: &str, hold: Hold) -> Embedded;
    fn work_target(&mut self, rect: Rect, name: &str) -> Work;
    fn document(
        &mut self,
        shown: Document<'_>,
        text: &mut String,
        caret: &mut Caret,
        colours: Option<Colours<'_>>,
    ) -> bool;
    fn wheel_sizes(&mut self, points: &mut f32);
    fn trail(&self) -> Vec<Trace>;
    fn show_cursor(&mut self, rect: Rect, cursor: Cursor);

    fn nest(&mut self, how: Nest<'_>, draw: Draw<'_>);
    /// `draw` gets each column's index.
    fn columns(&mut self, count: usize, draw: &mut dyn FnMut(&mut dyn Parts, usize));
    /// `count` rows of one height, `gap` apart. Only the ones in view are
    /// drawn, but all of them take their room.
    fn rows(
        &mut self,
        height: f32,
        gap: f32,
        count: usize,
        draw: &mut dyn FnMut(&mut dyn Parts, usize),
    );
    fn next_row(&mut self);
    fn space(&mut self, points: f32);
    fn fill_width(&mut self);
    fn set_height(&mut self, height: f32);

    fn words(&mut self, kind: Words, text: &str);
    fn text_in_face(&mut self, face: &str, style: Token, text: &str);
    fn text_at(&mut self, rect: Rect, style: Token, s: &str, ink: Ink, lines: usize, middle: bool);
    fn separator(&mut self);
    fn group_rule(&mut self);
    fn shortcuts(&mut self, rows: &[(&str, &str)]);
    /// Wrapping text of several inks. Answers the link clicked.
    fn prose(&mut self, style: Token, spans: &[Span<'_>], reveal: bool) -> Option<usize>;
    fn prose_width(&mut self, style: Token, spans: &[Span<'_>]) -> f32;
    /// Wrapping fixed-width text, its lines close together.
    fn output(&mut self, scale: f32, spans: &[Span<'_>]);
    fn icon_at(&mut self, rect: Rect, icon: Icon, ink: Ink);
    /// `part` of the image, as fractions of its size, stretched over `rect`.
    fn image_at(&mut self, rect: Rect, image: &Image, part: Rect, radius: f32);
    fn image_laid_at(&mut self, rect: Rect, image: &Image, laid: Laid);
    fn reveal(&mut self, rect: Rect);
    fn reveal_first(&mut self, rect: Rect);
    fn thumbnail(&mut self, rect: Rect, name: &str, image: Option<&Image>, initial: char) -> bool;
    /// With a reason `why`, it does not change.
    fn checkbox(&mut self, label: &str, why: Option<&str>, on: &mut bool) -> bool;
    fn spinner(&mut self, label: &str);
    /// Answers whether it is open now.
    fn fold(&mut self, title: &str, status: Option<&str>, open: &mut bool) -> bool;
    fn text_height(&self, style: Token, text: &str, width: f32) -> f32;
    fn text_size(&self, points: f32, text: &str) -> (f32, f32);
    fn passage(&mut self, passage: &Passage<'_>);
    fn passage_at(&mut self, rect: Rect, passage: &Passage<'_>) -> bool;
    fn read_out(&mut self, reading: &Reading<'_>);
    fn tip_at(&mut self, rect: Rect, tip: &str);
    fn tip_picture(&mut self, rect: Rect, title: &str, image: &Image, side: f32);
    /// What something is called, then what it is.
    fn mesh(&mut self, within: Rect, mesh: &Mesh, wearing: Option<&Image>);
    fn fact(&mut self, label: &str, value: &str);
    fn chart(&mut self, height: f32, stacked: bool, chart: &ChartSpec<'_>) -> Charted;
    fn stats(&mut self, stats: &[Stat<'_>]);

    /// `clicked` also stands for a switch that changed.
    fn press(&mut self, control: Control<'_>) -> Row;
    /// A row to press, with parts of its own on it that are pressed instead.
    fn handle(
        &mut self,
        height: f32,
        name: &str,
        said: Said,
        menu: &[Item<'_>],
        draw: Draw<'_>,
    ) -> Handled;
    /// `draw` answers whether what it drew was pressed, which opens `items`
    /// under it. Answers the id of the chosen one.
    fn menu(
        &mut self,
        id: &str,
        items: &[Item<'_>],
        draw: &mut dyn FnMut(&mut dyn Parts) -> bool,
    ) -> Option<String>;
    fn menu_at(&mut self, id: &str, at: Option<Point>, items: &[Item<'_>]) -> Opened;
    /// Answers whether it is open. `draw` answers whether to put it away.
    fn drop_down(
        &mut self,
        id: &str,
        width: f32,
        button: &mut dyn FnMut(&mut dyn Parts) -> bool,
        draw: &mut dyn FnMut(&mut dyn Parts) -> bool,
    ) -> bool;
    fn piece(
        &mut self,
        piece: Piece<'_>,
        menu: &[Item<'_>],
        draw: &mut dyn FnMut(&mut dyn Parts, Row),
    ) -> Touched;
    fn landing(&mut self, rect: Rect) -> Landing;
    fn ground(
        &mut self,
        id: &str,
        menu: &[Item<'_>],
        draw: &mut dyn FnMut(&mut dyn Parts, Option<Sweep>),
    ) -> Ground;
    /// `draw` gets the first part, then the second.
    fn split(
        &mut self,
        divider: Divider<'_>,
        size: &mut f32,
        draw: &mut dyn FnMut(&mut dyn Parts, bool),
    ) -> bool;
    fn divider(&mut self, part: Rect, divider: Divider<'_>, size: &mut f32) -> bool;
    fn scroll_from(&mut self, id: &str, offset: &mut f32, draw: Draw<'_>);
    fn scroll_across(&mut self, id: &str, draw: Draw<'_>);
    fn explorer_tree(&mut self, explorer: &mut Explorer) -> ExplorerResponse;
    fn footer(&mut self, secondary: &str, primary: &str) -> DialogFooter;
    fn segments(&mut self, options: &[(&str, bool)]) -> Option<usize>;
    /// A closed list of `options`; `missing` stands in while none is chosen.
    /// Answers the index of a newly chosen one.
    fn choice(&mut self, choice: &Choice<'_>) -> Option<usize>;
    fn choice_line(
        &mut self,
        id: &str,
        label: &str,
        hint: Option<&str>,
        options: &[(&str, bool)],
    ) -> Option<usize>;
    fn theme_thumbnail(&mut self, rect: Rect, theme: Theme);
    fn slider(&mut self, label: &str, at: &mut usize, last: usize) -> bool;
    fn amount(&mut self, amount: Amount<'_>, value: &mut i32) -> bool;
    /// Answers when it moved, and when the person let it go. What they moved it
    /// to is shown until then, whatever `value` is.
    fn amount_slid(&mut self, amount: Amount<'_>, value: i32) -> Option<super::Slid>;
    fn radio_line(&mut self, label: &str, hint: Option<&str>, chosen: bool) -> bool;
    fn slider_line(&mut self, label: &str, stops: &[(f64, &str)], chosen: usize) -> Option<usize>;
    fn split_tool(&mut self, tool: super::SplitTool<'_>) -> super::SplitPressed;
    fn toggle_chip(&mut self, label: &str, on: bool) -> bool;
    /// A slider over the fractions from 0 to `most`, as wide as its room. An
    /// arrow key moves it a hundredth of the way.
    fn position(
        &mut self,
        label: &str,
        value: &mut f64,
        most: f64,
        shown: &dyn Fn(f64) -> String,
    ) -> bool;
    fn number(&mut self, label: &str, value: &mut i32, ends: (i32, i32), unit: &str) -> bool;
    fn color(&mut self, label: &str, rgb: &mut [u8; 3]) -> bool;
    fn color_and_opacity(&mut self, label: &str, rgba: &mut [u8; 4]) -> bool;
    fn quantity(&mut self, quantity: Quantity<'_>, value: &mut f64) -> bool;
    #[cfg(feature = "wgpu")]
    fn gpu_image_at(&mut self, rect: Rect, image: &super::GpuImage);
    fn stops(&mut self, label: &str, stops: &[(f64, &str)], chosen: usize) -> Option<usize>;
    fn field(&mut self, field: Field<'_>, text: &mut String) -> FieldResponse;
    fn level(&mut self, rect: Rect, level: &Level<'_>) -> (Rect, Option<i32>);
    fn table(
        &mut self,
        table: Table<'_>,
        rows: usize,
        key: &mut dyn FnMut(usize, usize) -> SortValue,
        cell: &mut dyn FnMut(&mut dyn Parts, usize, usize),
    ) -> TableResponse;

    /// Takes a part of the flow and says where.
    fn claim(&mut self, width: f32, height: f32) -> Rect;
    /// A drawing in the flow. One without a name is decoration. It may reach
    /// 2 points past its room, for a border around it.
    fn drawing(
        &mut self,
        size: (f32, f32),
        name: Option<&str>,
        paint: &mut dyn FnMut(&mut dyn Canvas, Rect),
    );
    /// A button drawn by the page, focus ring aside. `paint` gets its room and
    /// what is happening to it. `chosen` is None unless it is one of a choice.
    fn painted(
        &mut self,
        spot: Spot<'_>,
        name: &str,
        said: Said,
        paint: &mut dyn FnMut(&mut dyn Canvas, Rect, Row),
    ) -> Row;
    /// A slider along cells the page paints, focus ring aside. `paint` gets its
    /// room and the cell it is at now. Answers a newly chosen one.
    fn seek_bar(
        &mut self,
        seek: &Seek<'_>,
        paint: &mut dyn FnMut(&mut dyn Canvas, Rect, usize),
    ) -> Option<usize>;
    /// `paint` gets the picture's room.
    fn picture_card(
        &mut self,
        size: (f32, f32),
        title: &str,
        about: &str,
        selected: bool,
        paint: &mut dyn FnMut(&mut dyn Canvas, Rect),
    ) -> bool;
}
