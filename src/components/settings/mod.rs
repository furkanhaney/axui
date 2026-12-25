//! Settings-page components ported from the web design mock (`web/studio.html` /
//! `web/styles/studio.css`, the `settings` tab): section cards (`.panel`/`.sec-head`), the
//! theme segmented control (`.seg`), and the canvas-defaults toggle chips (`.togglegrid .tg`).
//!
//! Kept in its own file (not `kit.rs`) because another lane owns `kit.rs`/`controls.rs` while
//! this ships — see the settings-parity work item. Wired in with one `pub mod settings_kit;`
//! line in `lib.rs`.

use egui::{self, Align2, Color32, Pos2, Sense, Stroke, Vec2};

use crate::components::{
    a11y_toggle, glass_btn, glass_btn_hover, glass_ring, hover_t, lerp_color, PanelBudget,
};
use crate::design::icons::Icon;
use crate::design::typography::Token;

/// One Settings section, styled like the web mock's `.panel`: a quiet bordered card with a
/// small leading icon (optional — not every section has a fitting glyph in the kit's catalog)
/// and an uppercase overline title, in place of the flat in-panel section labels this
/// replaces. Registered against the SAME page-local `PanelBudget` as every other content
/// panel on the page — sibling cards are legal (each call borrows the budget only for its own
/// body), a card nested inside another card is still the compile error `one_level_panel`
/// already gives.
///
/// **The title is ellipsized to the room the header has, and carries the full string as its
/// hover text when it was cut.** It used to be a bare `ui.label`, and a bare label that does
/// not fit does not clip in egui — it makes room for itself (`egui::Ui::max_rect`'s own doc:
/// "If a new widget doesn't fit within the `max_rect` then the Ui will make room for it by
/// expanding both `min_rect` and `max_rect`"). So a `title` the caller did not write — a
/// discovered app's display name is runtime data, as unbounded as a device name — widened
/// the whole card and every row drawn inside it. Settings found it with a 68-character name
/// on a 420pt phone frame and wrote its own `card_title` to stand in front of this call;
/// that copy is what the roof's doctrine forbids, and
/// `long_title_card_is_no_wider_than_a_short_one` is the witness that lets it be deleted.
///
/// Search is unaffected wherever a caller filters on the title: only the DRAWN text is
/// capped, and the caller still holds the string it passed.
pub fn section_card<R>(
    ui: &mut egui::Ui,
    budget: &mut PanelBudget,
    icon: Option<Icon>,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    crate::components::one_level_panel(ui, budget, |ui| {
        ui.set_width(ui.available_width());
        let pal = crate::design::palette::current();
        ui.horizontal(|ui| {
            if let Some(icon) = icon {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                crate::design::icons::draw_icon(ui.painter(), rect, icon, pal.fg_faint);
                ui.add_space(7.0);
            }
            // Read HERE and nowhere else: after the icon and its gap and their item spacing
            // (subtracting the two by hand was 8pt wrong, which is a card that still spills),
            // and before the label, since it is the label that widens `max_rect` — a budget
            // read afterwards measures the damage rather than the room. A horizontal layout
            // leaves its CURSOR unbounded but `available_width` still intersects `max_rect`,
            // so this is the real remaining width, not infinity.
            let room = ui.available_width();
            let (shown, cut) =
                crate::components::ellipsize(ui.painter(), Token::Overline, title, room);
            let header = ui.label(Token::Overline.rich(shown, pal).color(pal.fg_faint));
            if cut {
                // `ellipsize`'s own contract: a cut owes a tooltip carrying the full text,
                // or the reader is told a name continues and never told what it continues to.
                crate::components::tooltip(header, title);
            }
        });
        ui.add_space(10.0);
        add_contents(ui)
    })
    .inner
}

/// [`seg_pick`]'s fixed row height — public so a caller wrapping it in a fixed-height lane
/// (`kit::control_row`, `PanelBudget` rows) can size that lane from the same constant instead
/// of a copied magic number that can silently drift out of sync.
pub const SEG_PICK_HEIGHT: f32 = crate::design::geometry::Height::Control.pt();

