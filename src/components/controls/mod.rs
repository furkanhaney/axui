//! Settings switches, discrete sliders, and plugin cards.
//!
//! These are the stateful controls built from the lower-level geometry in `kit`. Keeping
//! them separate holds the shared vocabulary below the file-size ceiling without creating
//! a second implementation of any visual pattern.

use egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, Vec2};

use crate::components::{
    a11y_label, a11y_slider, a11y_switch, glass_ring, hover_t, lerp_color, one_level_card,
    PanelBudget, DASH_CARD_HEIGHT,
};
use crate::design::typography::Token;

/// Responses from a compound toolbar selector: the primary segment opens the choice menu,
/// while the trailing segment changes the current choice's direction.
pub struct ToolbarSplitResponse {
    pub primary: egui::Response,
    pub secondary: egui::Response,
}

/// One interactive segment of a compound toolbar action.
pub struct ToolbarSplitSegment<'a> {
    pub icon: crate::design::icons::Icon,
    pub accessible_label: &'a str,
    pub tooltip: &'a str,
}

/// One capsule containing a labeled selector and a trailing icon action.
///
/// This keeps a sort key and its direction together as one control while preserving two clear
/// hit targets and accessibility names. The primary width is stable across choice labels.
/// [`toolbar_split_action`]'s geometry, shared between paint and measurement.
const SPLIT_HEIGHT: f32 = 30.0;
const SPLIT_SUFFIX_W: f32 = 32.0;
const SPLIT_ICON: f32 = 15.0;
const SPLIT_PAD: f32 = 11.0;
const SPLIT_GAP: f32 = 9.0;

/// The full width [`toolbar_split_action`] will claim for this label — band tenants
/// measure before painting so a control that cannot fit the lane is elided whole,
/// never painted cut against the band's clip.
pub fn toolbar_split_action_width(
    ui: &egui::Ui,
    visible_label: &str,
    primary_min_width: f32,
) -> f32 {
    let text_w = Token::Control
        .layout_no_wrap(ui.painter(), visible_label, Color32::WHITE)
        .size()
        .x;
    primary_min_width.max(SPLIT_PAD * 2.0 + SPLIT_ICON + SPLIT_GAP + text_w) + SPLIT_SUFFIX_W
}

/// A two-segment toolbar control: a primary action and an attached secondary segment that
/// opens its alternatives, sharing one shell and one hover.
///
/// `primary_min_width` keeps the split from resizing as its label changes — a toolbar whose
/// buttons shift sideways between frames is unusable, and a primary action's label often
/// carries a changing target ("Export PNG" / "Export `GeoJSON`"). Measure with
/// [`toolbar_split_action_width`] before painting: a band tenant that will not fit its lane
/// is elided whole rather than clipped. The primary segment's accessible name may add context
/// but must contain `visible_label`; this constructor enforces WCAG 2.2 SC 2.5.3.
pub fn toolbar_split_action(
    ui: &mut egui::Ui,
    primary_segment: ToolbarSplitSegment<'_>,
    visible_label: &str,
    secondary_segment: ToolbarSplitSegment<'_>,
    primary_min_width: f32,
) -> ToolbarSplitResponse {
    crate::components::labels::assert_visible_label_in_name(
        visible_label,
        primary_segment.accessible_label,
    );
    const HEIGHT: f32 = SPLIT_HEIGHT;
    const SUFFIX_W: f32 = SPLIT_SUFFIX_W;
    const ICON: f32 = SPLIT_ICON;
    const PAD: f32 = SPLIT_PAD;
    const GAP: f32 = SPLIT_GAP;

    let primary_w = toolbar_split_action_width(ui, visible_label, primary_min_width) - SUFFIX_W;
    let (rect, shell) =
        ui.allocate_exact_size(Vec2::new(primary_w + SUFFIX_W, HEIGHT), Sense::hover());
    let primary_rect =
        Rect::from_min_max(rect.min, Pos2::new(rect.left() + primary_w, rect.bottom()));
    let secondary_rect = Rect::from_min_max(Pos2::new(primary_rect.right(), rect.top()), rect.max);
    let primary = ui.interact(primary_rect, shell.id.with("primary"), Sense::click());
    let secondary = ui.interact(secondary_rect, shell.id.with("secondary"), Sense::click());
    let primary_t = hover_t(ui, &primary);
    let secondary_t = hover_t(ui, &secondary);
    let pal = crate::design::palette::current();
    let rest = crate::design::palette::gray_tier(pal, 0x17);
    let hover = crate::design::palette::gray_tier(pal, 0x2c);
    let ink = crate::design::palette::gray_tier(pal, 0xb8);
    let p = ui.painter();
    // Capsule ends, derived from the height: the control sits on the band's line beside
    // capsule chips, and a second radius grammar in that lane read as a defect.
    let radius = HEIGHT / 2.0;
    p.rect_filled(rect, radius, rest);
    if primary_t > 0.0 {
        p.with_clip_rect(primary_rect).rect_filled(
            rect,
            radius,
            lerp_color(rest, hover, primary_t),
        );
    }
    if secondary_t > 0.0 {
        p.with_clip_rect(secondary_rect).rect_filled(
            rect,
            radius,
            lerp_color(rest, hover, secondary_t),
        );
    }
    p.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, glass_ring()),
        egui::StrokeKind::Middle,
    );
    p.line_segment(
        [
            Pos2::new(primary_rect.right(), rect.top() + 6.0),
            Pos2::new(primary_rect.right(), rect.bottom() - 6.0),
        ],
        Stroke::new(1.0, glass_ring()),
    );
    let icon_center = Pos2::new(primary_rect.left() + PAD + ICON * 0.5, rect.center().y);
    crate::design::icons::draw_icon(
        p,
        Rect::from_center_size(icon_center, Vec2::splat(ICON)),
        primary_segment.icon,
        ink,
    );
    Token::Control.paint(
        p,
        Pos2::new(icon_center.x + ICON * 0.5 + GAP, rect.center().y),
        Align2::LEFT_CENTER,
        visible_label,
        pal.fg,
    );
    crate::design::icons::draw_icon(
        p,
        Rect::from_center_size(secondary_rect.center(), Vec2::splat(ICON)),
        secondary_segment.icon,
        ink,
    );
    // Each segment's ring paints the FULL joined `rect`, clipped to its own half — the same
    // trick the hover fill above uses — so the outer end stays rounded and the shared inner
    // edge stays flat, rather than rounding a seam that reads as one shape.
    crate::components::focus_ring_at(
        &p.with_clip_rect(primary_rect),
        rect,
        primary.has_focus(),
        radius,
    );
    crate::components::focus_ring_at(
        &p.with_clip_rect(secondary_rect),
        rect,
        secondary.has_focus(),
        radius,
    );
    a11y_label(&primary, primary_segment.accessible_label);
    a11y_label(&secondary, secondary_segment.accessible_label);
    ToolbarSplitResponse {
        primary: primary.on_hover_text(primary_segment.tooltip),
        secondary: secondary.on_hover_text(secondary_segment.tooltip),
    }
}

