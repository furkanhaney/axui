//! Where egui would lay something out differently from what the interface
//! promises on every backend.
use crate::app::hosted::backend::Parts;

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