/// The web mock's `.seg`: joined pill buttons sharing one outline, the selected one filled
/// `accent_soft` with accent-coloured text — visually one strip, not `choice_pill`'s separate
/// floating pills. `options` is `(label, selected)` in display order; returns the clicked
/// index (never the already-selected one).
///
/// Accessibility is unchanged from the pill it replaces: every option still calls
/// [`a11y_toggle`], the same hook `choice_pill` uses, so each segment keeps exposing
/// `WidgetType::SelectableLabel` (an accesskit `Button` with the option text as its name) —
/// the golden kittests query `Role::Button` by these names ("Dark"/"Light"/"Deep" + their
/// localizations) and see no difference from the pill layout this replaces.
pub fn seg_pick(ui: &mut egui::Ui, options: &[(&str, bool)]) -> Option<usize> {
    const HEIGHT: f32 = SEG_PICK_HEIGHT;
    const H_PAD: f32 = 16.0;
    const RADIUS: u8 = (HEIGHT / 2.0) as u8;

    let pal = crate::design::palette::current();
    let mut clicked = None;
    let widths: Vec<f32> = options
        .iter()
        .map(|(label, _)| {
            let words = Token::Control.layout_no_wrap(ui.painter(), *label, Color32::WHITE);
            words.size().x + H_PAD * 2.0
        })
        .collect();
    // Its own size, not `ui.horizontal`: that takes the least height of a row and grows down
    // from there, so among other parts the strip stood low and made its row taller. And left
    // to right in a row that fills from its far end too, or the options read backwards.
    let whole = Vec2::new(widths.iter().sum(), HEIGHT);
    let along = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(whole, along, |ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let n = options.len();
        let mut rects: Vec<egui::Rect> = Vec::with_capacity(n);
        for (i, (label, selected)) in options.iter().enumerate() {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(widths[i], HEIGHT), Sense::click());
            rects.push(rect);
            let t = hover_t(ui, &resp);
            let selected = *selected;
            // 2026-08-23 (owner, asked four times): the SELECTED fill is a true capsule,
            // filling its segment — never a position-dependent corner set. Deriving the
            // corners from the segment's index made the last segment render capped on the
            // right and SQUARE on the left, which is an off-tier corner on an interactive
            // one-line control and therefore unrepresentable by `geometry::pill`. The
            // previous comment here asserted the opposite ("the selected segment must never
            // get a capsule of its own") and is DELETED, not amended: three earlier fix
            // attempts read it, concluded the asymmetry was intentional, and left. A comment
            // defending a defect is why the defect survives.
            //
            // Unselected segments keep the strip's real corner geometry, so the joined
            // outline is unchanged; only the moving indicator is a capsule.
            let p = ui.painter();
            let corners = egui::CornerRadius {
                nw: if i == 0 { RADIUS } else { 0 },
                sw: if i == 0 { RADIUS } else { 0 },
                ne: if i + 1 == n { RADIUS } else { 0 },
                se: if i + 1 == n { RADIUS } else { 0 },
            };
            // The track runs behind the selected capsule's corners too, and the capsule
            // fills its whole segment (owner, 2026-12-24): inset, it stood in a gap where
            // the page showed through.
            let warm = if selected { 0.0 } else { t };
            p.rect_filled(
                rect,
                corners,
                lerp_color(glass_btn(), glass_btn_hover(), warm),
            );
            if selected {
                p.rect_filled(
                    rect,
                    crate::design::geometry::pill(rect.height()),
                    pal.accent_soft,
                );
            }
            let fg = if selected { pal.accent } else { pal.fg_dim };
            Token::Control.paint(p, rect.center(), Align2::CENTER_CENTER, *label, fg);
            crate::components::focus_ring(p, &resp, corners);
            a11y_toggle(&resp, label, selected);
            if resp.clicked() && !selected {
                clicked = Some(i);
            }
        }
        // Hairline separators between adjacent UNSELECTED neighbours only — the web
        // mock's `.seg` border-right. A selected segment's accent-soft fill already
        // reads as its own boundary, so butting a line against it would double the
        // seam the single outer stroke below removes.
        let p = ui.painter();
        for i in 0..n.saturating_sub(1) {
            if !options[i].1 && !options[i + 1].1 {
                let x = rects[i].right();
                p.line_segment(
                    [
                        Pos2::new(x, rects[i].top() + 5.0),
                        Pos2::new(x, rects[i].bottom() - 5.0),
                    ],
                    Stroke::new(1.0, pal.edge),
                );
            }
        }
        // ONE outline around the whole strip, painted once — never per segment — so
        // the control reads as one joined shape sharing a single edge, matching the
        // web mock's `.seg` (one border, rounded only at the two ends). Per-segment
        // `rect_stroke` here was the doubled-seam/gap bug: every inner segment painted
        // a full 4-sided box, so two overlapping strokes met at each internal boundary.
        if let (Some(first), Some(last)) = (rects.first(), rects.last()) {
            let outer = egui::Rect::from_min_max(first.min, last.max);
            p.rect_stroke(
                outer,
                RADIUS,
                Stroke::new(1.0, pal.edge),
                egui::StrokeKind::Inside,
            );
        }
    });
    clicked
}

