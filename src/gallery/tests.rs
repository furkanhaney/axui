use std::collections::BTreeSet;

use super::*;
use crate::app::hosted::{App, Unseen};
use crate::app::runtime::AppSpec;
use crate::design::theme::Theme;

#[test]
fn every_example_shows_its_own_function() {
    for page in pages() {
        for example in page.examples {
            let source = page
                .source_of(example)
                .unwrap_or_else(|| panic!("{}: no fence for example {}", page.id, example.id));
            assert!(
                source.starts_with(&format!("fn {}(", example.id)),
                "{}: the {} fence must hold exactly its function, got:\n{source}",
                page.id,
                example.id
            );
        }
    }
}

#[test]
fn ids_and_icons_are_distinct() {
    let mut ids = BTreeSet::new();
    let mut icons = BTreeSet::new();
    for page in pages() {
        assert!(ids.insert(page.id), "two pages are called {}", page.id);
        assert!(
            icons.insert(page.icon.name()),
            "{} reuses the icon {}",
            page.id,
            page.icon.name()
        );
        let mut examples = BTreeSet::new();
        for example in page.examples {
            assert!(
                examples.insert(example.id),
                "{}: {} twice",
                page.id,
                example.id
            );
        }
        assert!(!page.examples.is_empty(), "{} shows nothing", page.id);
        assert!(!page.api.is_empty(), "{} documents no API", page.id);
    }
}

/// One page with all its parts, or one of its examples that needs a window.
struct Shown<'a> {
    page: &'static Page,
    window: Option<fn(&Context<'_>, &mut State)>,
    theme: Theme,
    state: &'a mut State,
}

impl App for Shown<'_> {
    fn frame(&mut self, ctx: &Context<'_>) {
        ctx.set_theme(self.theme);
        if let Some(run) = self.window {
            return run(ctx, self.state);
        }
        ctx.scroll(self.page.id, false, |ui| {
            if let Some(playground) = self.page.playground {
                ui.keyed("playground", |ui| playground(ui, self.state));
            }
            for example in self.page.examples {
                if let Run::Part(run) = example.run {
                    ui.keyed(example.id, |ui| run(ui, self.state));
                }
            }
        });
    }
}

/// Every page, examples and playground, in every theme, two frames each (the
/// kit's own layout and accessibility asserts fire on real frames).
pub(crate) fn draw_everything(mut frame: impl FnMut(&mut dyn App)) {
    let mut state = State::default();
    for theme in Theme::ALL {
        for page in pages() {
            let windows = page
                .examples
                .iter()
                .filter_map(|example| match example.run {
                    Run::Window(run) => Some(run),
                    Run::Part(_) => None,
                });
            for window in std::iter::once(None).chain(windows.map(Some)) {
                let state = &mut state;
                let mut shown = Shown {
                    page,
                    window,
                    theme,
                    state,
                };
                frame(&mut shown);
                frame(&mut shown);
            }
        }
    }
}

#[test]
fn every_page_draws_in_every_theme() {
    let window = Unseen::new(&AppSpec::default(), 1200.0, 900.0);
    draw_everything(|app| window.frame(app));
}

/// Public component functions (top-level `pub fn` in `src/components`) that no
/// page names in its `api`. A ratchet: a new component without a page raises
/// the count and fails; documenting one lowers it and asks you to lower this.
const UNDOCUMENTED_CEILING: usize = 0;

#[test]
fn undocumented_components_do_not_grow() {
    let documented: BTreeSet<&str> = pages()
        .iter()
        .flat_map(|page| page.api.iter().chain(page.egui))
        .filter_map(|path| path.rsplit("::").next())
        .collect();
    let mut public = BTreeSet::new();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/components");
    let mut dirs = vec![root];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).expect("components dir").flatten() {
            let path = entry.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if path.is_dir() {
                if name != "tests" {
                    dirs.push(path);
                }
                continue;
            }
            if !name.ends_with(".rs") || name.contains("test") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("source");
            for line in text.lines() {
                if let Some(rest) = line.strip_prefix("pub fn ") {
                    let fn_name: String = rest
                        .chars()
                        .take_while(|c| c.is_alphanumeric() || *c == '_')
                        .collect();
                    public.insert(fn_name);
                }
            }
        }
    }
    let missing: Vec<&String> = public
        .iter()
        .filter(|name| !documented.contains(name.as_str()))
        .collect();
    if missing.len() > UNDOCUMENTED_CEILING {
        panic!(
            "{} public component functions have no gallery page (ceiling {UNDOCUMENTED_CEILING}). \
             Document the new one: {missing:?}",
            missing.len()
        );
    }
    assert!(
        missing.len() == UNDOCUMENTED_CEILING,
        "only {} are undocumented now: lower UNDOCUMENTED_CEILING to match",
        missing.len()
    );
}

/// Methods of `Ui` and `Context` that no page names. A ratchet like the one
/// above.
const UNDOCUMENTED_METHODS: usize = 0;

#[test]
fn undocumented_methods_do_not_grow() {
    let documented: BTreeSet<&str> = pages()
        .iter()
        .flat_map(|page| page.api.iter().copied())
        .collect();
    let hosted = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/app");
    let mut files = vec![hosted.join("hosted.rs")];
    for entry in std::fs::read_dir(hosted.join("hosted")).expect("hosted dir") {
        files.push(entry.expect("entry").path());
    }
    let mut public = BTreeSet::new();
    for file in files.iter().filter(|file| file.is_file()) {
        let text = std::fs::read_to_string(file).expect("source");
        let mut of = None;
        for line in text.lines() {
            if line.starts_with("impl") {
                of = match line {
                    "impl Ui<'_> {" => Some("Ui"),
                    "impl Context<'_> {" => Some("Context"),
                    _ => None,
                };
            }
            if let (Some(of), Some(rest)) = (of, line.strip_prefix("    pub fn ")) {
                let name = rest.split(['(', '<']).next().unwrap_or_default();
                public.insert(format!("{of}::{name}"));
            }
        }
    }
    assert!(public.len() > 200, "found only {}", public.len());
    let missing: Vec<&String> = public
        .iter()
        .filter(|name| !documented.contains(name.as_str()))
        .collect();
    assert_eq!(
        missing.len(),
        UNDOCUMENTED_METHODS,
        "name these in the `api` of a gallery page, or lower the ceiling: {missing:?}"
    );
    let gone: Vec<&&str> = documented
        .iter()
        .filter(|name| name.starts_with("Ui::") || name.starts_with("Context::"))
        .filter(|name| !public.contains(**name))
        .collect();
    assert!(
        gone.is_empty(),
        "pages name methods that are gone: {gone:?}"
    );
}
