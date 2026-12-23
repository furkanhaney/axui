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
pub(super) fn on_each(test: impl Fn(&dyn Fn() -> Setup)) {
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

        bench.focus("Bold");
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
        // The bar's empty middle moves the window.
        bench.point_at(Point::new(500.0, 12.0));
        bench.did();
        bench.hold(Mouse::Main);
        bench.let_go(Mouse::Main);
        assert_eq!(bench.did(), [Did::DraggedWindow]);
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
    on_each(|setup| {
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
        let mut dialogs = bench.parts().iter().filter(|p| p.kind == Kind::Dialog);
        assert!(dialogs
            .next()
            .is_some_and(|d| d.name == "Set up" && d.modal && d.rect.height > 80.0));
        assert_eq!(bench.part("Set up").kind, Kind::Button);
        assert!(meant.iter().all(|name| met.contains(*name)), "{met:?}");
        assert_eq!(met.len(), meant.len(), "{met:?}");
        for _ in 0..8 {
            bench.key(Shortcut::Plain, Key::Tab);
            if let Some(part) = bench.focused() {
                assert_eq!(bench.focus_faults(), [], "{}", part.name);
            }
        }
        bench.press("Kind");
        bench.press("Large");
        assert_eq!(bench.app().state.1, 1);
        bench.key(Shortcut::Plain, Key::Escape);
        assert!(!bench.app().state.0);
        assert!(walk(&mut bench).contains("Behind"));
    });
}

#[test]
fn going_through_a_number_does_not_change_it() {
    on_each(|setup| {
        type Numbers = (f64, f64, i32);
        let start: Numbers = (-0.000_012_3, 0.123_456_789, 40);
        let mut bench = setup().page(start, |(tiny, long, far), ctx| {
            ctx.body(false, |ui| {
                ui.quantity("Tiny", tiny, -9.0..=9.0, 0.1, "");
                let wording = crate::app::hosted::Wording {
                    show: &|v| format!("{v:.2}"),
                    read: &|text| text.parse().ok(),
                };
                ui.quantity_as("Long", long, 0.0..=9.0, 0.1, wording);
                ui.number("Far", far, 0..=9, "");
                ui.button(100.0, "End");
            });
        });
        for _ in 0..12 {
            bench.key(Shortcut::Plain, Key::Tab);
        }
        for name in ["Tiny", "Long", "Far", "End"] {
            bench.press(name);
        }
        assert_eq!(bench.app().state, start);
        bench.press("Long");
        bench.key(Shortcut::Command, Key::A);
        bench.type_text("0.5");
        bench.press("Far");
        bench.key(Shortcut::Command, Key::A);
        bench.type_text("7");
        bench.press("End");
        assert_eq!(bench.app().state, (start.0, 0.5, 7));
    });
}