/// The web mock's `.togglegrid`: a wrapping row of [`toggle_chip`]s with fixed 8pt spacing on
/// BOTH axes, owned by the grid itself. `toggle_chip`'s 30pt capsules touched/overlapped when a
/// call site laid them out in a bare `ui.horizontal_wrapped` (egui's default wrap spacing is too
/// tight vertically) and the row's left edge drifted between wraps — the fix is structural: no
/// caller can reintroduce the overlap because the grid, not the call site, owns the spacing.
pub fn chip_grid<R>(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    const GAP: f32 = 8.0;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(GAP);
        ui.horizontal_wrapped(add_contents).inner
    })
    .inner
}

/// The web mock's `.togglegrid .tg`: a rounded chip with a small leading state dot, filled
/// `accent_soft` with accent text (+ an accent dot) when on, an edge outline with faint text
/// (+ a faint dot) when off. Replaces the bare `choice_pill` the canvas-defaults row used
/// before, same click contract (returns whether this call's click toggled it).
///
/// Same accessibility contract as `seg_pick`/`choice_pill`: [`a11y_toggle`] names the chip
/// with `label` and carries `on` as the selected state.
pub fn toggle_chip(ui: &mut egui::Ui, label: &str, on: bool) -> bool {
    // The shared constant, not a copy of its value: `kit::slider` sits beside this chip in
    // Settings' Volume row, and two controls that agree by coincidence stop agreeing the
    // first time one of them is edited.
    const HEIGHT: f32 = crate::components::controls::BAND_CONTROL_H;
    const DOT: f32 = 6.0;
    const H_PAD: f32 = 12.0;
    const GAP: f32 = 6.0;

    let pal = crate::design::palette::current();
    let galley = Token::Control.layout_no_wrap(ui.painter(), label, Color32::WHITE);
    let width = H_PAD * 2.0 + DOT + GAP + galley.size().x;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, HEIGHT), Sense::click());
    let t = hover_t(ui, &resp);
    let fill = if on {
        pal.accent_soft
    } else {
        lerp_color(glass_btn(), glass_btn_hover(), t)
    };
    let p = ui.painter();
    p.rect_filled(rect, crate::design::geometry::pill(HEIGHT), fill);
    p.rect_stroke(
        rect,
        crate::design::geometry::pill(HEIGHT),
        Stroke::new(
            if on { 1.4 } else { 1.0 },
            if on {
                crate::design::palette::accent()
            } else {
                lerp_color(
                    glass_ring(),
                    crate::design::palette::accent().gamma_multiply(0.5),
                    t,
                )
            },
        ),
        egui::StrokeKind::Middle,
    );
    let dot_center = Pos2::new(rect.left() + H_PAD + DOT / 2.0, rect.center().y);
    p.circle_filled(
        dot_center,
        DOT / 2.0,
        if on {
            crate::design::palette::accent()
        } else {
            pal.fg_faint
        },
    );
    let fg = if on { pal.fg } else { pal.fg_dim };
    Token::Control.paint(
        p,
        Pos2::new(rect.left() + H_PAD + DOT + GAP, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        fg,
    );
    crate::components::focus_ring(p, &resp, crate::design::geometry::pill(HEIGHT));
    crate::components::a11y_switch(&resp, label, on);
    resp.clicked()
}

