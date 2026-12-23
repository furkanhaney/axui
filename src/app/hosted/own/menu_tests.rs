//! Menus that drop from a button, and the menus in them.
use super::core::{layer, Kind, Region};
use super::input::Event;
use super::tests::{key, over, Bench, DOWN, ENTER, ESC, UP};
use crate::app::hosted::Key;
use crate::components::menu::Item;

/// A page with one menu, and what was chosen in it.
struct Page {
    bench: Bench,
    long: usize,
    chosen: Vec<String>,
}
impl Page {
    fn new(long: usize) -> Self {
        let mut page = Self {
            bench: Bench::new(),
            long,
            chosen: Vec::new(),
        };
        page.give(&[]);
        page
    }
    fn give(&mut self, events: &[Event]) {
        let names: Vec<String> = (0..self.long).map(|i| format!("Row {i}")).collect();
        let mut events = events;
        for _ in 0..6 {
            let chosen = &mut self.chosen;
            self.bench.page(events, false, |ui| {
                let inner = Item::More("Deeper", vec![Item::action("deep", "Deepest")]);
                let mut items = vec![
                    Item::action("rename", "Rename"),
                    Item::More("Move to", vec![Item::action("far", "Far away"), inner]),
                    Item::action("last", "Last"),
                ];
                items.extend(names.iter().map(|name| Item::action(name, name)));
                chosen.extend(ui.menu("m", &items, |ui| ui.button(90.0, "Actions")));
            });
            events = &[];
        }
        assert!(!self.bench.out.unsettled, "it never settles");
    }
    fn point(&mut self, name: &str) {
        let at = over(&self.row(name));
        self.give(&[at]);
    }
    /// The row, and not the menu that it opens and names.
    fn row(&self, name: &str) -> Region {
        let mut regions = self.bench.regions().into_iter();
        let row = regions.find(|r| r.name == name && r.kind == Kind::Button);
        row.expect(name)
    }
    fn press(&mut self, name: &str) {
        self.point(name);
        self.give(&[DOWN, UP]);
    }
    fn has(&self, name: &str) -> bool {
        self.bench.regions().iter().any(|r| r.name == name)
    }
    fn focus(&self) -> Option<String> {
        let focus = self.bench.core.with(|s| s.focus())?;
        let regions = self.bench.regions();
        let at = regions.iter().find(|region| region.id == focus);
        at.map(|region| region.name.clone())
    }
}

#[test]
fn the_pointer_opens_a_menu_in_a_menu_by_coming_to_its_row() {
    let mut page = Page::new(0);
    page.press("Actions");
    let open = |page: &Page| page.row("Move to").said.open;
    assert_eq!(open(&page), Some(false));
    page.point("Move to");
    assert!(page.has("Far away") && !page.has("Deepest"));
    assert_eq!(open(&page), Some(true));
    let (row, inner) = (page.row("Move to"), page.row("Far away"));
    assert!(inner.rect.x > row.rect.x && inner.layer > row.layer);
    page.press("Move to");
    assert!(page.has("Far away"), "its press leaves it open");
    page.point("Deeper");
    assert!(page.has("Deepest") && page.has("Far away"));
    page.point("Last");
    assert!(!page.has("Far away") && page.has("Rename"));
    page.point("Move to");
    page.press("Far away");
    assert_eq!(page.chosen, ["far"]);
    assert!(!page.has("Rename"));
}

#[test]
fn escape_and_the_left_arrow_lead_back_one_menu() {
    let mut page = Page::new(0);
    page.bench.core.with(|s| {
        let button = s.last().iter().find(|region| region.name == "Actions");
        let own = button.map(|region| region.id);
        own.into_iter().for_each(|own| s.bring_focus(own));
    });
    page.give(&[key(ENTER)]);
    page.give(&[key(Key::ArrowDown)]);
    for back in [ESC, Key::ArrowLeft] {
        assert_eq!(page.focus().as_deref(), Some("Move to"));
        page.give(&[key(Key::ArrowRight)]);
        assert_eq!(page.focus().as_deref(), Some("Far away"));
        page.give(&[key(back)]);
        assert!(!page.has("Far away") && page.has("Rename"));
    }
    page.give(&[key(ESC)]);
    assert!(!page.has("Rename"));
    assert_eq!(page.focus().as_deref(), Some("Actions"));
    page.give(&[key(ENTER)]);
    assert!(!page.has("Far away"), "it opens as it was first");
}

#[test]
fn a_menu_longer_than_the_window_follows_the_keyboard() {
    let mut page = Page::new(40);
    page.press("Actions");
    let window = page.bench.core.with(|s| s.window());
    let regions = page.bench.regions();
    let ground = regions
        .iter()
        .rfind(|r| r.layer == layer::MENU && r.whole.height > 100.0);
    assert!(ground.is_some_and(|r| r.whole.bottom() <= window.height));
    assert_eq!(page.bench.named("Row 39").rect.height, 0.0);
    page.give(&[key(Key::ArrowUp)]);
    assert_eq!(page.focus().as_deref(), Some("Row 39"));
    assert_eq!(page.bench.named("Row 39").rect.height, 24.0);
    page.give(&[key(ENTER)]);
    assert_eq!(page.chosen, ["Row 39"]);
}
