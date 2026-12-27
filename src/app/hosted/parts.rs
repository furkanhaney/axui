//! The parts a page is laid out from: rows, columns, cards, lists, tables and
//! decorative drawings, each over the Axui component of the same purpose.
use super::backend::{Amount, Look, Quantity, Reading, Said, Seek, Spot};
use super::KeyMove;
use super::{
    once, Choice, Context, Control, Field, FieldResponse, Image, Laid, Mesh, Nest, Panel, Touched,
    Ui, Words,
};
use crate::components::chart::ChartSpec;
use crate::components::explorer::{Explorer, ExplorerResponse};
use crate::components::level::Level;
use crate::components::menu::Item;
use crate::components::stat::Stat;
use crate::components::table::{SortValue, Table, TableResponse};
use crate::components::tabs::{HorizontalTab, TabCommand, TabMenu, TabRailResponse};
use crate::components::{ChipKind, ToolbarActionKind};
use crate::design::file_icons::FileIcon;
use crate::design::geometry::Radius;
use crate::design::icons::Icon;
use crate::design::theme::Theme;
use crate::design::typography::Token;
use crate::surface::{Canvas, Ink, Pictures, Point, Rect, Side, Style};
use std::ops::RangeInclusive;
use std::sync::Arc;
use std::time::Duration;

/// Where a [`Context::floating`] part sits on the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// This far in from the bottom right corner of what the panels leave.
    BottomRight(f32, f32),
    /// This far in from the bottom left corner of what the panels leave.
    BottomLeft(f32, f32),
    /// This far in from the top left corner of what the panels leave.
    TopLeft(f32, f32),
    /// This far in from the top right corner of what the panels leave.
    TopRight(f32, f32),
    /// Centred on a point.
    Centred(Point),
    /// With its top left corner on a point.
    Under(Point),
    /// With its bottom left corner on a point.
    Over(Point),
}

/// How a [`Ui::quantity_as`] is written, such as 0.2 as "20 cm", and how what
/// was typed is read back. What `read` refuses changes nothing.
#[derive(Clone, Copy)]
pub struct Wording<'a> {
    pub show: &'a dyn Fn(f64) -> String,
    pub read: &'a dyn Fn(&str) -> Option<f64>,
}

/// A text field for [`Ui::enter`]. Nothing draws its label, so the words beside
/// it must say what it is for.
#[derive(Clone, Copy, Debug)]
pub struct Entry<'a> {
    pub label: &'a str,
    pub width: f32,
    pub hint: &'a str,
    /// What is typed is hidden, as for a password.
    pub secret: bool,
    /// Fixed-width, for a code or a key.
    pub mono: bool,
    /// A secret shown as it is, fixed-width: like a `secret`, no copy of it is
    /// kept to undo with.
    pub revealed: bool,
    /// More than one line of prose, this many of them in view.
    pub lines: Option<usize>,
    /// Tab is typed, in a field of several lines, and does not leave it.
    pub tabs: bool,
    /// Takes the keyboard, if it does not have it yet.
    pub focus: bool,
    /// All its words are chosen when it takes the keyboard.
    pub replace: bool,
    /// Fixed-width, this many times the usual size, and without a frame.
    pub prompt: Option<f32>,
    /// Without a frame, to change words where they stand.
    pub bare: bool,
    /// Written as a card's title is. Only without a frame.
    pub title: bool,
}
impl<'a> Entry<'a> {
    pub fn new(label: &'a str, width: f32) -> Self {
        Self {
            label,
            width,
            hint: "",
            secret: false,
            mono: false,
            revealed: false,
            lines: None,
            tabs: false,
            focus: false,
            replace: false,
            prompt: None,
            bare: false,
            title: false,
        }
    }
    /// Shown while the field is empty.
    pub fn hint(self, hint: &'a str) -> Self {
        Self { hint, ..self }
    }
    pub fn secret(self) -> Self {
        Self {
            secret: true,
            ..self
        }
    }
    pub fn mono(self) -> Self {
        Self { mono: true, ..self }
    }
    /// Takes the keyboard as [`Self::focus`] does, with all its words chosen, so
    /// that typing replaces them: for a new name in place of an old one.
    pub fn replace(self) -> Self {
        Self {
            focus: true,
            replace: true,
            ..self
        }
    }
    pub fn revealed(self) -> Self {
        Self {
            revealed: true,
            ..self
        }
    }
    pub fn lines(self, lines: usize) -> Self {
        Self {
            lines: Some(lines),
            ..self
        }
    }
    /// A field of `lines` in which Tab is typed, for text laid out with it. The
    /// mouse and the page's own shortcuts are then the ways out.
    pub fn lines_with_tabs(self, lines: usize) -> Self {
        Self {
            lines: Some(lines),
            tabs: true,
            ..self
        }
    }
    /// A place for commands: fixed-width text, `scale` times its usual size,
    /// without a frame.
    pub fn prompt(self, scale: f32) -> Self {
        Self {
            prompt: Some(scale),
            ..self
        }
    }
    /// Without a frame, for words changed where they stand, such as a file's
    /// name in a list.
    pub fn bare(self) -> Self {
        Self { bare: true, ..self }
    }
    /// [`Entry::bare`] for a card's title, written as [`Token::CardTitle`] is
    /// and starting where the field does.
    pub fn title(self) -> Self {
        Self {
            bare: true,
            title: true,
            ..self
        }
    }
    pub fn focus(self, focus: bool) -> Self {
        Self { focus, ..self }
    }
}

/// All of an image, for [`Ui::image_part_at`].
const WHOLE: Rect = Rect {
    x: 0.0,
    y: 0.0,
    width: 1.0,
    height: 1.0,
};

/// A stretch of [`Ui::prose`].
#[derive(Clone, Copy, Debug)]
pub struct Span<'a> {
    pub text: &'a str,
    pub ink: Ink,
    /// What it is marked with, such as a search's match.
    pub ground: Option<Ink>,
    /// Neighbours with the same number are one link.
    pub link: Option<usize>,
    pub underline: bool,
    pub strong: bool,
    pub italic: bool,
    /// In letters of one width, as code is.
    pub mono: bool,
    /// Struck through.
    pub struck: bool,
}
impl<'a> Span<'a> {
    pub fn new(text: &'a str, ink: Ink) -> Self {
        Self {
            text,
            ink,
            ground: None,
            link: None,
            underline: false,
            strong: false,
            italic: false,
            mono: false,
            struck: false,
        }
    }
    pub fn mono(self) -> Self {
        Self { mono: true, ..self }
    }
    pub fn struck(self) -> Self {
        Self {
            struck: true,
            ..self
        }
    }
    pub fn strong(self) -> Self {
        Self {
            strong: true,
            ..self
        }
    }
    pub fn italic(self) -> Self {
        Self {
            italic: true,
            ..self
        }
    }
}

/// Text in any script, for [`Ui::passage`]: joined and ordered as its own
/// writing asks, such as a card's words in Arabic or Hindi. Text the app wrote
/// itself in one of Axui's languages needs only [`Ui::text`].
#[derive(Clone, Copy, Debug)]
pub struct Passage<'a> {
    pub text: &'a str,
    pub style: Token,
    pub ink: Ink,
    /// Times the style's usual size.
    pub scale: f32,
    /// It is cut with an ellipsis after this many.
    pub lines: usize,
    /// Which side of its room it keeps to.
    pub side: Side,
}
impl<'a> Passage<'a> {
    pub fn new(text: &'a str, style: Token, ink: Ink) -> Self {
        Self {
            text,
            style,
            ink,
            scale: 1.,
            lines: usize::MAX,
            side: Side::Start,
        }
    }
    pub fn scaled(self, scale: f32) -> Self {
        Self { scale, ..self }
    }
    pub fn lines(self, lines: usize) -> Self {
        Self { lines, ..self }
    }
    pub fn centred(self) -> Self {
        Self {
            side: Side::Middle,
            ..self
        }
    }
}

/// What [`Ui::amount_live`] answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slid {
    pub value: i32,
    /// The person let it go, or turned to something else.
    pub settled: bool,
}

/// What [`Context::held`] answers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub shift: bool,
    pub command: bool,
    pub alt: bool,
}

/// What the pointer looks like, for [`Ui::cursor`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    Arrow,
    Hand,
    Crosshair,
    /// Something can be put down in this cell.
    Cell,
    /// Something here can be taken hold of, or is being held.
    Grab,
    Grabbing,
    /// An edge that moves across, or down.
    ResizeAcross,
    ResizeDown,
    Hidden,
    /// Text that can be selected, and text that runs down the page.
    Text,
    TextDown,
    Help,
    /// A menu opens here.
    Menu,
    /// Busy, though it can be used, and busy so that it cannot.
    Working,
    Wait,
    /// A link to this will be made, a copy, or it will be moved.
    Link,
    Copy,
    Move,
    /// What is held cannot be put down, or done, here.
    Refused,
    /// The page moves with the pointer, any way.
    PanAnywhere,
    ZoomIn,
    ZoomOut,
    /// A corner that moves along the diagonal that rises to the right, or
    /// falls.
    ResizeRising,
    ResizeFalling,
    /// The line between two columns, or two rows.
    ResizeColumn,
    ResizeRow,
}

/// A button of the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Primary,
    Middle,
    Secondary,
}

/// One thing the pointer did, for [`Ui::trail`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trace {
    Moved(Point),
    Pressed(Point, Button),
    Released(Point, Button),
    /// It left the window, or the window lost the keyboard: a stroke in
    /// progress ends here, as its release may never be heard of.
    Gone,
}

