//! The one action bar: a band across the top of a page's content holding its
//! search and its actions, with a hairline beneath.
//!
//! Layout rule (owner, 2026-12-12): the app's [`Sidebar`](crate::components::Sidebar)
//! runs the full height of the app, and the action bar sits over the content
//! only. Draw the sidebar first and the bar second, before the central panel,
//! and that is what egui gives. The bar belongs to the page: a page with no
//! search and no actions has no bar.
//!
//! Search, when there is one, comes first and stops at [`SEARCH_MAX_WIDTH`]:
//! it does not need the whole band, and stopping keeps bars alike across apps.
//! In a narrow window it gives way to the actions, down to [`SEARCH_MIN_WIDTH`].
//! Actions follow it, left to right, in the order they are added.
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

/// The widest a search field grows.
pub const SEARCH_MAX_WIDTH: f32 = 480.0;
/// Below this a search field stops shrinking.
pub const SEARCH_MIN_WIDTH: f32 = 160.0;

#[cfg(all(test, feature = "egui"))]
mod tests {
    use super::*;
    use crate::design::icons::Icon;
    use egui::Pos2;

    fn run(width: f32, mut draw: impl FnMut(&egui::Context)) -> egui::FullOutput {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut out = None;
        for i in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(width, 400.0),
                )),
                time: Some(f64::from(i) * 0.05),
                ..Default::default()
            };
            out = Some(ctx.run(input, |ctx| {
                draw(ctx);
                egui::CentralPanel::default().show(ctx, |_| {});
            }));
        }
        out.unwrap()
    }

    #[test]
    fn search_comes_first_stops_at_its_widest_and_actions_follow_it() {
        let mut query = String::new();
        let (mut search, mut action) = (egui::Rect::NOTHING, egui::Rect::NOTHING);
        run(1400.0, |ctx| {
            ActionBar::new("t").show(ctx, |bar| {
                search = bar.search(&mut query, "Search words").rect;
                action = bar.primary(Icon::Plus, "Add words").rect;
            });
        });
        assert_eq!(search.width(), SEARCH_MAX_WIDTH);
        assert_eq!(search.left(), 16.0);
        assert!(
            (action.left() - search.right() - GAP).abs() < 0.5,
            "the action sits right after the search, not at the far end: {search:?} {action:?}"
        );
    }

    #[test]
    fn a_narrow_bar_shrinks_the_search_but_not_past_its_narrowest() {
        let mut query = String::new();
        let mut search = egui::Rect::NOTHING;
        run(300.0, |ctx| {
            ActionBar::new("t").show(ctx, |bar| {
                search = bar.search(&mut query, "Search").rect;
            });
        });
        assert!(search.width() < SEARCH_MAX_WIDTH);
        assert!(search.width() >= SEARCH_MIN_WIDTH);
    }

    #[test]
    fn the_bar_sits_beside_a_sidebar_not_above_it() {
        let mut query = String::new();
        let mut search = egui::Rect::NOTHING;
        let file = std::env::temp_dir().join(format!(
            "axui-action-bar-{}-{:?}.toml",
            std::process::id(),
            std::thread::current().id()
        ));
        run(1000.0, |ctx| {
            crate::components::Sidebar::new("t")
                .file(&file)
                .show(ctx, 0, |rows| {
                    rows.item(0, "Home", Icon::House);
                });
            ActionBar::new("t").show(ctx, |bar| {
                search = bar.search(&mut query, "Search").rect;
            });
        });
        assert!(search.left() > crate::components::sidebar::DEFAULT_WIDTH);
        assert!(
            search.top() < 20.0,
            "the bar starts at the top, beside the sidebar"
        );
    }

    #[test]
    fn a_search_gives_way_to_the_actions_in_a_narrow_window() {
        for (width, whole) in [(1000.0, true), (560.0, false)] {
            let mut query = String::new();
            let mut search = 0.0;
            let mut last = 0.0;
            run(width, |ctx| {
                ActionBar::new("narrow").show(ctx, |bar| {
                    search = bar.search(&mut query, "Find").rect.width();
                    bar.action(Icon::Plus, "New");
                    last = bar.action(Icon::Folder, "Open").rect.right();
                });
            });
            assert_eq!(search > SEARCH_MAX_WIDTH - 1.0, whole, "{search}");
            assert!(search >= SEARCH_MIN_WIDTH - 1.0);
            assert!(last <= width - 15.0, "{last} of {width}");
        }
    }
}
