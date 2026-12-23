//! The sheet: the one way a kit app puts something modal over its page.
//!
//! Owner, 2026-09-09, on the phone, with a song's information over the
//! picture and no way out of it but a force quit: "every panel and modal
//! MUST HAVE A CLOSE BUTTON … it is also not scrollable … nothing on Rasat
//! is scrollable until I ask, half stuck, half clipped, with no actions or
//! buttons in sight." A rule from three months earlier, said again. So it
//! lives here, where an app cannot skip it: a sheet has a title bar with a
//! Close button, closes on Esc and on a tap outside, its body scrolls, and
//! it is never taller than the page. An app writes the body; the rest is
//! the kit's.

use egui::{Align2, Id, Pos2, Rect, Sense, Stroke, Vec2};

use crate::design::geometry::{Height, Pad, Radius};
use crate::design::icons::{draw_icon, Icon};
use crate::design::typography::Token;

/// The title bar's height, and the close button's square.
pub const HEADER_H: f32 = 44.0;
const CLOSE: f32 = Height::Control.pt();
/// The gap between the sheet and the page edge.
const MARGIN: f32 = Pad::Panel.pt() as f32;
/// The inset of the title and of the body: the dialog tier.
const INSET: f32 = Pad::Dialog.pt() as f32;
const MAX_W: f32 = 560.0;

/// What the sheet reported this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SheetResponse {
    /// The person closed it: the button, Esc, or a tap outside. `open` has
    /// already been set false.
    pub closed: bool,
    /// Which exit it was: "close", "esc" or "outside" — what a log names
    /// when a sheet closes under a finger that meant something else.
    pub how: Option<&'static str>,
}

/// Show the keyboard shortcuts guide; Command/Ctrl+Shift+/ opens it.
/// Escape, the close button, and the backdrop use the regular sheet behavior.
pub fn shortcuts(
    ctx: &egui::Context,
    id: impl std::hash::Hash,
    open: &mut bool,
    body: impl FnOnce(&mut egui::Ui),
) -> SheetResponse {
    if ctx.input_mut(|input| {
        input.consume_key(
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            egui::Key::Slash,
        )
    }) {
        *open = true;
    }
    show(ctx, id, "Shortcuts", open, body)
}

/// The body of a keyboard-help sheet: one row per `(keys, action)` pair, in
/// the order given. Keys sit in a monospace column as wide as the widest
/// chord, so every action starts at the same edge, and an action wraps
/// rather than running off the sheet. Where the sheet is too narrow for two
/// columns, each action stacks under its keys. The caller owns the words
/// (translated already) and what the keys do; this lays them out.
pub fn shortcut_list(ui: &mut egui::Ui, rows: &[(&str, &str)]) {
    const GAP: f32 = 16.0;
    /// The narrowest an action column may be before the rows stack.
    const MIN_ACTION: f32 = 140.0;
    let pal = crate::design::palette::current();
    let key_width = rows
        .iter()
        .map(|(keys, _)| {
            Token::Mono
                .layout_no_wrap(ui.painter(), (*keys).to_owned(), pal.fg)
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    let stacked = ui.available_width() < key_width + GAP + MIN_ACTION;
    for (i, (keys, action)) in rows.iter().enumerate() {
        if i > 0 {
            ui.add_space(if stacked { 8.0 } else { 4.0 });
        }
        let action = egui::Label::new(Token::Body.rich(*action, pal).color(pal.fg_dim)).wrap();
        if stacked {
            ui.label(Token::Mono.rich(*keys, pal));
            ui.add(action);
        } else {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.allocate_ui_with_layout(
                    Vec2::new(key_width, 0.0),
                    egui::Layout::left_to_right(egui::Align::Min),
                    |ui| {
                        ui.set_min_width(key_width);
                        ui.label(Token::Mono.rich(*keys, pal));
                    },
                );
                ui.add_space(GAP);
                ui.add(action);
            });
        }
    }
}