/// A compact dashboard search field: one coherent surface with a search glyph, frameless
/// editor, and integrated clear action. It deliberately has no visual hint: the glyph and
/// shared geometry identify search without repeating per-tab "Filter …" copy. `width` is the
/// whole surface width, not merely the editor width, so the clear control can never spill over
/// a neighboring toolbar action.
/// The one height for every control that sits on the reserved band's line — the field,
/// its chips, the sort selector, and the sidebar's scope selector across the seam. A
/// second height in that lane is a defect by definition, so there is no second constant.
pub const BAND_CONTROL_H: f32 = 30.0;

/// A full-width settings row that IS the control ([`Sense::click`] over the whole row):
/// title + one-line description at the left, an animated switch at the right, and an
/// optional third `note` line for dependency/status text ("Requires Annotation" — painted
/// `warn` while `note.1` says the requirement is unmet). Enabled rows carry a faint
/// accent tint and ring rather than relying on the switch alone, per the plugins-panel
/// design review (2026-07-22): plugins are architectural capabilities, and the row itself
/// should read as selected. Returns true on click; the caller flips its state and
/// persists (changes apply immediately — the row promises nothing it can't keep).
pub fn switch_row(
    ui: &mut egui::Ui,
    on: bool,
    label: &str,
    desc: crate::components::labels::Desc<'_>,
    note: Option<(&str, bool)>,
) -> bool {
    let desc = desc.0;
    switch_row_impl(ui, on, label, desc, note, false, true)
}

/// A settings switch inside an existing [`one_level_panel`](crate::components::one_level_panel). It keeps the full-row click,
/// hover, animation, and accessibility semantics without painting a second card boundary.
pub fn switch_row_flat(
    ui: &mut egui::Ui,
    on: bool,
    label: &str,
    desc: crate::components::labels::Desc<'_>,
    note: Option<(&str, bool)>,
) -> bool {
    let desc = desc.0;
    switch_row_impl(ui, on, label, desc, note, false, false)
}

/// The same control as [`switch_row`], but its two primary strings bypass No Text mode.
/// Reserved for the No Text switch itself: an escape hatch that disappears when armed is
/// not an escape hatch. Geometry, interaction and accessibility remain shared.
pub fn switch_row_unveiled(
    ui: &mut egui::Ui,
    on: bool,
    label: &str,
    desc: crate::components::labels::Desc<'_>,
    note: Option<(&str, bool)>,
) -> bool {
    let desc = desc.0;
    switch_row_impl(ui, on, label, desc, note, true, true)
}

/// Flat escape-hatch variant for No Text inside an existing settings panel.
pub fn switch_row_flat_unveiled(
    ui: &mut egui::Ui,
    on: bool,
    label: &str,
    desc: crate::components::labels::Desc<'_>,
    note: Option<(&str, bool)>,
) -> bool {
    let desc = desc.0;
    switch_row_impl(ui, on, label, desc, note, true, false)
}