#[test]
fn a_button_drops_a_menu_that_the_keyboard_walks() {
    on_each(|setup| {
        use crate::components::menu::{MenuRow, RowMark};
        use crate::surface::Ink;
        let mut bench = setup().page((Vec::new(), true), |(chosen, only), ctx| {
            ctx.body(false, |ui| {
                let why = only.then_some("It is the last one.");
                let items = [
                    Item::Heading("Scene"),
                    Item::action("rename", "Rename"),
                    MenuRow::new("red", "Red")
                        .mark(RowMark::Dot(Ink::DANGER))
                        .chosen(true)
                        .into(),
                    Item::More("Move to", vec![Item::action("far", "Far away")]),
                    Item::Separator,
                    MenuRow::new("delete", "Delete").grave().unless(why).into(),
                ];
                ui.row(|ui| {
                    ui.button(60.0, "Before");
                    chosen.extend(ui.menu("scene", &items, |ui| ui.button(90.0, "Actions")));
                });
            });
        });
        let opener = bench.part("Actions").rect;
        assert!(!bench.has("Rename"));
        bench.press("Actions");
        let row = bench.part("Rename");
        assert_eq!(row.kind, Kind::MenuItem);
        assert!(row.rect.y >= opener.bottom(), "{row:?} {opener:?}");
        assert!((row.rect.x - opener.x).abs() < 30.0, "{row:?} {opener:?}");
        assert!(bench.shows("SCENE") || bench.shows("Scene"));
        assert_eq!(bench.part("Red").on, Some(true));
        bench.press("Delete");
        assert!(bench.shows("It is the last one."));
        assert_eq!(bench.app().state.0, Vec::<String>::new());
        bench.press("Rename");
        assert_eq!(bench.app().state.0, ["rename"]);
        assert!(!bench.has("Rename"));
        bench.press("Actions");
        bench.press("Actions");
        assert!(!bench.has("Rename"), "pressed again, it closes");
        // From the keyboard, all of it.
        bench.app_mut().state.1 = false;
        bench.focus("Actions");
        bench.key(Shortcut::Plain, Key::Enter);
        let on = |bench: &Bench<_>| bench.focused().map(|part| part.name.clone());
        let mut met = Vec::new();
        for key in [Key::ArrowDown, Key::Tab, Key::ArrowDown, Key::ArrowDown] {
            met.extend(on(&bench));
            bench.key(Shortcut::Plain, key);
        }
        assert_eq!(met, ["Rename", "Red", "Move to", "Delete"]);
        assert_eq!(on(&bench).as_deref(), Some("Rename"), "round again");
        bench.key(Shortcut::Plain, Key::ArrowUp);
        bench.key(Shortcut::Plain, Key::Enter);
        assert_eq!(bench.app().state.0, ["rename", "delete"]);
        assert_eq!(on(&bench).as_deref(), Some("Actions"));
        bench.key(Shortcut::Plain, Key::Enter);
        bench.key(Shortcut::Plain, Key::ArrowDown);
        bench.key(Shortcut::Plain, Key::ArrowDown);
        bench.key(Shortcut::Plain, Key::Enter);
        assert_eq!(on(&bench).as_deref(), Some("Far away"));
        bench.key(Shortcut::Plain, Key::Enter);
        assert_eq!(bench.app().state.0.last().map(String::as_str), Some("far"));
        assert!(!bench.has("Rename"));
    });
}

#[test]
fn a_box_drops_with_a_field_to_search() {
    on_each(|setup| {
        let mut bench = setup().page((String::new(), 0, false), |(query, chosen, open), ctx| {
            ctx.body(false, |ui| {
                *open = ui.drop_down(
                    "project",
                    240.0,
                    |ui| ui.button(120.0, "Atlas"),
                    |ui| {
                        ui.enter(Entry::new("Find", 200.0), query);
                        let picked = ui.button(120.0, "Pick");
                        *chosen += usize::from(picked);
                        picked
                    },
                );
                ui.space(300.0);
                ui.button(120.0, "Beside");
            });
        });
        bench.press("Atlas");
        assert!(bench.app().state.2);
        bench.press("Find");
        bench.type_text("sea");
        assert_eq!(bench.app().state.0, "sea");
        let (opener, pick) = (bench.part("Atlas").rect, bench.part("Pick").rect);
        assert!(pick.y > opener.bottom());
        bench.press("Pick");
        assert!(!bench.app().state.2 && !bench.has("Pick"));
        assert_eq!(bench.app().state.1, 1);
        bench.press("Atlas");
        bench.press("Atlas");
        assert!(!bench.has("Pick"), "the button puts it away");
        bench.press("Atlas");
        let beside = bench.part("Beside").rect.center();
        bench.click(beside);
        assert!(!bench.has("Pick"), "a press beside puts it away");
        // From the keyboard, all of it.
        bench.focus("Atlas");
        bench.key(Shortcut::Plain, Key::Enter);
        let on = |bench: &Bench<_>| bench.focused().map(|part| part.name.clone());
        assert_eq!(on(&bench).as_deref(), Some("Find"));
        bench.key(Shortcut::Plain, Key::Tab);
        assert_eq!(on(&bench).as_deref(), Some("Pick"));
        bench.key(Shortcut::Plain, Key::Escape);
        assert!(!bench.has("Pick"));
        assert_eq!(on(&bench).as_deref(), Some("Atlas"));
    });
}

