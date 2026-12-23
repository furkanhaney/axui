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

#[test]
fn a_hidden_page_works_on_and_shows_nothing() {
    #[derive(Default)]
    struct Clock {
        shown: usize,
        behind: usize,
        woken: usize,
    }
    impl App for Clock {
        fn frame(&mut self, ctx: &Context<'_>) {
            self.shown += 1;
            ctx.body(false, |ui| {
                ui.button(80.0, "Start");
            });
        }
        fn background(&mut self, _: &Context<'_>) {
            self.behind += 1;
        }
        fn on_activate(&mut self, _: &Context<'_>) {
            self.woken += 1;
        }
    }
    on_each(|setup| {
        let mut bench = setup().start(|_| Clock::default());
        let (shown, woken) = (bench.app().shown, bench.app().woken);
        assert_eq!(bench.app().behind, 0);
        bench.hide();
        assert!(!bench.has("Start") && bench.app().behind > 0);
        assert_eq!((bench.app().shown, bench.app().woken), (shown, woken));
        bench.unhide();
        assert!(bench.has("Start") && bench.app().shown > shown);
        assert_eq!(bench.app().woken, woken + 1);
    });
}

#[derive(Default)]
struct Controls {
    words: String,
    find: String,
    on: bool,
    whole: i32,
    exact: f64,
    rgb: [u8; 3],
    stop: usize,
}
fn controls(all: &mut Controls, ctx: &Context<'_>) {
    use crate::components::ChipKind;
    ctx.body(false, |ui| {
        let Controls {
            words, on, whole, ..
        } = all;
        ui.enter(Entry::new("Title", 200.0), words);
        ui.search(&mut all.find, "Find", false);
        ui.button(120.0, "Keep");
        ui.primary(120.0, "Save");
        ui.action_chip("Delete", ChipKind::Danger);
        ui.icon_button(Icon::Search, "Set up", "Changes how it works");
        ui.checkbox("Bold", on);
        ui.switch("Wrap", "Long lines go on below", on);
        ui.switch_line("Sound", None, *on);
        ui.setting("Backup", "Every night", None, *on);
        ui.toggle_chip("Rust", *on);
        ui.radio_line("Loud", None, *on);
        ui.segments(&[("Day", true), ("Week", false)]);
        ui.tab("Page", false);
        ui.list_item("Row", false);
        ui.link("Help", "https://example.org");
        ui.choice("Kind", &["Small", "Large"], Some(0), "None");
        ui.slider("Speed", &mut all.stop, 10);
        ui.slider_line("Size", &[(0.0, "S"), (1.0, "L")], 0);
        ui.amount("Volume", whole, 0..=9, 1, |v| v.to_string());
        ui.number("Rows", whole, 0..=9, "");
        ui.quantity("Width", &mut all.exact, 0.0..=9.0, 0.5, "mm");
        ui.color("Ink", &mut all.rgb);
        ui.fold("More", on, |_| {});
    });
}

#[test]
fn every_control_shows_that_it_has_the_keyboard() {
    on_each(|setup| {
        let setup = setup().size(600.0, 1600.0);
        let mut bench = setup.page(Controls::default(), controls);
        for theme in [Theme::DARK, Theme::LIGHT] {
            bench.wear(theme);
            let mut met = std::collections::BTreeSet::new();
            let mut faults = Vec::new();
            for _ in 0..60 {
                bench.key(Shortcut::Plain, Key::Tab);
                let Some(part) = bench.focused().cloned() else {
                    continue;
                };
                if met.insert(part.name.clone()) {
                    let found = bench.focus_faults().into_iter();
                    faults.extend(found.map(|fault| (part.name.clone(), fault)));
                }
            }
            assert!(met.len() >= 25, "{met:?}");
            assert_eq!(faults, [], "{theme:?}");
        }
    });
}

#[test]
fn a_page_too_narrow_for_its_parts_is_told() {
    on_each(|setup| {
        let mut bench = setup().page(String::new(), |title, ctx| {
            ctx.body(false, |ui| {
                ui.enter(Entry::new("Title", 200.0), title);
            });
        });
        assert_eq!(bench.fit_faults(), Vec::<String>::new());
        bench.resize(90.0, 700.0);
        let faults = bench.fit_faults().join("\n");
        assert!(faults.contains("\"Title\""), "{faults}");
    });
}

#[test]
fn what_hides_the_keyboard_is_told_apart() {
    let part = rect_of(10.0, 10.0, 40.0, 20.0);
    let page = rect_of(0.0, 0.0, 300.0, 200.0);
    let layer = |rect, hollow| Layer { rect, hollow };
    let accent = crate::design::palette::current().accent;
    let ring = |rect| Painted {
        rect,
        clip: page,
        fill: None,
        line: Some((accent.to_srgba_unmultiplied(), 2.0)),
    };
    let faults = |rect, painted, layers| {
        let seen = Seen {
            painted,
            layers,
            ..Seen::default()
        };
        focus_faults(rect, &seen, (300.0, 200.0))
    };
    let own = [layer(page, false), layer(part, false)];
    assert_eq!(faults(part, vec![ring(part)], own.to_vec()), []);
    assert_eq!(faults(part, vec![], own.to_vec()), [FocusFault::NoRing]);
    let mut under = own.to_vec();
    under.push(layer(page, true));
    assert_eq!(faults(part, vec![ring(part)], under.clone()), []);
    under.push(layer(page, false));
    assert_eq!(faults(part, vec![ring(part)], under), [FocusFault::Covered]);
    let away = rect_of(10.0, 250.0, 40.0, 20.0);
    assert_eq!(
        faults(away, vec![ring(away)], own.to_vec()),
        [FocusFault::OffPage]
    );
}

#[test]
fn the_keyboard_stays_with_an_open_sheet() {
    on_each(|setup| {
        let setup = setup().window(spec());
        let mut bench = setup.page((false, 0), |(open, chosen), ctx| {
            ctx.body(false, |ui| {
                if ui.button(120.0, "Set up") {
                    *open = true;
                }
                ui.button(120.0, "Behind");
            });
            ctx.sheet("set-up", "Set up", open, |ui| {
                ui.button(120.0, "First");
                if let Some(now) = ui.choice("Kind", &["Small", "Large"], Some(*chosen), "None") {
                    *chosen = now;
                }
            });
        });
        let walk = |bench: &mut Bench<_>| {
            let mut met = std::collections::BTreeSet::new();
            for _ in 0..30 {
                bench.key(Shortcut::Plain, Key::Tab);
                met.extend(bench.focused().map(|part| part.name.clone()));
            }
            met
        };
        bench.press("Set up");
        let met = walk(&mut bench);
        let meant = ["Close", "Dismiss", "First", "Kind"];
        assert!(meant.iter().all(|name| met.contains(*name)), "{met:?}");
        assert_eq!(met.len(), meant.len(), "{met:?}");
        bench.press("Kind");
        bench.press("Large");
        assert_eq!(bench.app().state.1, 1);
        bench.key(Shortcut::Plain, Key::Escape);
        assert!(!bench.app().state.0);
        assert!(walk(&mut bench).contains("Behind"));
    });
}
