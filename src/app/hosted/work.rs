//! A picture that is worked on, such as a drawing or a photograph being marked.
use super::{Button, Ui};
use crate::components::menu::Item;
use crate::surface::{Point, Rect};

/// What the pointer does over a [`Ui::work_target`] this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Work {
    pub hover: Option<Point>,
    /// A button went down on it, here. It may yet become a pull, or a finger
    /// that stays put: what a click does belongs to `clicked`.
    pub pressed: Option<(Button, Point)>,
    /// The button that went down on it and is still down, and where it is now,
    /// even once it has left. A finger that stayed put holds nothing any more.
    pub held: Option<(Button, Point)>,
    /// A button came up again without a [`Pull`], and where it had gone down:
    /// a hand moves a little as it clicks, and means the first place.
    ///
    /// A finger that stays put a while is the secondary button: it clicks while
    /// it is still down, and does nothing more when it is taken away.
    pub clicked: Option<(Button, Point)>,
    /// The click was the second of two in quick succession. The first was also
    /// a click of its own.
    pub double_clicked: bool,
    pub pull: Option<Pull>,
    /// How far the wheel turned over it, in points: down is negative. What it
    /// stands on does not scroll then, as over a
    /// [`Pictures::grab_target`](crate::surface::Pictures::grab_target).
    pub wheel: f32,
    /// The factor a pinch, or the wheel with Ctrl, asks to zoom by; 1 is none.
    /// The wheel is then 0.
    pub zoom: f32,
}
impl Default for Work {
    fn default() -> Self {
        Self {
            hover: None,
            pressed: None,
            held: None,
            clicked: None,
            double_clicked: false,
            pull: None,
            wheel: 0.0,
            zoom: 1.0,
        }
    }
}

/// A drag that began on a [`Ui::work_target`], even once it has left it. The
/// first button to go down keeps it.
///
/// It may stop coming without having been `let_go`, as when the window loses the
/// keyboard, so finish what it did when there is none either.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pull {
    pub button: Button,
    /// Where the button went down.
    pub from: Point,
    pub at: Point,
    /// How far it moved since the last frame, across and then down. The first
    /// frame has all the way from where the button went down.
    pub moved: (f32, f32),
    /// This is its first frame.
    pub began: bool,
    /// The button came up: this is its last frame.
    pub let_go: bool,
}

/// What [`Ui::menu_at`] answers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Opened {
    /// It is open. The page may want to keep still what the rows are about.
    pub open: bool,
    /// The id of the row that was chosen.
    pub chosen: Option<String>,
}

impl Ui<'_> {
    /// A [`Pictures::target`] for a picture that is worked on: every button
    /// tells where it went down, and what it drags. Like that one, it claims
    /// its place and name and draws nothing. For the keys held meanwhile ask
    /// [`Context::held`], and [`Ui::trail`] for a stroke finer than frames.
    ///
    /// [`Pictures::target`]: crate::surface::Pictures::target
    /// [`Context::held`]: super::Context::held
    pub fn work_target(&mut self, rect: Rect, name: &str) -> Work {
        self.0.work_target(rect, name)
    }
    /// A menu that opens at a point of the page, such as where the secondary
    /// button clicked on a [`Ui::work_target`]. Say `at` once, to open it there;
    /// it stays until a row is chosen, or a press beside it or Escape puts it
    /// away. Pass the rows on every frame. `id` tells the page's menus apart.
    pub fn menu_at(&mut self, id: &str, at: Option<Point>, items: &[Item<'_>]) -> Opened {
        self.0.menu_at(id, at, items)
    }
}