#[test]
fn a_chip_counts_and_two_joined_tools_answer_apart() {
    use crate::app::hosted::{Chip, SplitTool};
    use crate::components::menu::MenuRow;
    on_each(|setup| {
        #[derive(Default)]
        struct Seen {
            shown: bool,
            turned: usize,
            chosen: Vec<String>,
            wide: (f32, f32),
        }
        let mut bench = setup().page(Seen::default(), |seen, ctx| {
            ctx.body(false, |ui| {
                let done = Chip::new("Completed").named("Show completed").count("12");
                let sort = SplitTool {
                    icon: Icon::Grid,
                    label: "Recent",
                    name: "Sort by Recent",
                    tooltip: "Choose the order",
                    end: (Icon::Close, "Newest first", "Turn it round"),
                    least: 132.0,
                };
                seen.wide = (ui.chip_width(done), ui.split_tool_width(sort));
                ui.row(|ui| {
                    if ui.chip_with(done, seen.shown) {
                        seen.shown = !seen.shown;
                    }
                    let mut turned = false;
                    let items = [MenuRow::new("name", "By name").named("Sort by name").into()];
                    let chosen = ui.menu("sort", &items, |ui| {
                        let pressed = ui.split_tool(sort);
                        turned = pressed.end;
                        pressed.main
                    });
                    seen.turned += usize::from(turned);
                    seen.chosen.extend(chosen);
                });
            });
        });
        let chip = bench.part("Show completed 12").clone();
        assert_eq!(chip.on, Some(false));
        let (main, end) = (
            bench.part("Sort by Recent").rect,
            bench.part("Newest first").rect,
        );
        let wide = bench.app().state.wide;
        assert!((chip.rect.width - wide.0).abs() < 1.0);
        assert!((main.width + end.width - wide.1).abs() < 1.0);
        assert!((main.right() - end.x).abs() < 0.1);
        bench.press("Show completed 12");
        assert_eq!(bench.part("Show completed 12").on, Some(true));
        bench.press("Newest first");
        assert_eq!(bench.app().state.turned, 1);
        assert!(!bench.has("Sort by name"));
        bench.press("Sort by Recent");
        let row = bench.part("Sort by name").rect;
        assert!(row.y >= main.bottom() && row.x < main.right());
        let written = |row: &str| bench.drawn().iter().any(|line| line.words == row);
        assert!(written("By name") && !written("Sort by name"));
        bench.press("Sort by name");
        assert_eq!(bench.app().state.chosen, ["name"]);
        assert_eq!(bench.app().state.turned, 1);
    });
}

#[test]
fn a_setting_is_heard_around_its_control() {
    on_each(|setup| {
        let bench = setup().page((), |(), ctx| {
            ctx.body(false, |ui| {
                ui.setting_line("Backup", Some("Every night"), |ui| {
                    ui.action_chip_named(
                        "Run",
                        "Run the backup",
                        crate::components::ChipKind::Neutral,
                    );
                });
            });
        });
        let line = bench.part("Backup");
        assert_eq!(line.about.as_deref(), Some("Every night"));
        assert!(bench.has("Run the backup"));
    });
}

#[test]
fn a_slider_is_heard_while_it_moves_and_once_it_settles() {
    on_each(|setup| {
        let start = (20, Vec::new());
        let mut bench = setup().page(start, |(value, heard), ctx| {
            ctx.body(false, |ui| {
                let slid = ui.amount_live("Volume", *value, 0..=100, 5, |v| format!("{v}%"));
                if let Some(slid) = slid {
                    *value = slid.value;
                    heard.push(slid);
                }
                ui.button(90.0, "Beside");
            });
        });
        let track = bench.part("Volume").rect;
        let at = |share: f32| Point::new(track.x + track.width * share, track.center().y);
        bench.drag(at(0.2), at(0.6));
        let (value, heard) = &bench.app().state;
        assert!(*value > 20);
        assert!(heard.len() > 1 && !heard[0].settled);
        assert_eq!(heard.iter().filter(|slid| slid.settled).count(), 1);
        let last = heard.last().expect("it was heard");
        assert!(last.settled && last.value == *value);
    });
}

