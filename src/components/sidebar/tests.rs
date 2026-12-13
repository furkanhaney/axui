use super::*;
use crate::components::pane::{change_mode, current, store, PaneLayout};
use crate::design::icons::Icon;
use egui::{Pos2, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    One,
    Two,
    Three,
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "axui-sidebar-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("sidebar.toml")
}

/// Runs frames of one or more sidebars over a central panel, as an app would.
struct Rig {
    ctx: egui::Context,
    time: f64,
}

impl Rig {
    fn new() -> Self {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        Self { ctx, time: 0.0 }
    }

    fn frame(
        &mut self,
        events: Vec<egui::Event>,
        mut draw: impl FnMut(&egui::Context),
    ) -> egui::FullOutput {
        self.time += 0.05;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        self.ctx.run(input, |ctx| {
            draw(ctx);
            egui::CentralPanel::default().show(ctx, |_| {});
        })
    }

    /// Let eases finish.
    fn settle(&mut self, mut draw: impl FnMut(&egui::Context)) {
        for _ in 0..8 {
            self.frame(vec![], &mut draw);
        }
    }
}

fn three(rows: &mut SidebarRows<'_, Page>) -> Vec<Rect> {
    [
        (Page::One, "One", Icon::House),
        (Page::Two, "Two", Icon::Tag),
        (Page::Three, "Three", Icon::Gauge),
    ]
    .into_iter()
    .filter_map(|(page, label, icon)| rows.item(page, label, icon).map(|r| r.rect))
    .collect()
}

fn press(pos: Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn key(key: Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

// ---- drawn ----

#[test]
fn the_first_row_meets_the_top_edge_and_rows_fill_the_width() {
    let path = scratch("flush");
    let mut rig = Rig::new();
    let mut rects = Vec::new();
    rig.settle(|ctx| {
        Sidebar::new("app")
            .file(&path)
            .show(ctx, Page::One, |rows| {
                rects = three(rows);
            });
    });
    assert_eq!(rects.len(), 3);
    assert_eq!(rects[0].top(), 0.0, "no gap above the first row");
    assert_eq!(rects[1].top(), rects[0].bottom(), "rows are one sequence");
    assert_eq!(rects[0].width(), DEFAULT_WIDTH);
}

#[test]
fn the_width_is_shared_and_the_mode_belongs_to_each_app() {
    let path = scratch("shared");
    let mut layout = PaneLayout::new(&SIDEBAR);
    layout.width = 280.0;
    layout.set_mode("compact", SidebarMode::Icons);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, layout.to_text()).unwrap();

    let mut rig = Rig::new();
    let mut wide = Vec::new();
    rig.settle(|ctx| {
        Sidebar::new("roomy")
            .file(&path)
            .show(ctx, Page::One, |rows| {
                wide = three(rows);
            });
    });
    let mut rig = Rig::new();
    let mut narrow = Vec::new();
    rig.settle(|ctx| {
        Sidebar::new("compact")
            .file(&path)
            .show(ctx, Page::One, |rows| {
                narrow = three(rows);
            });
    });
    assert_eq!(
        wide[0].width(),
        280.0,
        "an app with no mode uses the shared width"
    );
    assert_eq!(narrow[0].width(), ICONS_WIDTH, "an app's own mode wins");
}

#[test]
fn dragging_the_edge_left_snaps_to_icons_and_saves_only_that_apps_mode() {
    let path = scratch("drag");
    let mut rig = Rig::new();
    let mut draw = |ctx: &egui::Context| {
        Sidebar::new("drags")
            .file(&path)
            .show(ctx, Page::One, |rows| {
                three(rows);
            });
    };
    rig.settle(&mut draw);
    let edge = Pos2::new(DEFAULT_WIDTH - 2.0, 300.0);
    rig.frame(vec![egui::Event::PointerMoved(edge)], &mut draw);
    rig.frame(vec![press(edge, true)], &mut draw);
    for x in [200.0, 150.0, 90.0] {
        rig.frame(
            vec![egui::Event::PointerMoved(Pos2::new(x, 300.0))],
            &mut draw,
        );
    }
    rig.frame(vec![press(Pos2::new(90.0, 300.0), false)], &mut draw);

    let saved = PaneLayout::parse(
        &SIDEBAR,
        &std::fs::read_to_string(&path).expect("saved on release"),
    );
    assert_eq!(saved.mode("drags"), SidebarMode::Icons);
    assert_eq!(saved.mode("other"), SidebarMode::Open);
    assert_eq!(
        saved.width, DEFAULT_WIDTH,
        "snapping to icons in one app leaves every other app's width alone"
    );
}

#[test]
fn hidden_draws_no_rows_and_a_double_click_on_the_strip_brings_them_back() {
    let path = scratch("hidden");
    let mut layout = PaneLayout::new(&SIDEBAR);
    layout.set_mode("tucked", SidebarMode::Hidden);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, layout.to_text()).unwrap();

    let mut rig = Rig::new();
    let count = std::cell::Cell::new(0);
    let mut draw = |ctx: &egui::Context| {
        Sidebar::new("tucked")
            .file(&path)
            .show(ctx, Page::One, |rows| {
                count.set(three(rows).len());
            });
    };
    rig.settle(&mut draw);
    assert_eq!(count.get(), 0);

    let strip = Pos2::new(HIDDEN_WIDTH / 2.0, 300.0);
    rig.frame(vec![egui::Event::PointerMoved(strip)], &mut draw);
    for _ in 0..2 {
        rig.frame(vec![press(strip, true)], &mut draw);
        rig.frame(vec![press(strip, false)], &mut draw);
    }
    rig.settle(&mut draw);
    assert_eq!(count.get(), 3);
    let saved = PaneLayout::parse(&SIDEBAR, &std::fs::read_to_string(&path).unwrap());
    assert_eq!(saved.mode("tucked"), SidebarMode::Open);
}

