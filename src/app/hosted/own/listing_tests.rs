//! Things on a ground, the edges between parts, the documents open and a
//! folder's tree, used as a person uses them.
use super::input::{Button as Side, Event, Mods, Press};
use super::tests::{at, key, over, Bench, DOWN, ENTER, TAB, UP};
use super::tree::tree;
use crate::app::hosted::{
    By, Context, Divider, Given, Key, KeyMove, Landing, Load, OpenTab, Piece, Sweep, Touched, Ui,
    Wording,
};
use crate::components::explorer::{Explorer, ExplorerResponse};
use crate::components::tabs::{HorizontalTabAction as Action, TabCommand, TabMenu};
use crate::design::file_icons::{FileIcon, FileTone};
use crate::surface::*;
use accesskit::{ActionRequest, Node, NodeId, Role};
use std::path::PathBuf;

const OTHER: [Event; 2] = [
    Event::Button(Side::Secondary, true),
    Event::Button(Side::Secondary, false),
];
const THING: Rect = Rect {
    x: 20.0,
    y: 20.0,
    width: 60.0,
    height: 40.0,
};
const THERE: Rect = Rect { x: 200.0, ..THING };

fn page(bench: &mut Bench, events: &[Event], mut draw: impl FnMut(&mut Ui<'_>)) {
    bench.page(events, false, &mut draw);
}

/// What each frame answered: the thing, the place to put it, and a sweep.
fn listing(batches: &[&[Event]]) -> Vec<(Touched, Landing, Option<Sweep>)> {
    let mut bench = Bench::new();
    bench.pace = 0.05;
    let mut seen = Vec::new();
    for events in [&[][..]].iter().chain(batches) {
        let mut now = (Touched::default(), Landing::default(), None);
        page(&mut bench, events, |ui| {
            ui.ground("all", &[], |ui, sweep| {
                let load = || Load {
                    kind: "file".into(),
                    ids: vec![4, 7],
                };
                let thing = Piece::new(4, THING, "Letter").carries(&load);
                now.0 = ui.piece(thing, &[], |ui, _| ui.label("Letter"));
                now.1 = ui.landing(THERE);
                now.2 = sweep;
            });
        });
        seen.push(now);
    }
    seen
}

#[test]
fn a_thing_is_clicked_or_carried_and_put_down_once() {
    let (thing, there) = (at(50.0, 40.0), at(230.0, 40.0));
    let on_the_way = at(90.0, 40.0);
    let seen = listing(&[
        &[thing],
        &[DOWN],
        &[UP],
        &[DOWN],
        &[on_the_way],
        &[there],
        &[],
        &[UP],
        &[],
    ]);
    let clicks: Vec<usize> = (0..10).filter(|&i| seen[i].0.clicked).collect();
    assert_eq!(clicks, [3], "the press that carried it is no click");
    assert!(seen[7].0.carried && !seen[4].0.carried);
    assert_eq!(seen[7].1.over.as_ref().map(|l| l.ids.len()), Some(2));
    let dropped: Vec<usize> = (0..10).filter(|&i| seen[i].1.dropped.is_some()).collect();
    assert_eq!(dropped, [8]);
    assert!(seen.iter().all(|s| s.2.is_none()), "nothing was swept");
    assert_eq!(seen[9].1, Landing::default());
}

#[test]
fn a_drag_over_the_ground_sweeps_what_it_touches() {
    let seen = listing(&[
        &[at(130.0, 90.0), DOWN],
        &[at(100.0, 60.0)],
        &[at(70.0, 50.0)],
        &[UP],
        &[],
    ]);
    let swept: Vec<Sweep> = seen.iter().filter_map(|s| s.2).collect();
    let began: Vec<bool> = swept.iter().map(|s| s.began).collect();
    assert!(began[0] && began[1..].iter().all(|b| !b), "{began:?}");
    let last = swept[swept.len() - 1];
    assert!(last.touches(THING) && !last.touches(THERE), "{last:?}");
    assert_eq!((last.rect.right(), last.rect.bottom()), (130.0, 90.0));
    assert!(seen[5].2.is_none());
    assert!(seen.iter().all(|s| !s.0.clicked && !s.0.carried));
}

#[test]
fn an_edge_follows_the_pointer_and_the_arrows_to_its_limits() {
    let mut bench = Bench::new();
    let mut size = 120.0;
    let mut give = |bench: &mut Bench, events: &[Event]| {
        let mut changed = false;
        page(bench, events, |ui| {
            let edge = Divider {
                id: "edge",
                label: "Resize",
                down: false,
                least: 80.0,
                most: 200.0,
            };
            changed |= ui.split(edge, &mut size, |ui, second| {
                ui.label(if second { "Right" } else { "Left" });
            });
        });
        (changed, size)
    };
    give(&mut bench, &[]);
    let edge = bench.named("Resize").rect;
    let y = edge.center().y;
    let x = edge.center().x;
    assert_eq!(give(&mut bench, &[at(x, y), DOWN]), (false, 120.0));
    assert_eq!(give(&mut bench, &[at(x + 30.0, y)]), (true, 150.0));
    assert_eq!(give(&mut bench, &[at(x + 300.0, y)]), (true, 200.0));
    assert_eq!(give(&mut bench, &[at(x - 300.0, y), UP]), (true, 80.0));
    assert_eq!(give(&mut bench, &[at(x, y)]), (false, 80.0));
    assert!(bench.wrote("Left") && bench.wrote("Right"));
}

#[test]
fn a_page_sets_how_far_a_list_is_scrolled_and_hears_of_it() {
    let mut bench = Bench::new();
    let mut offset = 0.0;
    let mut give = |events: &[Event], to: Option<f32>| {
        offset = to.unwrap_or(offset);
        page(&mut bench, events, |ui| {
            ui.scroll_from("list", &mut offset, |ui| {
                ui.rows(20.0, 0.0, 100, |ui, row| ui.label(&format!("row {row}.")));
            });
        });
        (offset, bench.wrote("row 0."), bench.wrote("row 50."))
    };
    give(&[], None);
    let near = |(offset, first, later): (f32, bool, bool), to: f32| {
        assert!((offset - to).abs() < 0.5, "{offset} is not {to}");
        (first, later)
    };
    assert_eq!(near(give(&[], Some(1000.0)), 1000.0), (false, true));
    let wheel = [at(100.0, 100.0), Event::Wheel(0.0, 40.0)];
    let mut last = give(&wheel, None);
    for _ in 0..12 {
        last = give(&[], None);
    }
    assert!(last.0 < 1000.0 && last.0 > 900.0, "{last:?}");
    // As far as there is, and no farther.
    give(&[], Some(1e6));
    let end = give(&[], None).0;
    assert!(end > 1600.0 && end < 2000.0, "{end}");
}

struct Rail {
    bench: Bench,
    names: Vec<&'static str>,
    chosen: usize,
}
impl Rail {
    fn give(&mut self, events: &[Event]) -> (Option<Action>, Option<(usize, TabCommand)>) {
        let Self {
            bench,
            names,
            chosen,
        } = self;
        let mark = Some(FileIcon::badge("RS", FileTone::Red));
        let tabs: Vec<OpenTab<'_>> = names
            .iter()
            .enumerate()
            .map(|(i, label)| OpenTab {
                label,
                selected: i == *chosen,
                dirty: i == 1,
                mark,
            })
            .collect();
        let mut answer = (None, None);
        // A press and its release are felt in frames of their own.
        for events in [events, &[], &[]] {
            bench.frame(events, |ctx| {
                let menu = TabMenu::default();
                let rail = ctx.document_tabs_with_add("rail", &tabs, "New", menu);
                answer.0 = answer.0.or(rail.action);
                answer.1 = answer.1.or(rail.command);
            });
        }
        answer
    }
    fn on(
        &mut self,
        name: &str,
        events: &[Event],
    ) -> (Option<Action>, Option<(usize, TabCommand)>) {
        let on = over(&self.bench.named(name));
        let events: Vec<Event> = [on].iter().chain(events).copied().collect();
        self.give(&events)
    }
}

#[test]
fn open_documents_are_chosen_closed_moved_and_added() {
    let mut rail = Rail {
        bench: Bench::new(),
        names: vec!["one", "two", "six"],
        chosen: 0,
    };
    rail.bench.size.0 = 900.0;
    rail.bench.pace = 0.05;
    rail.give(&[]);
    assert_eq!(rail.on("six", &[DOWN, UP]).0, Some(Action::Select(2)));
    assert_eq!(rail.on("one", &[DOWN, UP]).0, None, "it is the one shown");
    // Its changes are said, and its cross does not choose it.
    assert_eq!(rail.on("Close two", &[DOWN, UP]).0, Some(Action::Close(1)));
    assert_eq!(rail.on("New", &[DOWN, UP]).0, Some(Action::Add));
    let last = rail.bench.named("six").rect;
    assert_eq!(rail.on("two, modified", &[DOWN]).0, None);
    assert_eq!(rail.give(&[at(last.right() - 4.0, last.y + 9.0)]).0, None);
    let moved = Action::Reorder { from: 1, to: 2 };
    assert_eq!(rail.give(&[UP]).0, Some(moved));
    assert_eq!(rail.give(&[]).0, None);
    rail.on("one", &OTHER);
    rail.give(&[]);
    let row = rail
        .bench
        .regions()
        .into_iter()
        .find(|r| r.name.starts_with("Close") && r.name.contains("ight"))
        .expect("a row that closes those to its right");
    let command = rail.give(&[over(&row), DOWN, UP]).1;
    assert_eq!(command, Some((0, TabCommand::CloseRight)));
}

#[test]
fn a_document_newly_chosen_comes_into_sight_on_a_full_rail() {
    let mut rail = Rail {
        bench: Bench::new(),
        names: vec![
            "a.rs", "b.rs", "c.rs", "d.rs", "e.rs", "f.rs", "g.rs", "h.rs",
        ],
        chosen: 0,
    };
    let seen = |rail: &Rail| {
        let rect = rail.bench.named("h.rs").rect;
        rect.x >= 0.0 && rect.right() <= rail.bench.size.0
    };
    rail.give(&[]);
    assert!(!seen(&rail));
    rail.chosen = 7;
    for _ in 0..12 {
        rail.give(&[]);
    }
    assert!(seen(&rail));
    let add = rail.bench.named("New").rect;
    assert_eq!(add.right(), rail.bench.size.0, "it waits at the end");
}

/// A folder of its own for a test: docs/a.md, notes.md, z.txt.
struct Folder {
    base: PathBuf,
    bench: Bench,
    explorer: Explorer,
}
impl Folder {
    fn new(name: &str) -> Self {
        let own = format!("axui-own-{name}-{}", std::process::id());
        let base = std::env::temp_dir().join(own);
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("project");
        std::fs::create_dir_all(root.join("docs")).unwrap();
        for file in ["docs/a.md", "notes.md", "z.txt"] {
            std::fs::write(root.join(file), file).unwrap();
        }
        let explorer = Explorer::new("test.app", &root)
            .memory(base.join("open.txt"))
            .pane_file(base.join("pane.toml"))
            .trash(base.join("Trash"));
        let mut bench = Bench::new();
        bench.pace = 0.05;
        bench.size = (900.0, 600.0);
        let mut folder = Self {
            base,
            bench,
            explorer,
        };
        folder.give(&[]);
        folder
    }
    fn give(&mut self, events: &[Event]) -> ExplorerResponse {
        let mut first = self.once(events);
        for _ in 0..4 {
            let next = self.once(&[]);
            first.opened = first.opened.or(next.opened);
        }
        first
    }
    fn once(&mut self, events: &[Event]) -> ExplorerResponse {
        let mut answer = ExplorerResponse::default();
        let explorer = &mut self.explorer;
        self.bench.frame(events, |ctx: &Context<'_>| {
            answer = ctx.explorer(explorer);
        });
        answer
    }
    fn on(&mut self, name: &str, events: &[Event]) -> ExplorerResponse {
        let text = self.place(name);
        let events: Vec<Event> = [text].iter().chain(events).copied().collect();
        self.give(&events)
    }
    /// Where a row's name is written.
    fn place(&self, name: &str) -> Event {
        let texts = self.bench.texts();
        let found = texts.iter().find(|(words, ..)| words == name);
        let (_, _, area) = found.unwrap_or_else(|| panic!("no row {name}"));
        at(area.left as f32 + 4.0, area.top as f32 + 4.0)
    }
    fn has(&self, path: &str) -> bool {
        self.base.join("project").join(path).exists()
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

#[test]
fn a_folder_opens_and_a_file_is_opened_from_either() {
    let mut folder = Folder::new("open");
    assert!(folder.bench.wrote("notes.md") && !folder.bench.wrote("a.md"));
    folder.on("docs", &[DOWN, UP]);
    let opened = folder.on("a.md", &[DOWN, UP]).opened;
    assert_eq!(opened, Some(folder.base.join("project/docs/a.md")));
    // Up to the folder, which Left closes, and down to the next file.
    folder.give(&[key(Key::ArrowUp)]);
    folder.give(&[key(Key::ArrowLeft)]);
    assert!(!folder.bench.wrote("a.md"));
    folder.give(&[key(Key::ArrowDown)]);
    let opened = folder.give(&[key(ENTER)]).opened;
    assert_eq!(opened, Some(folder.base.join("project/notes.md")));
}

#[test]
fn a_file_is_renamed_in_place_and_carried_into_a_folder() {
    let mut folder = Folder::new("change");
    folder.on("notes.md", &[DOWN, UP]);
    folder.give(&[key(Key::F2)]);
    for letter in "old".chars() {
        folder.give(&[Event::Text(letter)]);
    }
    folder.give(&[key(ENTER)]);
    assert!(folder.has("old.md") && !folder.has("notes.md"));

    let docs = folder.place("docs");
    folder.on("old.md", &[DOWN]);
    folder.give(&[docs]);
    folder.give(&[UP]);
    assert!(folder.has("docs/old.md") && !folder.has("old.md"));
}

/// The tree has the keyboard for its rows, and is told of as the row it is at.
#[test]
fn a_row_of_a_tree_is_given_the_keyboard_by_name() {
    let mut folder = Folder::new("asked");
    folder.bench.core.with(|s| s.heard_out = true);
    folder.give(&[]);
    let row = |folder: &Folder| {
        let tree = folder.bench.core.with(|s| tree(s, "Page"));
        let named = |(_, node): &&(NodeId, Node)| {
            node.role() == Role::TreeItem && node.label() == Some("notes.md")
        };
        let (id, node) = tree.nodes.iter().find(named).expect("the row");
        assert!(node.supports_action(accesskit::Action::Focus));
        (*id, tree.focus)
    };
    let (target, before) = row(&folder);
    assert_ne!(target, before);
    folder.bench.core.with(|s| {
        s.ask(ActionRequest {
            action: accesskit::Action::Focus,
            target,
            data: None,
        });
    });
    folder.give(&[]);
    let (now, focus) = row(&folder);
    assert_eq!(now, focus);
    let opened = folder.give(&[key(ENTER)]).opened;
    assert_eq!(opened, Some(folder.base.join("project/notes.md")));
}

#[test]
fn an_embedded_page_feels_the_pointer_and_then_the_keyboard() {
    let mut bench = Bench::new();
    let mut give = |events: &[Event]| {
        let mut answer = None;
        page(&mut bench, events, |ui| {
            answer = Some(ui.embed(THERE, "Page"));
            ui.chip("Beside", false);
        });
        answer.map(|a| (a.hovered, a.focused, a.events)).unwrap()
    };
    give(&[]);
    let typed = [key(Key::A), Event::Text('a')];
    assert_eq!(give(&typed), (false, false, Vec::new()));
    let (hovered, focused, events) = give(&[at(230.0, 40.0), DOWN, UP]);
    assert!(hovered && focused, "a click gives it the keyboard");
    assert!(!events.is_empty());
    let (_, _, events) = give(&typed);
    assert!(events.contains(&Given::Text("a".into())), "{events:?}");
    // The page's own wheel, in the way it came.
    let (_, _, events) = give(&[Event::Turn(By::Lines, 0.0, -1.0)]);
    assert!(!events.is_empty());
    assert!(!give(&[key(TAB)]).1 || !give(&[]).1, "Tab leaves it");
}

#[test]
fn cells_keep_tab_and_take_the_keyboard_when_asked() {
    let mut bench = Bench::new();
    let mut give = |events: &[Event], take: bool| {
        let mut answer = None;
        page(&mut bench, events, |ui| {
            ui.chip("Before", false);
            answer = Some(ui.cells(THERE, "Cells", take));
            ui.chip("Beside", false);
        });
        answer.unwrap()
    };
    give(&[], false);
    assert!(!give(&[], false).focused);
    give(&[], true);
    assert!(give(&[], false).focused);
    let down = KeyMove {
        place: TAB,
        key: TAB,
        down: true,
        repeat: false,
        shift: false,
        alt: false,
        command: false,
        ctrl: false,
        meta: false,
    };
    let given = give(&[key(TAB), Event::Move(down)], false);
    let tab = |g: &Given| matches!(g, Given::Key(k) if k.key == TAB && k.down);
    assert!(given.events.iter().any(tab), "{given:?}");
    assert!(give(&[], false).focused, "Tab stays in it");
}

#[test]
fn a_quantity_is_typed_with_its_fraction_and_kept_in_its_range() {
    let mut bench = Bench::new();
    let mut value = 80.5;
    let mut give = |events: &[Event]| {
        page(&mut bench, events, |ui| {
            ui.quantity("Weight", &mut value, 20.0..=300.0, 0.1, "kg");
        });
        value
    };
    give(&[]);
    give(&[key(TAB)]);
    let up = give(&[key(Key::ArrowUp)]);
    assert!((up - 80.6).abs() < 1e-9, "{up}");
    let all = Event::Key(Press {
        key: Key::A,
        mods: Mods {
            command: true,
            shift: false,
            alt: false,
        },
        repeat: false,
    });
    let mut typed = |words: &str| {
        let letters = words.chars().map(Event::Text);
        let events: Vec<Event> = [all].into_iter().chain(letters).collect();
        for event in events {
            give(&[event]);
        }
        let typed = give(&[key(ENTER)]);
        give(&[key(TAB)]);
        typed
    };
    assert_eq!(typed("71.25"), 71.25);
    assert_eq!(typed("9000"), 300.0);
}

#[test]
fn a_quantity_in_the_pages_words_is_read_back_in_them() {
    let mut bench = Bench::new();
    let mut length = 0.2;
    let mut give = |events: &[Event]| {
        page(&mut bench, events, |ui| {
            let wording = Wording {
                show: &|m| format!("{:.0} cm", m * 100.0),
                read: &|words| {
                    Some(words.trim_end_matches("cm").trim().parse::<f64>().ok()? / 100.0)
                },
            };
            ui.quantity_as("Long", &mut length, 0.0..=9.0, 0.01, wording);
        });
        length
    };
    give(&[]);
    give(&[key(TAB)]);
    // It is all chosen, so typing replaces it. Half a word changes nothing.
    for letter in "35 cm".chars() {
        give(&[Event::Text(letter)]);
    }
    assert!((give(&[key(ENTER)]) - 0.35).abs() < 1e-9);
}

#[test]
fn a_part_with_a_key_and_the_rows_of_a_list_stay_where_they_would_be() {
    let mut bench = Bench::new();
    let mut tops = Vec::new();
    for keyed in [false, true] {
        page(&mut bench, &[], |ui| {
            for name in ["one", "two", "three"] {
                if keyed {
                    ui.keyed(name, |ui| ui.label(name));
                } else {
                    ui.label(name);
                }
            }
            ui.rows(30.0, 5.0, 3, |ui, row| {
                ui.label(&"tall\n".repeat(row));
                ui.label(&format!("row {row}"));
            });
        });
        let named = |name| bench.named(name).rect.y;
        tops.push(["one", "two", "three", "row 0"].map(named));
    }
    assert_eq!(tops[0], tops[1]);
}

#[test]
fn a_dividing_line_takes_a_gap_and_no_more() {
    let mut bench = Bench::new();
    let mut moved = Vec::new();
    bench.page(&[], false, |ui| {
        let part = Rect {
            height: 40.,
            ..ui.room()
        };
        let mut size = 50.;
        let mut line = |ui: &mut Ui<'_>, id| {
            let before = ui.room();
            let at = Divider {
                id,
                label: "Name",
                down: false,
                least: 9.,
                most: 99.,
            };
            ui.divider(part, at, &mut size);
            moved.push((ui.room().x - before.x, ui.room().y - before.y));
        };
        line(ui, "first");
        line(ui, "second");
        ui.row(|ui| line(ui, "in a row"));
    });
    moved.truncate(3);
    assert_eq!(moved, [(0., 3.), (0., 3.), (8., 0.)]);
}
