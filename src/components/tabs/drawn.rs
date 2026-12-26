//! What of `tabs` is drawn with egui, for apps written to egui itself.
use super::*;
use crate::design::icons::draw_icon;
use crate::design::typography::Token;
use egui::{Align2, CornerRadius, Rect, Sense, Stroke, Vec2};
use std::hash::Hash;

pub(super) const CORNERS: CornerRadius = CornerRadius::ZERO;

/// Hang tab `index`'s right-click menu on its response; returns the chosen row.
/// [`horizontal_tabs_with_menu`] and [`window_tabs_with_menu`] do this for
/// every tab; call it yourself only from a [`horizontal_tabs_with_context`] hook.
#[must_use]
pub fn tab_menu(
    response: &egui::Response,
    index: usize,
    tabs: &[HorizontalTab<'_>],
    menu: TabMenu,
) -> Option<TabCommand> {
    let chosen = crate::components::menu::context(response, &tab_menu_items(index, tabs, menu))?;
    TabCommand::ALL
        .into_iter()
        .find(|command| command.id() == chosen)
}

pub(super) fn insertion_slot(rects: &[Rect], x: f32) -> usize {
    rects
        .iter()
        .position(|rect| x < rect.center().x)
        .unwrap_or(rects.len())
}

/// Paint one horizontally scrolling work-tab rail and return its single action.
///
/// The selected tab is a surface joined to the content below it, not a filled
/// text chip. Dirty state has its own dot, the close mark lives inside the tab,
/// and both selection and close expose separate accessible controls.
pub fn horizontal_tabs(
    ui: &mut egui::Ui,
    id_salt: impl Hash,
    tabs: &[HorizontalTab<'_>],
) -> Option<HorizontalTabAction> {
    horizontal_tabs_with_context(ui, id_salt, tabs, |_, _| {})
}

/// The same rail with an add button right after the last tab, which answers
/// [`HorizontalTabAction::Add`]. `add` names what it adds ("New tab"), for the
/// tooltip and the accessible name. When the tabs overflow, the button stays
/// pinned at the rail's right end.
pub fn horizontal_tabs_with_add(
    ui: &mut egui::Ui,
    id_salt: impl Hash,
    tabs: &[HorizontalTab<'_>],
    add: &str,
) -> Option<HorizontalTabAction> {
    tabs_with_scrollbar(
        ui,
        id_salt,
        tabs,
        |_, _| {},
        crate::components::scroll::ScrollBarVisibility::VisibleWhenNeeded,
        Some(add),
    )
}

/// The same rail with a response hook for app-owned tab context menus.
/// The hook receives each tab's body response, so a right-click menu can use
/// [`crate::components::menu::context`] without Kit knowing the app's commands.
pub fn horizontal_tabs_with_context(
    ui: &mut egui::Ui,
    id_salt: impl Hash,
    tabs: &[HorizontalTab<'_>],
    mut context: impl FnMut(usize, &egui::Response),
) -> Option<HorizontalTabAction> {
    tabs_with_scrollbar(
        ui,
        id_salt,
        tabs,
        &mut context,
        crate::components::scroll::ScrollBarVisibility::VisibleWhenNeeded,
        None,
    )
}

/// The rail with the standard right-click menu on every tab (see
/// [`TabMenu`]), and an add button after the last tab when `add` is Some.
pub fn horizontal_tabs_with_menu(
    ui: &mut egui::Ui,
    id_salt: impl Hash,
    tabs: &[HorizontalTab<'_>],
    add: Option<&str>,
    menu: TabMenu,
) -> TabRailResponse {
    rail_with_menu(
        ui,
        id_salt,
        tabs,
        add,
        menu,
        crate::components::scroll::ScrollBarVisibility::VisibleWhenNeeded,
    )
}

/// [`horizontal_tabs_with_menu`] for a window strip, which has no scrollbar row.
pub fn window_tabs_with_menu(
    ui: &mut egui::Ui,
    id_salt: impl Hash,
    tabs: &[HorizontalTab<'_>],
    add: Option<&str>,
    menu: TabMenu,
) -> TabRailResponse {
    rail_with_menu(
        ui,
        id_salt,
        tabs,
        add,
        menu,
        crate::components::scroll::ScrollBarVisibility::AlwaysHidden,
    )
}

pub(super) fn rail_with_menu(
    ui: &mut egui::Ui,
    id_salt: impl Hash,
    tabs: &[HorizontalTab<'_>],
    add: Option<&str>,
    menu: TabMenu,
    visibility: crate::components::scroll::ScrollBarVisibility,
) -> TabRailResponse {
    let mut command = None;
    let action = tabs_with_scrollbar(
        ui,
        id_salt,
        tabs,
        |index, response| {
            if let Some(chosen) = tab_menu(response, index, tabs, menu) {
                command = Some((index, chosen));
            }
        },
        visibility,
        add,
    );
    TabRailResponse { action, command }
}

/// Tabs in a window strip scroll without introducing a second scrollbar row.
pub fn window_tabs(
    ui: &mut egui::Ui,
    id_salt: impl Hash,
    tabs: &[HorizontalTab<'_>],
) -> Option<HorizontalTabAction> {
    window_tabs_with_add(ui, id_salt, tabs, None)
}

/// [`window_tabs`] with an optional add button after the last tab, as in
/// [`horizontal_tabs_with_add`].
pub fn window_tabs_with_add(
    ui: &mut egui::Ui,
    id_salt: impl Hash,
    tabs: &[HorizontalTab<'_>],
    add: Option<&str>,
) -> Option<HorizontalTabAction> {
    tabs_with_scrollbar(
        ui,
        id_salt,
        tabs,
        |_, _| {},
        crate::components::scroll::ScrollBarVisibility::AlwaysHidden,
        add,
    )
}

pub(super) fn tabs_with_scrollbar(
    ui: &mut egui::Ui,
    id_salt: impl Hash,
    tabs: &[HorizontalTab<'_>],
    mut context: impl FnMut(usize, &egui::Response),
    visibility: crate::components::scroll::ScrollBarVisibility,
    add: Option<&str>,
) -> Option<HorizontalTabAction> {
    let palette = crate::design::palette::current();
    let rail = Rect::from_min_size(
        ui.cursor().min,
        Vec2::new(ui.available_width(), HORIZONTAL_TAB_RAIL_HEIGHT),
    );
    ui.painter().line_segment(
        [rail.left_bottom(), rail.right_bottom()],
        Stroke::new(1.0, palette.edge),
    );
    let base = ui.make_persistent_id(id_salt);
    let mut action = None;
    let add_room = if add.is_some() { ADD_SLOT } else { 0.0 };
    let shown = crate::components::scroll::ScrollArea::horizontal()
        .id_salt(base.with("scroll"))
        .scroll_bar_visibility(visibility)
        .max_width((rail.width() - add_room).max(0.0))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.set_height(HORIZONTAL_TAB_RAIL_HEIGHT);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let mut rects = Vec::with_capacity(tabs.len());
                let mut dragging = None;
                let mut dropped = None;
                for (index, tab) in tabs.iter().enumerate() {
                    let full_label_w = Token::Control
                        .layout_no_wrap(ui.painter(), tab.label, palette.fg)
                        .size()
                        .x;
                    let fixed = TAB_PAD * 2.0
                        + if tab.mark.is_some() { MARK_SLOT } else { 0.0 }
                        + if tab.dirty { DIRTY_SLOT } else { 0.0 }
                        + if tab.closable { CLOSE_SLOT } else { 0.0 };
                    let width = (full_label_w + fixed).clamp(TAB_MIN_WIDTH, TAB_MAX_WIDTH);
                    let (rect, mut response) = ui
                        .allocate_exact_size(Vec2::new(width, TAB_HEIGHT), Sense::click_and_drag());
                    rects.push(rect);
                    let previously_selected = ui.ctx().data_mut(|data| {
                        let key = response.id.with("selected-work-tab");
                        let previous = data.get_temp::<bool>(key).unwrap_or(false);
                        data.insert_temp(key, tab.selected);
                        previous
                    });
                    if tab.selected && !previously_selected {
                        response.scroll_to_me(Some(egui::Align::Center));
                    }
                    if response.dragged() {
                        dragging = Some(index);
                    }
                    if response.drag_stopped() {
                        dropped = Some(index);
                    }
                    let accessible = if tab.dirty {
                        format!("{}, modified", tab.label)
                    } else {
                        tab.label.to_owned()
                    };
                    crate::components::a11y_toggle(&response, &accessible, tab.selected);

                    if tab.selected {
                        ui.painter().rect_filled(rect, CORNERS, palette.bg);
                        ui.painter().rect_filled(
                            Rect::from_min_max(
                                rect.min,
                                egui::pos2(rect.right(), rect.top() + TOP_ACCENT),
                            ),
                            CORNERS,
                            palette.accent,
                        );
                        ui.painter().line_segment(
                            [rect.left_top(), rect.left_bottom()],
                            Stroke::new(1.0, palette.edge),
                        );
                        ui.painter().line_segment(
                            [rect.right_top(), rect.right_bottom()],
                            Stroke::new(1.0, palette.edge),
                        );
                    } else {
                        let t = crate::components::hover_t(ui, &response);
                        if t > 0.0 {
                            ui.painter()
                                .rect_filled(rect, CORNERS, palette.well.gamma_multiply(t));
                        }
                    }
                    crate::components::focus_ring(ui.painter(), &response, CORNERS);

                    let mut x = rect.left() + TAB_PAD;
                    if let Some((mark, color)) = tab.mark {
                        let mark_rect = Rect::from_center_size(
                            egui::pos2(x + MARK_SIZE / 2.0, rect.center().y),
                            Vec2::splat(MARK_SIZE),
                        );
                        match mark {
                            TabMark::Icon(icon) => draw_icon(ui.painter(), mark_rect, icon, color),
                            TabMark::Badge(text) if !crate::design::icons::no_icons() => {
                                Token::Control.paint(
                                    ui.painter(),
                                    mark_rect.center(),
                                    Align2::CENTER_CENTER,
                                    text,
                                    color,
                                );
                            }
                            TabMark::Badge(_) => {}
                        }
                        x += MARK_SLOT;
                    }
                    if tab.dirty {
                        ui.painter().circle_filled(
                            egui::pos2(x + 3.0, rect.center().y),
                            3.0,
                            palette.accent,
                        );
                        x += DIRTY_SLOT;
                    }
                    let label_room =
                        (rect.right() - x - TAB_PAD - if tab.closable { CLOSE_SLOT } else { 0.0 })
                            .max(0.0);
                    let (shown, truncated) = crate::components::ellipsize(
                        ui.painter(),
                        Token::Control,
                        tab.label,
                        label_room,
                    );
                    Token::Control.paint(
                        ui.painter(),
                        egui::pos2(x, rect.center().y),
                        Align2::LEFT_CENTER,
                        shown,
                        if tab.selected {
                            palette.fg
                        } else {
                            palette.fg_dim
                        },
                    );
                    if truncated {
                        response = crate::components::tooltip(response, tab.label);
                    }

                    let close_clicked = if tab.closable {
                        let close_rect = Rect::from_center_size(
                            egui::pos2(rect.right() - TAB_PAD - 7.0, rect.center().y),
                            Vec2::splat(24.0),
                        );
                        let close =
                            ui.interact(close_rect, base.with(("close", index)), Sense::click());
                        crate::components::a11y_label(&close, &format!("Close {}", tab.label));
                        let close_t = crate::components::hover_t(ui, &close);
                        if close_t > 0.0 {
                            ui.painter().rect_filled(
                                close_rect.shrink(3.0),
                                crate::design::geometry::pill(close_rect.height() - 6.0),
                                palette.accent_soft.gamma_multiply(close_t),
                            );
                        }
                        draw_icon(
                            ui.painter(),
                            Rect::from_center_size(close_rect.center(), Vec2::splat(14.0)),
                            Icon::Close,
                            if close.hovered() || close.has_focus() {
                                palette.fg
                            } else {
                                palette.fg_faint
                            },
                        );
                        crate::components::focus_ring(
                            ui.painter(),
                            &close,
                            crate::design::geometry::pill(close_rect.height() - 6.0),
                        );
                        crate::components::tooltip(close.clone(), &format!("Close {}", tab.label));
                        close.clicked()
                    } else {
                        false
                    };

                    context(index, &response);
                    if action.is_none() {
                        if close_clicked {
                            action = Some(HorizontalTabAction::Close(index));
                        } else if response.clicked() && !tab.selected {
                            action = Some(HorizontalTabAction::Select(index));
                        }
                    }
                }
                let pointer = ui.input(|input| input.pointer.interact_pos());
                if let Some(pos) = pointer.filter(|pos| ui.clip_rect().contains(*pos)) {
                    let slot = insertion_slot(&rects, pos.x);
                    if let Some(from) = dropped {
                        let to = if slot > from { slot - 1 } else { slot };
                        if to != from {
                            action = Some(HorizontalTabAction::Reorder { from, to });
                        }
                    } else if dragging.is_some() && !rects.is_empty() {
                        let x = if slot == rects.len() {
                            rects.last().unwrap().right()
                        } else {
                            rects[slot].left()
                        };
                        ui.painter().line_segment(
                            [
                                egui::pos2(x, rail.top() + 4.0),
                                egui::pos2(x, rail.bottom() - 4.0),
                            ],
                            Stroke::new(2.0, palette.accent),
                        );
                    }
                }
            });
        });
    if let Some(add) = add {
        // Right after the last tab, or pinned at the end once the tabs overflow.
        let left = (rail.left() + shown.content_size.x).min(rail.right() - ADD_SLOT);
        let slot = Rect::from_min_size(egui::pos2(left, rail.top()), Vec2::splat(ADD_SLOT));
        let response = ui.interact(slot, base.with("add"), Sense::click());
        crate::components::a11y_label(&response, add);
        let button = slot.shrink(6.0);
        let corners = crate::design::geometry::pill(button.height());
        let t = crate::components::hover_t(ui, &response);
        if t > 0.0 {
            ui.painter()
                .rect_filled(button, corners, palette.well.gamma_multiply(t));
        }
        draw_icon(
            ui.painter(),
            Rect::from_center_size(slot.center(), Vec2::splat(16.0)),
            Icon::Plus,
            if response.hovered() || response.has_focus() {
                palette.fg
            } else {
                palette.fg_dim
            },
        );
        crate::components::focus_ring(ui.painter(), &response, corners);
        let response = crate::components::tooltip(response, add);
        if response.clicked() && action.is_none() {
            action = Some(HorizontalTabAction::Add);
        }
    }
    action
}

pub(super) const TAB_HEIGHT: f32 = HORIZONTAL_TAB_RAIL_HEIGHT;
/// The add button's square, right after the last tab.
pub(super) const ADD_SLOT: f32 = HORIZONTAL_TAB_RAIL_HEIGHT;
