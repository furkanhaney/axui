//! Named editors for numbers and finite sets of choices.
//!
//! The application owns units, valid ranges and choice identities. Kit owns how
//! edits become values: displaying an imported value never repairs it, invalid
//! numeric input never reaches the model, and `changed` means an accepted edit.

use crate::components::labels::{A11y, Id, Placeholder};
use crate::components::menu::kept::{in_sight, walked, Kept, Walk};
use crate::design::typography::Token;
use egui::{Rect, Sense, Stroke, Vec2};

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
    worded: Option<Worded<'a>>,
    alone: bool,
}

/// The widest a list of choices grows beyond its field.
const LIST_WIDEST: f32 = 420.0;

/// An open list shows its options whole, where its field had to shorten one.
fn list_width<'a>(ui: &egui::Ui, field: f32, labels: impl Iterator<Item = &'a str>) -> f32 {
    let around = 2.0 * f32::from(crate::design::geometry::Pad::Tight.pt()) + 24.0;
    let widest = labels
        .map(|label| {
            let run = Token::Body.layout_no_wrap(ui.painter(), label, egui::Color32::PLACEHOLDER);
            run.size().x + around
        })
        .fold(field, f32::max);
    widest.min(LIST_WIDEST.max(field))
}

/// How a number is shown, and how what was typed is read.
type Worded<'a> = (&'a dyn Fn(f64) -> String, &'a dyn Fn(&str) -> Option<f64>);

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
        worded: None,
        alone: false,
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

    /// Show it, and read it back, in the caller's own words.
    #[cfg(feature = "app")]
    pub(crate) fn worded(
        mut self,
        show: &'a dyn Fn(f64) -> String,
        read: &'a dyn Fn(&str) -> Option<f64>,
    ) -> Self {
        self.worded = Some((show, read));
        self
    }

    /// Leave the name to be written elsewhere.
    #[cfg(feature = "app")]
    pub(crate) fn alone(mut self) -> Self {
        self.alone = true;
        self
    }

    /// Draw the named field. Non-finite input and disabled edits are rejected.
    pub fn show(self, ui: &mut egui::Ui) -> egui::Response {
        // No id from the visible name: it is localised and two fields may share one. The
        // horizontal's own positional id keys the `DragValue`, as it does for any widget.
        {
            ui.horizontal(|ui| {
                if !self.alone {
                    ui.label(self.name.0);
                }
                let previous = *self.value;
                let mut edited = previous;
                let suffix = if self.unit.is_empty() {
                    String::new()
                } else {
                    format!(" {}", self.unit)
                };
                // The text the value is shown as. It may be rounded, so read back
                // unedited it must not become the value.
                let shown = std::cell::RefCell::new(String::new());
                let plain = ui.style().number_formatter.clone();
                let words = self.worded;
                let field = egui::DragValue::from_get_set(|incoming| {
                    if let Some(value) = incoming.filter(|value| value.is_finite()) {
                        edited = T::from_f64(value.clamp(*self.range.start(), *self.range.end()));
                    }
                    edited.to_f64()
                })
                .speed(self.speed)
                .range(self.range.clone())
                .clamp_existing_to_range(false)
                .max_decimals(if T::INTEGRAL { 0 } else { 12 })
                .custom_formatter(|value, decimals| {
                    let text = match words {
                        Some((show, _)) => show(value),
                        None => plain.format(value, decimals),
                    };
                    shown.replace(text.clone());
                    text
                })
                .custom_parser(|text| {
                    if *shown.borrow() == text {
                        return None;
                    }
                    if let Some((_, read)) = words {
                        return read(text).filter(|v| v.is_finite());
                    }
                    // Match the formatter's minus sign and grouping spaces.
                    text.chars()
                        .filter(|c| !c.is_whitespace())
                        .map(|c| if c == '−' { '-' } else { c })
                        .collect::<String>()
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite())
                })
                .suffix(suffix);
                let mut response = ui.add(field);
                let inset = crate::design::geometry::Radius::Inset;
                crate::components::focus_ring(ui.painter(), &response, inset);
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
        }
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
    let choices = choices.into_iter().map(|(value, label)| Offered {
        value,
        label,
        about: "",
    });
    let offered = choices.collect();
    choice_of(ui, (id, name, missing), value, offered, (CHOICE_W, None))
}

/// One of the values of a [`choice_of`].
pub(crate) struct Offered<'a, T> {
    pub value: T,
    pub label: &'a str,
    /// What it does, to read before it is chosen.
    pub about: &'a str,
}

/// The most a closed choice takes across, unless it is told to fill its room.
pub(crate) const CHOICE_W: f32 = 240.0;