/// A Settings-card fold row: `kit::fold_header_sized` at a roomier 28 pt with a
/// right-aligned status, persisted per `id` — and, unlike a floating panel's
/// `kit::fold_section`, it defaults CLOSED. On a settings page the collapsed state is the
/// resting state (owner 2026-08-18: collapsed keyboard groups keep the page compact); the
/// status string is what keeps a closed row informative instead of bare.
pub fn fold_row(
    ui: &mut egui::Ui,
    id: crate::components::labels::Id<'_>,
    title: &str,
    status: Option<String>,
) -> bool {
    let id = id.0;
    let key = egui::Id::new(("settings_fold", id));
    let mut open = ui.ctx().data_mut(|d| *d.get_persisted_mut_or(key, false));
    let shown = crate::components::fold_header_sized(ui, &mut open, title, status, 28.0);
    ui.ctx().data_mut(|d| d.insert_persisted(key, open));
    shown
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

/// One settings line's height, without a hint under its label.
pub const LINE_H: f32 = 40.0;
/// The same with a one-line hint.
const LINE_HINT_H: f32 = 54.0;
/// Room kept between a line's label and its control.
const LINE_GAP: f32 = 16.0;
/// How many rows its words may take before they are cut. A line grows with them.
pub(crate) const LINE_ROWS: usize = 6;
/// Room kept above and below words that take more rows than usual, together.
pub(crate) const LINE_PAD: f32 = 8.0;

type Words = std::sync::Arc<egui::Galley>;

/// The words of a line, laid out `width` wide, and how tall the line is with them.
fn line_words(
    ui: &egui::Ui,
    width: f32,
    label: &str,
    hint: Option<&str>,
    ink: Color32,
) -> (Words, Option<Words>, f32) {
    let faint = crate::design::palette::current().fg_faint;
    let (p, width) = (ui.painter(), width.max(1.0));
    let label = Token::Control.layout_wrapped(p, label, ink, width, LINE_ROWS);
    let hint = hint.map(|h| Token::Subtitle.layout_wrapped(p, h, faint, width, LINE_ROWS));
    let words = label.size().y + hint.as_ref().map_or(0.0, |h| h.size().y + 2.0);
    let least = if hint.is_some() { LINE_HINT_H } else { LINE_H };
    (label, hint, least.max(words + LINE_PAD))
}

/// The label and optional hint of a line, left-aligned and vertically centred in `rect`,
/// wrapped to its width.
fn line_text(ui: &egui::Ui, rect: egui::Rect, label: &str, hint: Option<&str>, strong: bool) {
    let pal = crate::design::palette::current();
    let p = ui.painter();
    let ink = if strong { pal.fg } else { pal.fg_dim };
    let (label, hint, _) = line_words(ui, rect.width(), label, hint, ink);
    let height = label.size().y + hint.as_ref().map_or(0.0, |h| h.size().y + 2.0);
    let mut y = rect.center().y - height / 2.0;
    let label_h = label.size().y;
    p.galley(Pos2::new(rect.left(), y), label, pal.fg);
    y += label_h + 2.0;
    if let Some(hint) = hint {
        p.galley(Pos2::new(rect.left(), y), hint, pal.fg_faint);
    }
}

/// One setting as a line: its label (and an optional one-line hint under it) at the left,
/// its control at the right, on the line's vertical centre. The control is drawn first, so
/// the label wraps into whatever room it leaves. The grammar every row of a settings page
/// shares, whatever its control: [`switch_line`], [`choice_line`], [`slider_line`], or a
/// caller's own (a field, a button).
pub fn line<R>(
    ui: &mut egui::Ui,
    label: &str,
    hint: Option<&str>,
    add_control: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let width = ui.available_width();
    // What the control leaves for the words is known once it is drawn, so the height they
    // took last time is kept.
    let kept = ui.next_auto_id().with(("line height", label));
    let least = if hint.is_some() { LINE_HINT_H } else { LINE_H };
    let height = ui.data(|d| d.get_temp::<f32>(kept)).unwrap_or(least);
    ui.allocate_ui_with_layout(
        Vec2::new(width, height),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            let outer = ui.max_rect();
            ui.set_min_size(Vec2::new(width, height));
            // The control is heard inside a group with the line's own words.
            #[cfg(feature = "accesskit")]
            ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
                node.set_role(egui::accesskit::Role::Group);
                node.set_label(label);
                node.set_bounds(egui::accesskit::Rect {
                    x0: outer.left().into(),
                    y0: outer.top().into(),
                    x1: outer.right().into(),
                    y1: (outer.top() + height).into(),
                });
                if let Some(hint) = hint {
                    node.set_description(hint);
                }
            });
            let out = add_control(ui);
            // Right to left: what is left of the control is the label's, the full height of
            // the line, so the label centres on the same line as the control.
            let rest = ui.available_rect_before_wrap();
            let text = egui::Rect::from_min_max(
                Pos2::new(outer.left(), outer.top()),
                Pos2::new(
                    (rest.right() - LINE_GAP).max(outer.left()),
                    outer.top() + height,
                ),
            );
            line_text(ui, text, label, hint, true);
            let ink = crate::design::palette::current().fg;
            let needed = line_words(ui, text.width(), label, hint, ink).2;
            if (needed - height).abs() > 0.5 {
                ui.data_mut(|d| d.insert_temp(kept, needed));
                crate::components::draw_again(ui.ctx(), "a settings line fits its words");
            }
            out
        },
    )
    .inner
}