#[test]
fn a_settings_line_grows_with_its_words() {
    const LONG: &str = "Développer les RAW sans perte en PNG 16 bits, environ dix fois plus \
        lourds, puis garder l'original à côté pour pouvoir recommencer";
    on_each(|setup| {
        let bench = setup().size(320.0, 600.0).page((), |(), ctx| {
            ctx.body(false, |ui| {
                ui.switch_line("Short", None, true);
                ui.switch_line(LONG, None, true);
                ui.radio_line("One of them", Some(LONG), false);
                ui.setting_line("Folder", Some(LONG), |ui| {
                    ui.action_chip("Choose", crate::components::ChipKind::Neutral);
                });
            });
        });
        let drawn = bench.drawn();
        assert!(drawn.iter().all(|line| !line.words.contains('\u{2026}')));
        let tall = |name: &str| bench.part(name).rect;
        assert_eq!(tall("Short").height, 40.0);
        let (switch, radio, folder) = (tall(LONG), tall("One of them"), tall("Folder"));
        assert!(switch.height > 60.0, "{switch:?}");
        assert!(radio.height > 70.0, "{radio:?}");
        assert!(folder.height > 70.0, "{folder:?}");
        assert!(radio.y >= switch.bottom() - 0.5 && folder.y >= radio.bottom() - 0.5);
        let words = drawn
            .iter()
            .filter(|line| line.words.starts_with("Développer"));
        for (line, room) in words.zip([switch, radio, folder]) {
            assert!(line.rect.y >= room.y - 0.5 && line.rect.bottom() <= room.bottom() + 0.5);
        }
    });
}

#[test]
fn columns_wrap_too() {
    on_each(|setup| {
        let bench = setup().page((), |(), ctx| {
            ctx.body(false, |ui| {
                ui.region(330.0, 400.0, |ui| {
                    ui.wrapped(10.0, |ui| {
                        for name in ["One", "Two", "Three", "Four", "Five", "Six", "Seven"] {
                            ui.column(100.0, |ui| {
                                ui.button(100.0, name);
                                ui.label("under it");
                            });
                        }
                    });
                    ui.button(100.0, "After");
                });
            });
        });
        let at = |name: &str| bench.part(name).rect;
        let (one, four) = (at("One"), at("Four"));
        for (name, column) in [("Two", 1.0), ("Three", 2.0)] {
            assert_eq!(at(name).y, one.y);
            assert!((at(name).x - one.x - 110.0 * column).abs() < 0.1, "{name}");
        }
        assert_eq!(four.x, one.x);
        let under = bench.named("under it")[0].rect;
        assert!(four.y > under.bottom(), "{four:?} {under:?}");
        assert_eq!((at("Six").y, at("Seven").x), (four.y, one.x));
        assert!(at("After").y > at("Seven").bottom());
    });
}

#[test]
fn a_dialog_keeps_the_keyboard_and_is_heard_by_name() {
    on_each(|setup| {
        let mut bench = setup().page((true, 0), |(asking, left), ctx| {
            ctx.body(false, |ui| {
                ui.button(120.0, "Behind");
            });
            if *asking {
                let leave = ctx.dialog("quit", "Quit?", 300.0, |ui| {
                    ui.label("Your work is not saved.");
                    ui.button(120.0, "Save");
                    ui.button(120.0, "Discard");
                });
                *left += usize::from(leave);
            }
        });
        let mut met = Vec::new();
        for _ in 0..6 {
            bench.key(Shortcut::Plain, Key::Tab);
            met.push(bench.focused().map(|part| part.name.clone()));
            assert_eq!(bench.focus_faults(), [], "{met:?}");
        }
        let met: Vec<_> = met.iter().map(|name| name.as_deref()).collect();
        let round = [Some("Dismiss"), Some("Save"), Some("Discard")];
        assert_eq!(met, [round, round].concat());
        let dialog = bench.part("Quit?");
        assert_eq!(dialog.kind, Kind::Dialog);
        let save = bench.part("Save").rect;
        assert!(dialog.rect.contains(save.center()));
        bench.key(Shortcut::Plain, Key::Escape);
        assert_eq!(bench.app().state.1, 1);
    });
}

#[test]
fn a_picture_marks_a_menu_row_and_shows_large_in_a_tip() {
    on_each(|setup| {
        use crate::app::hosted::Image;
        use crate::components::menu::{MenuRow, RowMark};
        let image = Image::new(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255]).expect("two pixels");
        let mut bench = setup().page(image, |image, ctx| {
            ctx.body(false, |ui| {
                let items = [MenuRow::new("pen", "Pen")
                    .mark(RowMark::Picture(image))
                    .into()];
                ui.menu("add", &items, |ui| ui.button(90.0, "Add"));
                ui.tip_picture(rect_of(40.0, 200.0, 30.0, 30.0), "A pen", image, 160.0);
            });
        });
        assert!(bench.pictures().is_empty());
        bench.press("Add");
        let row = bench.part("Pen").rect;
        let [mark] = bench.pictures() else {
            panic!("{:?}", bench.pictures());
        };
        // Not stretched, and inside its row.
        assert!((mark.rect.width - 2.0 * mark.rect.height).abs() < 0.01);
        assert!(mark.rect.x >= row.x && mark.rect.right() < row.right());
        bench.press("Add");
        assert!(bench.pictures().is_empty());
        bench.point_at(Point::new(50.0, 210.0));
        for _ in 0..4 {
            bench.step_after(0.5);
        }
        assert!(bench.shows("A pen"));
        let [large] = bench.pictures() else {
            panic!("{:?}", bench.pictures());
        };
        assert_eq!((large.rect.width, large.rect.height), (160.0, 80.0));
    });
}

