use super::*;
use crate::app::hosted::{Entry, Saved};
use crate::components::menu::{Item, Menu};

#[derive(Default)]
struct Notes {
    title: String,
    kept: Vec<String>,
    bold: bool,
    woken: usize,
    unsaved: bool,
}
impl App for Notes {
    fn frame(&mut self, ctx: &Context<'_>) {
        ctx.body(false, |ui| {
            let field = Entry::new("Title", 200.0);
            ui.enter(field, &mut self.title);
            if ui.button(120.0, "Keep") {
                self.kept.push(std::mem::take(&mut self.title));
            }
            ui.checkbox("Bold", &mut self.bold);
            for (i, note) in self.kept.iter().enumerate() {
                ui.text(crate::design::typography::Token::Body, note);
                if ui.button(80.0, &format!("Copy {i}")) {
                    ui.copy_text(note.clone());
                }
            }
        });
    }
    fn menus(&self) -> Vec<Menu<'_>> {
        vec![Menu::new("Notes", vec![Item::action("clear", "Clear all")])]
    }
    fn on_menu(&mut self, id: &str) {
        assert_eq!(id, "clear");
        self.kept.clear();
    }
    fn on_activate(&mut self, _: &Context<'_>) {
        self.woken += 1;
    }
    fn may_close(&mut self) -> bool {
        !self.unsaved
    }
    fn save(&self, saved: &mut Saved<'_>) {
        saved.set("kept", self.kept.join("\n"));
    }
}
/// Runs a test on every backend there is.
fn on_each(test: impl Fn(&dyn Fn() -> Setup)) {
    test(&Setup::default);
    #[cfg(feature = "own-backend")]
    test(&|| Setup {
        own: true,
        ..Setup::default()
    });
}

fn notes(host: &Host<'_>) -> Notes {
    let kept = host.saved("kept").unwrap_or_default();
    Notes {
        kept: kept.lines().map(str::to_owned).collect(),
        ..Notes::default()
    }
}
fn spec() -> AppSpec {
    AppSpec {
        name: "Notes",
        app_id: "org.example.Notes",
        ..AppSpec::default()
    }
}

#[test]
fn it_presses_types_and_reads_back() {
    on_each(|setup| {
        let mut bench = setup().size(500.0, 400.0).start(notes);
        bench.press("Title");
        assert_eq!(bench.focused().map(|p| p.name.as_str()), Some("Title"));
        bench.type_text("Milk");
        let title = bench.part("Title");
        assert_eq!(
            (title.kind, title.value.as_deref()),
            (Kind::Field, Some("Milk"))
        );
        bench.fill("Title", "Tea");
        bench.press("Keep");
        assert_eq!(bench.app().kept, ["Tea"]);
        assert!(bench.shows("Tea") && !bench.shows("Milk"));

        assert_eq!(bench.part("Bold").on, Some(false));
        bench.key(Shortcut::Plain, Key::Tab);
        bench.press("Bold");
        assert_eq!(bench.part("Bold").on, Some(true));
        assert!(bench.app().bold);

        let ring = bench.focused().unwrap().rect;
        let near = |a: f32, b: f32| (a - b).abs() < 6.0;
        let lines = bench.painted().iter().filter(|b| b.line.is_some());
        assert!(lines
            .clone()
            .any(|b| near(b.rect.x, ring.x) && near(b.rect.y, ring.y)));
        crate::testing::accessibility::assert_every_control_named(bench.tree(), "notes");

        bench.press("Title");
        let field = bench.part("Title");
        bench.at_once(|bench| {
            bench.type_text("ab");
            bench.key(Shortcut::Plain, Key::ArrowLeft);
            bench.type_text("c");
        });
        assert_eq!(bench.app().title, "acb");
        assert!(bench.part("Title").is(&field) && !bench.part("Bold").is(&field));

        bench.press("Copy 0");
        assert_eq!(bench.copied(), Some("Tea"));
        assert_eq!(bench.did(), [Did::Copied("Tea".into())]);
        assert_eq!(bench.did(), []);
    });
}

#[test]
fn a_run_goes_on_where_the_last_one_ended() {
    on_each(|setup| {
        let mut first = setup().start(notes);
        first.app_mut().kept = vec!["One".into(), "Two".into()];
        let saved = first.save();
        let again = setup().saved(saved).start(notes);
        assert_eq!(again.app().kept, ["One", "Two"]);
        assert!(again.shows("Two"));
    });
}

