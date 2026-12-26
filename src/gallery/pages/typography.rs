use crate::app::hosted::{Span, Ui};
use crate::design::icons::Icon;
use crate::design::typography::{Token, ALL_TOKENS};
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};
use crate::surface::{Ink, Style};

pub(super) const PAGE: Page = Page {
    id: "typography",
    title: "Typography",
    group: Group::Foundations,
    icon: Icon::TypeT,
    summary: "Text is set by role, not by size: pick the Token that says what the text \
              IS. There are exactly four sizes; roles differ by weight, tracking, case \
              and color. A `Style` is the same choice for words painted on a `Canvas`.",
    api: &[
        "design::typography::Token",
        "design::typography::ALL_TOKENS",
        "design::typography::SIZES",
        "surface::Style",
        "Ui::text",
        "Ui::text_in",
        "Ui::text_in_face",
        "Ui::label",
        "Ui::prose",
        "Ui::prose_width",
        "app::hosted::Span",
        "Ui::written",
        "Ui::written_in",
        "Ui::passage",
        "Ui::passage_at",
        "app::hosted::Passage",
        "Ui::text_at",
        "Ui::measure",
        "Ui::text_height",
        "Ui::text_size",
        "Ui::output",
        "Ui::link",
        "Ui::open_url",
        "Context::add_face",
    ],
    egui: &[],
    accessibility: &[
        "Sizes are logical points: they scale with the person's zoom and the OS.",
        "Overline and Caption are for labels, never for sentences someone must read.",
        "Words put at a place (`text_at`, `passage_at`) are not read aloud: the part they \
         are on must carry them in its name.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "roles",
            title: "Every role",
            about: "Each token with its name, size and weight, set in itself.",
            run: Part(roles),
        },
        Example {
            id: "rich",
            title: "On a page",
            about: "`text` sets a line in its role, and `text_in` in an ink of your choice.",
            run: Part(rich),
        },
        Example {
            id: "prose",
            title: "Prose with links",
            about: "Spans change ink, weight and face on the way. The answer is the link clicked.",
            run: Part(prose),
        },
        Example {
            id: "written",
            title: "Text from outside",
            about: "A file's name or a message may be in any script: `written` sets what the \
                    usual faces do not have.",
            run: Part(written),
        },
        Example {
            id: "output",
            title: "What a program printed",
            about: "Letters of one width that wrap and can be selected.",
            run: Part(output),
        },
    ],
    source: include_str!("typography.rs"),
};

// example: roles
fn roles(ui: &mut Ui<'_>, _state: &mut State) {
    ui.grid("roles", 3, (24.0, 10.0), |ui| {
        for token in ALL_TOKENS {
            let spec = token.spec();
            ui.text(Token::Mono, spec.name);
            ui.text(Token::Caption, format!("{} pt", spec.size));
            ui.text(token, "Sphinx of black quartz");
            ui.next_row();
        }
    });
}
// end

// example: rich
fn rich(ui: &mut Ui<'_>, _state: &mut State) {
    ui.text(Token::CardTitle, "Weekly report");
    ui.text(Token::Body, "Twelve apps built, none failing.");
    ui.text_in(Token::Metadata, "One took longer than usual.", Ink::WARN);
    ui.link("Read the log", "https://example.com/log");
}
// end

// example: prose
fn prose(ui: &mut Ui<'_>, state: &mut State) {
    let spans = [
        Span::new("Run ", Ink::STRONG),
        Span::new("cargo test", Ink::STRONG).mono(),
        Span::new(" before you ", Ink::STRONG),
        Span::new("publish", Ink::STRONG).strong(),
        Span::new(", or read ", Ink::STRONG),
        Span {
            link: Some(0),
            underline: true,
            ..Span::new("the guide", Ink::ACCENT)
        },
        Span::new(".", Ink::STRONG),
    ];
    if ui.prose(Token::Body, &spans, false) == Some(0) {
        *state.count("guide read", 0) += 1;
    }
    let read = *state.count("guide read", 0);
    ui.text(Token::Metadata, format!("Guide opened {read} times"));
}
// end

// example: written
fn written(ui: &mut Ui<'_>, _state: &mut State) {
    for name in ["Doğum günü.jpg", "Рецепты.txt", "שלום.md"] {
        ui.written(name);
    }
    let (wide, _) = ui.measure(Style::Body, 1.0, "Doğum günü.jpg");
    ui.text(
        Token::Metadata,
        format!("The first is {wide:.0} points wide."),
    );
}
// end

// example: output
fn output(ui: &mut Ui<'_>, _state: &mut State) {
    let spans = [
        Span::new("   Compiling axui\n", Ink::DIM),
        Span::new("    Finished", Ink::GOOD).strong(),
        Span::new(" in 4.2 s", Ink::STRONG),
    ];
    ui.output(1.0, &spans);
}
// end