/// Something done while a [`Ui::capture_input`] part held the input.
#[derive(Clone, Debug, PartialEq)]
pub enum Taken {
    Key(KeyMove),
    /// Typed or pasted.
    Text(String),
    /// A button went down or came up, perhaps outside the part.
    Button {
        at: Point,
        button: Button,
        down: bool,
    },
}

/// What a [`Ui::capture_input`] part was given this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Captured {
    /// Whether it holds the input. The rest is empty when it does not.
    pub held: bool,
    /// It was clicked, or a screen reader or the keyboard pressed it.
    pub activated: bool,
    pub events: Vec<Taken>,
    /// Shift, Ctrl, Alt and Command as they are now, in that order.
    pub modifiers: [bool; 4],
    /// Which buttons are down now: primary, middle and secondary.
    pub buttons: [bool; 3],
    pub pointer: Option<Point>,
    /// How far the wheel turned, in points: down is negative.
    pub wheel: f32,
}

/// What a wheel's turn is counted in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Points,
    Lines,
    Pages,
}

/// One thing done to a [`Ui::embed`] part.
#[derive(Clone, Debug, PartialEq)]
pub enum Given {
    Moved(Point),
    Button {
        at: Point,
        button: Button,
        down: bool,
    },
    /// The button at the side of the pointer that goes back, or forward.
    Side {
        at: Point,
        forward: bool,
        down: bool,
    },
    /// Up and to the left count up.
    Wheel {
        at: Point,
        by: By,
        across: f32,
        down: f32,
    },
    Text(String),
    Key(KeyMove),
    Copy,
    Cut,
    Paste(String),
}

/// How a [`Ui::embed`] part holds the keyboard.
#[derive(Clone, Copy, Default)]
pub(crate) struct Hold {
    /// Tab is its own.
    pub tab: bool,
    /// It gets the keyboard now.
    pub take: bool,
}

/// What a [`Ui::embed`] part was given this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Embedded {
    pub hovered: bool,
    /// It has the keyboard. Without it, only the pointer's doings come.
    pub focused: bool,
    /// Shift, Ctrl, Alt and Command as they are now, in that order.
    pub modifiers: [bool; 4],
    pub events: Vec<Given>,
}

/// A [`Context::notice`].
pub struct Notice<'a> {
    /// Tells it from another notice; the same while it lasts.
    pub id: &'a str,
    pub message: &'a str,
    /// The word for "Error", when it is one.
    pub error: Option<&'a str>,
    /// What sends it away.
    pub dismiss: &'a str,
    /// How long it still lasts; None until it is sent away.
    pub remaining: Option<Duration>,
}

/// Where a [`Ui::chart`] is, and what the pointer is on in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Charted {
    pub room: Rect,
    pub sample: Option<usize>,
    /// The index of a stacked chart's band.
    pub series: Option<usize>,
    /// That band's own value there.
    pub value: Option<f64>,
}

/// How a [`Ui::document`] is shown.
#[derive(Clone, Copy, Debug)]
pub struct Document<'a> {
    pub id: &'a str,
    /// Its name for screen readers.
    pub label: &'a str,
    /// The size of its letters, in points.
    pub points: f32,
    /// Break long lines at the edge, or let them run on and scroll across.
    pub wrap: bool,
    /// It can be read, selected and copied, and nothing can change it.
    pub read_only: bool,
}
impl<'a> Document<'a> {
    pub fn new(id: &'a str, label: &'a str, points: f32) -> Self {
        Self {
            id,
            label,
            points,
            wrap: true,
            read_only: false,
        }
    }
    pub fn wrap(self, wrap: bool) -> Self {
        Self { wrap, ..self }
    }
    pub fn read_only(self, read_only: bool) -> Self {
        Self { read_only, ..self }
    }
}

/// The colours of a text, for [`Ui::code`]: how many bytes each run takes, in
/// order, and its ink. Text past the last run is plain.
pub type Colours<'a> = &'a dyn Fn(&str) -> Vec<(usize, Ink)>;

/// The caret of a [`Ui::document`], counted in characters. It starts at the
/// beginning of the text, where a person who opens a file reads. The document
/// keeps it current; [`Self::select`] moves it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Caret {
    /// Where typing goes, and the end of a selection that moves with the arrows.
    pub at: usize,
    /// The other end of the selection: the same as `at` when there is none.
    pub from: usize,
    /// The document has the keyboard.
    pub focused: bool,
    pub(super) moved: bool,
    /// The text before the app changed it, and the selection there.
    pub(super) before: Option<(String, usize, usize)>,
}
impl Caret {
    /// The selection in order. Empty where there is none.
    pub fn selection(&self) -> (usize, usize) {
        (self.at.min(self.from), self.at.max(self.from))
    }
    /// Selects between the two, with the caret at `at`, and gives the document
    /// the keyboard once it has been drawn. The same twice puts the caret there.
    pub fn select(&mut self, from: usize, at: usize) {
        *self = Self {
            at,
            from,
            moved: true,
            focused: self.focused,
            before: self.before.take(),
        };
    }
    /// Says the app itself changed the text, which was `before`, so that undo
    /// brings that back. Call it ahead of [`Self::select`].
    pub fn replaced(&mut self, before: String) {
        self.before = Some((before, self.from, self.at));
    }
}

/// One of [`Context::sidebar_things`].
#[derive(Clone, Copy, Debug)]
pub struct Thing<'a> {
    pub label: &'a str,
    pub icon: Icon,
    /// How many others it sits under.
    pub depth: u8,
}

/// One of [`Context::document_tabs`]. It can be closed and dragged.
#[derive(Clone, Copy, Debug)]
pub struct OpenTab<'a> {
    pub label: &'a str,
    pub selected: bool,
    /// Has changes that are not saved.
    pub dirty: bool,
    pub mark: Option<FileIcon>,
}
impl OpenTab<'_> {
    /// Which of `tabs` a command chosen on the one at `index` closes, in
    /// order.
    pub fn closed_by(command: TabCommand, index: usize, tabs: &[OpenTab<'_>]) -> Vec<usize> {
        let rail: Vec<HorizontalTab<'_>> = tabs
            .iter()
            .map(|tab| HorizontalTab::new(tab.label, tab.selected).dirty(tab.dirty))
            .collect();
        command.targets(index, &rail)
    }
}

/// What was done to a [`Ui::handle`] this frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Handled {
    pub clicked: bool,
    /// The secondary button, which also opens the menu.
    pub other_clicked: bool,
    /// Held during the click.
    pub shift: bool,
    pub command: bool,
    /// The id of the menu row that was chosen.
    pub chosen: Option<String>,
}

/// Wakes a sleeping page from another thread, when work it waits for is done.
#[derive(Clone)]
pub struct Waker(pub(in crate::app) Arc<dyn Fn() + Send + Sync>);
impl Waker {
    pub fn wake(&self) {
        (self.0)();
    }
}

/// What the person does on one row of a list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub clicked: bool,
    /// Clicked twice in a row. The first click is also a click of its own.
    pub double_clicked: bool,
    /// The pointer or the keyboard's focus is on it.
    pub pointed: bool,
}

/// What a [`Ui::find`] says.
#[derive(Clone, Copy, Debug)]
pub struct Find<'a> {
    /// What a screen reader calls it.
    pub label: &'a str,
    /// Shown while it is empty.
    pub hint: &'a str,
    /// What the button that empties it is called, if not as Axui calls it.
    pub clear: Option<&'a str>,
    /// Takes the keyboard, if it does not have it yet.
    pub focus: bool,
}
impl<'a> Find<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            hint: label,
            clear: None,
            focus: false,
        }
    }
}

/// The ground of a [`Ui::framed`] part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub ground: Ink,
    pub edge: Option<Ink>,
    pub radius: f32,
    pub padding: f32,
}