fn switch_row_impl(
    ui: &mut egui::Ui,
    on: bool,
    label: &str,
    desc: &str,
    note: Option<(&str, bool)>,
    unveiled: bool,
    framed: bool,
) -> bool {
    const LEFT_PAD: f32 = 14.0;
    // The track starts 52pt from the right edge. Reserve 66pt before shaping text so even
    // the last glyph has a 14pt gutter; translation length can grow the row, never invade it.
    const CONTROL_RESERVE: f32 = 66.0;
    const TOP_PAD: f32 = 12.0;
    const BOTTOM_PAD: f32 = 12.0;
    const TEXT_GAP: f32 = 3.0;

    let w = ui.available_width();
    let text_width = (w - LEFT_PAD - CONTROL_RESERVE).max(1.0);
    let pal = crate::design::palette::current();
    let painter = ui.painter();
    let label_galley = if unveiled {
        Token::Control.layout_wrapped_unveiled(
            painter,
            label,
            if on {
                pal.fg
            } else {
                crate::design::palette::gray_tier(pal, 0xa8)
            },
            text_width,
            usize::MAX,
        )
    } else {
        Token::Control.layout_wrapped(
            painter,
            label,
            if on {
                pal.fg
            } else {
                crate::design::palette::gray_tier(pal, 0xa8)
            },
            text_width,
            usize::MAX,
        )
    };
    let desc_galley = if unveiled {
        Token::Subtitle.layout_wrapped_unveiled(painter, desc, pal.fg_faint, text_width, usize::MAX)
    } else {
        Token::Subtitle.layout_wrapped(painter, desc, pal.fg_faint, text_width, usize::MAX)
    };
    let note_galley = note.map(|(text, unmet)| {
        Token::Subtitle.layout_wrapped(
            painter,
            text,
            if unmet { pal.warn } else { pal.fg_faint },
            text_width,
            usize::MAX,
        )
    });
    let label_height = label_galley.size().y;
    let desc_height = desc_galley.size().y;
    let mut text_height = label_height + TEXT_GAP + desc_height;
    if let Some(galley) = &note_galley {
        text_height += TEXT_GAP + galley.size().y;
    }
    let h = (TOP_PAD + text_height + BOTTOM_PAD).max(if note.is_some() { 84.0 } else { 72.0 });
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let t = hover_t(ui, &resp);
    let p = ui.painter();
    if framed {
        let fill = if on {
            crate::design::palette::accent().gamma_multiply(0.07 + 0.05 * t)
        } else {
            crate::design::palette::gray_tier(pal, 0x17).gamma_multiply(0.6 + 0.8 * t)
        };
        p.rect_filled(rect, 10.0, fill);
        p.rect_stroke(
            rect,
            10.0,
            Stroke::new(
                1.0,
                if on {
                    crate::design::palette::accent().gamma_multiply(0.45 + 0.25 * t)
                } else {
                    glass_ring()
                },
            ),
            egui::StrokeKind::Inside,
        );
    }
    if resp.has_focus() {
        p.rect_stroke(
            rect.shrink(1.0),
            10.0,
            Stroke::new(2.0, pal.accent),
            egui::StrokeKind::Inside,
        );
    }
    // WCAG 2.2 SC 2.4.11: see the identical comment on `kit::focus_ring` — a row a
    // `ScrollArea` has clipped below the fold is Tab-reachable but invisible until this
    // scrolls it back on the frame it gains focus.
    if resp.gained_focus() {
        resp.scroll_to_me(Some(egui::Align::Center));
    }
    let text_x = rect.left() + LEFT_PAD;
    let mut text_y = rect.top() + TOP_PAD;
    p.galley(Pos2::new(text_x, text_y), label_galley, pal.fg);
    text_y += label_height + TEXT_GAP;
    p.galley(Pos2::new(text_x, text_y), desc_galley, pal.fg_faint);
    if let Some(galley) = note_galley {
        text_y += desc_height + TEXT_GAP;
        p.galley(
            Pos2::new(text_x, text_y),
            galley,
            note.map_or(
                pal.fg_faint,
                |(_, unmet)| {
                    if unmet {
                        pal.warn
                    } else {
                        pal.fg_faint
                    }
                },
            ),
        );
    }
    // The switch: 36×20 track, knob glides on the shared animation clock.
    let k = ui.ctx().animate_bool(resp.id.with("knob"), on);
    let track = Rect::from_center_size(
        Pos2::new(rect.right() - 34.0, rect.center().y),
        Vec2::new(36.0, 20.0),
    );
    p.rect_filled(
        track,
        10.0,
        lerp_color(
            crate::design::palette::gray_tier(pal, 0x2c),
            crate::design::palette::accent(),
            k,
        ),
    );
    p.circle_filled(
        Pos2::new(
            track.left() + 10.0 + k * (track.width() - 20.0),
            track.center().y,
        ),
        7.0,
        lerp_color(
            crate::design::palette::gray_tier(pal, 0xd2),
            pal.on_accent,
            k,
        ),
    );
    a11y_switch(&resp, label, on);
    resp.clicked()
}