/// Show a sheet titled `title` while `open` is true, with `body` inside a
/// scrolling area. It sits on the page's content, the page's width up to
/// 560 points, and never taller than the page: a longer body scrolls.
/// Close: the button at the right of the title bar, Esc, a tap outside.
pub fn show(
    ctx: &egui::Context,
    id: impl std::hash::Hash,
    title: &str,
    open: &mut bool,
    body: impl FnOnce(&mut egui::Ui),
) -> SheetResponse {
    if !*open {
        return SheetResponse::default();
    }
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|data| data.insert_temp(Id::new("kit-sheet-frame"), frame));
    let pal = crate::design::palette::current();
    let id = Id::new(("kit-sheet", id));
    let page = ctx.content_rect();
    let w = (page.width() - 2.0 * MARGIN).clamp(120.0, MAX_W);
    let max_h = (page.height() - 2.0 * MARGIN).max(HEADER_H + 40.0);
    let left = page.center().x - w / 2.0;
    let top = page.top() + MARGIN;

    // the backdrop: the page dimmed, and a tap on it closes the sheet
    let backdrop = egui::Area::new(id.with("backdrop"))
        .order(egui::Order::Foreground)
        .fixed_pos(page.min)
        .movable(false)
        // The Area positions and blocks; its explicit children own all actions.
        .sense(Sense::hover())
        .interactable(true)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(page.size(), Sense::click());
            ui.painter()
                .rect_filled(rect, 0.0, crate::design::palette::modal_scrim());
            // WCAG 2.2 SC 4.1.2: this dismiss-on-click backdrop is real, page-covering
            // click-sensed surface — and so a real, keyboard-focusable Tab stop — that
            // painted no accessible name at all before this. Naming it also makes it a
            // genuine keyboard route (Enter/Space activate a focused clickable response),
            // not merely a label on a pointer-only convenience.
            crate::components::a11y_label(&resp, "Dismiss");
            crate::components::focus_ring(ui.painter(), &resp, 0.0);
            resp
        });

    let mut closed = false;
    // Popups belong above their owning sheet. Tooltip order would paint the
    // body over a ComboBox menu and intercept clicks on the overlapping items.
    let sheet = egui::Area::new(id.with("sheet"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(left, top))
        .movable(false)
        // The Area positions and blocks; its explicit children own all actions.
        .sense(Sense::hover())
        .show(ctx, |ui| {
            let own = ui.unique_id();
            ui.set_max_width(w);
            ui.set_max_height(max_h);
            egui::Frame::NONE
                .fill(pal.panel)
                .stroke(Stroke::new(1.0, pal.edge))
                .corner_radius(Radius::Overlay)
                .show(ui, |ui| {
                    ui.set_width(w - 2.0);
                    // the title bar: the title, and Close at its right
                    let (bar, _) =
                        ui.allocate_exact_size(Vec2::new(w - 2.0, HEADER_H), Sense::hover());
                    let name = Token::CardTitle.layout_no_wrap(ui.painter(), title, pal.fg);
                    ui.painter().galley(
                        Align2::LEFT_CENTER
                            .anchor_size(Pos2::new(bar.left() + INSET, bar.center().y), name.size())
                            .min,
                        name,
                        pal.fg,
                    );
                    let close_rect = Rect::from_center_size(
                        Pos2::new(bar.right() - 8.0 - CLOSE / 2.0, bar.center().y),
                        Vec2::splat(CLOSE),
                    );
                    let close = ui.interact(close_rect, id.with("close"), Sense::click());
                    crate::components::a11y_label(&close, "Close");
                    let t = crate::components::hover_t(ui, &close);
                    if t > 0.0 {
                        ui.painter().rect_filled(
                            close_rect,
                            Radius::Surface,
                            pal.well.gamma_multiply(t),
                        );
                    }
                    crate::components::focus_ring(ui.painter(), &close, Radius::Surface);
                    draw_icon(ui.painter(), close_rect.shrink(8.0), Icon::Close, pal.fg);
                    if close.clicked() {
                        closed = true;
                    }
                    ui.painter().hline(
                        bar.left()..=bar.right(),
                        bar.bottom(),
                        Stroke::new(1.0, pal.edge),
                    );
                    // the body, scrolling, within what is left of the page
                    crate::components::scroll::ScrollArea::vertical()
                        .id_salt(id.with("scroll"))
                        .max_height(max_h - HEADER_H - 2.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            egui::Frame::NONE.inner_margin(INSET as i8).show(ui, |ui| {
                                // What the scroll bar leaves: a body that scrolls must not
                                // push the bar past the sheet's edge.
                                ui.set_width(ui.available_width().min(w - 2.0 - 2.0 * INSET));
                                body(ui);
                            });
                        });
                });
            own
        });
    #[cfg(feature = "accesskit")]
    ctx.accesskit_node_builder(sheet.inner, |node| {
        let (from, to) = (sheet.response.rect.min, sheet.response.rect.max);
        node.set_role(egui::accesskit::Role::Dialog);
        node.set_label(title);
        node.set_modal();
        node.set_bounds(egui::accesskit::Rect {
            x0: from.x.into(),
            y0: from.y.into(),
            x1: to.x.into(),
            y1: to.y.into(),
        });
    });
    // Clicking the backdrop raises its Area, including on the dismissal frame.
    // Keep the sheet directly above it across reopenings without raising either
    // above independent foreground popups belonging to the sheet.
    ctx.set_sublayer(backdrop.response.layer_id, sheet.response.layer_id);
    // The keyboard stays with the sheet: what is dimmed cannot be reached.
    ctx.memory_mut(|memory| memory.set_modal_layer(backdrop.response.layer_id));
    let esc = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    // a tap outside: the backdrop's own click, which the sheet's widgets
    // (above it) never share
    let outside = backdrop.inner.clicked()
        && !sheet.response.rect.contains(ctx.input(|i| {
            i.pointer
                .interact_pos()
                .unwrap_or(Pos2::new(f32::NAN, f32::NAN))
        }));
    let how = if closed {
        Some("close")
    } else if esc {
        Some("esc")
    } else if outside {
        Some("outside")
    } else {
        None
    };
    if how.is_some() {
        *open = false;
        return SheetResponse { closed: true, how };
    }
    SheetResponse::default()
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

