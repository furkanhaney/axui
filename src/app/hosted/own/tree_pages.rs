//! Pages with every part there is, for comparing what two backends say of them.
use crate::app::close_guard::{CloseChoice, ClosePrompt};
use crate::app::hosted::*;
use crate::components::chart::{ChartSpec, Series};
use crate::components::level::{Level, Step};
use crate::components::stat::Stat;
use crate::components::table::{Column, SortValue, Table};
use crate::components::{ChipKind, ToolbarActionKind};
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::surface::*;

type Page = Box<dyn FnMut(&Context<'_>)>;

fn body(mut draw: impl FnMut(&mut Ui<'_>) + 'static) -> Page {
    Box::new(move |ctx| ctx.body(false, |ui| draw(ui)))
}

pub fn all() -> Vec<(&'static str, Page)> {
    vec![
        ("words", body(words)),
        ("buttons", body(buttons)),
        ("rows", body(rows)),
        ("settings", body(settings)),
        ("numbers", body(numbers)),
        ("fields", body(fields)),
        ("pictures", body(pictures)),
        ("table", body(table)),
        ("nested", body(nested)),
        ("window", Box::new(window)),
        ("sheet", Box::new(sheet)),
        ("dialog", Box::new(dialog)),
        ("question", Box::new(question)),
    ]
}

fn words(ui: &mut Ui<'_>) {
    ui.label("Plain");
    ui.heading("Heading");
    ui.title("Title");
    ui.text(Token::Metadata, "Quiet");
    ui.written("Written");
    ui.section("Section");
    ui.section_long("Long section");
    ui.prose(
        Token::Body,
        &[
            Span::new("See ", Ink::STRONG),
            Span {
                link: Some(1),
                ..Span::new("the guide", Ink::ACCENT)
            },
            Span::new(" first.", Ink::STRONG),
        ],
        false,
    );
    ui.output(1.0, &[Span::new("one\ntwo", Ink::STRONG)]);
    ui.passage(&Passage::new("A passage", Token::Body, Ink::STRONG));
    ui.tag("12/12", Ink::GOOD);
    ui.fact("Size", "4 KB");
    ui.stats(&[Stat::new("5", "games"), Stat::new("2", "won")]);
    ui.shortcuts(&[("Ctrl+N", "New")]);
}

fn buttons(ui: &mut Ui<'_>) {
    ui.button(90.0, "Button");
    ui.primary(90.0, "Primary");
    ui.enabled(false, |ui| {
        ui.button(90.0, "Switched off");
    });
    ui.tool(
        Icon::Folder,
        "Open",
        "Open a file",
        ToolbarActionKind::Neutral,
    );
    ui.tool_toggle(Icon::Folder, "Wrap", "Wrap lines", true);
    ui.icon_button(Icon::Close, "Close it", "Closes it");
    ui.icon_toggle(Icon::Grid, "Grid", "As a grid", true);
    ui.icon_action(
        Icon::Close,
        "Remove",
        "Removes it",
        ToolbarActionKind::Neutral,
    );
    ui.tab("Tab", true);
    ui.link("A link", "https://example.com");
    ui.segments(&[("One", true), ("Two", false)]);
    ui.toggle_chip("Chip", true);
    ui.chip_with(Chip::new("Done").named("Show done").count("3"), true);
    ui.split_tool(SplitTool {
        icon: Icon::Grid,
        label: "Recent",
        name: "Sort by Recent",
        tooltip: "Choose the order",
        end: (Icon::Close, "Newest first", "Turn it round"),
        least: 100.0,
    });
    ui.action_chip("Act", ChipKind::Neutral);
    ui.action_chip_named("Export", "Export the settings", ChipKind::Neutral);
    ui.choice("Colour", &["Red", "Blue"], Some(1), "None");
    ui.footer("No", "Yes");
    ui.painted(40.0, 20.0, "Painted", |_, _, _| {});
    ui.painted_choice(40.0, 20.0, "Swatch", true, |_, _, _| {});
    ui.painted_card(90.0, 40.0, "Card", |_, _, _| {});
    ui.picture_card(
        (120.0, 90.0),
        "Picture card",
        "About it",
        true,
        |_, _, _| {},
    );
}

fn rows(ui: &mut Ui<'_>) {
    ui.list_item("Row", true);
    ui.list_item_noted(Icon::Folder, "Noted", "12", false);
    ui.nav_item(Icon::Folder, "Place", true);
    ui.handle(30.0, "Handle", &[], |ui| {
        ui.button(40.0, "On it");
    });
    ui.handle_choice(30.0, "Handled", true, &[], |ui| ui.label("Words on it"));
    let rect = ui.claim(200.0, 30.0);
    ui.piece(Piece::new(1, rect, "Piece").chosen(true), &[], |_, _| {});
    let mut width = 60.0;
    let divider = Divider {
        id: "divider",
        label: "Resize it",
        down: false,
        least: 20.0,
        most: 100.0,
    };
    ui.divider(rect, divider, &mut width);
    ui.ground("ground", &[], |ui, _| ui.label("On the ground"));
}

fn settings(ui: &mut Ui<'_>) {
    let mut on = true;
    ui.checkbox("Checkbox", &mut on);
    ui.switch("Switch", "What it does", &mut on);
    ui.setting("Setting", "About it", Some(("A note", true)), true);
    ui.switch_line("Switch line", Some("A hint"), false);
    ui.choice_line(
        "line",
        "Choice line",
        None,
        &[("Low", true), ("High", false)],
    );
    ui.setting_line("Setting line", Some("Why"), |ui| {
        ui.button(60.0, "Change");
    });
    ui.radio_line("Radio", None, true);
    ui.radio_line("Other radio", None, false);
    ui.slider_line("Slider line", &[(0.0, "Off"), (1.0, "On")], 1);
    ui.fold("Fold", &mut false, |_| {});
    ui.fold_with("Fold with", "3 hidden", &mut false, |_| {});
    ui.section_card(None, "Section card", |ui| ui.label("Inside"));
}

fn numbers(ui: &mut Ui<'_>) {
    ui.slider("Slider", &mut 2, 5);
    ui.amount("Amount", &mut 30, 0..=100, 5, |n| format!("{n} %"));
    ui.position("Position", &mut 20.0, 60.0, |at| format!("{at:.0} s"));
    ui.stops("Stops", &[(0.0, "Slow"), (1.0, "Fast")], 1);
    ui.number("Number", &mut 7, 1..=9, "px");
    ui.quantity("Quantity", &mut 2.5, 0.0..=10.0, 0.5, "kg");
    ui.color("Color", &mut [10, 20, 30]);
    ui.color_and_opacity("Clear color", &mut [10, 20, 30, 128]);
    let rect = ui.claim(100.0, 100.0);
    ui.meter(rect, "Meter", 30.0, 120.0, "Kilometres an hour");
    ui.spoken(rect, "Spoken");
    ui.progress(200.0, 0.4, "4 of 10");
    ui.spinner("Busy");
}

fn fields(ui: &mut Ui<'_>) {
    let mut text = "typed".to_owned();
    ui.entry(120.0, &mut text, "Entry", "A hint");
    ui.enter(Entry::new("Secret", 120.0).secret(), &mut text);
    ui.enter(Entry::new("Lines", 120.0).lines(3), &mut text);
    ui.field("Labelled", &mut text, 20);
    ui.search(&mut text, "Search it", false);
    let mut empty = String::new();
    ui.entry(120.0, &mut empty, "Empty", "Nothing yet");
    ui.region(300.0, 100.0, |ui| {
        ui.document(
            Document::new("document", "Document", 14.0),
            &mut text,
            &mut Caret::default(),
        );
    });
}

fn pictures(ui: &mut Ui<'_>) {
    ui.figure(60.0, 40.0, "Figure", |_, _| {});
    ui.fact_card(60.0, 40.0, "Fact card", |_, _| {});
    ui.drawing(60.0, 40.0, |_, _| {});
    let rect = ui.claim(200.0, 60.0);
    ui.picture(rect, "Picture", &mut |_| {});
    ui.target(rect, "Target");
    ui.part(rect, "Part");
    ui.thumbnail(rect, "Thumbnail", None, 'a');
    let read = Readout {
        name: "Readout",
        value: "42",
        inset: 4.0,
        radius: 4.0,
        font_size: 14.0,
        min_font_size: 8.0,
    };
    ui.readout(rect, read);
    let tile = Tile {
        label: "Tile",
        tone: Tone::Neutral,
        font_size: 14.0,
        radius: 4.0,
        selected: false,
    };
    ui.tile(rect, tile);
    let series = [Series {
        id: "Runs",
        samples: &[(0.0, 1.0), (1.0, 3.0)],
        color: None,
    }];
    let chart = ChartSpec {
        series: &series,
        x_label: &|x| format!("day {x:.0}"),
        caption: None,
        accessible_name: "Chart",
        compact: false,
        x_ticks: None,
    };
    ui.chart(120.0, false, &chart);
    let step = |open, label| Step { open, label };
    let level = Level {
        label: "LEVEL",
        level: 3,
        done: 5,
        total: 24,
        accessible_name: "Level 3, 5 of 24",
        steps: Some([step(true, "Back"), step(false, "Finish it")]),
    };
    let rect = ui.claim(380.0, 40.0);
    ui.level(rect, &level);
}

fn table(ui: &mut Ui<'_>) {
    let columns = vec![Column::new("Name", 100.0), Column::new("Size", 80.0)];
    let table = Table::new("table", columns)
        .sort(0, false)
        .selected(Some(1));
    let key = |row: usize, _| SortValue::from(row as f64);
    ui.table(table, 3, key, |ui, row, column| {
        ui.label(&format!("{row}/{column}"));
    });
}

fn nested(ui: &mut Ui<'_>) {
    ui.scroll("scroll", 60.0, |ui| {
        for row in 0..6 {
            ui.button(60.0, &format!("Row {row}"));
        }
    });
    ui.card(|ui| ui.label("On a card"));
    ui.tip("What it does", |ui| {
        ui.painted(30.0, 20.0, "Tipped", |_, _, _| {});
    });
    ui.grid("grid", 2, (8.0, 4.0), |ui| {
        ui.label("Cell");
        ui.label("Beside");
        ui.next_row();
    });
    ui.scroll("rows", 60.0, |ui| {
        ui.rows(20.0, 0.0, 100, |ui, row| ui.label(&format!("line {row}")));
    });
}

fn window(ctx: &Context<'_>) {
    let file = std::env::temp_dir().join("axui-tree-sidebar.toml");
    ctx.sidebar_file(&file);
    ctx.sidebar(
        "tree",
        0,
        &[(0, "Home", Icon::Folder), (1, "Work", Icon::Grid)],
    );
    ctx.action_bar("actions", |ui| {
        ui.search(&mut String::new(), "Find", false);
        ui.button(60.0, "New");
    });
    let tab = |label, selected, dirty| OpenTab {
        label,
        selected,
        dirty,
        mark: None,
    };
    let tabs = [tab("One.txt", true, false), tab("Two.txt", false, true)];
    ctx.document_tabs_with_add("tabs", &tabs, "New file", Default::default());
    ctx.side_panel("side", 150.0, |ui| ui.label("At the side"));
    ctx.bottom_panel("bottom", |ui| ui.label("Below"));
    ctx.body(false, |ui| ui.label("The page"));
    ctx.floating("floating", Place::BottomRight(8.0, 8.0), |ui| {
        ui.button(60.0, "Afloat");
    });
}

fn sheet(ctx: &Context<'_>) {
    ctx.body(false, |ui| {
        ui.button(90.0, "Under");
    });
    ctx.sheet("sheet", "Sheet", &mut true, |ui| {
        ui.button(90.0, "On it");
    });
}
fn dialog(ctx: &Context<'_>) {
    ctx.body(false, |ui| {
        ui.button(90.0, "Under");
    });
    ctx.dialog("dialog", "Dialog", 240.0, |ui| {
        ui.heading("Sure?");
        ui.footer("No", "Yes");
    });
}
fn question(ctx: &Context<'_>) {
    ctx.body(false, |ui| {
        ui.button(90.0, "Under");
    });
    let prompt = ClosePrompt::new("Quit?")
        .detail("Work is unsaved.")
        .choice(CloseChoice::Discard, "Discard")
        .choice(CloseChoice::Cancel, "Cancel")
        .primary(CloseChoice::Cancel);
    ctx.close_question(&prompt);
}