impl Context<'_> {
    pub fn waker(&self) -> Waker {
        self.0.waker()
    }
    /// Whether a text field is taking what is typed, so the page's own keys
    /// should keep out of it.
    pub fn typing(&self) -> bool {
        self.0.typing()
    }
    /// Whether the keyboard's focus is on a button or the like. Enter and Space
    /// are then that control's, so a page that uses them itself should not. A
    /// picture that takes the pointer has no use for them, so it is not one.
    pub fn control_focused(&self) -> bool {
        self.0.control_focused()
    }
    /// Whether what has the keyboard's focus stands within `rect`: for a page
    /// that must know which of its controls the focus is on.
    pub fn focus_within(&self, rect: Rect) -> bool {
        self.0.focus_within(rect)
    }
    /// Takes the keyboard from whatever has it, so that the page's own keys
    /// work again.
    pub fn release_keyboard(&self) {
        self.0.release_keyboard();
    }
    /// A part over the page, as large as its content and whole on the page.
    /// Draw it after the body. Sheets and menus lie over it. It answers where
    /// it stands, for a page that keeps such parts off one another.
    pub fn floating(&self, id: &str, place: Place, draw: impl FnOnce(&mut Ui<'_>)) -> Rect {
        let mut draw = Some(draw);
        self.0.floating(id, place, &mut |parts| {
            if let Some(draw) = draw.take() {
                draw(&mut Ui(parts));
            }
        })
    }
    /// An action bar holding only a search for the page's content.
    pub fn search_bar(&self, id: &str, query: &mut String, label: &str) {
        self.0.search_bar(id, query, label);
    }
    /// How many pixels an [`Image`] may have across or down and still be shown
    /// whole. A larger one is shown smaller, so a page that wants every pixel
    /// of it cuts it up. A host without such a limit says `usize::MAX`.
    pub fn image_side(&self) -> usize {
        self.0.image_side()
    }
    /// Gets `image` ready now, which else happens when it is first shown: for
    /// one the page will soon need, such as the next photograph.
    pub fn prepare_image(&self, image: &Image) {
        self.0.prepare_image(image);
    }
    /// The width of the whole page, to choose between layouts.
    pub fn width(&self) -> f32 {
        self.0.width()
    }
    /// The height of the whole page, for what floats over it and has to fit.
    pub fn height(&self) -> f32 {
        self.0.height()
    }
    /// The app's places, in the shared sidebar. Answers a clicked one.
    pub fn sidebar<T: Copy + PartialEq>(
        &self,
        app_id: &str,
        current: T,
        places: &[(T, &str, Icon)],
    ) -> Option<T> {
        let current = places.iter().position(|(place, _, _)| *place == current);
        let rows: Vec<(&str, Icon)> = places
            .iter()
            .map(|&(_, label, icon)| (label, icon))
            .collect();
        let clicked = self.0.sidebar(app_id, current, &rows)?;
        places.get(clicked).map(|&(place, _, _)| place)
    }
    /// The things an app is about (drives, documents) in the shared sidebar,
    /// where icons may repeat and a thing can sit under another. `empty` is
    /// said when there are none. Answers the index of a clicked one.
    pub fn sidebar_things(
        &self,
        app_id: &str,
        current: Option<usize>,
        things: &[Thing<'_>],
        empty: &str,
    ) -> Option<usize> {
        self.sidebar_touched(app_id, current, things, &[], empty)
            .filter(|(_, touched)| touched.clicked)
            .map(|(i, _)| i)
    }
    /// [`Self::sidebar_things`] that are more than places to go, such as the
    /// sheets of a workbook: each opens its own of `menus` with the secondary
    /// button, and a double click is told from one. Things past the end of
    /// `menus` have none. Answers the index of the one that was touched, and how.
    pub fn sidebar_touched(
        &self,
        app_id: &str,
        current: Option<usize>,
        things: &[Thing<'_>],
        menus: &[&[Item<'_>]],
        empty: &str,
    ) -> Option<(usize, Touched)> {
        self.0
            .sidebar_touched(app_id, current, things, menus, empty)
    }
    /// Hide the app's sidebar, or bring it back as it was: for the app's own
    /// command, such as Ctrl+B. Answers whether it now shows.
    pub fn toggle_sidebar(&self, app_id: &str) -> bool {
        self.0.toggle_sidebar(app_id)
    }
    /// Keep sidebars' width and mode in this file: for tests, so they leave the
    /// person's own sidebar alone.
    pub fn sidebar_file(&self, path: &std::path::Path) {
        self.0.sidebar_file(path);
    }
    /// A folder's tree down the left side: see [`Explorer`]. Drawn before the
    /// action bar, so it runs the full height.
    pub fn explorer(&self, explorer: &mut Explorer) -> ExplorerResponse {
        self.0.explorer(explorer)
    }
    /// Something else for now where `explorer` stands, such as what a search
    /// found: the same width, and hidden when the person hid the tree.
    pub fn in_place_of_explorer(&self, explorer: &Explorer, draw: impl FnOnce(&mut Ui<'_>)) {
        self.panel(Panel::Explorer(explorer), draw);
    }
    /// The documents open in the page, on a rail over its content.
    pub fn document_tabs(&self, id: &str, tabs: &[OpenTab<'_>], menu: TabMenu) -> TabRailResponse {
        self.0.document_tabs(id, tabs, None, menu)
    }
    /// [`Context::document_tabs`] with a button after the last one that opens
    /// another; `add` says so.
    pub fn document_tabs_with_add(
        &self,
        id: &str,
        tabs: &[OpenTab<'_>],
        add: &str,
        menu: TabMenu,
    ) -> TabRailResponse {
        self.0.document_tabs(id, tabs, Some(add), menu)
    }
    /// The page's actions, over its content, spaced as in any row.
    pub fn action_bar(&self, id: &str, draw: impl FnOnce(&mut Ui<'_>)) {
        self.panel(Panel::Actions { id }, draw);
    }
    /// A panel of fixed width down the right side.
    pub fn side_panel(&self, id: &str, width: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        self.panel(Panel::Side { id, width }, draw);
    }
    /// The things a page is about, in a scrolling panel down the left side that
    /// the person can drag between two widths.
    pub fn list_panel(
        &self,
        id: &str,
        width: f32,
        between: (f32, f32),
        draw: impl FnOnce(&mut Ui<'_>),
    ) {
        self.panel(Panel::List { id, width, between }, draw);
    }
    /// What is chosen on the page, in a scrolling panel of fixed width down
    /// the right side.
    pub fn detail_panel(&self, id: &str, width: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        self.detail_panel_between(id, width, (width, width), draw);
    }
    /// [`Context::detail_panel`] that the person can drag between two widths.
    pub fn detail_panel_between(
        &self,
        id: &str,
        width: f32,
        between: (f32, f32),
        draw: impl FnOnce(&mut Ui<'_>),
    ) {
        self.panel(Panel::Detail { id, width, between }, draw);
    }
    /// The page's own places down its left side, for one that needs more there
    /// than [`Context::sidebar`] draws: a button, counts, a note at the foot.
    pub fn nav_panel(&self, id: &str, width: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        self.panel(Panel::Nav { id, width }, draw);
    }
    /// A narrow strip of tools down the left side, `width` wide.
    pub fn rail(&self, id: &str, width: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        self.panel(Panel::Rail { id, width }, draw);
    }
    /// [`Context::side_panel`]'s place on a page too narrow for one.
    pub fn bottom_panel(&self, id: &str, draw: impl FnOnce(&mut Ui<'_>)) {
        self.panel(Panel::Bottom { id, height: None }, draw);
    }
    /// [`Context::bottom_panel`], `height` tall at first, that the person can
    /// drag between two heights.
    pub fn bottom_panel_between(
        &self,
        id: &str,
        height: f32,
        between: (f32, f32),
        draw: impl FnOnce(&mut Ui<'_>),
    ) {
        let height = Some((height, between));
        self.panel(Panel::Bottom { id, height }, draw);
    }
    /// A scrolling body whose content is at most `width` wide.
    pub fn scroll_column(&self, id: &str, width: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        let panel = Panel::Scroll {
            id,
            width: Some(width),
            disabled: false,
        };
        self.panel(panel, draw);
    }
}

/// Layout.
impl Ui<'_> {
    /// The room left on this line. In a row that wraps it is the width of a
    /// whole line, wherever on one the next part would go: a part of that width
    /// has a line to itself.
    pub fn width(&self) -> f32 {
        self.0.left().0
    }
    /// The room left below. In a row it is the height left below the row's top,
    /// not the row's own height, which is known only once its parts are placed.
    /// A part that scrolls has no end, so there it is what is left of what can
    /// be seen of it before it is scrolled.
    pub fn height(&self) -> f32 {
        self.0.left().1
    }
    /// The room left, both ways.
    pub fn room(&self) -> Rect {
        self.0.room()
    }
    /// The space the layout puts between two neighbours on a line.
    pub fn gap(&self) -> f32 {
        self.0.gap()
    }
    /// The space the layout puts between a part and the one below it.
    pub fn row_gap(&self) -> f32 {
        self.0.row_gap()
    }
    /// Parts side by side, each with the whole height left.
    pub fn beside(&mut self, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Beside, draw);
    }
    /// A row in a room of this size, its parts centred on its height. It takes
    /// all of that height, even with nothing in it, and more only if a part is
    /// taller. Across it ends where its last part does, so what comes after it
    /// moves with its content; [`Ui::region`] keeps the whole size.
    pub fn line(&mut self, width: f32, height: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Line(width, height), draw);
    }
    /// `count` columns of equal width. `draw` gets each one's index.
    pub fn columns(&mut self, count: usize, mut draw: impl FnMut(&mut Ui<'_>, usize)) {
        self.0
            .columns(count, &mut |parts, i| draw(&mut Ui(parts), i));
    }
    /// Cells in `columns` columns, each as wide as its widest cell. End a row
    /// with [`Ui::next_row`].
    pub fn grid(
        &mut self,
        id: &str,
        columns: usize,
        gap: (f32, f32),
        draw: impl FnOnce(&mut Ui<'_>),
    ) {
        self.ruled_grid(id, columns, gap, false, draw);
    }
    /// [`Ui::grid`] with every other row on a ground of its own, for a table
    /// of figures read along the row.
    pub fn striped_grid(
        &mut self,
        id: &str,
        columns: usize,
        gap: (f32, f32),
        draw: impl FnOnce(&mut Ui<'_>),
    ) {
        self.ruled_grid(id, columns, gap, true, draw);
    }
    fn ruled_grid(
        &mut self,
        id: &str,
        columns: usize,
        gap: (f32, f32),
        striped: bool,
        draw: impl FnOnce(&mut Ui<'_>),
    ) {
        let grid = Nest::Grid {
            id,
            columns,
            gap,
            striped,
        };
        self.nest(grid, draw);
    }
    pub fn next_row(&mut self) {
        self.0.next_row();
    }
    /// One line that slides sideways when it is wider than its room.
    pub fn sliding(&mut self, id: &str, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Sliding { id, bar: false }, draw);
    }
    /// [`Ui::sliding`] with a bar to drag, for content that must be found to go
    /// on, such as long lines of code.
    pub fn sliding_with_bar(&mut self, id: &str, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Sliding { id, bar: true }, draw);
    }
    /// A framed card for [`Context::floating`], `padding` inside its edge.
    pub fn popup(&mut self, padding: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Popup(padding), draw);
    }
    /// Says `tip` while the pointer rests on what `draw` puts here. Assistive
    /// technology has it as the description of the one part drawn, or of a group
    /// around them where there are several.
    pub fn tip(&mut self, tip: &str, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Tip(tip), draw);
    }
    /// A row whose parts hang from its top.
    pub fn row_top(&mut self, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::RowTop, draw);
    }
    /// A row that wraps, with `gap` between its parts both ways. Each part
    /// stands on the middle of its line.
    pub fn wrapped(&mut self, gap: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Wrapped(Some(gap)), draw);
    }
    /// Parts one under another, as wide as they need.
    pub fn stack(&mut self, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Stack, draw);
    }
    /// Parts one under another in a column of fixed width.
    pub fn column(&mut self, width: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Column(width, None), draw);
    }
    /// [`Ui::column`] with `apart` between two parts instead of the page's own
    /// [`Ui::row_gap`], as for rows that touch.
    pub fn column_spaced(&mut self, width: f32, apart: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Column(width, Some(apart)), draw);
    }
    pub fn centered(&mut self, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Centered, draw);
    }
    /// A part of a set size, laid out from its top left.
    pub fn region(&mut self, width: f32, height: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Region(width, height), draw);
    }
    /// A part `x` in from the sides and `y` from above and below, on a tinted
    /// ground when given one.
    pub fn inset(&mut self, x: f32, y: f32, ground: Option<Ink>, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Inset { x, y, ground }, draw);
    }
    /// A line of a plain list, `x` in from the sides and `y` from above and
    /// below. It takes the whole width, shows its ground while the pointer is
    /// on it, and ends in a hairline. For a line with a button of its own; one
    /// that is pressed whole is a [`Ui::list_item`].
    pub fn ruled(&mut self, x: f32, y: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Ruled(x, y), draw);
    }
    /// Makes the part being drawn take the whole width it was offered.
    pub fn fill_width(&mut self) {
        self.0.fill_width();
    }
    /// A raised card as wide as its room.
    pub fn card(&mut self, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Card, draw);
    }
    /// A part that scrolls when its content is taller than `height`.
    pub fn scroll(&mut self, id: &str, height: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        let shrink = false;
        self.nest(Nest::Scroll { id, height, shrink }, draw);
    }
    /// [`Ui::scroll`] that is no taller than its content.
    pub fn scroll_up_to(&mut self, id: &str, height: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        let shrink = true;
        self.nest(Nest::Scroll { id, height, shrink }, draw);
    }
    /// One of several alike parts that may come and go, such as a form's
    /// repeated fields: what is typed in it stays with its `key`.
    pub fn keyed(&mut self, key: &str, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Keyed(key), draw);
    }
    /// `count` rows of one height, `gap` apart, in a part that scrolls. Only
    /// the ones in view are drawn, so the list may be as long as it likes. A row
    /// with more or less in it than fits is still `height` tall.
    pub fn rows(
        &mut self,
        height: f32,
        gap: f32,
        count: usize,
        mut draw: impl FnMut(&mut Ui<'_>, usize),
    ) {
        self.0
            .rows(height, gap, count, &mut |parts, i| draw(&mut Ui(parts), i));
    }
    /// Makes the part being drawn this tall.
    pub fn set_height(&mut self, height: f32) {
        self.0.set_height(height);
    }
    /// How many of the screen's pixels a point takes, to make an [`Image`] as
    /// large as it will show.
    pub fn density(&self) -> f32 {
        self.0.density()
    }
    /// The page's clock, in seconds. Only differences mean anything.
    pub fn now(&self) -> f64 {
        self.0.now()
    }
    /// Asks for another frame after `seconds`, or sooner if something happens.
    pub fn repaint_after(&self, seconds: f32) {
        self.0.repaint_after(Duration::from_secs_f32(seconds));
    }
    /// [`Context::waker`], for a part that starts loading when it is drawn.
    pub fn waker(&self) -> Waker {
        self.0.waker()
    }
    /// Asks for the next frame at once, while something moves.
    pub fn repaint(&self) {
        self.0.repaint_after(Duration::ZERO);
    }
}