/// Whether a shared sheet was shown in this frame, including its dismissal frame.
/// App keyboard handlers called after the shell use this to avoid acting behind
/// About or treating the same Escape as a second action. This excludes native
/// resize handles, which also use foreground layers but are not transient UI.
#[must_use]
pub fn shown_this_frame(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<u64>(Id::new("kit-sheet-frame")))
        == Some(ctx.cumulative_frame_nr())
}

/// Whether a sheet is over the page: shown in this frame, or in the last one
/// for a page that asks before it draws its sheets.
#[cfg(feature = "app")]
pub(crate) fn over_the_page(ctx: &egui::Context) -> bool {
    let shown = ctx.data(|data| data.get_temp::<u64>(Id::new("kit-sheet-frame")));
    shown.is_some_and(|frame| frame + 1 >= ctx.cumulative_frame_nr())
}

#[cfg(test)]
mod visibility_tests {
    #[test]
    fn dismissal_frame_is_owned_but_next_frame_is_clear() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut open = true;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            assert!(!super::shown_this_frame(ctx));
            super::show(ctx, "visibility-test", "Sheet", &mut open, |ui| {
                ui.label("body");
            });
            assert!(super::shown_this_frame(ctx));
        });
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..egui::RawInput::default()
        };
        let _ = ctx.run(input, |ctx| {
            super::show(ctx, "visibility-test", "Sheet", &mut open, |_| {});
            assert!(!open);
            assert!(super::shown_this_frame(ctx));
        });
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            super::show(ctx, "visibility-test", "Sheet", &mut open, |_| {});
            assert!(!super::shown_this_frame(ctx));
        });
    }

    #[test]
    fn ctrl_slash_opens_the_shortcuts_guide() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut open = false;
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Slash,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            }],
            ..egui::RawInput::default()
        };
        let _ = ctx.run(input, |ctx| {
            super::shortcuts(ctx, "shortcuts-guide", &mut open, |ui| {
                ui.label("body");
            });
        });
        assert!(open);
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            super::shortcuts(ctx, "shortcuts-guide", &mut open, |_| {});
        });
        assert!(!open);
    }
}
