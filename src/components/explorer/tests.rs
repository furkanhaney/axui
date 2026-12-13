use super::*;
use egui::{Pos2, RawInput};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "axui-explorer-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// root/{docs/{a.md,b.md}, src/main.rs, image.png, notes.md}
fn project(name: &str) -> (PathBuf, PathBuf) {
    let base = scratch(name);
    let root = base.join("project");
    std::fs::create_dir_all(root.join("docs")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("docs/a.md"), "a").unwrap();
    std::fs::write(root.join("docs/b.md"), "b").unwrap();
    std::fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
    std::fs::write(root.join("image.png"), [0u8; 4]).unwrap();
    std::fs::write(root.join("notes.md"), "notes").unwrap();
    (base, root)
}

fn explorer(base: &Path, root: &Path) -> Explorer {
    Explorer::new("test.app", root)
        .memory(base.join("open.txt"))
        .pane_file(base.join("pane.toml"))
        .trash(base.join("Trash"))
}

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

    fn frame(&mut self, explorer: &mut Explorer, events: Vec<Event>) -> ExplorerResponse {
        self.frame_with(explorer, events, Modifiers::NONE)
    }

    fn frame_with(
        &mut self,
        explorer: &mut Explorer,
        events: Vec<Event>,
        modifiers: Modifiers,
    ) -> ExplorerResponse {
        self.time += 0.05;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            time: Some(self.time),
            events,
            modifiers,
            ..Default::default()
        };
        let mut response = ExplorerResponse::default();
        let _ = self.ctx.run(input, |ctx| {
            response = explorer.show(ctx);
            egui::CentralPanel::default().show(ctx, |_| {});
        });
        response
    }

    fn settle(&mut self, explorer: &mut Explorer) {
        for _ in 0..4 {
            self.frame(explorer, vec![]);
        }
    }

    fn wait(&mut self, explorer: &mut Explorer, seconds: f64) {
        self.time += seconds;
        self.frame(explorer, vec![]);
    }

    /// Click row `index` (0 is the root's header).
    fn click(&mut self, explorer: &mut Explorer, index: usize) -> ExplorerResponse {
        let pos = row(index);
        self.frame(explorer, vec![Event::PointerMoved(pos)]);
        self.frame(explorer, vec![press(pos, true)]);
        self.frame(explorer, vec![press(pos, false)])
    }

    fn key(&mut self, explorer: &mut Explorer, key: Key) -> ExplorerResponse {
        self.key_with(explorer, key, Modifiers::NONE)
    }

    fn key_with(
        &mut self,
        explorer: &mut Explorer,
        key: Key,
        modifiers: Modifiers,
    ) -> ExplorerResponse {
        self.frame_with(
            explorer,
            vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            modifiers,
        )
    }

    fn drag(
        &mut self,
        explorer: &mut Explorer,
        from: usize,
        to: usize,
        modifiers: Modifiers,
    ) -> ExplorerResponse {
        let start = row(from);
        let end = row(to);
        self.frame(explorer, vec![Event::PointerMoved(start)]);
        self.frame(explorer, vec![press(start, true)]);
        for step in 1..=6 {
            let t = step as f32 / 6.0;
            let pos = start + (end - start) * t;
            self.frame_with(explorer, vec![Event::PointerMoved(pos)], modifiers);
        }
        self.frame_with(explorer, vec![Event::PointerMoved(end)], modifiers);
        self.frame_with(
            explorer,
            vec![Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers,
            }],
            modifiers,
        )
    }
}

fn row(index: usize) -> Pos2 {
    egui::pos2(120.0, index as f32 * ROW_HEIGHT + ROW_HEIGHT / 2.0)
}

