//! Named editors for numbers and finite sets of choices.
//!
//! The application owns units, valid ranges and choice identities. Kit owns how
//! edits become values: displaying an imported value never repairs it, invalid
//! numeric input never reaches the model, and `changed` means an accepted edit.

use crate::components::labels::{A11y, Id, Placeholder};

// So an app writes `axui::components::inputs::Key::Tab` instead of naming `egui::Key` itself —
// the third door in `docs/egui.md`, the smallest of the three: the vocabulary is already
// here, only the path was missing.
pub use egui::{Key, Modifiers};

/// Was `key` pressed THIS frame? `Context::input` reads the frame egui is currently
/// running, so this only answers for a call made during or after that frame began — the
/// same rule as every other `ctx.input(..)` read in the kit.
pub fn key_pressed(ctx: &egui::Context, key: Key) -> bool {
    ctx.input(|input| input.key_pressed(key))
}

/// Was Escape pressed this frame — the "leave" key almost every sheet, modal and dialog
/// listens for.
pub fn escape_pressed(ctx: &egui::Context) -> bool {
    key_pressed(ctx, Key::Escape)
}

/// Was Enter pressed this frame — the "commit" key a single-line field listens for.
pub fn enter_pressed(ctx: &egui::Context) -> bool {
    key_pressed(ctx, Key::Enter)
}

/// A numeric editor with an explicit name, optional units and domain bounds.
pub struct NumberField<'a, T: egui::emath::Numeric> {
    value: &'a mut T,
    name: A11y<'a>,
    unit: &'a str,
    speed: f64,
    range: std::ops::RangeInclusive<f64>,
}

/// Start a numeric field. Integers step by one; fractional values by 0.01.
pub fn number_field<'a, T: egui::emath::Numeric>(
    value: &'a mut T,
    name: A11y<'a>,
) -> NumberField<'a, T> {
    NumberField {
        value,
        name,
        unit: "",
        speed: if T::INTEGRAL { 1.0 } else { 0.01 },
        range: T::MIN.to_f64()..=T::MAX.to_f64(),
    }
}

impl<'a, T: egui::emath::Numeric> NumberField<'a, T> {
    /// Unit shown beside the value and announced with its name, such as `m`.
    pub fn unit(mut self, unit: &'a str) -> Self {
        self.unit = unit;
        self
    }

    /// Drag and keyboard increment in domain units.
    pub fn speed(mut self, speed: f64) -> Self {
        assert!(speed.is_finite() && speed > 0.0);
        self.speed = speed;
        self
    }

    /// Bounds applied to accepted edits, never to an untouched imported value.
    pub fn range(mut self, range: std::ops::RangeInclusive<f64>) -> Self {
        assert!(range.start().is_finite() && range.end().is_finite());
        assert!(range.start() <= range.end());
        self.range = range;
        self
    }

    /// Draw the named field. Non-finite input and disabled edits are rejected.
    pub fn show(self, ui: &mut egui::Ui) -> egui::Response {
        ui.push_id(self.name.0, |ui| {
            ui.horizontal(|ui| {
                ui.label(self.name.0);
                let previous = *self.value;
                let mut edited = previous;
                let suffix = if self.unit.is_empty() {
                    String::new()
                } else {
                    format!(" {}", self.unit)
                };
                let mut response = ui.add(
                    egui::DragValue::from_get_set(|incoming| {
                        if let Some(value) = incoming.filter(|value| value.is_finite()) {
                            edited =
                                T::from_f64(value.clamp(*self.range.start(), *self.range.end()));
                        }
                        edited.to_f64()
                    })
                    .speed(self.speed)
                    .range(self.range.clone())
                    .clamp_existing_to_range(false)
                    .max_decimals(if T::INTEGRAL { 0 } else { 12 })
                    .custom_parser(|text| {
                        // Match the formatter's minus sign and grouping spaces.
                        text.chars()
                            .filter(|c| !c.is_whitespace())
                            .map(|c| if c == '−' { '-' } else { c })
                            .collect::<String>()
                            .parse::<f64>()
                            .ok()
                            .filter(|v| v.is_finite())
                    })
                    .suffix(suffix),
                );
                // Accessibility actions also enter through the numeric backend;
                // validate here as well as in the text parser.
                let accepted = ui.is_enabled() && edited.to_f64().is_finite() && edited != previous;
                if accepted {
                    *self.value = edited;
                }
                response.flags.set(
                    egui::response::Flags::CHANGED,
                    accepted && *self.value != previous,
                );
                let name = if self.unit.is_empty() {
                    self.name.0.to_owned()
                } else {
                    format!("{} ({})", self.name.0, self.unit)
                };
                response.widget_info(|| {
                    let mut info =
                        egui::WidgetInfo::drag_value(ui.is_enabled(), self.value.to_f64());
                    info.label = Some(name.clone());
                    info
                });
                response
            })
            .inner
        })
        .inner
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

/// Select a value from named choices. Unknown values retain their identity and
/// show `missing` until the user chooses; opening the list never changes them.
/// The control's accessible name is its purpose, separate from its current value.
pub fn choice_field<'a, T: Clone + PartialEq>(
    ui: &mut egui::Ui,
    id: Id<'_>,
    value: &mut T,
    name: A11y<'_>,
    missing: Placeholder<'_>,
    choices: impl IntoIterator<Item = (T, &'a str)>,
) -> egui::Response {
    let choices: Vec<_> = choices.into_iter().collect();
    let previous = value.clone();
    let selected_text = |value: &T| {
        choices
            .iter()
            .find(|(candidate, _)| candidate == value)
            .map_or(missing.0, |(_, label)| *label)
    };
    let filter_id = ui.make_persistent_id((id.0, "choice-filter"));
    let mut query = ui
        .data(|data| data.get_temp::<String>(filter_id))
        .unwrap_or_default();
    let popup = egui::ComboBox::from_id_salt(id.0)
        .selected_text(selected_text(value))
        .width(ui.available_width().min(240.0))
        .truncate()
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
            if choices.len() > 12 {
                crate::components::controls::search_field(
                    ui,
                    &mut query,
                    ui.available_width().min(240.0),
                    A11y("Filter choices"),
                    crate::components::labels::ClearLabel("Clear filter"),
                    Placeholder("Search…"),
                );
                ui.separator();
            }
            let needle = query.trim().to_lowercase();
            let mut matches = 0;
            for (candidate, label) in &choices {
                if !label.to_lowercase().contains(&needle) {
                    continue;
                }
                matches += 1;
                if ui
                    .selectable_value(value, candidate.clone(), *label)
                    .clicked()
                {
                    ui.close();
                }
            }
            if matches == 0 {
                ui.label("No matching choices");
            }
        });
    if popup.inner.is_none() {
        query.clear();
    }
    ui.data_mut(|data| data.insert_temp(filter_id, query));
    let mut response = popup.response;
    response
        .flags
        .set(egui::response::Flags::CHANGED, *value != previous);
    response.widget_info(|| {
        let mut info =
            egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, ui.is_enabled(), name.0);
        info.current_text_value = Some(selected_text(value).to_owned());
        info
    });
    response.on_hover_text(name.0)
}