/// A compact slider for a small, fixed set of named values. The track, progress fill,
/// stop dots and labels are one click/drag target; keyboard focus supports arrows plus
/// Home/End. Returns the newly selected index when the value changed.
///
/// This is intentionally not an `egui::Slider`: every supported value remains a visible stop,
/// rather than implying that values between stops are available. Labels thin responsively when
/// they would collide, with the selected label taking priority; keyboard and pointer interaction
/// still reach every stop, and the numeric value is exposed through slider accessibility.
pub fn stepped_slider(
    ui: &mut egui::Ui,
    label: &str,
    steps: &[(f64, &str)],
    selected: usize,
) -> Option<usize> {
    if steps.is_empty() {
        return None;
    }

    let selected = selected.min(steps.len() - 1);
    let (rect, mut resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), 54.0),
        Sense::click_and_drag(),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let mut next = selected;
    let divisions = (steps.len() - 1).max(1) as f32;
    let track_left = rect.left() + 22.0;
    let track_right = rect.right() - 22.0;
    let track_y = rect.top() + 15.0;
    let step_x = |index: usize| {
        egui::lerp(
            track_left..=track_right,
            (index as f32 / divisions).clamp(0.0, 1.0),
        )
    };

    if (resp.clicked() || resp.dragged()) && resp.interact_pointer_pos().is_some() {
        let pointer_x = resp.interact_pointer_pos().map_or(track_left, |pos| pos.x);
        let fraction = ((pointer_x - track_left) / (track_right - track_left)).clamp(0.0, 1.0);
        next = (fraction * divisions).round() as usize;
    }
    if resp.has_focus() {
        ui.input(|input| {
            if input.key_pressed(egui::Key::ArrowLeft) || input.key_pressed(egui::Key::ArrowDown) {
                next = next.saturating_sub(1);
            }
            if input.key_pressed(egui::Key::ArrowRight) || input.key_pressed(egui::Key::ArrowUp) {
                next = (next + 1).min(steps.len() - 1);
            }
            if input.key_pressed(egui::Key::Home) {
                next = 0;
            }
            if input.key_pressed(egui::Key::End) {
                next = steps.len() - 1;
            }
        });
    }
    #[cfg(feature = "accesskit")]
    ui.input(|input| {
        use egui::accesskit::{Action, ActionData};
        for _ in 0..input.num_accesskit_action_requests(resp.id, Action::Decrement) {
            next = next.saturating_sub(1);
        }
        for _ in 0..input.num_accesskit_action_requests(resp.id, Action::Increment) {
            next = (next + 1).min(steps.len() - 1);
        }
        for request in input.accesskit_action_requests(resp.id, Action::SetValue) {
            if let Some(ActionData::NumericValue(value)) = request.data {
                next = steps
                    .iter()
                    .enumerate()
                    .min_by(|(_, (a, _)), (_, (b, _))| {
                        (a - value).abs().total_cmp(&(b - value).abs())
                    })
                    .map_or(next, |(index, _)| index);
            }
        }
    });
    if next != selected {
        resp.mark_changed();
    }

    let pal = crate::design::palette::current();
    let painter = ui.painter();
    if resp.has_focus() {
        painter.rect_stroke(
            rect.shrink(1.0),
            8.0,
            Stroke::new(2.0, pal.accent),
            egui::StrokeKind::Inside,
        );
    }
    if resp.gained_focus() {
        resp.scroll_to_me(Some(egui::Align::Center));
    }
    painter.line_segment(
        [
            Pos2::new(track_left, track_y),
            Pos2::new(track_right, track_y),
        ],
        Stroke::new(3.0, crate::design::palette::gray_tier(pal, 0x35)),
    );
    painter.line_segment(
        [
            Pos2::new(track_left, track_y),
            Pos2::new(step_x(next), track_y),
        ],
        Stroke::new(3.0, crate::design::palette::accent()),
    );

    let label_galleys: Vec<_> = steps
        .iter()
        .enumerate()
        .map(|(index, (_, step_label))| {
            Token::Metadata.layout_no_wrap(
                painter,
                *step_label,
                if index == next { pal.fg } else { pal.fg_dim },
            )
        })
        .collect();
    let label_rect = |index: usize| {
        Rect::from_center_size(
            Pos2::new(step_x(index), rect.top() + 39.0),
            label_galleys[index].size(),
        )
    };
    let mut visible_labels = vec![false; steps.len()];
    let mut occupied: Vec<Rect> = Vec::new();
    let mut priority = vec![selected, 0, steps.len() - 1];
    priority.extend(0..steps.len());
    for index in priority {
        if visible_labels[index] {
            continue;
        }
        let candidate = label_rect(index);
        if occupied
            .iter()
            .all(|existing| !existing.expand(8.0).intersects(candidate))
        {
            visible_labels[index] = true;
            occupied.push(candidate);
        }
    }

    for (index, _) in steps.iter().enumerate() {
        let x = step_x(index);
        let reached = index <= next;
        let active = index == next;
        if active {
            painter.circle_filled(
                Pos2::new(x, track_y),
                9.0,
                crate::design::palette::accent().gamma_multiply(0.18),
            );
        }
        painter.circle_filled(
            Pos2::new(x, track_y),
            if active { 5.5 } else { 4.0 },
            if reached {
                crate::design::palette::accent()
            } else {
                crate::design::palette::gray_tier(pal, 0x58)
            },
        );
        if active {
            painter.circle_filled(Pos2::new(x, track_y), 2.0, pal.on_accent);
        }
        if visible_labels[index] {
            painter.galley(
                label_rect(index).min,
                label_galleys[index].clone(),
                if active { pal.fg } else { pal.fg_dim },
            );
        }
    }

    a11y_slider(&resp, label, steps[next].0);
    #[cfg(feature = "accesskit")]
    ui.ctx().accesskit_node_builder(resp.id, |node| {
        use egui::accesskit::Action;
        node.set_min_numeric_value(steps.first().map_or(steps[next].0, |step| step.0));
        node.set_max_numeric_value(steps.last().map_or(steps[next].0, |step| step.0));
        node.add_action(Action::SetValue);
        if next > 0 {
            node.add_action(Action::Decrement);
        }
        if next + 1 < steps.len() {
            node.add_action(Action::Increment);
        }
    });
    if next != selected {
        Some(next)
    } else {
        None
    }
}