#[test]
fn a_window_has_its_bar_and_closes_unless_the_app_objects() {
    on_each(|setup| {
        let mut bench = setup().window(spec()).start(notes);
        bench.app_mut().kept.push("One".into());
        bench.step();
        assert!(bench.shows("One"));
        bench.press("File");
        assert_eq!(bench.part("Quit").keys.as_deref(), Some("Ctrl+Q"));
        bench.key(Shortcut::Plain, Key::Escape);
        assert!(!bench.has("Quit"));
        bench.press("Notes");
        bench.press("Clear all");
        assert_eq!(bench.app().kept, [""; 0]);
        bench.activate();
        assert_eq!(bench.app().woken, 1);
        bench.deactivate();
        assert_eq!(bench.app().woken, 1);
        assert!(
            bench.next_frame() > Some(Duration::ZERO),
            "the bar looks at settings"
        );
        bench.did();
        bench.ask_to_close();
        assert_eq!(bench.did(), [Did::Closed]);
        bench.app_mut().unsaved = true;
        bench.ask_to_close();
        assert_eq!(bench.did(), [Did::StayedOpen]);
    });
}

#[test]
fn a_guest_is_started_as_its_host_starts_it() {
    on_each(|setup| {
        let registration = Registration::new(spec(), |host, _, args| {
            let mut app = notes(host);
            app.kept
                .extend(args.iter().filter_map(|a| a.to_str().map(str::to_owned)));
            Ok(Box::new(app))
        });
        let open = |saved, args| {
            let setup = setup().saved(saved);
            setup.open(registration, Harness::default(), args).unwrap()
        };
        let mut bench = open(Values::new(), vec!["One".into()]);
        assert!(bench.shows("One"));
        assert_eq!(bench.menus(), ["clear"]);
        let saved = bench.save();
        assert!(open(saved, Vec::new()).shows("One"));
        bench.choose("clear");
        assert!(!bench.shows("One"));
    });
}

#[test]
fn a_part_alone_is_dragged_scrolled_and_pressed_out_of_sight() {
    on_each(|setup| {
        let setup = setup().size(300.0, 200.0);
        let mut bench = setup.page((0, 0usize), |(at, pressed), ctx| {
            ctx.body(false, |ui| {
                ui.scroll("all", 180.0, |ui| {
                    ui.slider("Speed", at, 10);
                    ui.space(900.0);
                    *pressed += usize::from(ui.button(100.0, "Last"));
                });
            });
        });
        let slider = bench.part("Speed").rect;
        bench.drag(
            slider.center(),
            Point::new(slider.right() - 1.0, slider.center().y),
        );
        assert_eq!(bench.app().state.0, 10);
        assert!(bench.part("Last").rect.y > 200.0);
        bench.press("Last");
        assert_eq!(bench.app().state.1, 1);
        let missing = bench.missing_letters(crate::design::typography::Token::Body, "aé \u{E123}");
        assert_eq!(missing, ['\u{E123}']);
        let below = bench.part("Last").rect.y;
        bench.wheel(0.0, 300.0);
        assert!(bench.part("Last").rect.y > below + 100.0);
    });
}

#[test]
fn a_button_that_refuses_is_reached_and_says_why() {
    on_each(|setup| {
        let mut bench = setup().page((true, 0), |(blocked, pressed), ctx| {
            ctx.body(false, |ui| {
                let why = blocked.then_some("Give it a name first.");
                *pressed += usize::from(ui.primary_unless(why, 200.0, "Create"));
                let kind = crate::components::ChipKind::Danger;
                *pressed += usize::from(ui.action_chip_unless(why, "Delete", kind));
            });
        });
        for name in ["Create", "Delete"] {
            let part = bench.part(name);
            assert!(part.off, "{part:?}");
            assert_eq!(part.about.as_deref(), Some("Give it a name first."));
            bench.press(name);
            assert!(bench.shows("Give it a name first."));
            bench.focus(name);
            assert!(bench.part(name).focused);
        }
        assert_eq!(bench.app().state.1, 0);
        bench.app_mut().state.0 = false;
        bench.settle();
        bench.press("Create");
        bench.press("Delete");
        assert!(!bench.part("Create").off);
        assert_eq!(bench.app().state.1, 2);
    });
}

#[test]
fn an_open_list_shows_its_options_whole() {
    on_each(|setup| {
        let long = "An option longer than the field it is chosen in";
        let mut bench = setup().page(None, |chosen, ctx| {
            ctx.body(false, |ui| {
                let long = "An option longer than the field it is chosen in";
                if let Some(now) = ui.choice("Kind", &["Short", long], *chosen, "None yet") {
                    *chosen = Some(now);
                }
            });
        });
        bench.press("Kind");
        let row = bench.part(long).rect;
        let words = bench.drawn().iter().find(|d| d.words == long);
        let words = words.unwrap_or_else(|| panic!("cut short: {:?}", bench.drawn()));
        assert!(words.rect.width < row.width);
        bench.press(long);
        assert_eq!(bench.app().state, Some(1));
    });
}

#[test]
#[should_panic(expected = "There is: Bold")]
fn a_part_that_is_not_there_says_what_is() {
    let setup = Setup::new();
    let bench = setup.page(false, |on, ctx| {
        ctx.body(false, |ui| {
            ui.checkbox("Bold", on);
        });
    });
    bench.part("Italic");
}
