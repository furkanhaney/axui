//! Where egui would lay something out differently from what the interface
//! promises on every backend.
use crate::app::hosted::backend::Parts;
use egui::{Align, Layout, Vec2};

/// How tall a row was, to stand its parts on its middle from the first.
#[derive(Clone, Copy)]
struct Level {
    height: f32,
    /// The tallest part met in it at that height, which tells when it may
    /// have become lower. Not known until it was drawn at that height once.
    tallest: Option<f32>,
}

/// Lays `draw` out as one row, each part on the middle of its height.
///
/// egui centres a part on the row as it is so far, so what comes before a
/// taller part is left standing high. This row starts out as tall as it was
/// the last time, and has the page drawn again at once when it was wrong.
pub fn row(ui: &mut egui::Ui, from_the_end: bool, draw: &mut dyn FnMut(&mut dyn Parts)) {
    let least = ui.spacing().interact_size.y;
    let id = ui.id().with(("axui.row", ui.next_auto_id()));
    let known = ui.data(|d| d.get_temp::<Level>(id)).unwrap_or(Level {
        height: least,
        tallest: None,
    });
    let layout = if from_the_end || ui.layout().prefer_right_to_left() {
        Layout::right_to_left(Align::Center)
    } else {
        Layout::left_to_right(Align::Center)
    };
    let size = Vec2::new(ui.available_size_before_wrap().x, known.height);
    let met = parts_so_far(ui);
    let end = end_below(ui).unwrap_or(ui.available_rect_before_wrap().bottom());
    let row = ui
        .allocate_ui_with_layout(size, layout, |ui| {
            let key = ui.id().with("axui.row.end");
            ui.data_mut(|d| d.insert_temp(key, end));
            draw(ui);
        })
        .response;
    let height = row.rect.height();
    let tallest = tallest_since(ui, met, &row);
    let now = match known.tallest {
        // It is exactly this tall: it began lower and grew.
        _ if height > known.height + 0.5 => Level {
            height,
            tallest: None,
        },
        // It cannot be told to shrink, only begun lower. It grows from there
        // when that was too low.
        Some(before) if (before - tallest).abs() > 0.5 => Level {
            height: tallest.max(least),
            tallest: None,
        },
        _ => Level {
            tallest: Some(tallest),
            ..known
        },
    };
    ui.data_mut(|d| d.insert_temp(id, now));
    if (now.height - known.height).abs() > 0.5 {
        ui.ctx().request_discard("a row found its height");
    }
}

/// Where the page around a row ends, for a part of that row. The row's own room
/// is only as tall as it was, and a part that filled that would hold it there.
pub fn end_below(ui: &egui::Ui) -> Option<f32> {
    if !ui.layout().is_horizontal() {
        return None;
    }
    let key = ui.id().with("axui.row.end");
    ui.data(|d| d.get_temp(key))
}

/// How many parts this layer has yet.
fn parts_so_far(ui: &egui::Ui) -> usize {
    let layer = ui.layer_id();
    ui.ctx()
        .viewport(|v| v.this_pass.widgets.get_layer(layer).count())
}
/// The height of the tallest part that came after the first `met` and lies in
/// `row`. What scrolls or was cut off in it does not.
fn tallest_since(ui: &egui::Ui, met: usize, row: &egui::Response) -> f32 {
    let around = row.rect.expand(0.5);
    ui.ctx().viewport(|v| {
        let parts = v.this_pass.widgets.get_layer(ui.layer_id()).skip(met);
        parts
            .filter(|part| part.id != row.id && around.contains_rect(part.rect))
            .map(|part| part.rect.height())
            .fold(0.0, f32::max)
    })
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
