use std::collections::BTreeSet;

use super::*;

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

/// Every page, examples and playground, in every theme, two frames each (the
/// kit's own layout and accessibility asserts fire on real frames).
#[test]
fn every_page_draws_in_every_theme() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let mut state = State::default();
    for theme in crate::design::theme::Theme::ALL {
        theme.apply(&ctx);
        for page in pages() {
            for _ in 0..2 {
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1200.0, 900.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            egui::ScrollArea::vertical().show(ui, |ui| {
                                if let Some(playground) = page.playground {
                                    ui.push_id("playground", |ui| playground(ui, &mut state));
                                }
                                for example in page.examples {
                                    ui.push_id(example.id, |ui| (example.run)(ui, &mut state));
                                }
                            });
                        });
                    },
                );
            }
        }
    }
}

/// Public component functions (top-level `pub fn` in `src/components`) that no
/// page names in its `api`. A ratchet: a new component without a page raises
/// the count and fails; documenting one lowers it and asks you to lower this.
const UNDOCUMENTED_CEILING: usize = 0;

#[test]
fn undocumented_components_do_not_grow() {
    let documented: BTreeSet<&str> = pages()
        .iter()
        .flat_map(|page| page.api.iter())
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