/// Text and controls.
impl Ui<'_> {
    /// [`Ui::text`] in a given ink.
    pub fn text_in(&mut self, style: Token, s: impl Into<String>, ink: Ink) {
        self.0.words(Words::Styled(style, Some(ink)), &s.into());
    }
    /// Reading text that changes ink on the way and may hold links. Answers the
    /// number of the link clicked. `reveal` scrolls the page to it.
    pub fn prose(&mut self, style: Token, spans: &[Span<'_>], reveal: bool) -> Option<usize> {
        self.0.prose(style, spans, reveal)
    }
    /// How wide [`Ui::prose`] is on one line.
    pub fn prose_width(&mut self, style: Token, spans: &[Span<'_>]) -> f32 {
        self.0.prose_width(style, spans)
    }
    /// Reading text from outside the app, such as a file's name, which may be in
    /// any script.
    pub fn written(&mut self, s: &str) {
        self.written_in(Token::Body, s);
    }
    /// [`Ui::written`] in a style of the caller's.
    pub fn written_in(&mut self, style: Token, s: &str) {
        self.0.words(Words::Written(style), s);
    }
    /// Text at a style's size in the letters of a font added with
    /// [`Context::add_face`], to show what the font looks like. A face shows
    /// from the frame after it was added; until then, and for a name that was
    /// never added, there is nothing.
    pub fn text_in_face(&mut self, face: &str, style: Token, s: &str) {
        self.0.text_in_face(face, style, s);
    }
    /// A word or a figure that says how something stands ("Private", "12/12"),
    /// in a capsule tinted with its ink. It is not pressed.
    pub fn tag(&mut self, text: &str, ink: Ink) {
        let size = Token::Body.spec().size;
        let (width, height) = self.text_size(size, text);
        self.figure(width + 16., height + 4., text, |canvas, room| {
            canvas.fill(room, room.height / 2., ink.at(41));
            canvas.text(room.center(), size, text, ink);
        });
    }
    /// What something is called, then what it is, on one line of a list. The two
    /// are heard as one text, "Size: 4 KB".
    pub fn fact(&mut self, label: &str, value: &str) {
        self.0.fact(label, value);
    }
    /// An icon in a place of its own, over what is painted there. The words
    /// beside it must say what it means.
    pub fn icon_at(&mut self, rect: Rect, icon: Icon, ink: Ink) {
        self.0.icon_at(rect, icon, ink);
    }
    /// An image stretched over a place of its own. Give it a name for assistive
    /// technology with [`Pictures::part`] or by drawing it over a picture.
    pub fn image_at(&mut self, rect: Rect, image: &Image) {
        self.0.image_at(rect, image, WHOLE, 0.0);
    }
    /// [`Ui::image_at`] of one part of the image, given as fractions of its
    /// width and height, for one that is zoomed or cropped.
    pub fn image_part_at(&mut self, rect: Rect, image: &Image, part: Rect) {
        self.0.image_at(rect, image, part, 0.0);
    }
    /// [`Ui::image_part_at`] with round corners.
    pub fn image_rounded_at(&mut self, rect: Rect, image: &Image, part: Rect, radius: f32) {
        self.0.image_at(rect, image, part, radius);
    }
    /// [`Ui::image_part_at`] turned, mirrored or seen through, such as a page
    /// that was scanned on its side or a mask over a photograph.
    pub fn image_laid_at(&mut self, rect: Rect, image: &Image, laid: Laid) {
        self.0.image_laid_at(rect, image, laid);
    }
    /// Shows what the app drew on the graphics device, filling `rect`.
    #[cfg(feature = "wgpu")]
    pub fn gpu_image_at(&mut self, rect: Rect, image: &super::GpuImage) {
        self.0.gpu_image_at(rect, image);
    }
    /// Scrolls the page so that `rect`, a place on it, is in the middle.
    pub fn reveal(&mut self, rect: Rect) {
        self.0.reveal(rect);
    }
    /// Scrolls the page until `rect` is at the top of it, as for a heading.
    pub fn reveal_first(&mut self, rect: Rect) {
        self.0.reveal_first(rect);
    }
    /// A box to tick. Answers whether it changed.
    pub fn checkbox(&mut self, label: &str, on: &mut bool) -> bool {
        self.0.checkbox(label, None, on)
    }
    /// [`Ui::checkbox`] that refuses while there is a reason `why`, and says it.
    /// It can still be reached, so nobody has to guess.
    pub fn checkbox_unless(&mut self, why: Option<&str>, label: &str, on: &mut bool) -> bool {
        self.0.checkbox(label, why, on)
    }
    /// Turns while something is being waited for; `label` says what.
    pub fn spinner(&mut self, label: &str) {
        self.0.spinner(label);
    }
    /// A part under a heading that folds it away, and says whether it is open.
    pub fn fold(&mut self, title: &str, open: &mut bool, draw: impl FnOnce(&mut Ui<'_>)) {
        if self.0.fold(title, None, open) {
            draw(self);
        }
    }
    /// [`Ui::fold`] that says `closed` at the heading's far end while it is
    /// folded away, such as a count of what is inside.
    pub fn fold_with(
        &mut self,
        title: &str,
        closed: &str,
        open: &mut bool,
        draw: impl FnOnce(&mut Ui<'_>),
    ) {
        let status = (!*open).then_some(closed);
        if self.0.fold(title, status, open) {
            draw(self);
        }
    }
    /// [`Ui::fold`] that always says `note` at the heading's far end, such as
    /// which of its choices is in use.
    pub fn fold_noted(
        &mut self,
        title: &str,
        note: &str,
        open: &mut bool,
        draw: impl FnOnce(&mut Ui<'_>),
    ) {
        if self.0.fold(title, Some(note), open) {
            draw(self);
        }
    }
    /// A mesh, as far as it is inside `within`, in its own colours or wearing
    /// an image. Give it a name for assistive technology as with
    /// [`Ui::image_at`].
    pub fn mesh(&mut self, within: Rect, mesh: &Mesh, wearing: Option<&Image>) {
        self.0.mesh(within, mesh, wearing);
    }
    /// The heading of a group of settings or figures.
    pub fn section(&mut self, title: &str) {
        self.0.words(Words::Section, title);
    }
    /// [`Ui::section`] for a phrase that may need a second line.
    pub fn section_long(&mut self, title: &str) {
        self.0.words(Words::LongSection, title);
    }
    /// Text in a place of its own, outside the page's flow: wrapped to `rect`,
    /// cut after `lines`, and centred on its height when `middle`.
    pub fn text_at(
        &mut self,
        rect: Rect,
        style: Token,
        s: &str,
        ink: Ink,
        lines: usize,
        middle: bool,
    ) {
        self.0.text_at(rect, style, s, ink, lines, middle);
    }
    /// A game's [`Level`] badge at the left of `rect`. Answers its place, and
    /// the arrow clicked: -1 for the level before, 1 for the one after.
    pub fn level(&mut self, rect: Rect, level: &Level<'_>) -> (Rect, Option<i32>) {
        self.0.level(rect, level)
    }
    /// A small word that stays lit while `on`. Answers whether it changed.
    pub fn switch(&mut self, label: &str, tooltip: &str, on: &mut bool) -> bool {
        let switch = Control::Switch {
            label,
            tooltip,
            on: *on,
        };
        let changed = self.0.press(switch).clicked;
        *on ^= changed;
        changed
    }
    /// A setting on a card as wide as its room: its switch, what it does, and a
    /// note, which is a warning when its flag is set. Answers a click, so the
    /// page can refuse the change.
    pub fn setting(
        &mut self,
        label: &str,
        about: &str,
        note: Option<(&str, bool)>,
        on: bool,
    ) -> bool {
        let setting = Control::Setting {
            label,
            about,
            note,
            on,
        };
        self.0.press(setting).clicked
    }
    /// One line of a settings card: a switch at the end, and an explanation
    /// under the label. Answers a click, so the page can refuse the change.
    pub fn switch_line(&mut self, label: &str, hint: Option<&str>, on: bool) -> bool {
        let line = Control::SwitchLine { label, hint, on };
        self.0.press(line).clicked
    }
    /// One line of a settings card with its options side by side, or in a menu
    /// where they do not fit. Each option says whether it is chosen. Answers
    /// the index of the one clicked.
    pub fn choice_line(
        &mut self,
        id: &str,
        label: &str,
        hint: Option<&str>,
        options: &[(&str, bool)],
    ) -> Option<usize> {
        self.0.choice_line(id, label, hint, options)
    }
    /// A setting with a control of the caller's at its right: a field, a
    /// button, a word.
    pub fn setting_line(
        &mut self,
        label: &str,
        hint: Option<&str>,
        draw: impl FnOnce(&mut Ui<'_>),
    ) {
        self.nest(Nest::Setting { label, hint }, draw);
    }
    /// One of a list where exactly one is chosen, as a line. Answers whether
    /// it was newly chosen.
    pub fn radio_line(&mut self, label: &str, hint: Option<&str>, chosen: bool) -> bool {
        self.0.radio_line(label, hint, chosen)
    }
    /// A setting with a few stops in order, named at the right with their
    /// slider below. Answers the index of a newly chosen one.
    pub fn slider_line(
        &mut self,
        label: &str,
        stops: &[(f64, &str)],
        chosen: usize,
    ) -> Option<usize> {
        self.0.slider_line(label, stops, chosen)
    }
    /// A small switch that says its own name, beside others.
    pub fn toggle_chip(&mut self, label: &str, on: bool) -> bool {
        self.0.toggle_chip(label, on)
    }
    /// A small button that says how grave its action is.
    pub fn action_chip(&mut self, label: &str, kind: ChipKind) -> bool {
        self.action_chip_named(label, label, kind)
    }
    /// [`Ui::action_chip`] whose accessible `name` says more than its label, as
    /// "Export settings" for the "Export" beside them. The label must be part
    /// of the name, so that it can be spoken to press the chip.
    pub fn action_chip_named(&mut self, label: &str, name: &str, kind: ChipKind) -> bool {
        self.0.press(Control::Act { label, name, kind }).clicked
    }
    /// [`Ui::action_chip`] that refuses while there is a reason `why`, and says
    /// it. It can still be reached and pressed, so nobody has to guess.
    pub fn action_chip_unless(&mut self, why: Option<&str>, label: &str, kind: ChipKind) -> bool {
        let Some(why) = why else {
            return self.action_chip(label, kind);
        };
        let look = Look::Act(kind);
        self.0.press(Control::Refusing { look, label, why });
        false
    }
    /// A raised card as wide as its room, under a title. It must not hold
    /// another card.
    pub fn section_card(
        &mut self,
        icon: Option<Icon>,
        title: &str,
        draw: impl FnOnce(&mut Ui<'_>),
    ) {
        self.nest(Nest::Section { icon, title }, draw);
    }
    /// A part on a ground of its own, as wide as its room.
    pub fn framed(&mut self, frame: Frame, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Framed(frame), draw);
    }
    /// A part drawn in another theme than the page's, to show what it looks
    /// like. `theme` is a [`Theme::id`], or one of the draft ids an editor
    /// shows its unsaved work under. The ground is still the page's: draw on a
    /// [`Ui::framed`] one.
    pub fn themed(&mut self, theme: u8, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Themed(theme), draw);
    }
    /// `theme` as a tiny window, for a picker of themes. It is as high as
    /// [`theme_thumbnail::ASPECT`](crate::components::theme_thumbnail::ASPECT)
    /// times its width.
    pub fn theme_thumbnail(&mut self, rect: Rect, theme: Theme) {
        self.0.theme_thumbnail(rect, theme);
    }
    /// A place on a line of `last` + 1 steps. Answers whether it moved.
    pub fn slider(&mut self, label: &str, at: &mut usize, last: usize) -> bool {
        self.0.slider(label, at, last)
    }
    /// A whole number the person can type, or change by dragging; `label` and
    /// `unit` stand beside it. Answers whether it changed.
    pub fn number(
        &mut self,
        label: &str,
        value: &mut i32,
        ends: RangeInclusive<i32>,
        unit: &str,
    ) -> bool {
        self.0
            .number(label, value, (*ends.start(), *ends.end()), unit)
    }
    /// A swatch that opens a colour picker. Answers whether the colour changed.
    pub fn color(&mut self, label: &str, rgb: &mut [u8; 3]) -> bool {
        self.0.color(label, rgb)
    }
    /// [`Ui::color`] for one that may be seen through: the fourth byte is how
    /// little.
    pub fn color_and_opacity(&mut self, label: &str, rgba: &mut [u8; 4]) -> bool {
        self.0.color_and_opacity(label, rgba)
    }
    /// A measured number in a field, dragged or moved with the arrows by
    /// `step`. Answers whether it changed.
    pub fn quantity(
        &mut self,
        label: &str,
        value: &mut f64,
        ends: RangeInclusive<f64>,
        step: f64,
        unit: &str,
    ) -> bool {
        let quantity = Quantity {
            label,
            least: *ends.start(),
            most: *ends.end(),
            step,
            unit,
            wording: None,
            alone: false,
        };
        self.0.quantity(quantity, value)
    }
    /// [`Ui::quantity`] in the page's own words, for a measure that changes its
    /// unit with its size.
    pub fn quantity_as(
        &mut self,
        label: &str,
        value: &mut f64,
        ends: RangeInclusive<f64>,
        step: f64,
        wording: Wording<'_>,
    ) -> bool {
        let quantity = Quantity {
            label,
            least: *ends.start(),
            most: *ends.end(),
            step,
            unit: "",
            wording: Some(wording),
            alone: false,
        };
        self.0.quantity(quantity, value)
    }
    /// [`Ui::quantity_as`] without its label, for a page that has written the
    /// name elsewhere. It is still what a screen reader says.
    pub fn quantity_alone(
        &mut self,
        label: &str,
        value: &mut f64,
        ends: RangeInclusive<f64>,
        step: f64,
        wording: Wording<'_>,
    ) -> bool {
        let quantity = Quantity {
            label,
            least: *ends.start(),
            most: *ends.end(),
            step,
            unit: "",
            wording: Some(wording),
            alone: true,
        };
        self.0.quantity(quantity, value)
    }
    /// A part that everything the person does goes to, such as the screen of
    /// another computer. A press on it takes hold; a press elsewhere, an open
    /// menu or Tab lets go. The page tells the far side to release what it
    /// held when that happens.
    pub fn capture_input(&mut self, rect: Rect, name: &str) -> Captured {
        self.0.capture_input(rect, name)
    }
    /// A page some other engine draws in `rect`, such as a web browser's: it
    /// feels the pointer as it passes, and the keyboard once it was clicked.
    /// Tab still leaves it.
    pub fn embed(&mut self, rect: Rect, name: &str) -> Embedded {
        self.0.embed(rect, name, Hold::default())
    }
    /// A grid of cells the page draws in `rect` and lets a person edit, like a
    /// spreadsheet. It is an [`Ui::embed`] in which Tab goes to the next cell:
    /// the page hears it with the other keys. So give another way out, such as
    /// F6 with [`Context::release_keyboard`]. With `take` it has the keyboard
    /// from now on: ask once, as when a field over the grid is done.
    pub fn cells(&mut self, rect: Rect, name: &str, take: bool) -> Embedded {
        self.0.embed(rect, name, Hold { tab: true, take })
    }
    /// All the pointer did this frame, in order, for a drawing that follows a
    /// fast stroke more finely than frames do. It is not tied to a place: ask
    /// [`Pictures::stroke_target`] whether a press was on the drawing.
    pub fn trail(&self) -> Vec<Trace> {
        self.0.trail()
    }
    /// Shows `cursor` while the pointer is over `rect` and nothing covers it.
    pub fn cursor(&mut self, rect: Rect, cursor: Cursor) {
        self.0.show_cursor(rect, cursor);
    }
    /// What a program printed: fixed-width text, `scale` times its usual size,
    /// that wraps and can be selected. Links are not followed here.
    pub fn output(&mut self, scale: f32, spans: &[Span<'_>]) {
        self.0.output(scale, spans);
    }
    /// A row as wide as its room that is pressed as a whole, except on the
    /// buttons `draw` puts on it. `menu` opens with the secondary button; leave
    /// it empty for none. Paint its ground first, in [`Ui::room`].
    pub fn handle(
        &mut self,
        height: f32,
        name: &str,
        menu: &[Item<'_>],
        draw: impl FnOnce(&mut Ui<'_>),
    ) -> Handled {
        self.0
            .handle(height, name, Said::Button, menu, &mut once(draw))
    }
    /// A menu that drops from the button `draw` puts there, whatever kind it is.
    /// `draw` answers whether it was pressed. `id` tells the page's menus apart.
    /// Answers the id of the row that was chosen. It keeps the keyboard while it
    /// is open: see [`Ui::choice`].
    ///
    /// ```no_run
    /// # use axui::app::hosted::Ui;
    /// use axui::components::menu::{Item, MenuRow};
    /// # fn page(ui: &mut Ui<'_>, only: Option<&str>) {
    /// let items = [
    ///     Item::action("rename", "Rename"),
    ///     MenuRow::new("delete", "Delete").grave().unless(only).into(),
    /// ];
    /// let chosen = ui.menu("scene", &items, |ui| ui.button(90.0, "Actions"));
    /// if chosen.as_deref() == Some("rename") {}
    /// # }
    /// ```
    pub fn menu(
        &mut self,
        id: &str,
        items: &[Item<'_>],
        draw: impl FnOnce(&mut Ui<'_>) -> bool,
    ) -> Option<String> {
        let mut draw = Some(draw);
        self.0.menu(id, items, &mut |parts| {
            draw.take().is_some_and(|draw| draw(&mut Ui(parts)))
        })
    }
    /// What `draw` shows, `width` wide, in a box that drops from the button
    /// `button` draws, once `button` answers that it was pressed. For a choice
    /// that needs a search field or parts of its own; rows alone are a
    /// [`Ui::menu`]. `draw` answers whether to put the box away; a press beside
    /// it, Escape and the button do too. Answers whether it is open.
    pub fn drop_down(
        &mut self,
        id: &str,
        width: f32,
        button: impl FnOnce(&mut Ui<'_>) -> bool,
        draw: impl FnOnce(&mut Ui<'_>) -> bool,
    ) -> bool {
        let (mut button, mut draw) = (Some(button), Some(draw));
        self.0.drop_down(
            id,
            width,
            &mut |parts| button.take().is_some_and(|draw| draw(&mut Ui(parts))),
            &mut |parts| draw.take().is_some_and(|draw| draw(&mut Ui(parts))),
        )
    }
    /// [`Ui::handle`] for one of a choice, such as the song that is playing.
    /// Show that it is `chosen` in the painting; this only says it aloud.
    pub fn handle_choice(
        &mut self,
        height: f32,
        name: &str,
        chosen: bool,
        menu: &[Item<'_>],
        draw: impl FnOnce(&mut Ui<'_>),
    ) -> Handled {
        self.0
            .handle(height, name, Said::Choice(chosen), menu, &mut once(draw))
    }
    /// [`Ui::handle`] for a row or card that is `on` or off as a whole, such as
    /// one of the things to include, with a field or a button of its own on it.
    /// Show whether it is on in the painting; this only says it aloud.
    pub fn handle_toggle(
        &mut self,
        height: f32,
        name: &str,
        on: bool,
        menu: &[Item<'_>],
        draw: impl FnOnce(&mut Ui<'_>),
    ) -> Handled {
        self.0
            .handle(height, name, Said::Toggle(on), menu, &mut once(draw))
    }
    /// A part `height` tall that scrolls and stays at its end while more is
    /// added there, unless the person has scrolled up.
    pub fn log(&mut self, id: &str, height: f32, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Log { id, height }, draw);
    }
    /// The room left, as a window over content that may be wider and taller.
    /// `draw` claims the content's size; what is in view of it is
    /// [`Ui::visible`].
    pub fn pan(&mut self, id: &str, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Pan(id), draw);
    }
    /// The part of the page that can be seen here, inside any scrolling.
    pub fn visible(&self) -> Rect {
        self.0.visible()
    }
    /// The width and height one line takes in a style, `scale` times its usual
    /// size, for a page that lays its text out before drawing it.
    pub fn measure(&mut self, style: Style, scale: f32, text: &str) -> (f32, f32) {
        let mut size = (0.0, 0.0);
        let anywhere = Rect {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        };
        self.paint(anywhere, &mut |canvas| {
            size = canvas.measure_scaled(style, scale, text);
        });
        size
    }
    /// A paragraph in any script, as wide as its room.
    pub fn passage(&mut self, passage: &Passage<'_>) {
        self.0.passage(passage);
    }
    /// [`Ui::passage`] inside `rect`, in the middle of its height and outside
    /// the page's flow: the words on a painted button or in a cell. It is not
    /// read aloud, so the button's name must say it. Answers whether it was cut.
    pub fn passage_at(&mut self, rect: Rect, passage: &Passage<'_>) -> bool {
        self.0.passage_at(rect, passage)
    }
    /// Reads `name` aloud for what is already drawn in `rect`, as one label: a
    /// row of a word and its value, which would be read apart.
    pub fn spoken(&mut self, rect: Rect, name: &str) {
        self.0.read_out(&Reading {
            rect,
            name,
            measured: None,
        });
    }
    /// Shows `tip` while the pointer rests on `rect`, over something drawn. A
    /// click goes to what is under it. Around a part that lays itself out, use
    /// [`Ui::tip`].
    pub fn tip_at(&mut self, rect: Rect, tip: &str) {
        self.0.tip_at(rect, tip);
    }
    /// [`Ui::tip_at`] that shows a picture under its `title`, fitted in a square
    /// of `side`: a larger look at a thumbnail.
    pub fn tip_picture(&mut self, rect: Rect, title: &str, image: &Image, side: f32) {
        self.0.tip_picture(rect, title, image, side);
    }
    /// Says that what is drawn in `rect` is a meter, such as a dial, at `value`
    /// from 0 to `full`. `about` is its description and the tip over it.
    pub fn meter(&mut self, rect: Rect, name: &str, value: f64, full: f64, about: &str) {
        self.0.read_out(&Reading {
            rect,
            name,
            measured: Some((value, full, about)),
        });
    }
    /// How high `text` is when it wraps to `width`, for a page that sizes a
    /// card before it draws on it with [`Ui::text_at`].
    pub fn text_height(&self, style: Token, text: &str, width: f32) -> f32 {
        self.0.text_height(style, text, width)
    }
    /// The width and height one line of plain text takes at a size in points,
    /// as [`Canvas::text`] draws it.
    pub fn text_size(&self, points: f32, text: &str) -> (f32, f32) {
        self.0.text_size(points, text)
    }
    /// A number between two ends, moved by `step` and shown beside the track
    /// as `shown` puts it. It takes the width there is. Answers whether it
    /// changed.
    pub fn amount(
        &mut self,
        label: &str,
        value: &mut i32,
        ends: RangeInclusive<i32>,
        step: i32,
        shown: impl Fn(i32) -> String,
    ) -> bool {
        let amount = Amount {
            label,
            least: *ends.start(),
            most: *ends.end(),
            step: step.max(1),
            shown: &shown,
        };
        self.0.amount(amount, value)
    }
    /// [`Ui::amount`] for something that should hear of a change once, such as
    /// a device: the slider moves under the hand, and the new number is
    /// answered when it is let go or the keyboard goes elsewhere.
    pub fn amount_once(
        &mut self,
        label: &str,
        value: i32,
        ends: RangeInclusive<i32>,
        step: i32,
        shown: impl Fn(i32) -> String,
    ) -> Option<i32> {
        let slid = self.amount_live(label, value, ends, step, shown)?;
        (slid.settled && slid.value != value).then_some(slid.value)
    }
    /// [`Ui::amount`] that also says when the person is done, for a volume that
    /// is heard while it moves and saved once: every change is answered, and the
    /// last number once more, settled.
    pub fn amount_live(
        &mut self,
        label: &str,
        value: i32,
        ends: RangeInclusive<i32>,
        step: i32,
        shown: impl Fn(i32) -> String,
    ) -> Option<Slid> {
        let amount = Amount {
            label,
            least: *ends.start(),
            most: *ends.end(),
            step: step.max(1),
            shown: &shown,
        };
        self.0.amount_slid(amount, value)
    }
    /// A place between 0 and `most` on a continuous line, such as the time in
    /// a film, shown beside the track as `shown` puts it. An arrow key moves
    /// it a hundredth of the way. Answers whether it moved.
    pub fn position(
        &mut self,
        label: &str,
        value: &mut f64,
        most: f64,
        shown: impl Fn(f64) -> String,
    ) -> bool {
        self.0.position(label, value, most, &shown)
    }
    /// A slider that rests only at `stops`, each a value and the word under
    /// it. It takes the width there is. Answers the index of a newly chosen
    /// one.
    pub fn stops(&mut self, label: &str, stops: &[(f64, &str)], chosen: usize) -> Option<usize> {
        self.0.stops(label, stops, chosen)
    }
    /// A text field that shows `hint` while empty. `label` is its accessible
    /// name; nothing draws it.
    pub fn entry(
        &mut self,
        width: f32,
        text: &mut String,
        label: &str,
        hint: &str,
    ) -> FieldResponse {
        self.enter(Entry::new(label, width).hint(hint), text)
    }
    /// A plain text filling the room, in letters of one width, where Tab types
    /// a tab. Answers whether it was changed.
    pub fn document(&mut self, shown: Document<'_>, text: &mut String, caret: &mut Caret) -> bool {
        self.0.document(shown, text, caret, None)
    }
    /// [`Ui::document`] in colours, for source code.
    pub fn code(
        &mut self,
        shown: Document<'_>,
        text: &mut String,
        caret: &mut Caret,
        colours: Colours<'_>,
    ) -> bool {
        self.0.document(shown, text, caret, Some(colours))
    }
    /// Lets the wheel with Ctrl (Command on a Mac) set the size of the letters
    /// drawn in this room. Call it ahead of the text.
    pub fn wheel_sizes(&mut self, points: &mut f32) {
        self.0.wheel_sizes(points);
    }
    /// [`Ui::entry`] with everything a text field can be.
    pub fn enter(&mut self, entry: Entry<'_>, text: &mut String) -> FieldResponse {
        self.0.field(Field::Plain(entry), text)
    }
    /// A search for the page's content, first in an action bar. `focus` gives
    /// it the keyboard.
    pub fn search(&mut self, text: &mut String, label: &str, focus: bool) -> FieldResponse {
        let find = Find {
            focus,
            ..Find::new(label)
        };
        let search = Field::Search {
            find,
            width: None,
            large: false,
        };
        self.0.field(search, text)
    }
    /// [`Ui::search`] of the page's own width and words, such as one with what
    /// it found in a [`Context::floating`] part under it.
    pub fn find(&mut self, width: f32, find: Find<'_>, text: &mut String) -> FieldResponse {
        let search = Field::Search {
            find,
            width: Some(width),
            large: false,
        };
        self.0.field(search, text)
    }
    /// [`Ui::find`], taller and with larger words, for a page that is mostly
    /// its search, such as a home screen. In a bar, use [`Ui::search`].
    pub fn find_large(&mut self, width: f32, find: Find<'_>, text: &mut String) -> FieldResponse {
        let search = Field::Search {
            find,
            width: Some(width),
            large: true,
        };
        self.0.field(search, text)
    }
    /// A choice from a list too long for [`Ui::segments`]. `missing` stands in
    /// while none is chosen. Answers the index of a newly chosen one.
    ///
    /// The open list keeps the keyboard, as a [`Ui::menu`] and a
    /// [`Ui::drop_down`] do: Tab goes round what is in it, and Escape puts it
    /// away and nothing else, such as a sheet under it. Then, and once one is
    /// chosen, what had the keyboard before gets it back.
    pub fn choice(
        &mut self,
        label: &str,
        options: &[&str],
        chosen: Option<usize>,
        missing: &str,
    ) -> Option<usize> {
        self.choose(Choice::new(label, options, chosen).missing(missing))
    }
    /// [`Ui::choice`] that can say what each option does, or why it refuses.
    pub fn choose(&mut self, choice: Choice<'_>) -> Option<usize> {
        self.0.choice(&choice)
    }
    /// One of a row of views, of which one is in effect.
    pub fn tab(&mut self, label: &str, selected: bool) -> bool {
        self.0.press(Control::Tab { label, selected }).clicked
    }
    /// Words that open an address, as [`Context::open_url`] does.
    pub fn link(&mut self, label: &str, url: &str) {
        self.0.press(Control::Link { label, url });
    }
    /// An icon button over a picture, its top left corner at `at`.
    pub fn button_over(&mut self, at: Point, icon: Icon, label: &str, tooltip: &str) -> bool {
        let over = Control::Over {
            at,
            icon,
            label,
            tooltip,
        };
        self.0.press(over).clicked
    }
    /// The page's main action.
    pub fn primary(&mut self, width: f32, label: &str) -> bool {
        let button = Control::Button {
            width,
            label,
            primary: true,
        };
        self.0.press(button).clicked
    }
    /// [`Ui::primary`] that refuses while there is a reason `why`, and says it.
    /// It can still be reached and pressed, so nobody has to guess.
    pub fn primary_unless(&mut self, why: Option<&str>, width: f32, label: &str) -> bool {
        let Some(why) = why else {
            return self.primary(width, label);
        };
        let look = Look::Primary(width);
        self.0.press(Control::Refusing { look, label, why });
        false
    }
    fn icon(&mut self, icon: Icon, label: &str, tooltip: &str, on: Option<bool>) -> bool {
        let control = Control::Icon {
            icon,
            label,
            tooltip,
            on,
        };
        self.0.press(control).clicked
    }
    /// A toolbar button without words; `label` is its accessible name.
    pub fn icon_button(&mut self, icon: Icon, label: &str, tooltip: &str) -> bool {
        self.icon(icon, label, tooltip, None)
    }
    /// [`Ui::icon_button`] that stays pressed while `on`.
    pub fn icon_toggle(&mut self, icon: Icon, label: &str, tooltip: &str, on: bool) -> bool {
        self.icon(icon, label, tooltip, Some(on))
    }
    /// [`Ui::icon_button`] that says what its action does: one that removes
    /// something, or the one that matters most.
    pub fn icon_action(
        &mut self,
        icon: Icon,
        label: &str,
        tooltip: &str,
        kind: ToolbarActionKind,
    ) -> bool {
        let action = Control::IconAct {
            icon,
            label,
            tooltip,
            kind,
        };
        self.0.press(action).clicked
    }
    /// The rule between two groups of toolbar buttons.
    pub fn group_rule(&mut self) {
        self.0.group_rule();
    }
    /// A choice among a few, each with whether it is in effect. Answers the
    /// index of a clicked one.
    pub fn segments(&mut self, options: &[(&str, bool)]) -> Option<usize> {
        self.0.segments(options)
    }
    /// One line of a list of places or things.
    pub fn list_item(&mut self, label: &str, selected: bool) -> bool {
        self.list_row(label, selected).clicked
    }
    /// [`Ui::list_item`] that also says when it is pointed at, for a page that
    /// previews what the row would do.
    pub fn list_row(&mut self, label: &str, selected: bool) -> Row {
        let row = Control::ListRow {
            icon: None,
            label,
            note: "",
            selected,
        };
        self.0.press(row)
    }
    /// [`Ui::list_row`] with a picture of what kind of thing it is.
    pub fn list_row_with(&mut self, icon: Icon, label: &str, selected: bool) -> Row {
        self.0.press(Control::ListRow {
            icon: Some(icon),
            label,
            note: "",
            selected,
        })
    }
    /// One of the page's main places, in a [`Context::nav_panel`].
    pub fn nav_item(&mut self, icon: Icon, label: &str, selected: bool) -> bool {
        let place = Control::Place {
            icon,
            label,
            selected,
            folded: false,
        };
        self.0.press(place).clicked
    }
    /// [`Ui::nav_item`] on a [`Context::strip`] the person can make narrow.
    /// `folded` shows only its icon, and the label as its tooltip. It also
    /// says when it is pointed at, for a page that gets a place ready before
    /// it is gone to.
    pub fn nav_row(&mut self, icon: Icon, label: &str, selected: bool, folded: bool) -> Row {
        self.0.press(Control::Place {
            icon,
            label,
            selected,
            folded,
        })
    }
    /// [`Ui::list_item`] with a picture of what kind of thing it is.
    pub fn list_item_with(&mut self, icon: Icon, label: &str, selected: bool) -> bool {
        self.list_item_noted(icon, label, "", selected)
    }
    /// [`Ui::list_item_with`] with a short quiet note at its far end, such as a
    /// count.
    pub fn list_item_noted(&mut self, icon: Icon, label: &str, note: &str, selected: bool) -> bool {
        let row = Control::ListRow {
            icon: Some(icon),
            label,
            note,
            selected,
        };
        self.0.press(row).clicked
    }
    pub fn stats(&mut self, stats: &[Stat<'_>]) {
        self.0.stats(stats);
    }
    /// Draws a [`Table`]; see [`Table::show`] for `key` and `cell`.
    pub fn table(
        &mut self,
        table: Table<'_>,
        rows: usize,
        mut key: impl FnMut(usize, usize) -> SortValue,
        mut cell: impl FnMut(&mut Ui<'_>, usize, usize),
    ) -> TableResponse {
        self.0.table(table, rows, &mut key, &mut |parts, row, col| {
            cell(&mut Ui(parts), row, col);
        })
    }
}

/// Drawings in the flow of a page.
impl Ui<'_> {
    fn draw(
        &mut self,
        size: (f32, f32),
        name: Option<&str>,
        paint: impl FnOnce(&mut dyn Canvas, Rect),
    ) {
        let mut paint = Some(paint);
        self.0.drawing(size, name, &mut |canvas, room| {
            if let Some(paint) = paint.take() {
                paint(canvas, room);
            }
        });
    }
    /// Takes a part of the flow for a [`Pictures`] call, and says where.
    pub fn claim(&mut self, width: f32, height: f32) -> Rect {
        self.0.claim(width, height)
    }
    /// A [`Pictures::picture`] of a set size, in the flow of the page. Like
    /// [`Ui::drawing`], it may reach 2 points past its room.
    pub fn figure(
        &mut self,
        width: f32,
        height: f32,
        name: &str,
        paint: impl FnOnce(&mut dyn Canvas, Rect),
    ) {
        self.draw((width, height), Some(name), paint);
    }
    /// A bar filled to `share`, from 0 to 1, with `reading` in it.
    pub fn progress(&mut self, width: f32, share: f32, reading: &str) {
        self.figure(width, 18., reading, |canvas, room| {
            let radius = room.height / 2.;
            canvas.fill(room, radius, Ink::PANEL);
            let share = share.clamp(0., 1.);
            if share > 0. {
                let filled = Rect {
                    // Never narrower than its own round ends.
                    width: (room.width * share).max(room.height),
                    ..room
                };
                canvas.fill(filled, radius, Ink::ACCENT_SOFT);
            }
            let at = Point::new(room.x + 8., room.center().y);
            let anchor = (Side::Start, Side::Middle);
            canvas.write(at, anchor, Style::Body, 1., reading, Ink::STRONG);
        });
    }
    /// A decorative drawing of a set size. It has no accessible name, so the
    /// words beside it must say what it shows.
    pub fn drawing(&mut self, width: f32, height: f32, paint: impl FnOnce(&mut dyn Canvas, Rect)) {
        self.draw((width, height), None, paint);
    }
    /// A raised card of a set size that says something and is not pressed.
    /// `name` is read out for all of it.
    pub fn fact_card(
        &mut self,
        width: f32,
        height: f32,
        name: &str,
        paint: impl FnOnce(&mut dyn Canvas, Rect),
    ) {
        let radius = Radius::Surface.pt();
        self.draw((width, height), Some(name), |canvas, room| {
            canvas.fill(room, radius, Ink::PANEL);
            canvas.outline(room, radius, 1.0, Ink::EDGE);
            paint(canvas, room);
        });
    }
    /// A chart as wide as its room: bands on top of one another when
    /// `stacked`, otherwise one line for each series.
    pub fn chart(&mut self, height: f32, stacked: bool, chart: &ChartSpec<'_>) -> Charted {
        self.0.chart(height, stacked, chart)
    }
    /// A button that is a drawing, such as a list's own kind of row. `paint`
    /// gets its room and whether it is pointed at. The host adds the focus ring.
    pub fn painted(
        &mut self,
        width: f32,
        height: f32,
        name: &str,
        paint: impl FnOnce(&mut dyn Canvas, Rect, Row),
    ) -> bool {
        self.paint_button(Spot::Next(width, height), name, paint)
    }
    /// [`Ui::painted`] that refuses while there is a reason `why`, as
    /// [`Ui::action_chip_unless`] does.
    pub fn painted_unless(
        &mut self,
        why: Option<&str>,
        width: f32,
        height: f32,
        name: &str,
        paint: impl FnOnce(&mut dyn Canvas, Rect, Row),
    ) -> bool {
        let Some(why) = why else {
            return self.painted(width, height, name, paint);
        };
        self.paint_button(Spot::Refusing { width, height, why }, name, paint);
        false
    }
    /// A slider the page paints: a line of `of` equal cells, such as a film's
    /// frames, that is `at` one of them, counted from 0. It takes the width
    /// there is. A click or a drag picks the cell under the pointer, an arrow
    /// key the next one, Home and End the outermost. `shown` puts a cell in
    /// words, for the tip over it and for who hears where it is. `paint` gets
    /// its room and the cell it is at now. The host adds the focus ring.
    /// Answers a newly chosen cell. Without cells it is only painted.
    pub fn seek_bar(
        &mut self,
        height: f32,
        name: &str,
        (at, of): (usize, usize),
        shown: impl Fn(usize) -> String,
        paint: impl FnOnce(&mut dyn Canvas, Rect, usize),
    ) -> Option<usize> {
        let seek = Seek {
            height,
            name,
            at: at.min(of.saturating_sub(1)),
            of,
            shown: &shown,
        };
        let mut paint = Some(paint);
        self.0.seek_bar(&seek, &mut |canvas, rect, at| {
            if let Some(paint) = paint.take() {
                paint(canvas, rect, at);
            }
        })
    }
    /// [`Ui::painted`] on a raised card that lifts when it is pointed at.
    pub fn painted_card(
        &mut self,
        width: f32,
        height: f32,
        name: &str,
        paint: impl FnOnce(&mut dyn Canvas, Rect, Row),
    ) -> bool {
        self.paint_button(Spot::Card(width, height), name, paint)
    }
    /// [`Ui::painted`] over something already drawn, such as a card or a map.
    /// It is pressed instead of what it covers, and takes no room in the flow.
    pub fn painted_over(
        &mut self,
        rect: Rect,
        name: &str,
        tooltip: &str,
        paint: impl FnOnce(&mut dyn Canvas, Rect, Row),
    ) -> bool {
        self.paint_button(Spot::Over { rect, tooltip }, name, paint)
    }
    /// [`Ui::painted_over`] with a small picture on it, or a letter until there
    /// is one, such as a file in a strip of them.
    pub fn thumbnail(
        &mut self,
        rect: Rect,
        name: &str,
        image: Option<&Image>,
        initial: char,
    ) -> bool {
        self.0.thumbnail(rect, name, image, initial)
    }
    /// [`Ui::painted`] for one of a choice, such as a colour among swatches.
    /// Show that it is `chosen` in the painting; this only says it aloud.
    pub fn painted_choice(
        &mut self,
        width: f32,
        height: f32,
        name: &str,
        chosen: bool,
        paint: impl FnOnce(&mut dyn Canvas, Rect, Row),
    ) -> Row {
        self.paint_row(Said::Choice(chosen), Spot::Next(width, height), name, paint)
    }
    /// [`Ui::painted`] for something that is `on` or off by itself. Show that in
    /// the painting; this only says it aloud. Answers a click.
    pub fn painted_toggle(
        &mut self,
        width: f32,
        height: f32,
        name: &str,
        on: bool,
        paint: impl FnOnce(&mut dyn Canvas, Rect, Row),
    ) -> bool {
        self.paint_row(Said::Toggle(on), Spot::Next(width, height), name, paint)
            .clicked
    }
    /// [`Ui::painted_toggle`] that refuses while there is a reason `why`, as
    /// [`Ui::action_chip_unless`] does.
    pub fn painted_toggle_unless(
        &mut self,
        why: Option<&str>,
        width: f32,
        height: f32,
        name: &str,
        on: bool,
        paint: impl FnOnce(&mut dyn Canvas, Rect, Row),
    ) -> bool {
        let Some(why) = why else {
            return self.painted_toggle(width, height, name, on, paint);
        };
        let spot = Spot::Refusing { width, height, why };
        self.paint_row(Said::Toggle(on), spot, name, paint);
        false
    }
    fn paint_button(
        &mut self,
        spot: Spot<'_>,
        name: &str,
        paint: impl FnOnce(&mut dyn Canvas, Rect, Row),
    ) -> bool {
        self.paint_row(Said::Button, spot, name, paint).clicked
    }
    fn paint_row(
        &mut self,
        said: Said,
        spot: Spot<'_>,
        name: &str,
        paint: impl FnOnce(&mut dyn Canvas, Rect, Row),
    ) -> Row {
        let mut paint = Some(paint);
        let mut once = |canvas: &mut dyn Canvas, room: Rect, row: Row| {
            if let Some(paint) = paint.take() {
                paint(canvas, room, row);
            }
        };
        self.0.painted(spot, name, said, &mut once)
    }
    /// A selectable card with a picture over its title and explanation.
    /// `paint` gets the picture's room and the ink that shows selection.
    pub fn picture_card(
        &mut self,
        size: (f32, f32),
        title: &str,
        about: &str,
        selected: bool,
        paint: impl FnOnce(&mut dyn Canvas, Rect, Ink),
    ) -> bool {
        let ink = if selected { Ink::ACCENT } else { Ink::FAINT };
        let mut paint = Some(paint);
        self.0
            .picture_card(size, title, about, selected, &mut |canvas, room| {
                if let Some(paint) = paint.take() {
                    paint(canvas, room, ink);
                }
            })
    }
}