#[test]
fn pictures_fingers_keys_and_the_screen_are_the_benchs_too() {
    on_each(|setup| {
        use crate::app::hosted::Image;
        use crate::surface::Pictures;
        #[derive(Default)]
        struct Stage {
            image: Option<Image>,
            zoom: f32,
            full: bool,
            down: Vec<bool>,
            pressed: usize,
        }
        let state = Stage {
            image: Image::new(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255]).map(Image::crisp),
            zoom: 1.0,
            ..Stage::default()
        };
        let mut bench = setup().page(state, |stage, ctx| {
            stage.full = ctx.fullscreen();
            let moves = ctx.key_moves();
            stage.down.extend(moves.iter().map(|moved| moved.down));
            ctx.body(false, |ui| {
                stage.pressed += usize::from(ui.button(80.0, "Copy"));
                if let Some(image) = &stage.image {
                    let at = rect_of(40.0, 100.0, 60.0, 30.0);
                    stage.zoom *= ui.grab_target(at, "Picture").zoom;
                    ui.image_at(at, image);
                    if stage.pressed == 1 {
                        stage.pressed += 1;
                        ctx.copy_image(image);
                    }
                }
            });
        });
        let [picture] = bench.pictures() else {
            panic!("{:?}", bench.pictures());
        };
        assert_eq!(picture.rect, rect_of(40.0, 100.0, 60.0, 30.0));
        assert!(picture.crisp);
        let part = bench.part("Copy");
        bench.press_aloud(&part);
        let copied = bench.copied_image().map(Image::pixels);
        assert_eq!(copied, Some(&[255, 0, 0, 255, 0, 0, 255, 255][..]));
        bench.point_at(Point::new(60.0, 110.0));
        bench.pinch(1.5);
        assert!((bench.app().state.zoom - 1.5).abs() < 0.01);
        bench.app_mut().state.down.clear();
        bench.key_down(Key::A);
        assert_eq!(bench.app().state.down, [true]);
        bench.key_up(Key::A);
        assert_eq!(bench.app().state.down, [true, false]);
        assert!(!bench.app().state.full);
        bench.fullscreen(true);
        assert!(bench.app().state.full);
        assert!(bench
            .font_families()
            .values()
            .any(|fonts| !fonts.is_empty()));
    });
}

#[test]
fn frames_come_as_far_apart_as_a_test_says() {
    on_each(|setup| {
        let mut bench = setup().page(0.0_f64, |time, ctx| *time = ctx.now());
        let start = bench.app().state;
        for _ in 0..30 {
            bench.step_after(1.0 / 30.0);
        }
        assert!((bench.app().state - start - 1.0).abs() < 1e-6);
    });
}

#[test]
fn keys_held_within_one_frame_and_the_end_are_told() {
    on_each(|setup| {
        struct Keys(
            Vec<(Key, bool)>,
            std::sync::Arc<std::sync::atomic::AtomicBool>,
        );
        impl App for Keys {
            fn frame(&mut self, ctx: &Context<'_>) {
                let moves = ctx.key_moves();
                let down = moves.iter().filter(|moved| moved.down);
                self.0.extend(down.map(|moved| (moved.key, moved.shift)));
            }
            fn on_exit(&mut self) {
                self.1.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        let ended = std::sync::Arc::default();
        let mut bench = setup().start(|_| Keys(Vec::new(), std::sync::Arc::clone(&ended)));
        assert_eq!(bench.focused(), None);
        bench.at_once(|bench| {
            bench.key(Shortcut::Shift, Key::A);
            bench.key(Shortcut::Plain, Key::B);
        });
        assert_eq!(bench.app().0, [(Key::A, true), (Key::B, false)]);
        bench.exit();
        assert!(ended.load(std::sync::atomic::Ordering::Relaxed));
    });
}