/// [`choice_field`] whose options may say what they do. It is at most `widest` across.
/// With a reason `why` it does not open, and says it.
pub(crate) fn choice_of<T: Clone + PartialEq>(
    ui: &mut egui::Ui,
    (id, name, missing): (Id<'_>, A11y<'_>, Placeholder<'_>),
    value: &mut T,
    choices: Vec<Offered<'_, T>>,
    (widest, why): (f32, Option<&str>),
) -> egui::Response {
    let previous = value.clone();
    let selected_text = |value: &T| {
        choices
            .iter()
            .find(|offered| offered.value == *value)
            .map_or(missing.0, |offered| offered.label)
    };
    let filter_id = ui.make_persistent_id((id.0, "choice-filter"));
    let mut query = ui
        .data(|data| data.get_temp::<String>(filter_id))
        .unwrap_or_default();
    // The closed control is the text field's capsule — same height, fill, edge, hover and
    // focus ring — so a form that mixes typed and chosen values reads as one grammar. Only
    // the chevron says "this one opens a list".
    let height = crate::components::controls::BAND_CONTROL_H;
    let width = ui.available_width().min(widest);
    // A persistent id from the caller's `id`, as egui's ComboBox had: the open popup and
    // the filter are found by it, not by where the field happens to sit this frame.
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let response = ui.interact(rect, ui.make_persistent_id(id.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let pal = crate::design::palette::current();
        let radius = crate::design::geometry::pill(height);
        let warm = response.hovered() || response.has_focus();
        ui.painter().rect_filled(rect, radius, pal.panel);
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, if warm { pal.hover_edge() } else { pal.edge }),
            egui::StrokeKind::Inside,
        );
        crate::components::focus_ring_at(ui.painter(), rect, response.has_focus(), radius);
        // The text field's own inset, so typed and chosen values start on one line.
        let pad = 12.0;
        let chevron = egui::pos2(rect.right() - pad - 4.0, rect.center().y);
        let stroke = Stroke::new(1.5, pal.fg_dim);
        ui.painter().line_segment(
            [
                chevron + Vec2::new(-4.0, -2.0),
                chevron + Vec2::new(0.0, 2.0),
            ],
            stroke,
        );
        ui.painter().line_segment(
            [
                chevron + Vec2::new(0.0, 2.0),
                chevron + Vec2::new(4.0, -2.0),
            ],
            stroke,
        );
        let known = choices.iter().any(|offered| offered.value == *value);
        let lane = Rect::from_min_max(
            egui::pos2(rect.left() + pad, rect.top()),
            egui::pos2(chevron.x - 4.0 - pad / 2.0, rect.bottom()),
        );
        let (text, _) = crate::components::ellipsize(
            ui.painter(),
            Token::Body,
            selected_text(value),
            lane.width().max(0.0),
        );
        ui.painter().with_clip_rect(lane).text(
            egui::pos2(lane.left(), rect.center().y),
            egui::Align2::LEFT_CENTER,
            text,
            Token::Body.font_id(),
            if known { pal.fg } else { pal.fg_faint },
        );
    }
    let told = |response: &egui::Response, enabled: bool, value: &T| {
        response.widget_info(|| {
            let mut info = egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, enabled, name.0);
            info.current_text_value = Some(selected_text(value).to_owned());
            info
        });
    };
    if let Some(reason) = why {
        let state = crate::components::Availability::Blocked(crate::components::Blocked {
            reason,
            remediation: None,
        });
        let kind = egui::WidgetType::ComboBox;
        crate::components::gate_widget(ui, &response, name.0, &state, kind);
        // The gate does not know what is chosen.
        told(&response, false, value);
        return response;
    }
    let frame = {
        let pal = crate::design::palette::current();
        egui::Frame::popup(ui.style())
            .fill(pal.well)
            .stroke(Stroke::new(1.0, pal.edge))
            .corner_radius(crate::design::geometry::Radius::Surface.pt())
            .inner_margin(crate::design::geometry::Pad::Tight.pt())
    };
    let list = list_width(ui, width, choices.iter().map(|offered| offered.label));
    let popup_id = egui::Popup::default_response_id(&response);
    let list_kept = Kept::new(ui.ctx(), popup_id, response.clicked());
    let walk = Walk {
        arrows: true,
        enters: false,
    };
    let mut picked = false;
    let mut draw = |ui: &mut egui::Ui| {
        // The popup would shrink to its options. Its edge is outside its padding.
        let around = 2.0 * (f32::from(crate::design::geometry::Pad::Tight.pt()) + 1.0);
        ui.set_width(list - around);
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
            ui.add_space(4.0);
        }
        // Dragging its ground would make that a stop for Tab.
        let source = egui::containers::scroll_area::ScrollSource {
            drag: false,
            ..Default::default()
        };
        egui::ScrollArea::vertical()
            .scroll_source(source)
            .max_height(320.0)
            .show(ui, |ui| {
                let needle = query.trim().to_lowercase();
                let mut matches = 0;
                for offered in &choices {
                    if !offered.label.to_lowercase().contains(&needle) {
                        continue;
                    }
                    matches += 1;
                    let row = ui.add_sized(
                        Vec2::new(
                            ui.available_width(),
                            crate::design::geometry::Height::Chip.pt(),
                        ),
                        egui::Button::selectable(*value == offered.value, offered.label),
                    );
                    crate::components::told::describe_control(&row, offered.about);
                    in_sight(&row);
                    if row.clicked() {
                        *value = offered.value.clone();
                        picked = true;
                        ui.close();
                    }
                    if !offered.about.is_empty() {
                        row.on_hover_text(offered.about);
                    }
                }
                if matches == 0 {
                    ui.weak("No matching choices");
                }
            });
    };
    let popup = egui::Popup::menu(&response)
        .style(crate::components::menu::popup_style)
        .frame(frame)
        .gap(4.0)
        .width(list)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            if walked(ui, popup_id, walk, &mut draw) {
                ui.close();
            }
        });
    list_kept.leave(picked);
    let open = popup.is_some();
    if !open {
        query.clear();
    }
    ui.data_mut(|data| data.insert_temp(filter_id, query));
    let mut response = response;
    response
        .flags
        .set(egui::response::Flags::CHANGED, *value != previous);
    told(&response, ui.is_enabled(), value);
    crate::components::told::a11y_opens(&response, open);
    crate::components::tooltip(response, name.0)
}