fn press(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn names(explorer: &mut Explorer) -> Vec<String> {
    explorer.rows().into_iter().map(|r| r.name).collect()
}

// ---- disk operations ----

#[test]
fn a_clashing_name_gets_the_next_free_number_before_its_extension() {
    let dir = scratch("free");
    assert_eq!(free_name(&dir, "notes.md"), dir.join("notes.md"));
    std::fs::write(dir.join("notes.md"), "").unwrap();
    assert_eq!(free_name(&dir, "notes.md"), dir.join("notes 2.md"));
    std::fs::write(dir.join("notes 2.md"), "").unwrap();
    assert_eq!(free_name(&dir, "notes.md"), dir.join("notes 3.md"));
    std::fs::create_dir(dir.join("src")).unwrap();
    assert_eq!(free_name(&dir, "src"), dir.join("src 2"));
    std::fs::write(dir.join(".env"), "").unwrap();
    assert_eq!(free_name(&dir, ".env"), dir.join(".env 2"));
}

#[test]
fn a_name_must_be_present_plain_and_free() {
    let dir = scratch("names");
    std::fs::write(dir.join("taken.md"), "").unwrap();
    assert!(name_problem(&dir, "", None).is_some());
    assert!(name_problem(&dir, "a/b", None).is_some());
    assert!(name_problem(&dir, "..", None).is_some());
    assert!(name_problem(&dir, " padded", None).is_some());
    assert!(name_problem(&dir, "taken.md", None)
        .unwrap()
        .contains("already exists"));
    assert_eq!(
        name_problem(&dir, "taken.md", Some(&dir.join("taken.md"))),
        None
    );
    assert_eq!(name_problem(&dir, "fresh.md", None), None);
}

#[test]
fn copying_a_folder_copies_everything_inside_and_moving_leaves_nothing_behind() {
    let (base, root) = project("copy");
    let copy = base.join("copy");
    copy_path(&root, &copy).unwrap();
    assert_eq!(
        std::fs::read_to_string(copy.join("docs/b.md")).unwrap(),
        "b"
    );
    let moved = base.join("moved");
    move_path(&copy, &moved).unwrap();
    assert!(!copy.exists());
    assert!(moved.join("src/main.rs").is_file());
}

#[test]
fn the_trash_keeps_a_note_of_where_things_came_from_and_can_put_them_back() {
    let (base, root) = project("trash");
    let ops = Ops {
        trash: Some(base.join("Trash")),
    };
    let notes = root.join("notes.md");
    let kept = ops.trash(&notes).unwrap();
    assert!(!notes.exists());
    assert_eq!(kept, base.join("Trash/files/notes.md"));
    let info = std::fs::read_to_string(base.join("Trash/info/notes.md.trashinfo")).unwrap();
    assert!(info.starts_with("[Trash Info]\nPath=/"));
    assert!(info.contains("/project/notes.md\n"));
    assert!(info.contains("DeletionDate="));

    // A second file of the same name does not overwrite the first.
    std::fs::write(&notes, "again").unwrap();
    let second = ops.trash(&notes).unwrap();
    assert_eq!(second, base.join("Trash/files/notes.md.2"));

    ops.restore(&kept, &notes).unwrap();
    assert_eq!(std::fs::read_to_string(&notes).unwrap(), "notes");
    assert!(!base.join("Trash/info/notes.md.trashinfo").exists());
}

#[test]
fn deletion_dates_are_calendar_dates() {
    assert_eq!(ops::date_for_tests(0), "1970-01-01T00:00:00");
    assert_eq!(ops::date_for_tests(1_700_000_000), "2023-11-14T22:13:20");
    assert_eq!(ops::date_for_tests(951_782_400), "2000-02-29T00:00:00");
}

#[test]
fn open_folders_are_remembered_per_root() {
    let mut all = HashMap::new();
    all.insert(
        PathBuf::from("/a"),
        vec![PathBuf::from("/a/x"), PathBuf::from("/a/y")],
    );
    all.insert(PathBuf::from("/b"), vec![]);
    assert_eq!(parse_memory(&memory_text(&all)), all);
}

// ---- the tree ----

#[test]
fn folders_come_first_then_files_each_by_name_under_the_roots_header() {
    let (base, root) = project("order");
    let mut explorer = explorer(&base, &root);
    let mut rig = Rig::new();
    rig.settle(&mut explorer);
    assert_eq!(
        names(&mut explorer),
        ["project", "docs", "src", "image.png", "notes.md"]
    );
}

#[test]
fn clicking_a_folder_opens_it_and_the_next_explorer_remembers() {
    let (base, root) = project("remember");
    let mut explorer = explorer(&base, &root);
    let mut rig = Rig::new();
    rig.settle(&mut explorer);
    let response = rig.click(&mut explorer, 1);
    assert_eq!(response.opened, None);
    assert_eq!(
        names(&mut explorer),
        [
            "project",
            "docs",
            "a.md",
            "b.md",
            "src",
            "image.png",
            "notes.md"
        ]
    );
    let mut again = self::explorer(&base, &root);
    assert!(again.is_open(&root.join("docs")));
    assert_eq!(names(&mut again).len(), 7);
}

#[test]
fn a_click_opens_a_file_unless_the_app_asks_for_double_clicks() {
    let (base, root) = project("open");
    let mut explorer = explorer(&base, &root);
    let mut rig = Rig::new();
    rig.settle(&mut explorer);
    let response = rig.click(&mut explorer, 4);
    assert_eq!(response.opened, Some(root.join("notes.md")));
    assert_eq!(response.selected, Some(root.join("notes.md")));

    let mut explorer = self::explorer(&base, &root).open_on(OpenOn::DoubleClick);
    let mut rig = Rig::new();
    rig.settle(&mut explorer);
    assert_eq!(rig.click(&mut explorer, 4).opened, None);
    let pos = row(4);
    rig.frame(&mut explorer, vec![press(pos, true)]);
    let response = rig.frame(&mut explorer, vec![press(pos, false)]);
    assert_eq!(response.opened, Some(root.join("notes.md")));
}

#[test]
fn the_app_decides_what_shows_and_what_is_greyed() {
    let (base, root) = project("rules");
    // Reader's rule: folders and Markdown only.
    let mut reader = explorer(&base, &root).show_when(|entry| {
        if entry.is_dir || entry.name.ends_with(".md") {
            Show::Shown
        } else {
            Show::Hidden
        }
    });
    assert_eq!(names(&mut reader), ["project", "docs", "src", "notes.md"]);

    let mut edit = explorer(&base, &root).show_when(|entry| {
        if entry.name.ends_with(".png") {
            Show::Dimmed
        } else {
            Show::Shown
        }
    });
    let rows = edit.rows();
    let image = rows.iter().find(|r| r.name == "image.png").unwrap();
    assert_eq!(image.show, Show::Dimmed);
}

#[test]
fn keys_move_open_and_close_like_any_file_tree() {
    let (base, root) = project("keys");
    let mut explorer = explorer(&base, &root);
    let mut rig = Rig::new();
    rig.settle(&mut explorer);
    rig.click(&mut explorer, 2); // src: selects and opens it
    assert!(explorer.is_open(&root.join("src")));
    rig.key(&mut explorer, Key::ArrowLeft); // closes src
    assert!(!explorer.is_open(&root.join("src")));
    rig.key(&mut explorer, Key::ArrowUp);
    assert_eq!(explorer.selected(), Some(root.join("docs").as_path()));
    rig.key(&mut explorer, Key::ArrowRight); // opens docs
    assert!(explorer.is_open(&root.join("docs")));
    rig.key(&mut explorer, Key::ArrowRight); // into its first child
    assert_eq!(explorer.selected(), Some(root.join("docs/a.md").as_path()));
    let response = rig.key(&mut explorer, Key::Enter);
    assert_eq!(response.opened, Some(root.join("docs/a.md")));
    rig.key(&mut explorer, Key::ArrowLeft); // a file: to its folder
    assert_eq!(explorer.selected(), Some(root.join("docs").as_path()));
    rig.key(&mut explorer, Key::End);
    assert_eq!(explorer.selected(), Some(root.join("notes.md").as_path()));
}

#[test]
fn typing_jumps_to_the_next_name_that_starts_with_it() {
    let (base, root) = project("typeahead");
    let mut explorer = explorer(&base, &root);
    let mut rig = Rig::new();
    rig.settle(&mut explorer);
    rig.click(&mut explorer, 3); // image.png
    rig.frame(&mut explorer, vec![Event::Text("n".into())]);
    assert_eq!(explorer.selected(), Some(root.join("notes.md").as_path()));
    rig.wait(&mut explorer, 1.0);
    rig.frame(&mut explorer, vec![Event::Text("s".into())]);
    assert_eq!(explorer.selected(), Some(root.join("src").as_path()));
}

#[test]
fn a_filter_keeps_matches_and_the_folders_that_hold_them() {
    let (base, root) = project("filter");
    let mut explorer = explorer(&base, &root);
    explorer.set_filter("MAIN");
    assert_eq!(names(&mut explorer), ["project", "src", "main.rs"]);
    explorer.set_filter("zzz");
    assert_eq!(names(&mut explorer), ["project", "No matches"]);
    explorer.set_filter("");
    assert_eq!(names(&mut explorer).len(), 5);
}

#[test]
fn an_empty_or_unreadable_folder_says_so() {
    let base = scratch("empty");
    let root = base.join("empty");
    std::fs::create_dir_all(&root).unwrap();
    let mut explorer = explorer(&base, &root);
    assert_eq!(names(&mut explorer), ["empty", "Empty folder"]);
    let mut missing = self::explorer(&base, &base.join("gone"));
    let mut rig = Rig::new();
    rig.settle(&mut missing);
    assert!(names(&mut missing)[1].starts_with("Can't read this folder"));
}

// ---- changes ----

#[test]
fn f2_renames_in_place_and_ctrl_z_puts_the_old_name_back() {
    let (base, root) = project("rename");
    let mut explorer = explorer(&base, &root);
    let mut rig = Rig::new();
    rig.settle(&mut explorer);
    rig.click(&mut explorer, 4); // notes.md
    rig.key(&mut explorer, Key::F2);
    rig.settle(&mut explorer);
    // The stem is selected, so typing replaces it and keeps ".md".
    rig.frame(&mut explorer, vec![Event::Text("journal".into())]);
    let response = rig.key(&mut explorer, Key::Enter);
    let renamed = root.join("journal.md");
    assert_eq!(
        response.changes,
        [Change::Renamed {
            from: root.join("notes.md"),
            to: renamed.clone()
        }]
    );
    assert!(renamed.is_file());
    assert_eq!(explorer.selected(), Some(renamed.as_path()));

    rig.settle(&mut explorer);
    let response = rig.key_with(&mut explorer, Key::Z, Modifiers::COMMAND);
    assert_eq!(response.changes.len(), 1);
    assert!(root.join("notes.md").is_file());
    assert!(!renamed.exists());
}

#[test]
fn a_rename_onto_a_taken_name_is_refused_and_esc_leaves_things_alone() {
    let (base, root) = project("refuse");
    let mut explorer = explorer(&base, &root);
    let mut rig = Rig::new();
    rig.settle(&mut explorer);
    rig.click(&mut explorer, 4);
    rig.key(&mut explorer, Key::F2);
    rig.settle(&mut explorer);
    rig.frame(&mut explorer, vec![Event::Text("image.png".into())]);
    // The whole name was not selected, so select all and retype.
    rig.key_with(&mut explorer, Key::A, Modifiers::COMMAND);
    rig.frame(&mut explorer, vec![Event::Text("image.png".into())]);
    let response = rig.key(&mut explorer, Key::Enter);
    assert!(response.changes.is_empty());
    assert!(explorer.rename.is_some(), "still naming");
    rig.key(&mut explorer, Key::Escape);
    assert!(explorer.rename.is_none());
    assert!(root.join("notes.md").is_file());
}

#[test]
fn delete_moves_to_the_trash_and_ctrl_z_brings_it_back() {
    let (base, root) = project("delete");
    let mut explorer = explorer(&base, &root);
    let mut rig = Rig::new();
    rig.settle(&mut explorer);
    rig.click(&mut explorer, 1); // docs
    let response = rig.key(&mut explorer, Key::Delete);
    assert!(
        matches!(&response.changes[..], [Change::Trashed { from, .. }] if from == &root.join("docs"))
    );
    assert!(!root.join("docs").exists());
    assert!(base.join("Trash/files/docs/a.md").is_file());
    rig.settle(&mut explorer);
    rig.key_with(&mut explorer, Key::Z, Modifiers::COMMAND);
    assert!(root.join("docs/a.md").is_file());
}

#[test]
fn cut_and_paste_moves_and_copy_and_paste_names_around_clashes() {
    let (base, root) = project("paste");
    let mut explorer = explorer(&base, &root);
    let mut rig = Rig::new();
    rig.settle(&mut explorer);
    rig.click(&mut explorer, 4); // notes.md
    rig.frame(&mut explorer, vec![Event::Copy]);
    rig.frame(&mut explorer, vec![Event::Paste(String::new())]);
    assert!(root.join("notes 2.md").is_file(), "pasted beside itself");

    rig.settle(&mut explorer);
    let rows = names(&mut explorer);
    let notes = rows.iter().position(|n| n == "notes.md").unwrap();
    rig.click(&mut explorer, notes);
    rig.frame(&mut explorer, vec![Event::Cut]);
    rig.click(&mut explorer, 2); // src
    let response = rig.frame(&mut explorer, vec![Event::Paste(String::new())]);
    assert_eq!(
        response.changes,
        [Change::Moved {
            from: root.join("notes.md"),
            to: root.join("src/notes.md")
        }]
    );
    assert!(clip().is_none(), "a cut is pasted once");
}

#[test]
fn a_new_file_is_named_before_it_exists() {
    let (base, root) = project("new");
    let mut explorer = explorer(&base, &root);
    let mut rig = Rig::new();
    rig.settle(&mut explorer);
    explorer.rename = Some(Rename {
        naming: Naming::New {
            dir: root.join("docs"),
            kind: NewKind::File,
        },
        text: String::new(),
        suffix: String::new(),
        fresh: true,
    });
    rig.settle(&mut explorer);
    assert!(explorer.is_open(&root.join("docs")), "its folder opens");
    rig.frame(&mut explorer, vec![Event::Text("c.md".into())]);
    let response = rig.key(&mut explorer, Key::Enter);
    assert_eq!(response.changes, [Change::Created(root.join("docs/c.md"))]);
    assert_eq!(response.opened, Some(root.join("docs/c.md")));
}

#[test]
fn dragging_a_row_onto_a_folder_moves_it_and_ctrl_copies() {
    let (base, root) = project("drag");
    let mut explorer = explorer(&base, &root);
    let mut rig = Rig::new();
    rig.settle(&mut explorer);
    let response = rig.drag(&mut explorer, 4, 1, Modifiers::NONE); // notes.md → docs
    assert_eq!(
        response.changes,
        [Change::Moved {
            from: root.join("notes.md"),
            to: root.join("docs/notes.md")
        }]
    );
    rig.settle(&mut explorer);
    // docs is open now: project, docs, a.md, b.md, notes.md, src, image.png
    let rows = names(&mut explorer);
    let image = rows.iter().position(|n| n == "image.png").unwrap();
    let src = rows.iter().position(|n| n == "src").unwrap();
    let response = rig.drag(&mut explorer, image, src, Modifiers::COMMAND);
    assert!(matches!(&response.changes[..], [Change::Copied { .. }]));
    assert!(root.join("image.png").is_file());
    assert!(root.join("src/image.png").is_file());
}

#[test]
fn a_folder_cannot_be_dropped_into_itself() {
    let (base, root) = project("itself");
    let mut explorer = explorer(&base, &root);
    let mut rig = Rig::new();
    rig.settle(&mut explorer);
    rig.click(&mut explorer, 1); // open docs
    rig.settle(&mut explorer);
    // docs onto its own child a.md (whose folder is docs itself).
    let response = rig.drag(&mut explorer, 1, 2, Modifiers::NONE);
    assert!(response.changes.is_empty());
    assert!(root.join("docs/a.md").is_file());
    assert_eq!(
        allowed_target(&root.join("docs"), &root.join("docs/sub")),
        None
    );
    assert_eq!(
        allowed_target(&root.join("docs/a.md"), &root.join("docs")),
        None
    );
    assert_eq!(
        allowed_target(&root.join("docs/a.md"), &root),
        Some(root.clone())
    );
}

#[test]
fn esc_cancels_a_drag() {
    let (base, root) = project("cancel");
    let mut explorer = explorer(&base, &root);
    let mut rig = Rig::new();
    rig.settle(&mut explorer);
    let start = row(4);
    let end = row(1);
    rig.frame(&mut explorer, vec![Event::PointerMoved(start)]);
    rig.frame(&mut explorer, vec![press(start, true)]);
    for step in 1..=4 {
        let pos = start + (end - start) * (step as f32 / 4.0);
        rig.frame(&mut explorer, vec![Event::PointerMoved(pos)]);
    }
    assert!(explorer.drag.is_some());
    rig.key(&mut explorer, Key::Escape);
    let response = rig.frame(&mut explorer, vec![press(end, false)]);
    assert!(response.changes.is_empty());
    assert!(root.join("notes.md").is_file());
}

// ---- options ----

#[test]
fn hidden_extensions_show_names_and_a_rename_keeps_the_extension() {
    let (base, root) = project("noext");
    let mut explorer = explorer(&base, &root).hide_extensions();
    assert_eq!(
        names(&mut explorer),
        ["project", "docs", "src", "image", "notes"]
    );
    let mut rig = Rig::new();
    rig.settle(&mut explorer);
    rig.click(&mut explorer, 4);
    rig.key(&mut explorer, Key::F2);
    rig.settle(&mut explorer);
    // The whole visible name is selected: typing replaces it.
    rig.frame(&mut explorer, vec![Event::Text("journal".into())]);
    let response = rig.key(&mut explorer, Key::Enter);
    assert_eq!(
        response.changes,
        [Change::Renamed {
            from: root.join("notes.md"),
            to: root.join("journal.md")
        }]
    );
}

#[test]
fn an_apps_labels_replace_names_and_the_filter_finds_them() {
    let (base, root) = project("labels");
    let mut explorer = explorer(&base, &root)
        .labels(|entry| (entry.name == "notes.md").then(|| "Meeting notes".to_owned()));
    assert!(names(&mut explorer).contains(&"Meeting notes".to_owned()));
    explorer.set_filter("meeting");
    assert_eq!(names(&mut explorer), ["project", "Meeting notes"]);
}

#[test]
fn a_new_document_gets_the_apps_extension() {
    let (base, root) = project("newdoc");
    let mut explorer = explorer(&base, &root).new_file_as("New Document", "md");
    assert!(explorer
        .menu_items(&root, true, true)
        .iter()
        .any(|item| matches!(
            item,
            Item::Action {
                label: "New Document",
                ..
            }
        )));
    let mut rig = Rig::new();
    rig.settle(&mut explorer);
    explorer.rename = Some(Rename {
        naming: Naming::New {
            dir: root.clone(),
            kind: NewKind::File,
        },
        text: String::new(),
        suffix: ".md".into(),
        fresh: true,
    });
    rig.settle(&mut explorer);
    rig.frame(&mut explorer, vec![Event::Text("plan".into())]);
    let response = rig.key(&mut explorer, Key::Enter);
    assert_eq!(response.changes, [Change::Created(root.join("plan.md"))]);
}

#[test]
fn an_apps_file_action_sits_after_open_in_a_files_menu_only() {
    let (base, root) = project("actions");
    let explorer = explorer(&base, &root).file_action("reader.edit", "Edit");
    let file = explorer.menu_items(&root.join("notes.md"), false, false);
    assert!(matches!(
        file[1],
        Item::Action {
            id: "reader.edit",
            ..
        }
    ));
    let folder = explorer.menu_items(&root.join("docs"), true, false);
    assert!(!folder.iter().any(|item| matches!(
        item,
        Item::Action {
            id: "reader.edit",
            ..
        }
    )));
}
