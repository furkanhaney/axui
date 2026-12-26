//! Runs an app on a machine that has one screen and no windows, such as MosaicOS.
//! The [`Machine`] says what the person did and shows the picture; all else is here,
//! and std has to give files and a clock.
//!
//! This is an experiment and may change.
use super::core::Core;
pub use super::core::Guard;
use super::guests::{self, Starting, Stored};
pub use super::input::{Event, Mods, Press};
use super::list::{changed, draw, Item};
use super::raster::{Area, Pixels};
use super::saved::{self, Kept};
use super::shell::Shell;
use super::text::Text;
use crate::app::hosted::{App, Host, Shelf, Waker};
use crate::app::runtime::{AppSpec, Harness};
use crate::design::{palette, theme::Theme};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub trait Machine {
    /// The screen in pixels, and how many of them one point has.
    fn screen(&self) -> (usize, usize, f32);
    /// What the person did since the last call. It waits for something, at most this
    /// long if a time is given.
    fn wait(&mut self, most: Option<Duration>) -> Vec<Event>;
    /// Shows `pixels`, a whole screen of `0x00RRGGBB`. Only the parts in
    /// `changed`, each by its left, top, right and bottom, are new.
    fn show(&mut self, pixels: &[u32], changed: &[[usize; 4]]);
    /// What another thread calls when it has something to show: it ends a
    /// [`Machine::wait`]. Without it that shows at the next event.
    fn waker(&self) -> Arc<dyn Fn() + Send + Sync> {
        Arc::new(|| {})
    }
    /// Runs something of an app, and answers what it said if it panicked. With it, a
    /// [`Guest`](crate::app::hosted::Guest) that panics ends alone: its page says so,
    /// and the others keep their work. Without it the program ends.
    fn guard(&self) -> Option<Guard> {
        None
    }
}

/// The least time between two frames nothing but the page asked for.
const FRAME: Duration = Duration::from_millis(16);

