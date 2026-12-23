//! Where egui would lay something out differently from what the interface
//! promises on every backend.
use crate::app::hosted::backend::Parts;
use crate::components::told::so_far;
use egui::{Align, Layout, Vec2};

/// Marks a part that floats and yet is as wide as it was made.
const SET_WIDTH: &str = "axui.set-width";

/// Marks a part that slides sideways, to whatever is in it.
const SLIDES: &str = "axui.slides";

/// Draws what is in a dialog or a sheet, which has the width it was given.
pub fn of_set_width(ui: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui)) {
    marked(ui, SET_WIDTH, draw);
}
/// Draws what slides sideways, and so is as wide as it needs.
pub fn sliding(ui: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui)) {
    marked(ui, SLIDES, draw);
}
fn marked(ui: &mut egui::Ui, mark: &str, draw: impl FnOnce(&mut egui::Ui)) {
    let marked = egui::UiStackInfo::default().with_tag(mark);
    let part = egui::UiBuilder::new().ui_stack_info(marked);
    ui.scope_builder(part.layout(*ui.layout()), draw);
}
/// Whether the part being drawn may become as wide as its content.
fn grows(ui: &egui::Ui) -> bool {
    for part in ui.stack().iter() {
        if part.tags().contains(SLIDES) {
            return true;
        }
        if part.tags().contains(SET_WIDTH) {
            return false;
        }
    }
    ui.layer_id().order != egui::Order::Background
}

/// Draws one part of a page. What of it is wider than its room sticks out, as
/// egui has it, but no longer widens the page for everything after it. A row
/// may grow, since its next part goes after this one, and so may what slides
/// or floats over the page.
pub fn contained(ui: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui)) {
    if grows(ui) || ui.layout().is_horizontal() || ui.is_sizing_pass() {
        draw(ui);
        return;
    }
    let room = ui.available_rect_before_wrap();
    let whole = egui::UiBuilder::new().max_rect(room).layout(*ui.layout());
    let mut part = ui.new_child(whole);
    draw(&mut part);
    let mut used = part.min_rect();
    used.min.x = used.left().clamp(room.left(), room.right());
    used.max.x = used
        .right()
        .clamp(used.left(), room.right().max(used.left()));
    ui.advance_cursor_after_rect(used);
}

/// How tall a row was, to stand its parts on its middle from the first.
#[derive(Clone, Copy)]
struct Level {
    height: f32,
    /// The height it last began lower with, to see whether that was enough: that
    /// of its tallest part, as far as parts can be told apart.
    tried: Option<f32>,
}

/// Lays `draw` out as one row, each part on the middle of its height.
///
/// egui centres a part on the row as it is so far, so what comes before a
/// taller part is left standing high. This row starts out as tall as it was
/// the last time, and has the page drawn again at once when it was wrong.
pub fn row(ui: &mut egui::Ui, from_the_end: bool, draw: &mut dyn FnMut(&mut dyn Parts)) {
    let least = ui.spacing().interact_size.y;
    let id = ui.id().with(("axui.row", ui.next_auto_id()));
    let known = match strip(ui) {
        Some(height) => Level {
            height,
            tried: None,
        },
        None => ui.data(|d| d.get_temp::<Level>(id)).unwrap_or(Level {
            height: least,
            tried: None,
        }),
    };
    let layout = if from_the_end || ui.layout().prefer_right_to_left() {
        Layout::right_to_left(Align::Center)
    } else {
        Layout::left_to_right(Align::Center)
    };
    let size = Vec2::new(ui.available_size_before_wrap().x, known.height);
    let met = so_far(ui);
    let end = end_below(ui).unwrap_or(ui.available_rect_before_wrap().bottom());
    let row = ui
        .allocate_ui_with_layout(size, layout, |ui| {
            let key = ui.unique_id().with("axui.row.end");
            ui.data_mut(|d| d.insert_temp(key, end));
            draw(ui);
            // Another page's part may have this id next, and would take the row
            // for the one it stands in.
            ui.data_mut(|d| d.remove::<f32>(key));
        })
        .response;
    if strip(ui).is_some() {
        return;
    }
    let height = row.rect.height();
    let tallest = tallest_since(ui, met, &row).max(least);
    let near = |a: f32, b: f32| (a - b).abs() <= 0.5;
    let now = if height > known.height + 0.5 {
        // It is exactly this tall: it began lower and grew. Or a part in it did,
        // which stood on the wrong middle until then.
        Level { height, ..known }
    } else if tallest < height - 0.5 && !known.tried.is_some_and(|tried| near(tried, tallest)) {
        // It cannot be told to shrink, only begun lower. It grows from there
        // when that was too low.
        Level {
            height: tallest,
            tried: Some(tallest),
        }
    } else {
        known
    };
    ui.data_mut(|d| d.insert_temp(id, now));
    if (now.height - known.height).abs() > 0.5 {
        crate::components::draw_again(ui.ctx(), "a row found its height");
    }
}

