//! Horizontal work tabs: open documents and other peer resources that can be
//! selected, dirty, and closed. These are not the title bar's page tabs: page
//! tabs choose a place in an app; work tabs identify live instances.

use crate::design::icons::Icon;
use crate::design::palette::Color32;
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

/// The work-tab rail's height; the selected tab joins the content below at this edge.
pub const HORIZONTAL_TAB_RAIL_HEIGHT: f32 = 40.0;
pub(crate) const TAB_MIN_WIDTH: f32 = 104.0;
pub(crate) const TAB_MAX_WIDTH: f32 = 240.0;
pub(crate) const TAB_PAD: f32 = crate::design::geometry::Pad::Panel.pt() as f32;
pub(crate) const DIRTY_SLOT: f32 = 11.0;
pub(crate) const MARK_SLOT: f32 = 22.0;
pub(crate) const MARK_SIZE: f32 = 16.0;
pub(crate) const CLOSE_SLOT: f32 = 28.0;
pub(crate) const TOP_ACCENT: f32 = 3.0;

/// A resource's semantic mark, shared with its file-tree or list representation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabMark<'a> {
    /// A drawn icon, for a kind of resource (a document, a folder).
    Icon(Icon),
    /// A short text badge, for a kind an icon can't say (a file extension).
    Badge(&'a str),
}

/// One work tab: start with [`HorizontalTab::new`] and add what applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HorizontalTab<'a> {
    /// The visible name, and the tab's accessible name.
    pub label: &'a str,
    pub selected: bool,
    /// Unsaved work: draws a dot and adds ", modified" to the accessible name.
    pub dirty: bool,
    /// Whether the tab has a close mark (on by default).
    pub closable: bool,
    /// What kind of resource it is, and the mark's color.
    pub mark: Option<(TabMark<'a>, Color32)>,
}

impl<'a> HorizontalTab<'a> {
    /// A closable, clean tab with no mark.
    #[must_use]
    pub const fn new(label: &'a str, selected: bool) -> Self {
        Self {
            label,
            selected,
            dirty: false,
            closable: true,
            mark: None,
        }
    }

    #[must_use]
    pub const fn mark(mut self, mark: TabMark<'a>, color: Color32) -> Self {
        self.mark = Some((mark, color));
        self
    }

    #[must_use]
    pub const fn dirty(mut self, dirty: bool) -> Self {
        self.dirty = dirty;
        self
    }

    #[must_use]
    pub const fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }
}

/// What the person did to the rail this frame. Indices are into the slice you passed;
/// the rail changes nothing itself, so apply the action to your own list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HorizontalTabAction {
    /// The tab was clicked (or chosen by keyboard).
    Select(usize),
    /// Its close mark was pressed.
    Close(usize),
    /// It was dragged to a new position: remove at `from`, insert at `to`.
    Reorder { from: usize, to: usize },
    /// The add button after the last tab was pressed (only on rails that have one).
    Add,
}

/// The optional rows of a work tab's right-click menu. Every menu has the
/// closes (Close, Close Others, Close to the Right, Close All); these add more.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TabMenu {
    /// "Duplicate": open the same thing again in a new tab.
    pub duplicate: bool,
    /// "Close Saved": close every tab without unsaved work.
    pub close_saved: bool,
}

/// A row chosen from a work tab's right-click menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabCommand {
    Duplicate,
    Close,
    CloseOthers,
    CloseRight,
    CloseSaved,
    CloseAll,
}

impl TabCommand {
    /// The tabs a close command closes when chosen on tab `index`, in
    /// ascending order. Tabs that are not closable are never included, and
    /// [`TabCommand::Duplicate`] closes nothing.
    #[must_use]
    pub fn targets(self, index: usize, tabs: &[HorizontalTab<'_>]) -> Vec<usize> {
        tabs.iter()
            .enumerate()
            .filter(|(at, tab)| {
                tab.closable
                    && match self {
                        Self::Duplicate => false,
                        Self::Close => *at == index,
                        Self::CloseOthers => *at != index,
                        Self::CloseRight => *at > index,
                        Self::CloseSaved => !tab.dirty,
                        Self::CloseAll => true,
                    }
            })
            .map(|(at, _)| at)
            .collect()
    }

    fn id(self) -> &'static str {
        match self {
            Self::Duplicate => "kit.tab.duplicate",
            Self::Close => "kit.tab.close",
            Self::CloseOthers => "kit.tab.close-others",
            Self::CloseRight => "kit.tab.close-right",
            Self::CloseSaved => "kit.tab.close-saved",
            Self::CloseAll => "kit.tab.close-all",
        }
    }

