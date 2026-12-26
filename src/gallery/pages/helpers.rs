use crate::app::hosted::{Context, Find, Key, Shortcut, Ui};
use crate::components::search::{fold, score_match};
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::{Part, Window};
use crate::gallery::{Example, Group, Page, State};
use crate::surface::{Canvas, Ink, Pictures};

pub(super) const PAGE: Page = Page {
    id: "helpers",
    title: "Keys, time and names",
    group: Group::Foundations,
    icon: Icon::Keyboard,
    summary: "What a page asks its window: which keys were pressed, what time it is, when \
              to draw again. And the names a screen reader gives to what a page paints \
              itself. A key that something else on the page needs, such as a field, does \
              not arrive.",
    api: &[
        "Context::consume",
        "app::hosted::Shortcut",
        "app::hosted::Key",
        "Context::input",
        "Context::typed",
        "Context::key_moves",
        "Context::key_held",
        "Context::held",
        "Context::typing",
        "Context::control_focused",
        "Context::focus_within",
        "Context::focused",
        "Context::release_keyboard",
        "Context::menu_open",
        "Context::modal_open",
        "Context::wheel",
        "Context::pointer_down",
        "Context::touched",
        "Context::now",
        "Context::repaint_after",
        "Context::waker",
        "Ui::now",
        "Ui::repaint",
        "Ui::repaint_after",
        "Ui::waker",
        "app::hosted::Waker",
        "Context::copy_text",
        "Ui::copy_text",
        "Context::copy_image",
        "Context::dropped_files",
        "Context::files_over",
        "Ui::spoken",
        "Ui::meter",
        "Ui::keyed",
        "Ui::unveiled",
        "components::search::fold",
        "components::search::fold_char",
        "components::search::score_match",
    ],
    egui: &[
        "components::a11y_label",
        "components::a11y_toggle",
        "components::a11y_switch",
        "components::a11y_combo",
        "components::a11y_text_field",
        "components::a11y_slider",
        "components::a11y_disclosure",
        "components::focus_ring",
        "components::focus_ring_at",
        "components::inputs::key_pressed",
        "components::inputs::escape_pressed",
        "components::inputs::enter_pressed",
        "components::selection::autoscroll_velocity",
        "components::selection::Selection",
        "components::selection::Marquee",
        "components::sheet::shown_this_frame",
        "components::no_thumbnails",
        "components::set_no_thumbnails",
    ],
    accessibility: &[
        "`spoken` reads what is drawn in a place as one label; `meter` says that it is a \
         measurement, and of how much.",
        "Everything painted through `Ui::painted` and its kin has a name and a focus ring \
         already.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "keys",
            title: "Keys",
            about: "Press Space, Ctrl+S or Escape. Each press is answered once.",
            run: Window(keys),
        },
        Example {
            id: "clock",
            title: "Time",
            about: "A page is drawn when something happens. One that moves by itself says \
                    when it wants to be drawn next.",
            run: Part(clock),
        },
        Example {
            id: "gauge",
            title: "A name for what is painted",
            about: "The bar is only paint until `meter` says what it measures.",
            run: Part(gauge),
        },
        Example {
            id: "fuzzy",
            title: "Fuzzy matching",
            about: "Type a query; `score_match` ranks the list ignoring accents and case.",
            run: Part(fuzzy),
        },
    ],
    source: include_str!("helpers.rs"),
};

// example: keys
fn keys(ctx: &Context<'_>, state: &mut State) {
    if ctx.consume(Shortcut::Command, Key::S) {
        *state.count("keys saved", 0) += 1;
    }
    if ctx.consume(Shortcut::Plain, Key::Space) {
        *state.count("keys space", 0) += 1;
    }
    ctx.scroll_column("page", 640.0, |ui| {
        let saved = *state.count("keys saved", 0);
        let space = *state.count("keys space", 0);
        ui.title("Press a key");
        ui.fact("Ctrl+S", &format!("{saved} times"));
        ui.fact("Space", &format!("{space} times"));
    });
}
// end

// example: clock
fn clock(ui: &mut Ui<'_>, _state: &mut State) {
    let seconds = ui.now();
    ui.text(Token::Display, format!("{seconds:.0} s"));
    ui.repaint_after(1.0);
}
// end

// example: gauge
fn gauge(ui: &mut Ui<'_>, _state: &mut State) {
    let room = ui.claim(240.0, 12.0);
    ui.paint(room, &mut |canvas: &mut dyn Canvas| {
        canvas.fill(room, 6.0, Ink::WELL);
        let mut full = room;
        full.width *= 0.6;
        canvas.fill(full, 6.0, Ink::ACCENT);
    });
    ui.meter(room, "Battery", 60.0, 100.0, "About four hours left");
}
// end

// example: fuzzy
fn fuzzy(ui: &mut Ui<'_>, state: &mut State) {
    let query = state.text("helpers-query");
    let find = Find {
        hint: "Try stg or dogacal",
        ..Find::new("Search names")
    };
    ui.find(260.0, find, query);
    let names = [
        "Settings",
        "Storage Tag",
        "App Settings",
        "Çalışma",
        "Doğa",
        "Gemdoku",
    ];
    let mut hits: Vec<(f32, &str)> = names
        .into_iter()
        .filter_map(|name| Some((score_match(name, query)?, name)))
        .collect();
    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, name) in hits {
        ui.list_item_with(Icon::Search, name, false);
    }
    ui.text(
        Token::Metadata,
        format!("fold(\"İstanbul\") is {}", fold("İstanbul")),
    );
}
// end