/// Lays `draw` out in lines, each part on the middle of its line.
///
/// egui centres a part on the line as it is so far, as in a row, and a line is
/// never lower than the one before it. So they begin as tall as it takes for
/// every line that a small part begins.
pub fn wrapped(ui: &mut egui::Ui, gap: Option<f32>, draw: &mut dyn FnMut(&mut dyn Parts)) {
    // No taller than a strip it is put in, which may be a low one.
    let least = ui.spacing().interact_size.y;
    let least = strip(ui).map_or(least, |height| least.min(height));
    let id = ui.id().with(("axui.wrapped", ui.next_auto_id()));
    let known = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(least);
    let layout = if ui.layout().prefer_right_to_left() {
        Layout::right_to_left(Align::Center)
    } else {
        Layout::left_to_right(Align::Center)
    };
    let met = so_far(ui);
    let size = Vec2::new(ui.available_size_before_wrap().x, known);
    let whole = ui
        .allocate_ui_with_layout(size, layout.with_main_wrap(true), |ui| {
            if let Some(gap) = gap {
                ui.spacing_mut().item_spacing = Vec2::splat(gap);
            }
            draw(ui);
        })
        .response;
    let needed = begins(&parts_since(ui, met, &whole), known, least);
    if (needed - known).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, needed));
        crate::components::draw_again(ui.ctx(), "the lines of a row found their height");
    }
}

/// How tall the first line has to begin for the small parts of every line to be
/// on its middle: as tall as the tallest line that begins with a lower part.
///
/// Words that begin a line fill it, so a first part of just the `known` height
/// may be a lower one: it is judged by the rest of its line.
fn begins(parts: &[egui::Rect], known: f32, least: f32) -> f32 {
    let mut height = least;
    let (mut first, mut rest, mut bottom) = (f32::INFINITY, 0.0_f32, f32::NEG_INFINITY);
    let mut close = |first: f32, rest: f32| {
        if first < rest - 0.5 || (first - known).abs() < 0.5 {
            height = height.max(rest);
        }
    };
    for part in parts {
        if part.top() >= bottom - 0.5 {
            close(first, rest);
            (first, rest) = (part.height(), 0.0);
        } else {
            rest = rest.max(part.height());
        }
        bottom = bottom.max(part.bottom());
    }
    close(first, rest);
    height
}

/// The height of the strip a row is put in, when that is given: all of it is the
/// row's, whose parts stand on the middle of the strip from the first. Rows in
/// one of these rows have to find theirs.
fn strip(ui: &egui::Ui) -> Option<f32> {
    let centred = ui.layout().is_horizontal() && ui.layout().vertical_align() == Align::Center;
    let given = centred && !ui.layout().main_wrap() && end_below(ui).is_none();
    given.then(|| ui.available_rect_before_wrap().height())
}

/// Where the page around a row ends, for a part of that row. The row's own room
/// is only as tall as it was, and a part that filled that would hold it there.
pub fn end_below(ui: &egui::Ui) -> Option<f32> {
    if !ui.layout().is_horizontal() {
        return None;
    }
    let key = ui.unique_id().with("axui.row.end");
    ui.data(|d| d.get_temp(key))
}

/// The height of the tallest part that came after the first `met` and lies in
/// `row`. What scrolls or was cut off in it does not.
fn tallest_since(ui: &egui::Ui, met: usize, row: &egui::Response) -> f32 {
    let parts = parts_since(ui, met, row);
    parts.iter().map(egui::Rect::height).fold(0.0, f32::max)
}
/// Where the parts are that came after the first `met` and lie in `row`.
fn parts_since(ui: &egui::Ui, met: usize, row: &egui::Response) -> Vec<egui::Rect> {
    let around = row.rect.expand(0.5);
    ui.ctx().viewport(|v| {
        let parts = v.this_pass.widgets.get_layer(ui.layer_id()).skip(met);
        parts
            .filter(|part| part.id != row.id && around.contains_rect(part.rect))
            .map(|part| part.rect)
            .collect()
    })
}

/// Draws the button that something drops from, and answers its place and whether
/// it was pressed. In a row that wraps it is a part of that row like any other: a
/// room of its own would begin in what is left of a line and not move down whole.
pub fn opener(
    ui: &mut egui::Ui,
    key: (&str, &str),
    draw: &mut dyn FnMut(&mut dyn Parts) -> bool,
) -> (egui::Response, bool) {
    if !ui.layout().main_wrap() {
        let drawn = ui.push_id(key, |ui| ui.scope(|ui| draw(ui)).inner);
        return (drawn.response, drawn.inner);
    }
    let layer = ui.layer_id();
    let met = so_far(ui);
    let pressed = draw(ui);
    let place = ui.ctx().viewport(|v| {
        let parts = v.this_pass.widgets.get_layer(layer).skip(met);
        parts
            .map(|part| part.rect)
            .reduce(|all, rect| all.union(rect))
    });
    let place = place.unwrap_or_else(|| ui.cursor());
    let id = ui.id().with(key);
    (ui.interact(place, id, egui::Sense::hover()), pressed)
}