/// A setting that is on or off, as a line with a switch at its right. The whole line is the
/// control: a click anywhere on it flips the switch. Returns whether this frame's click asked
/// to flip it; the caller writes the new state.
pub fn switch_line(ui: &mut egui::Ui, label: &str, hint: Option<&str>, on: bool) -> bool {
    let pal = crate::design::palette::current();
    let width = ui.available_width();
    let height = line_words(ui, width - 36.0 - LINE_GAP, label, hint, pal.fg).2;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let t = hover_t(ui, &resp);
    if t > 0.0 {
        ui.painter().rect_filled(
            rect.expand2(Vec2::new(6.0, 0.0)),
            crate::design::geometry::Radius::Surface,
            glass_btn_hover().gamma_multiply(t),
        );
    }
    let track = egui::Rect::from_center_size(
        Pos2::new(rect.right() - 18.0, rect.center().y),
        Vec2::new(36.0, 20.0),
    );
    let text =
        egui::Rect::from_min_max(rect.min, Pos2::new(track.left() - LINE_GAP, rect.bottom()));
    line_text(ui, text, label, hint, true);
    let k = ui.ctx().animate_bool(resp.id.with("knob"), on);
    let p = ui.painter();
    p.rect_filled(
        track,
        crate::design::geometry::pill(track.height()),
        lerp_color(pal.edge, crate::design::palette::accent(), k),
    );
    p.circle_filled(
        Pos2::new(
            track.left() + 10.0 + k * (track.width() - 20.0),
            track.center().y,
        ),
        7.0,
        lerp_color(pal.fg, pal.on_accent, k),
    );
    crate::components::focus_ring(p, &resp, crate::design::geometry::Radius::Surface);
    crate::components::a11y_switch(&resp, label, on);
    crate::components::told::describe_control(&resp, hint.unwrap_or_default());
    resp.clicked()
}

/// The most a segmented control may take of a line before a dropdown is the better shape.
const SEG_MAX_SHARE: f32 = 0.6;