    /// The command of a menu row with this id.
    #[cfg_attr(not(feature = "own-backend"), allow(dead_code))]
    pub(crate) fn named(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|command| command.id() == id)
    }

    const ALL: [Self; 6] = [
        Self::Duplicate,
        Self::Close,
        Self::CloseOthers,
        Self::CloseRight,
        Self::CloseSaved,
        Self::CloseAll,
    ];
}

/// The rows of tab `index`'s right-click menu, greyed where they would do nothing.
#[must_use]
pub fn tab_menu_items(
    index: usize,
    tabs: &[HorizontalTab<'_>],
    menu: TabMenu,
) -> Vec<crate::components::menu::Item<'static>> {
    use crate::components::menu::Item;
    let row = |command: TabCommand, label| Item::Action {
        id: command.id(),
        label,
        shortcut: None,
        enabled: !command.targets(index, tabs).is_empty(),
    };
    let mut items = Vec::new();
    if menu.duplicate {
        items.push(Item::Action {
            id: TabCommand::Duplicate.id(),
            label: "Duplicate",
            shortcut: None,
            enabled: true,
        });
        items.push(Item::Separator);
    }
    items.push(row(TabCommand::Close, "Close"));
    items.push(row(TabCommand::CloseOthers, "Close Others"));
    items.push(row(TabCommand::CloseRight, "Close to the Right"));
    items.push(Item::Separator);
    if menu.close_saved {
        items.push(row(TabCommand::CloseSaved, "Close Saved"));
    }
    items.push(row(TabCommand::CloseAll, "Close All"));
    items
}

/// A rail's answer when it has a tab menu: the usual action, or a menu row
/// chosen on a tab (by index).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TabRailResponse {
    pub action: Option<HorizontalTabAction>,
    pub command: Option<(usize, TabCommand)>,
}

#[cfg(all(test, feature = "egui"))]
mod tests {
    use super::*;
    use egui::Rect;
    use egui::Vec2;

    #[test]
    fn tab_menu_targets_skip_pinned_tabs_and_respect_dirty_state() {
        let tabs = [
            HorizontalTab::new("pinned", false).closable(false),
            HorizontalTab::new("a", true),
            HorizontalTab::new("b", false).dirty(true),
            HorizontalTab::new("c", false),
        ];
        assert_eq!(TabCommand::Close.targets(1, &tabs), vec![1]);
        assert_eq!(TabCommand::Close.targets(0, &tabs), Vec::<usize>::new());
        assert_eq!(TabCommand::CloseOthers.targets(1, &tabs), vec![2, 3]);
        assert_eq!(TabCommand::CloseRight.targets(2, &tabs), vec![3]);
        assert_eq!(TabCommand::CloseSaved.targets(1, &tabs), vec![1, 3]);
        assert_eq!(TabCommand::CloseAll.targets(3, &tabs), vec![1, 2, 3]);
        assert_eq!(TabCommand::Duplicate.targets(1, &tabs), Vec::<usize>::new());
    }