/// A CONTINUOUS value as a track a person drags — the kit's answer to `egui::Slider`, at the
/// family's own control height.
///
/// [`stepped_slider`] above is the discrete sibling and stays the right control whenever the
/// supported values are a short named set; this is for the case it deliberately refuses, a
/// range where every value between the ends is real.
///
/// **Why it exists.** Counted 2026-09-17 across the family's consumers: five independent
/// applications reached for `egui::Slider` raw — Studio 9 call sites, frontier 4, lernara's
/// desktop 2, paint 1, Settings 1 — which is well past the second need that earns a shared
/// control. A stock slider sizes itself from the text style, so Settings' Volume row sat a
/// couple of points off the [`crate::components::settings::toggle_chip`] beside it and the app
/// recorded the misalignment as an artifact outside its reach. It was outside its reach:
/// a height every app agrees on is not something one app can fix.
///
/// [`BAND_CONTROL_H`] is that height, reused rather than restated — its own doc says a
/// second height in this lane is a defect by definition, and a slider that invented one
/// would BE the defect this control closes.
///
/// `label` is the accessible name and is never painted, the same contract
/// [`stepped_slider`] keeps: the caller draws whatever visible label its row wants, and both
/// sliders announce themselves the same way. It is a [`crate::components::labels::A11y`] rather than a
/// bare `&str` so it cannot trade places with `unit`, which IS painted — that swap compiles,
/// and the running app looks finished.
///
/// `unit` is the readout's suffix (`"%"`, `"px"`, `"°"`, or `""`), and the readout is not
/// optional: a track with no number is a control whose state a person can only estimate. It
/// is rendered by [`crate::text::numerals`], like every other number the kit draws, so two
/// applications cannot disagree about what a reading looks like. Two fraction digits for a
/// float, none for an integer, decided by the TYPE rather than by a parameter nobody would
/// set.
///
/// Returns the `egui::Response`, not a bool, because a slider has more than one moment a
/// caller cares about: `changed()` is every frame of a drag, while `drag_stopped()` /
/// `lost_focus()` is the single commit that should reach a device. Settings' volume needs
/// exactly that distinction and a bool would have hidden it.
///
/// Keyboard: arrows step, Home/End take the ends, with the step 1 for an integer type and a
/// hundredth of the span for a float one.
pub fn slider<Num: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    label: crate::components::labels::A11y<'_>,
    value: &mut Num,
    range: std::ops::RangeInclusive<Num>,
    unit: &str,
) -> egui::Response {
    /// The knob's radius, and therefore the inset the track needs at both ends so a knob at
    /// either extreme still sits inside the row.
    const KNOB: f32 = 7.0;
    /// The kit's standard gap, between the track and the readout it belongs to.
    const GAP: f32 = 8.0;
    /// [`stepped_slider`]'s track, verbatim: two sliders in one product paint one track.
    const TRACK: f32 = 3.0;

    let (low, high) = (range.start().to_f64(), range.end().to_f64());
    let span = high - low;
    let digits = usize::from(!Num::INTEGRAL) * 2;
    let readout = |v: f64| format!("{}{unit}", crate::text::numerals::number(v, digits));

    let (rect, mut resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), BAND_CONTROL_H),
        Sense::click_and_drag(),
    );
    let hover = hover_t(ui, &resp);

    // The readout's column is measured from the ENDS, never from the live value: a box that
    // widened as the number grew would pull the track out from under the pointer mid-drag,
    // which is a control that fights the hand holding it.
    let column = [readout(low), readout(high)]
        .into_iter()
        .map(|text| {
            Token::Control
                .layout_no_wrap(ui.painter(), text, Color32::WHITE)
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    let track_left = rect.left() + KNOB;
    let track_right = (rect.right() - column - GAP - KNOB).max(track_left + 1.0);

    let mut next = value.to_f64();
    if resp.clicked() || resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let fraction = ((pos.x - track_left) / (track_right - track_left)).clamp(0.0, 1.0);
            next = low + f64::from(fraction) * span;
        }
    }
    if resp.has_focus() {
        let step = if Num::INTEGRAL { 1.0 } else { span / 100.0 };
        ui.input(|input| {
            if input.key_pressed(egui::Key::ArrowLeft) || input.key_pressed(egui::Key::ArrowDown) {
                next -= step;
            }
            if input.key_pressed(egui::Key::ArrowRight) || input.key_pressed(egui::Key::ArrowUp) {
                next += step;
            }
            if input.key_pressed(egui::Key::Home) {
                next = low;
            }
            if input.key_pressed(egui::Key::End) {
                next = high;
            }
        });
    }
    #[cfg(feature = "accesskit")]
    ui.input(|input| {
        use egui::accesskit::{Action, ActionData};
        let step = if Num::INTEGRAL { 1.0 } else { span / 100.0 };
        for _ in 0..input.num_accesskit_action_requests(resp.id, Action::Decrement) {
            next -= step;
        }
        for _ in 0..input.num_accesskit_action_requests(resp.id, Action::Increment) {
            next += step;
        }
        for request in input.accesskit_action_requests(resp.id, Action::SetValue) {
            if let Some(ActionData::NumericValue(value)) = request.data {
                next = value;
            }
        }
    });
    next = next.clamp(low.min(high), high.max(low));
    // An integer type is SNAPPED here, not left to `from_f64`'s truncation: a pointer at
    // 50.7 would otherwise store 50 and compare unequal to 50.7 on every following frame, so
    // the control would report itself changed for as long as the mouse rested on it.
    if Num::INTEGRAL {
        next = next.round();
    }
    if (next - value.to_f64()).abs() > f64::EPSILON {
        *value = Num::from_f64(next);
        resp.mark_changed();
    }

    let pal = crate::design::palette::current();
    let knob_x = egui::lerp(track_left..=track_right, fraction_of(next, low, span));
    let y = rect.center().y;
    let p = ui.painter();
    if resp.has_focus() {
        p.rect_stroke(
            rect.shrink(1.0),
            8.0,
            Stroke::new(2.0, pal.accent),
            egui::StrokeKind::Inside,
        );
    }
    if resp.gained_focus() {
        resp.scroll_to_me(Some(egui::Align::Center));
    }
    p.line_segment(
        [Pos2::new(track_left, y), Pos2::new(track_right, y)],
        Stroke::new(TRACK, crate::design::palette::gray_tier(pal, 0x35)),
    );
    p.line_segment(
        [Pos2::new(track_left, y), Pos2::new(knob_x, y)],
        Stroke::new(TRACK, crate::design::palette::accent()),
    );
    if hover > 0.0 {
        p.circle_filled(
            Pos2::new(knob_x, y),
            KNOB + 2.0 * hover,
            crate::design::palette::accent().gamma_multiply(0.18),
        );
    }
    p.circle_filled(Pos2::new(knob_x, y), KNOB, crate::design::palette::accent());
    p.circle_filled(Pos2::new(knob_x, y), 2.5, pal.on_accent);
    Token::Control.paint(
        p,
        Pos2::new(rect.right(), y),
        Align2::RIGHT_CENTER,
        readout(next),
        pal.fg,
    );

    a11y_slider(&resp, label.0, next);
    #[cfg(feature = "accesskit")]
    ui.ctx().accesskit_node_builder(resp.id, |node| {
        use egui::accesskit::Action;
        node.set_min_numeric_value(low.min(high));
        node.set_max_numeric_value(low.max(high));
        node.set_numeric_value_step(if Num::INTEGRAL {
            1.0
        } else {
            span.abs() / 100.0
        });
        node.add_action(Action::SetValue);
        if next > low.min(high) {
            node.add_action(Action::Decrement);
        }
        if next < low.max(high) {
            node.add_action(Action::Increment);
        }
    });
    resp
}