/// Draws parts whose state goes with `key`, where they would be without it.
pub fn keyed(ui: &mut egui::Ui, key: &str, draw: &mut dyn FnMut(&mut dyn Parts)) {
    let mut part = ui.new_child(egui::UiBuilder::new().id_salt(key));
    draw(&mut part);
    let used = part.min_rect();
    // The space that is left after its last part, which may have none.
    let next = part.cursor();
    let (layout, before) = (*ui.layout(), ui.spacing().item_spacing);
    let after = &mut ui.spacing_mut().item_spacing;
    if !layout.is_horizontal() {
        after.y = next.top() - used.bottom();
    } else if !layout.main_wrap() {
        after.x = if layout.prefer_right_to_left() {
            used.left() - next.right()
        } else {
            next.left() - used.right()
        };
    }
    ui.advance_cursor_after_rect(used);
    ui.spacing_mut().item_spacing = before;
}

/// Adds `text` to `job` with its tabs reaching the next stop. `column` is how
/// many characters the line has before it.
pub fn with_tabs(
    job: &mut egui::text::LayoutJob,
    text: &str,
    format: &egui::TextFormat,
    column: &mut usize,
) {
    /// The toolkit's own tabs are always this many spaces wide.
    const STOP: usize = egui::epaint::text::TAB_SIZE;
    let mut from = 0;
    for (at, letter) in text.char_indices() {
        let short = *column % STOP;
        match letter {
            '\n' => *column = 0,
            '\t' if short > 0 => {
                if from < at {
                    job.append(&text[from..at], 0., format.clone());
                }
                // Narrower in a smaller size: nothing of it is seen but that.
                let mut tab = format.clone();
                tab.font_id.size *= (STOP - short) as f32 / STOP as f32;
                job.append("\t", 0., tab);
                from = at + 1;
                *column += STOP - short;
            }
            '\t' => *column += STOP,
            _ => *column += 1,
        }
    }
    if from < text.len() {
        job.append(&text[from..], 0., format.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::hosted::Ui;
    use crate::design::icons::Icon;
    use crate::design::typography::Token;

    /// A page that is part egui still puts a row in a strip of its own.
    #[test]
    fn a_row_keeps_to_a_low_strip_of_the_page() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        ctx.options_mut(|options| options.max_passes = 1.try_into().expect("not zero"));
        let mut heights = Vec::new();
        for pass in 0..8 {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    // The least height of a row, lower than the strip and higher.
                    ui.spacing_mut().interact_size.y = if pass < 4 { 18.0 } else { 36.0 };
                    let strip =
                        egui::Rect::from_min_size(ui.min_rect().min, Vec2::new(600.0, 30.0));
                    let across = Layout::left_to_right(Align::Center);
                    let whole = egui::UiBuilder::new().max_rect(strip).layout(across);
                    let mut strip = ui.new_child(whole);
                    Ui::from(&mut strip).trailing(|ui| {
                        ui.text_in(Token::Metadata, "4 entities", crate::surface::Ink::DIM);
                        ui.group_rule();
                        ui.icon_button(Icon::Close, "Close", "Close");
                    });
                    heights.push(strip.min_rect().height());
                });
            });
        }
        assert!(heights.iter().all(|&height| height <= 30.5), "{heights:?}");
    }

    #[test]
    fn lines_that_wrap_keep_to_a_low_strip_too() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        for _ in 0..3 {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let top = ui.cursor().top();
                    Ui::from(&mut *ui).line(600.0, 24.0, |ui| {
                        ui.wrapped(6.0, |ui| {
                            ui.text_in(Token::Metadata, "4 entities", crate::surface::Ink::DIM);
                            ui.region(20.0, 20.0, |ui| ui.space(1.0));
                        });
                    });
                    let height = ui.cursor().top() - top - ui.spacing().item_spacing.y;
                    assert!((height - 24.0).abs() < 0.5, "{height}");
                });
            });
        }
    }

    /// Words fill the line they begin, so their height says nothing of their own.
    #[test]
    fn words_that_begin_a_line_let_it_find_its_height_once() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut passes = 0;
        for _ in 0..4 {
            let out = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    Ui::from(ui).wrapped(6.0, |ui| {
                        ui.text_in(Token::Metadata, "Along", crate::surface::Ink::DIM);
                        ui.region(20.0, 60.0, |ui| ui.space(1.0));
                    });
                });
            });
            passes = out.platform_output.num_completed_passes;
        }
        assert_eq!(passes, 1, "it is still looking for its height");
    }

    /// Two pages in turn may give their parts the same ids.
    #[test]
    fn a_row_leaves_nothing_behind_for_the_next_page() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        for first in [true, true, false] {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut part = ui.new_child(egui::UiBuilder::new().id_salt("same"));
                    let mut within = None;
                    if first {
                        row(&mut part, false, &mut |_| ());
                    } else {
                        part.horizontal(|ui| within = end_below(ui));
                    }
                    assert_eq!(within, None);
                });
            });
        }
    }
}