    #[test]
    fn tab_menu_rows_follow_the_options_and_grey_what_would_do_nothing() {
        use crate::components::menu::Item;
        let tabs = [
            HorizontalTab::new("a", true),
            HorizontalTab::new("b", false),
        ];
        let rows = |index, menu| {
            tab_menu_items(index, &tabs, menu)
                .into_iter()
                .filter_map(|item| match item {
                    Item::Action { label, enabled, .. } => Some((label, enabled)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            rows(1, TabMenu::default()),
            vec![
                ("Close", true),
                ("Close Others", true),
                ("Close to the Right", false),
                ("Close All", true),
            ]
        );
        let full = TabMenu {
            duplicate: true,
            close_saved: true,
        };
        let labels: Vec<_> = rows(0, full).into_iter().map(|(label, _)| label).collect();
        assert_eq!(
            labels,
            [
                "Duplicate",
                "Close",
                "Close Others",
                "Close to the Right",
                "Close Saved",
                "Close All"
            ]
        );
        for command in TabCommand::ALL {
            assert!(
                TabCommand::ALL
                    .iter()
                    .filter(|other| other.id() == command.id())
                    .count()
                    == 1
            );
        }
    }

    #[test]
    fn constructors_keep_dirty_and_close_as_independent_state() {
        let tab = HorizontalTab::new("README.md", true)
            .dirty(true)
            .closable(false);
        assert!(tab.selected);
        assert!(tab.dirty);
        assert!(!tab.closable);
    }

    #[test]
    fn file_badges_reserve_room_before_dirty_state_and_truncated_labels() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let color = crate::design::palette::current().danger;
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(500.0, 100.0),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    horizontal_tabs(
                        ui,
                        "marked",
                        &[HorizontalTab::new(
                            "a_very_long_source_file_name_that_must_be_truncated.rs",
                            true,
                        )
                        .mark(TabMark::Badge("RS"), color)
                        .dirty(true)],
                    );
                });
            },
        );
        let text = |prefix: &str| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.text().starts_with(prefix) => Some(text),
                    _ => None,
                })
                .expect("painted tab text")
        };
        let badge = text("RS");
        let label = text("a_very");
        assert!(badge
            .galley
            .job
            .sections
            .iter()
            .all(|section| section.format.color == color));
        assert!(badge.pos.x + badge.galley.size().x < label.pos.x);
        assert!(label.galley.text().ends_with('…'));
        assert!(label.pos.x + label.galley.size().x <= 8.0 + TAB_MAX_WIDTH - TAB_PAD - CLOSE_SLOT);
        let dirty_x = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Circle(circle) if circle.radius == 3.0 => Some(circle.center.x),
                _ => None,
            })
            .expect("dirty dot");
        assert!(dirty_x > badge.pos.x + badge.galley.size().x);
        assert!(dirty_x < label.pos.x);
    }

    #[test]
    fn an_empty_rail_is_inert() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut action = Some(HorizontalTabAction::Select(9));
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                action = horizontal_tabs(ui, "empty", &[]);
            });
        });
        assert_eq!(action, None);
    }

    #[test]
    fn inactive_tab_right_click_reaches_its_context_hook() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let tabs = [
            HorizontalTab::new("first.rs", true),
            HorizontalTab::new("second.rs", false),
        ];
        let at = egui::pos2(150.0, 20.0);
        let event = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let run = |events| {
            let mut clicked = None;
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(600.0, 100.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        horizontal_tabs_with_context(ui, "context", &tabs, |index, response| {
                            if response.secondary_clicked() {
                                clicked = Some(index);
                            }
                        });
                    });
                },
            );
            clicked
        };
        run(vec![egui::Event::PointerMoved(at)]);
        run(vec![event(true)]);
        assert_eq!(run(vec![event(false)]), Some(1));
    }

    #[test]
    fn the_add_button_follows_the_last_tab_and_answers_add() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let screen = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(800.0, 100.0));
        let tabs = [
            HorizontalTab::new("One", true),
            HorizontalTab::new("Two", false),
        ];
        let run = |events: Vec<egui::Event>| {
            let mut action = None;
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            action = horizontal_tabs_with_add(ui, "add", &tabs, "New tab");
                        });
                },
            );
            action
        };
        let click = |at: egui::Pos2| {
            let press = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            run(vec![egui::Event::PointerMoved(at)]);
            run(vec![press(true)]);
            run(vec![press(false)])
        };
        run(vec![]);
        // Two short tabs take their minimum width; the add square comes right after.
        let after_tabs = egui::pos2(TAB_MIN_WIDTH * 2.0 + ADD_SLOT / 2.0, ADD_SLOT / 2.0);
        assert_eq!(click(after_tabs), Some(HorizontalTabAction::Add));
        // The rail's far end is empty: nothing there to press.
        assert_eq!(click(egui::pos2(780.0, ADD_SLOT / 2.0)), None);
    }

    #[test]
    fn dragging_a_tab_across_peers_reports_one_reorder_on_release() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let tabs = [
            HorizontalTab::new("alpha.rs", true),
            HorizontalTab::new("beta.rs", false),
            HorizontalTab::new("gamma.rs", false),
        ];
        let pos = |x| egui::pos2(x, 20.0);
        let button = |x, pressed| egui::Event::PointerButton {
            pos: pos(x),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let run = |time, events| {
            let mut action = None;
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(600.0, 100.0),
                    )),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        action = horizontal_tabs(ui, "reorder", &tabs);
                    });
                },
            );
            action
        };
        run(0.0, vec![egui::Event::PointerMoved(pos(50.0))]);
        assert_eq!(run(0.1, vec![button(50.0, true)]), None);
        assert_eq!(run(0.2, vec![egui::Event::PointerMoved(pos(290.0))]), None);
        assert_eq!(
            run(0.3, vec![button(290.0, false)]),
            Some(HorizontalTabAction::Reorder { from: 0, to: 2 })
        );
        assert_eq!(run(0.4, vec![]), None);
    }

    /// WCAG 2.2 SC 2.4.7 Focus Visible: the tab's own selected-state ring was hand-rolled at
    /// 1pt, under the 2pt `focus_ring` requires, and its close button painted no ring at all.
    /// Both now go through `kit::focus_ring`. Drives real keyboard Tab onto a real
    /// `horizontal_tabs` row: the tab body first, then its close button.
    #[cfg(feature = "accesskit")]
    #[test]
    fn horizontal_tab_and_its_close_button_paint_the_shared_focus_ring_when_tab_reached() {
        fn key(key: egui::Key) -> egui::Event {
            egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }
        }
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::design::typography::install_fonts(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(500.0, 100.0));
        let run = |events: Vec<egui::Event>| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let _ = horizontal_tabs(
                            ui,
                            "wcag",
                            &[HorizontalTab::new("main.rs", true).closable(true)],
                        );
                    });
                },
            )
        };
        let _ = run(Vec::new());
        let tab_focused = run(vec![key(egui::Key::Tab)]);
        let tree = tab_focused
            .platform_output
            .accesskit_update
            .clone()
            .expect("a real Tab-focused frame produces an AccessKit tree");
        crate::testing::accessibility::assert_wcag_2_4_7(
            &tree,
            crate::testing::accessibility::ExpectedFocus::new(
                "main.rs",
                egui::accesskit::Role::Button,
            ),
            &tab_focused.shapes,
            "horizontal_tabs · tab · Tab-focused",
        );

        let close_focused = run(vec![key(egui::Key::Tab)]);
        let close_tree = close_focused
            .platform_output
            .accesskit_update
            .expect("a real Tab-focused frame produces an AccessKit tree");
        crate::testing::accessibility::assert_wcag_2_4_7(
            &close_tree,
            crate::testing::accessibility::ExpectedFocus::new(
                "Close main.rs",
                egui::accesskit::Role::Button,
            ),
            &close_focused.shapes,
            "horizontal_tabs · close button · Tab-focused",
        );
    }

    /// Red witness: the SAME real Tab-focused tab body above, shapes withheld rather than a
    /// fabricated tree.
    #[cfg(feature = "accesskit")]
    #[test]
    #[should_panic(expected = "WCAG 2.2 SC 2.4.7")]
    fn horizontal_tab_without_its_painted_shapes_fails_the_focus_visible_contract() {
        fn key(key: egui::Key) -> egui::Event {
            egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }
        }
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::design::typography::install_fonts(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(500.0, 100.0));
        let run = |events: Vec<egui::Event>| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let _ = horizontal_tabs(
                            ui,
                            "wcag-red",
                            &[HorizontalTab::new("main.rs", true).closable(true)],
                        );
                    });
                },
            )
        };
        let _ = run(Vec::new());
        let tab_focused = run(vec![key(egui::Key::Tab)]);
        let tree = tab_focused
            .platform_output
            .accesskit_update
            .expect("a real Tab-focused frame produces an AccessKit tree");
        crate::testing::accessibility::assert_wcag_2_4_7(
            &tree,
            crate::testing::accessibility::ExpectedFocus::new(
                "main.rs",
                egui::accesskit::Role::Button,
            ),
            &[],
            "horizontal_tabs · shapes withheld (red witness)",
        );
    }
}