/// Where `value` sits in `low..low + span`, as the 0..=1 the track is drawn from. A span of
/// zero is a degenerate range, and its knob belongs at the start rather than at a NaN.
#[allow(
    clippy::cast_possible_truncation,
    reason = "a 0..=1 fraction is exact in f32; the f64 above is the caller's value type, not a precision claim"
)]
fn fraction_of(value: f64, low: f64, span: f64) -> f32 {
    if span == 0.0 {
        return 0.0;
    }
    ((value - low) / span).clamp(0.0, 1.0) as f32
}

/// A plugin as a CARD: icon, name, wrapped description, and the switch — sized to the shared
/// dashboard grid so Plugins reads like Tasks, Entities and Projects rather than a settings
/// list.
///
/// Why a card and not the [`switch_row`] above: a full-width row spends a 1200 pt window on
/// one 340 pt sentence and stacks nine of them into a column you have to scroll. These are
/// capabilities, not preferences — the same "library of things" the dashboard already shows
/// — so they get the same object. `dashboard_card_grid` decides the columns, which means the
/// card count reflows 1–4 across without a second responsive system to keep in step.
///
/// Height is [`DASH_CARD_HEIGHT`] verbatim, not a plugin-specific number: a card is a card
/// (`design_card_height_comes_from_the_kit`).
///
/// Returns true when clicked. The caller flips its own state — the switch is a report, not
/// the owner. Assistive tech sees a Checkbox named `label` carrying `on`, identical to the
/// row it replaces, so the AccessKit contract survives the change of shape.
/// Risk tier of one capability badge. The doctrine (owner, 2026-08-18): state is shown,
/// capability is badged, risk is signaled, explanation is on demand, prose is the fallback.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BadgeTier {
    Read,
    Write,
    Network,
    Warn,
    Unknown,
}

impl BadgeTier {
    /// Ink + ring for one tier — Read gray, Write brighter gray, Network fg+ring,
    /// Warn/Unknown orange-ish ring. The one lookup every capsule badge paints through, so a
    /// plugin capability and a fact stated on any other card read as the same grammar.
    #[must_use]
    pub fn ink_ring(self, pal: &crate::design::palette::Palette) -> (Color32, bool) {
        match self {
            Self::Read => (crate::design::palette::gray_tier(pal, 0x8e), false),
            Self::Write => (crate::design::palette::gray_tier(pal, 0xb4), false),
            Self::Network => (pal.fg, true),
            Self::Warn | Self::Unknown => (pal.warn, true),
        }
    }
}

/// One capability badge on a plugin card: scan reads the badge, hover reads the sentence.
/// The same shape carries any small typed fact a card states elsewhere (a dataset's
/// modality, durability, or location) — one capsule grammar, not a re-rolled look per screen.
pub struct PluginBadge<'a> {
    pub icon: Option<crate::design::icons::Icon>,
    pub label: &'a str,
    /// The full sentence — the tooltip and the assistive-tech name.
    pub detail: &'a str,
    pub tier: BadgeTier,
}

/// Height of one badge capsule — 16 pt, the plugin capability badge's own number.
pub const BADGE_H: f32 = 16.0;