/// Runs the app until it closes its window.
pub fn run<A: App + 'static>(
    spec: AppSpec,
    machine: &mut dyn Machine,
    build: impl FnOnce(&Host<'_>, Harness) -> A,
) {
    if let Some(palettes) = spec.host_palettes {
        palette::install_host_palettes(palettes);
    }
    palette::set_current_theme(Theme::default().id());
    let core = Rc::new(Core::new(Text::new(), Waker(machine.waker())));
    core.with(|s| {
        (s.front, s.maximized, s.only_screen) = (true, true, true);
        s.guard = machine.guard();
        for face in spec.fonts {
            s.text.add_face(face.family, face.bytes.to_vec());
        }
    });
    let mut kept = Kept::open(saved::path(spec.app_id));
    let harness = Harness::default();
    let shelf = Shelf::of(&spec, &harness, core.waker.clone());
    let start = Starting {
        core: &core,
        values: &Stored(&kept.values),
    };
    let mut app = build(&Host(&start, shelf.clone()), harness);
    let fleet = crate::design::theme::open_fleet_store();
    let mut shell = Shell::new(spec, fleet, true);
    shell.shelf = Some(shelf.clone());

    let (width, height, scale) = machine.screen();
    let mut pixels = Pixels::new(width, height);
    let mut items: Vec<Item> = Vec::new();
    let mut first = true;
    let opened = Instant::now();
    loop {
        let size = (width as f32, height as f32);
        let now = opened.elapsed().as_secs_f64();
        let output = core.settled(size, scale, now, |core| shell.frame(core, &mut app));
        let next = core.with(|s| std::mem::take(&mut s.items));
        let whole = pixels.area();
        let areas = match std::mem::take(&mut first) {
            true => vec![whole],
            false => changed(&items, &next),
        };
        let seen = areas.into_iter().map(|area| area.and(whole));
        let areas: Vec<Area> = seen.filter(|area| !area.is_empty()).collect();
        draw(&next, &mut pixels, &areas);
        items = next;
        let edges = |area: &Area| {
            let Area {
                left,
                top,
                right,
                bottom,
            } = *area;
            [left, top, right, bottom].map(|edge| edge as usize)
        };
        if !areas.is_empty() {
            let changed: Vec<[usize; 4]> = areas.iter().map(edges).collect();
            machine.show(&pixels.data, &changed);
        }
        let mut values = kept.values.clone();
        guests::save(&mut app, &mut values);
        if values != kept.values {
            if let Err(why) = kept.save(values) {
                eprintln!("{}: could not save: {why}", spec.name);
            }
        }
        if output.close && output.agreed == Some(true) {
            app.on_exit();
            shelf.finish();
            return;
        }
        let waiting = core.with(|s| s.waiting()) || output.unsettled;
        let most = match output.again {
            _ if waiting => Some(Duration::ZERO),
            again => again.map(|delay| delay.max(FRAME)),
        };
        let events = machine.wait(most);
        core.with(|s| {
            for event in events {
                if let Event::Key(press) = event {
                    s.mods = press.mods;
                }
                s.push(event);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::hosted::{Context, Key};
    use crate::surface::Point;

    #[derive(Default)]
    struct Fake {
        /// What happens at each wait, the last first.
        script: Vec<Vec<Event>>,
        shown: Vec<[usize; 4]>,
    }
    impl Machine for Fake {
        fn screen(&self) -> (usize, usize, f32) {
            (640, 400, 1.0)
        }
        fn wait(&mut self, _: Option<Duration>) -> Vec<Event> {
            self.script.pop().unwrap_or_else(|| {
                let mods = Mods {
                    command: true,
                    ..Mods::default()
                };
                vec![Event::Key(Press {
                    key: Key::Q,
                    mods,
                    repeat: false,
                })]
            })
        }
        fn show(&mut self, pixels: &[u32], changed: &[[usize; 4]]) {
            assert_eq!(pixels.len(), 640 * 400);
            self.shown.extend(changed);
        }
    }

    struct Notes(String, Rc<std::cell::RefCell<String>>);
    impl App for Notes {
        fn frame(&mut self, ctx: &Context<'_>) {
            ctx.body(false, |ui| {
                ui.field("Note", &mut self.0, 100);
            });
            self.1.borrow_mut().clone_from(&self.0);
        }
    }

    #[test]
    fn it_shows_the_page_hears_the_keys_and_ends_when_asked() {
        let folders = crate::testing::Folders::new();
        let words = Rc::default();
        let click = |down| Event::Button(crate::app::hosted::Button::Primary, down);
        let mut machine = Fake {
            script: vec![
                vec![Event::Text('h'), Event::Text('i')],
                vec![click(false)],
                vec![click(true)],
                vec![Event::Moved(Point::new(200.0, 75.0))],
            ],
            ..Fake::default()
        };
        let spec = AppSpec {
            app_id: "test.bare",
            ..AppSpec::default()
        };
        run(spec, &mut machine, |_, _| {
            Notes(String::new(), Rc::clone(&words))
        });
        drop(folders);
        assert_eq!(*words.borrow(), "hi");
        assert_eq!(machine.shown[0], [0, 0, 640, 400]);
        let part = |[l, t, r, b]: [usize; 4]| (r - l) * (b - t) < 640 * 200;
        assert!(machine.shown[1..].iter().any(|&area| part(area)));
    }

    #[test]
    fn the_bar_has_a_button_to_close_and_no_others() {
        let _folders = crate::testing::Folders::new();
        let click = |down| Event::Button(crate::app::hosted::Button::Primary, down);
        let pressed = |back: f32| {
            let mut machine = Fake {
                script: vec![
                    vec![Event::Text('!')],
                    vec![click(false)],
                    vec![click(true)],
                    vec![Event::Moved(Point::new(640.0 - back, 20.0))],
                ],
                ..Fake::default()
            };
            let spec = AppSpec {
                app_id: "test.bare.buttons",
                ..AppSpec::default()
            };
            run(spec, &mut machine, |_, _| {
                Notes(String::new(), Rc::default())
            });
            // What was still to happen when it ended.
            machine.script.len()
        };
        assert_eq!(pressed(19.0), 1);
        assert_eq!(pressed(19.0 + 36.0), 0);
    }
}