/// One choice among named options, as a line: a segmented control at its right when the
/// options are few (three or fewer) and short enough to sit beside the label, a dropdown
/// otherwise — so a list of eight timeouts is one tidy field, not a strip across the page.
/// `picks` is `(label, selected)` in display order; returns the index chosen this frame
/// (never the one already selected). `id` keeps the dropdown's state apart from others.
pub fn choice_line(
    ui: &mut egui::Ui,
    id: &str,
    label: &str,
    hint: Option<&str>,
    picks: &[(&str, bool)],
) -> Option<usize> {
    let measure = |ui: &egui::Ui, text: &str| {
        Token::Control
            .layout_no_wrap(ui.painter(), text, Color32::WHITE)
            .size()
            .x
    };
    let strip: f32 = picks.iter().map(|(text, _)| measure(ui, text) + 32.0).sum();
    let segmented = picks.len() <= 3 && strip <= ui.available_width() * SEG_MAX_SHARE;
    line(ui, label, hint, |ui| {
        if segmented {
            // Left to right inside the right-to-left line, or the options read backwards.
            return ui
                .allocate_ui_with_layout(
                    Vec2::new(strip, ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        // `seg_pick` starts its strip at the top of its row: pad it down
                        // to the line's centre by hand.
                        ui.add_space(((ui.available_height() - SEG_PICK_HEIGHT) / 2.0).max(0.0));
                        seg_pick(ui, picks)
                    },
                )
                .inner;
        }
        let before = picks.iter().position(|(_, selected)| *selected);
        let mut value = before.unwrap_or(usize::MAX);
        ui.scope(|ui| {
            ui.set_max_width(220.0);
            crate::components::inputs::choice_field(
                ui,
                crate::components::labels::Id(id),
                &mut value,
                crate::components::labels::A11y(label),
                crate::components::labels::Placeholder("—"),
                picks.iter().enumerate().map(|(i, (text, _))| (i, *text)),
            );
        });
        (Some(value) != before && value != usize::MAX).then_some(value)
    })
}

/// A setting with a few ordered stops (slowest to fastest), as a line naming the setting
/// and the stop it is at, with a [`stepped_slider`](crate::components::stepped_slider) under
/// it. Returns the stop chosen this frame.
pub fn slider_line(
    ui: &mut egui::Ui,
    label: &str,
    steps: &[(f64, &str)],
    selected: usize,
) -> Option<usize> {
    let pal = crate::design::palette::current();
    let current = steps.get(selected).map_or("", |s| s.1);
    line(ui, label, None, |ui| {
        ui.label(egui::RichText::new(current).color(pal.fg_faint));
    });
    let picked = crate::components::stepped_slider(ui, label, steps, selected);
    picked.filter(|&p| p != selected)
}

/// One option of a list where exactly one is chosen (a language, a keyboard layout), as a
/// line: its name, an optional hint under it, and a check at the right on the chosen one.
/// The whole line is the control. Returns whether it was clicked this frame while not
/// already chosen.
pub fn radio_line(ui: &mut egui::Ui, label: &str, hint: Option<&str>, selected: bool) -> bool {
    let pal = crate::design::palette::current();
    let width = ui.available_width();
    // Its words stand 4 points in, and end before the 20 of its mark.
    let height = line_words(ui, width - 24.0 - LINE_GAP, label, hint, pal.fg).2;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let t = hover_t(ui, &resp);
    let p = ui.painter();
    if selected {
        p.rect_filled(
            rect.expand2(Vec2::new(6.0, 0.0)),
            crate::design::geometry::Radius::Surface,
            pal.accent_soft,
        );
    } else if t > 0.0 {
        p.rect_filled(
            rect.expand2(Vec2::new(6.0, 0.0)),
            crate::design::geometry::Radius::Surface,
            glass_btn_hover().gamma_multiply(t),
        );
    }
    let mark = egui::Rect::from_center_size(
        Pos2::new(rect.right() - 12.0, rect.center().y),
        Vec2::splat(16.0),
    );
    if selected {
        crate::design::icons::draw_icon(p, mark, Icon::Complete, pal.accent);
    }
    let text = egui::Rect::from_min_max(
        Pos2::new(rect.left() + 4.0, rect.top()),
        Pos2::new(mark.left() - LINE_GAP, rect.bottom()),
    );
    line_text(ui, text, label, hint, selected);
    crate::components::focus_ring(
        ui.painter(),
        &resp,
        crate::design::geometry::Radius::Surface,
    );
    a11y_toggle(&resp, label, selected);
    crate::components::told::describe_control(&resp, hint.unwrap_or_default());
    resp.clicked() && !selected
}