#[test]
fn arrow_keys_move_between_rows_once_one_has_focus() {
    let path = scratch("arrows");
    let mut rig = Rig::new();
    let page = std::cell::Cell::new(Page::One);
    let mut draw = |ctx: &egui::Context| {
        let nav = Sidebar::new("keys")
            .file(&path)
            .show(ctx, page.get(), |rows| {
                three(rows);
            });
        if let Some(p) = nav.clicked {
            page.set(p);
        }
    };
    rig.settle(&mut draw);
    rig.frame(vec![key(Key::Tab)], &mut draw);
    rig.frame(vec![key(Key::ArrowDown)], &mut draw);
    rig.frame(vec![], &mut draw);
    assert_eq!(page.get(), Page::Two);
    rig.frame(vec![key(Key::End)], &mut draw);
    rig.frame(vec![], &mut draw);
    assert_eq!(page.get(), Page::Three);
    rig.frame(vec![key(Key::ArrowUp)], &mut draw);
    rig.frame(vec![], &mut draw);
    assert_eq!(page.get(), Page::Two);
}

#[test]
fn a_click_reports_the_row_and_leaves_the_choice_to_the_app() {
    let path = scratch("click");
    let mut rig = Rig::new();
    let rects = std::cell::RefCell::new(Vec::new());
    let mut clicked = None;
    let mut draw = |ctx: &egui::Context| {
        let nav = Sidebar::new("clicks")
            .file(&path)
            .show(ctx, Page::One, |rows| {
                *rects.borrow_mut() = three(rows);
            });
        clicked = clicked.or(nav.clicked);
    };
    rig.settle(&mut draw);
    let at = rects.borrow()[2].center();
    rig.frame(vec![egui::Event::PointerMoved(at)], &mut draw);
    rig.frame(vec![press(at, true)], &mut draw);
    rig.frame(vec![press(at, false)], &mut draw);
    assert_eq!(clicked, Some(Page::Three));
}

/// Inside Mosaic one context draws every app, one tab at a time. A width set
/// in one app must greet the next app at once, not stretch into place.
#[test]
fn coming_back_to_an_app_shows_the_width_set_elsewhere_at_once() {
    let path = scratch("return");
    let mut rig = Rig::new();
    let mut rects = Vec::new();
    rig.settle(|ctx| {
        Sidebar::new("first")
            .file(&path)
            .show(ctx, Page::One, |rows| {
                rects = three(rows);
            });
    });
    assert_eq!(rects[0].width(), DEFAULT_WIDTH);

    let mut layout = PaneLayout::parse(
        &SIDEBAR,
        &std::fs::read_to_string(&path).unwrap_or_default(),
    );
    layout.width = MIN_WIDTH;
    store(&path, &layout, true);
    rig.settle(|ctx| {
        Sidebar::new("second")
            .file(&path)
            .show(ctx, Page::One, |rows| {
                three(rows);
            });
    });

    rig.frame(vec![], |ctx| {
        Sidebar::new("first")
            .file(&path)
            .show(ctx, Page::One, |rows| {
                rects = three(rows);
            });
    });
    assert_eq!(
        rects[0].width(),
        MIN_WIDTH,
        "the first frame back is already at the new width"
    );
}

#[test]
fn toggling_hides_and_brings_back_the_mode_it_had() {
    let path = scratch("toggle");
    let bar = Sidebar::new("toggles").file(&path);
    assert_eq!(bar.mode(), SidebarMode::Open);
    let mut layout = current(&SIDEBAR, &path);
    change_mode(&path, &mut layout, "toggles", SidebarMode::Icons);
    assert_eq!(bar.toggle_hidden(), SidebarMode::Hidden);
    assert_eq!(bar.mode(), SidebarMode::Hidden);
    assert_eq!(
        bar.toggle_hidden(),
        SidebarMode::Icons,
        "back to icons, as it was"
    );
    let saved = PaneLayout::parse(&SIDEBAR, &std::fs::read_to_string(&path).unwrap());
    assert_eq!(saved.mode("toggles"), SidebarMode::Icons);
}

#[test]
fn entries_may_repeat_icons_and_nest_under_their_parent() {
    let path = scratch("entries");
    let mut rig = Rig::new();
    let mut rects = Vec::new();
    rig.settle(|ctx| {
        Sidebar::new("entries").file(&path).show(ctx, 1, |rows| {
            rects = [(0, "sda", 0.0), (1, "sda1", 18.0), (2, "sda2", 18.0)]
                .into_iter()
                .filter_map(|(i, label, indent)| {
                    rows.entry(i, label, Icon::Layers, indent).map(|r| r.rect)
                })
                .collect();
        });
    });
    assert_eq!(
        rects.len(),
        3,
        "a repeated icon is fine in a list of like things"
    );
    assert_eq!(rects[1].top(), rects[0].bottom());
}