/// Width one capsule needs before it is painted, for a caller packing a row itself.
#[must_use]
/// The width [`badge_capsule`] will claim for this badge, so a band can measure its tenants
/// before painting and elide any that will not fit the lane.
///
/// Measure-then-paint is the pattern throughout the kit's bands: a control that discovers
/// mid-paint that it does not fit has already committed pixels.
pub fn badge_w(ui: &egui::Ui, badge: &PluginBadge<'_>) -> f32 {
    let text_w = Token::Caption
        .layout_no_wrap(ui.painter(), badge.label.to_string(), Color32::WHITE)
        .size()
        .x;
    let icon_w = if badge.icon.is_some() { 15.0 } else { 0.0 };
    icon_w + text_w + 14.0
}

/// Paint one badge capsule at `pos` (top-left) and return its interact response — the caller
/// applies its own accessible name and hover text, since a filter capsule's a11y name
/// ("Toggle X filter") and a stated fact's ("X") are different sentences over the same shape.
/// `active` rings the capsule at full ink regardless of tier, for a selected filter.
pub fn badge_capsule(
    ui: &mut egui::Ui,
    id: egui::Id,
    pos: Pos2,
    badge: &PluginBadge<'_>,
    sense: Sense,
    active: bool,
) -> egui::Response {
    let pal = crate::design::palette::current();
    let (ink, ringed) = badge.tier.ink_ring(pal);
    let bw = badge_w(ui, badge);
    let pill = Rect::from_min_size(pos, Vec2::new(bw, BADGE_H));
    let resp = ui.interact(pill, id, sense);
    let hovered = sense.senses_click() && resp.hovered();
    let p = ui.painter();
    // The rest state is a TINT OF THE BADGE'S OWN INK, never a fixed gray. It used to be
    // `gray_tier(pal, 0x1e)` — an absolute colour almost exactly the value of a resting card,
    // so the same capsule painted a visible pill on an accent-tinted (enabled) plugin card and
    // vanished into a plain one. Photography's "Imported files" and Slides' "Imported files"
    // are the identical fact and rendered as two different controls, decided by a toggle that
    // has nothing to do with the badge (owner, 2026-08-20: "Why are all chips not
    // standardized?"). A translucent tint composites against whatever is behind it, so one
    // chip looks like one chip on every surface this kit paints.
    p.rect_filled(
        pill,
        BADGE_H / 2.0,
        ink.gamma_multiply(if active {
            0.30
        } else if hovered {
            0.22
        } else {
            0.14
        }),
    );
    // EVERY tier rings, so the capsule reads as one control family; the tier changes the ink
    // and the ring's WEIGHT, not whether the outline exists at all. A ringless Read badge beside
    // a ringed Network one made two shapes out of one grammar. The risk hierarchy is preserved:
    // Network/Warn still ring at nearly double a Read badge's alpha, on top of louder ink.
    p.rect_stroke(
        pill,
        BADGE_H / 2.0,
        Stroke::new(
            1.0,
            ink.gamma_multiply(if active {
                0.90
            } else if hovered {
                0.72
            } else if ringed {
                0.45
            } else {
                0.24
            }),
        ),
        egui::StrokeKind::Middle,
    );
    let mut tx = pill.left() + 7.0;
    if let Some(glyph) = badge.icon {
        crate::design::icons::draw_icon(
            p,
            Rect::from_center_size(Pos2::new(tx + 5.0, pill.center().y), Vec2::splat(11.0)),
            glyph,
            ink,
        );
        tx += 15.0;
    }
    Token::Caption.paint(
        p,
        Pos2::new(tx, pill.center().y),
        Align2::LEFT_CENTER,
        badge.label,
        ink,
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub struct PluginCard<'a> {
    pub width: f32,
    pub on: bool,
    pub icon: crate::design::icons::Icon,
    pub label: &'a str,
    pub description: &'a str,
    pub note: Option<(&'a str, bool)>,
    pub badges: &'a [PluginBadge<'a>],
}

/// A plugin's card in a library grid: icon, name, one-line description, optional note and
/// badge row, with the whole card acting as the enable toggle.
///
/// An enabled card is tinted and ringed in accent, but gently — the fill is 6%, because
/// nine lit cards must not turn the page into a wall of accent. The switch is the loud
/// part; the card only agrees with it.
///
/// Takes a `budget` because the card participates in a panel's space accounting: a grid
/// that overruns its lane elides whole cards rather than clipping one.
pub fn plugin_card(ui: &mut egui::Ui, budget: &mut PanelBudget, card_spec: PluginCard<'_>) -> bool {
    let PluginCard {
        width,
        on,
        icon,
        label,
        description,
        note,
        badges,
    } = card_spec;
    let card = one_level_card(ui, budget, Vec2::new(width, DASH_CARD_HEIGHT));
    let rect = card.rect;
    let pal = crate::design::palette::current();
    let p = ui.painter();
    // An enabled plugin is tinted and ringed in accent; a disabled one stays plain glass. The
    // fill is deliberately gentle (0.06) — nine lit cards must not turn the page into a wall
    // of accent, and the switch is the loud part.
    if on {
        p.rect_filled(
            rect,
            10.0,
            crate::design::palette::accent().gamma_multiply(0.06 + 0.04 * card.t),
        );
        p.rect_stroke(
            rect,
            10.0,
            Stroke::new(
                1.0,
                crate::design::palette::accent().gamma_multiply(0.40 + 0.25 * card.t),
            ),
            egui::StrokeKind::Middle,
        );
    }
    let pad = 14.0;
    let head_y = rect.top() + 25.0;
    // Icon, then the name to its right, then the switch hard against the right edge.
    crate::design::icons::draw_icon(
        p,
        Rect::from_center_size(
            Pos2::new(rect.left() + pad + 11.0, head_y),
            Vec2::splat(22.0),
        ),
        icon,
        if on {
            crate::design::palette::accent()
        } else {
            crate::design::palette::gray_tier(pal, 0x8a)
        },
    );
    Token::Control.paint(
        p,
        Pos2::new(rect.left() + pad + 32.0, head_y),
        Align2::LEFT_CENTER,
        label,
        if on {
            pal.fg
        } else {
            crate::design::palette::gray_tier(pal, 0xa8)
        },
    );
    // The switch: same 36×20 track and shared animation clock as `switch_row`, so the two
    // shapes are visibly the same control.
    let k = ui.ctx().animate_bool(card.resp.id.with("knob"), on);
    let track = Rect::from_center_size(
        Pos2::new(rect.right() - pad - 18.0, head_y),
        Vec2::new(36.0, 20.0),
    );
    p.rect_filled(
        track,
        10.0,
        lerp_color(
            crate::design::palette::gray_tier(pal, 0x2c),
            crate::design::palette::accent(),
            k,
        ),
    );
    p.circle_filled(
        Pos2::new(
            track.left() + 10.0 + k * (track.width() - 20.0),
            track.center().y,
        ),
        7.0,
        pal.on_accent,
    );
    // Description across the card's full width — the reason the card is worth its space.
    // Wrapped, not elided: these are whole sentences, and a card that shows half of one is
    // a row with extra steps. A dependency note takes the last line when there is one.
    let text_w = rect.width() - pad * 2.0;
    let footer = note.is_some() || !badges.is_empty();
    let rows = if footer { 1 } else { 2 };
    let galley = Token::Subtitle.layout_wrapped(p, description, pal.fg_faint, text_w, rows);
    // CENTRED in the space under the header, not hung from a fixed y. Every card is the same
    // height, but descriptions are one line or two — pinning the top left a one-line card
    // with a third of itself empty below the text, which is the space this whole change set
    // out to stop wasting.
    let body_top = rect.top() + 40.0;
    let body_bot = if footer {
        rect.bottom() - 26.0
    } else {
        rect.bottom() - 12.0
    };
    p.galley(
        Pos2::new(
            rect.left() + pad,
            body_top + ((body_bot - body_top) - galley.size().y) * 0.5,
        ),
        galley,
        pal.fg_faint,
    );
    // Scan -> badge, inspect -> tooltip: the capability lives ON the card, not in a prose
    // block the reader must map back to it. Shared capsule painter: [`badge_capsule`].
    //
    // The dependency note is a CAPSULE IN THE SAME ROW, not a line of prose on its own
    // baseline, and it no longer REPLACES the badges. This arm used to be `if note … else if
    // badges`, so a plugin with a requirement disclosed no capabilities at all: JPEG 2000 and
    // Volumes showed "Requires Slides" and dropped their badge rows entirely. That is not a
    // cosmetic loss — the badge row is the authority disclosure, and the spoke's rule is that
    // it is sourced from the descriptor and never quietly omitted. Having a dependency is not
    // a reason to stop saying what a plugin touches.
    //
    // Badges are packed FIRST so the disclosure gets the guaranteed width; the requirement
    // takes what is left. Both drop off the same overflow edge, which is the pre-existing
    // behaviour of this row.
    if note.is_some() || !badges.is_empty() {
        let mut x = rect.left() + pad;
        let y = rect.bottom() - 21.0;
        for (index, badge) in badges.iter().enumerate() {
            let bw = badge_w(ui, badge);
            if x + bw > rect.right() - pad {
                break;
            }
            let resp = badge_capsule(
                ui,
                card.resp.id.with(("capability-badge", index)),
                Pos2::new(x, y),
                badge,
                Sense::hover(),
                false,
            );
            a11y_label(&resp, badge.detail);
            x = resp.rect.right() + 6.0;
            resp.on_hover_text(badge.detail);
        }
        if let Some((text, unmet)) = note {
            // `Modules` is the plugins glyph: the thing being required IS another plugin, so
            // the chip's logo names its subject the way every other capsule's does. Warn tier
            // while the requirement is off — the same orange this kit gives any consequence —
            // and Read tier once it is met, because a satisfied dependency is a plain fact.
            let dependency = PluginBadge {
                icon: Some(crate::design::icons::Icon::Modules),
                label: text,
                detail: text,
                tier: if unmet {
                    BadgeTier::Warn
                } else {
                    BadgeTier::Read
                },
            };
            if x + badge_w(ui, &dependency) <= rect.right() - pad {
                let resp = badge_capsule(
                    ui,
                    card.resp.id.with("requires-badge"),
                    Pos2::new(x, y),
                    &dependency,
                    Sense::hover(),
                    false,
                );
                a11y_label(&resp, text);
                resp.on_hover_text(text);
            }
        }
    }
    a11y_switch(&card.resp, label, on);
    card.resp.clicked()
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

// Included controls return their editor response so shells can attach focused overlays while
// preserving one implementation of the field geometry.
include!("fields.rs");

#[cfg(test)]
#[path = "editor_tests.rs"]
mod editor_tests;
