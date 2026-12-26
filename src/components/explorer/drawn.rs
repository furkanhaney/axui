//! What of `explorer` is drawn with egui, for apps written to egui itself.
use super::*;
use crate::components::menu;
use crate::design::geometry::Radius;
use crate::design::palette;
use crate::design::typography::Token;
use egui::Color32;
use egui::{Align2, Event, EventFilter, Id, Key, Modifiers, Rect, Sense, Stroke, Ui, Vec2};

impl Explorer {
    /// Draw the Explorer as a side panel of the window.
    pub fn show(&mut self, ctx: &egui::Context) -> ExplorerResponse {
        let key = self.key.clone();
        let file = self.pane_file.clone();
        let mut response = ExplorerResponse::default();
        let shown = Pane::new(&EXPLORER, &key)
            .file_option(file)
            .show(ctx, |ui, _| self.contents(ui, &mut response));
        response.mode = shown.mode;
        response
    }

    /// Draw the Explorer as a side panel inside `ui`.
    pub fn show_inside(&mut self, ui: &mut Ui) -> ExplorerResponse {
        let key = self.key.clone();
        let file = self.pane_file.clone();
        let mut response = ExplorerResponse::default();
        let shown = Pane::new(&EXPLORER, &key)
            .file_option(file)
            .show_inside(ui, |ui, _| self.contents(ui, &mut response));
        response.mode = shown.mode;
        response
    }

    /// Draw only the tree, filling `ui`: for an app whose own side panel holds it
    /// (Files keeps its sidebar's width and splitter). Prefer [`Explorer::show`].
    pub fn show_tree(&mut self, ui: &mut Ui) -> ExplorerResponse {
        let mut response = ExplorerResponse::default();
        self.contents(ui, &mut response);
        response
    }

    pub(super) fn id(&self) -> Id {
        Id::new(("kit.explorer", &self.key))
    }

    pub(super) fn contents(&mut self, ui: &mut Ui, response: &mut ExplorerResponse) {
        self.now = ui.input(|i| i.time);
        let id = self.id();
        // Registered first, so the rows sit above it: empty space takes
        // focus and the root's menu.
        let background = ui.interact(ui.max_rect(), id, Sense::click());
        if background.clicked() || background.secondary_clicked() {
            background.request_focus();
        }
        let spoken = self.spoken();
        background
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, &spoken));
        let focused = background.has_focus();
        if focused {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    id,
                    EventFilter {
                        tab: false,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: true,
                    },
                );
            });
        }

        self.prepare();
        let mut rows = self.rows();
        let mut acts = Vec::new();
        if self.drag.is_some() && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.drag = None;
        }
        if focused && self.rename.is_none() {
            self.keys(ui, &rows, &mut acts);
        }

        if let Some(chosen) = menu::context(&background, &self.root_menu()) {
            acts.push(self.chosen_for_root(chosen));
        }

        // Rows that changed with this frame's keys come in before drawing.
        if !acts.is_empty() {
            self.apply(std::mem::take(&mut acts), response).give(ui, id);
            rows = self.rows();
        }

        let scroll_to = self.scroll_to(&rows);

        ui.style_mut().spacing.scroll = egui::style::ScrollStyle::floating();
        let mut area = egui::ScrollArea::vertical()
            .id_salt(id.with("scroll"))
            .auto_shrink([false, false]);
        if let Some(index) = scroll_to {
            let offset: f32 = ui
                .ctx()
                .data(|d| d.get_temp(id.with("offset")))
                .unwrap_or(0.0);
            let view = ui.available_height();
            let top = index as f32 * ROW_HEIGHT;
            if top < offset {
                area = area.vertical_scroll_offset(top);
            } else if top + ROW_HEIGHT > offset + view {
                area = area.vertical_scroll_offset(top + ROW_HEIGHT - view);
            }
        }
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let mut over_row = false;
        let output = area.show_rows(ui, ROW_HEIGHT, rows.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for row in &rows[range] {
                over_row |= self.row(ui, row, focused, &mut acts);
            }
            if self.drag.is_some() {
                if let Some(pointer) = pointer {
                    let view = ui.clip_rect();
                    if view.x_range().contains(pointer.x) {
                        let speed = if pointer.y < view.top() + EDGE_SCROLL {
                            8.0
                        } else if pointer.y > view.bottom() - EDGE_SCROLL {
                            -8.0
                        } else {
                            0.0
                        };
                        if speed != 0.0 {
                            ui.scroll_with_delta(Vec2::new(0.0, speed));
                            ui.ctx().request_repaint();
                        }
                    }
                }
            }
        });
        ui.ctx()
            .data_mut(|d| d.insert_temp(id.with("offset"), output.state.offset.y));

        // Below the last row the root is the target.
        if let Some(pointer) = pointer {
            self.dragged_past(over_row, output.inner_rect.contains(pointer));
        }

        self.apply(acts, response).give(ui, id);
        self.dragging(ui, response);
        self.paint_error(ui);
    }

    /// One row; returns whether the pointer is over it.
    pub(super) fn row(
        &mut self,
        ui: &mut Ui,
        row: &Row,
        focused: bool,
        acts: &mut Vec<Act>,
    ) -> bool {
        let pal = palette::current();
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_HEIGHT), Sense::hover());
        let row_id = self.id().with(("row", &row.path, row.naming.is_some()));
        // Clicks and drags, never focus: the tree is one Tab stop, walked with arrows.
        let response = ui.interact(rect, row_id, Sense::CLICK | Sense::DRAG);
        let label = if row.header {
            format!("Folder {}", row.name)
        } else {
            row.name.clone()
        };
        let selected = self.is_selected(row);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, &label)
        });
        let pointer_here = ui
            .input(|i| i.pointer.latest_pos())
            .is_some_and(|p| rect.contains(p) && ui.clip_rect().contains(p));

        // Ground: drop target, selection, hover.
        let target = self.lands_on(row);
        let ground = rect.shrink2(Vec2::new(4.0, 1.0));
        if target {
            ui.painter()
                .rect_filled(ground, Radius::Inset.pt(), pal.accent_soft);
            ui.painter().rect_stroke(
                ground,
                Radius::Inset.pt(),
                Stroke::new(1.0, pal.accent),
                egui::StrokeKind::Inside,
            );
        } else if selected {
            ui.painter()
                .rect_filled(ground, Radius::Inset.pt(), pal.selected_ground());
            if focused {
                ui.painter().rect_stroke(
                    ground,
                    Radius::Inset.pt(),
                    Stroke::new(1.0, pal.accent.gamma_multiply(0.6)),
                    egui::StrokeKind::Inside,
                );
            }
        } else if response.hovered() && self.drag.is_none() {
            ui.painter()
                .rect_filled(ground, Radius::Inset.pt(), pal.hover_ground());
        }

        let mut x = rect.left() + PAD;
        if row.note {
            Token::Metadata.paint_scaled(
                ui.painter(),
                egui::pos2(
                    x + (row.depth - 1) as f32 * INDENT + CHEVRON,
                    rect.center().y,
                ),
                Align2::LEFT_CENTER,
                &row.name,
                pal.fg_faint,
                SCALE,
            );
            return pointer_here;
        }
        if row.header {
            Token::Control.paint(
                ui.painter(),
                egui::pos2(x + 4.0, rect.center().y),
                Align2::LEFT_CENTER,
                &row.name,
                pal.fg_dim,
            );
        } else {
            // Indent guides, one per enclosing folder below the root.
            for level in 1..row.depth {
                let gx = rect.left() + PAD + (level - 1) as f32 * INDENT + CHEVRON / 2.0;
                ui.painter().line_segment(
                    [egui::pos2(gx, rect.top()), egui::pos2(gx, rect.bottom())],
                    Stroke::new(1.0, pal.fg_faint.gamma_multiply(0.35)),
                );
            }
            x += (row.depth - 1) as f32 * INDENT;
            let chevron =
                Rect::from_min_size(egui::pos2(x, rect.top()), Vec2::new(CHEVRON, ROW_HEIGHT));
            if row.is_dir {
                paint_chevron(ui, chevron, row.open, pal.fg_dim);
            }
            x += CHEVRON;
            let (icon, pale) = self.picture(row);
            let slot =
                Rect::from_min_size(egui::pos2(x, rect.top()), Vec2::new(ICON_SLOT, ROW_HEIGHT));
            let mut color = icon.color(pal);
            if pale {
                color = color.gamma_multiply(0.45);
            }
            icon.paint_in(
                ui.painter(),
                Rect::from_center_size(slot.center(), Vec2::splat(ICON)),
                color,
            );
            x += ICON_SLOT + 4.0;

            if self.names(row) {
                self.name_field(
                    ui,
                    Rect::from_min_max(
                        egui::pos2(x, rect.top() + 3.0),
                        egui::pos2(rect.right() - 6.0, rect.bottom() - 3.0),
                    ),
                    acts,
                );
            } else {
                let text = if pale {
                    pal.fg_faint
                } else if selected {
                    pal.fg
                } else {
                    pal.fg_dim
                };
                Token::Body.paint_scaled(
                    ui.painter(),
                    egui::pos2(x, rect.center().y),
                    Align2::LEFT_CENTER,
                    &row.name,
                    text,
                    SCALE,
                );
            }
        }

        if row.naming.is_some() {
            return pointer_here;
        }
        let entry_row = !row.header;
        if response.clicked() || response.secondary_clicked() {
            ui.memory_mut(|m| m.request_focus(self.id()));
        }
        if response.clicked() && entry_row {
            let on_chevron = ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| {
                p.x < rect.left() + PAD + (row.depth - 1) as f32 * INDENT + CHEVRON
            });
            self.clicked(row, on_chevron, response.double_clicked(), acts);
        }
        if response.secondary_clicked() && entry_row {
            acts.push(Act::Select(row.path.clone()));
        }
        let items = self.row_menu(row);
        if let Some(chosen) = menu::context(&response, &items) {
            acts.push(Act::Menu(
                row.path.clone(),
                row.is_dir || row.header,
                chosen,
            ));
        }
        if response.drag_started() && entry_row && self.rename.is_none() {
            acts.push(Act::StartDrag(row.path.clone()));
        }

        // While dragging, this row says where a drop would land.
        if pointer_here {
            if self.dragged_over(row) {
                ui.ctx().request_repaint();
            }
        }
        pointer_here
    }

    pub(super) fn name_field(&mut self, ui: &mut Ui, rect: Rect, acts: &mut Vec<Act>) {
        let pal = palette::current();
        let field_id = self.id().with("name");
        let Some(rename) = &mut self.rename else {
            return;
        };
        let (problem, complaint) = (rename.problem(), rename.complaint());
        let fresh = std::mem::take(&mut rename.fresh);
        let mut font = Token::Body.font_id();
        font.size *= SCALE;
        let edit = egui::TextEdit::singleline(&mut rename.text)
            .id(field_id)
            .font(font)
            .margin(Vec2::new(4.0, 2.0))
            .desired_width(rect.width());
        let response = ui.put(rect, edit);
        if fresh {
            response.request_focus();
            let stem = rename.stem();
            if let Some(mut state) = egui::text_edit::TextEditState::load(ui.ctx(), field_id) {
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0),
                        egui::text::CCursor::new(stem),
                    )));
                state.store(ui.ctx(), field_id);
            } else {
                let mut state = egui::text_edit::TextEditState::default();
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0),
                        egui::text::CCursor::new(stem),
                    )));
                state.store(ui.ctx(), field_id);
            }
            return;
        }
        if let Some(problem) = &complaint {
            ui.painter().rect_stroke(
                rect,
                Radius::Inset.pt(),
                Stroke::new(1.0, pal.danger),
                egui::StrokeKind::Outside,
            );
            egui::Area::new(field_id.with("problem"))
                .sense(egui::Sense::hover())
                .order(egui::Order::Tooltip)
                .fixed_pos(rect.left_bottom() + Vec2::new(0.0, 4.0))
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.label(Token::Metadata.rich(problem, pal).color(pal.danger));
                    });
                });
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            acts.push(Act::Cancel);
        } else if response.lost_focus() {
            if ui.input(|i| i.key_pressed(Key::Enter)) {
                if problem.is_none() {
                    acts.push(Act::Commit);
                } else {
                    response.request_focus();
                }
            } else if problem.is_none() {
                acts.push(Act::Commit);
            } else {
                acts.push(Act::Cancel);
            }
        }
    }

    /// Takes from the toolkit what is typed for the tree.
    pub(super) fn keys(&mut self, ui: &mut Ui, rows: &[Row], acts: &mut Vec<Act>) {
        let keys = [
            (Key::ArrowDown, TreeKey::Down),
            (Key::ArrowUp, TreeKey::Up),
            (Key::Home, TreeKey::Home),
            (Key::End, TreeKey::End),
            (Key::ArrowRight, TreeKey::Right),
            (Key::ArrowLeft, TreeKey::Left),
            (Key::Enter, TreeKey::Enter),
            (Key::F2, TreeKey::Rename),
            (Key::Delete, TreeKey::Trash),
        ];
        let took = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        let pressed = keys.into_iter().find(|(key, _)| took(*key));
        let mut heard: Vec<TreeKey> = pressed.map(|(_, key)| key).into_iter().collect();
        if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
            heard.push(TreeKey::Undo);
        }

        // Ctrl+C/X/V reach egui as clipboard events, sometimes as keys too.
        let (events, typed_mods) = ui.input(|i| (i.events.clone(), i.modifiers));
        let mut copy = false;
        let mut cut = false;
        let mut paste = false;
        let mut text = String::new();
        for event in &events {
            match event {
                Event::Copy => copy = true,
                Event::Cut => cut = true,
                Event::Paste(_) => paste = true,
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.command => match key {
                    Key::C => copy = true,
                    Key::X => cut = true,
                    Key::V => paste = true,
                    _ => {}
                },
                Event::Text(t) if !typed_mods.command => text.push_str(t),
                _ => {}
            }
        }
        if copy {
            heard.push(TreeKey::Copy);
        } else if cut {
            heard.push(TreeKey::Cut);
        } else if paste {
            heard.push(TreeKey::Paste);
        }
        self.press(&heard, &text, rows, acts);
    }

    /// The drag ghost, and the drop when the button comes up.
    pub(super) fn dragging(&mut self, ui: &mut Ui, response: &mut ExplorerResponse) {
        if self.drag.is_none() {
            return;
        }
        let (released, down, copy, pointer) = ui.input(|i| {
            (
                i.pointer.any_released(),
                i.pointer.any_down(),
                i.modifiers.command || i.modifiers.ctrl,
                i.pointer.latest_pos(),
            )
        });
        if released {
            self.drop_here(copy, response);
            return;
        }
        if !down {
            self.drag = None;
            return;
        }
        if let (Some(pointer), Some(text)) = (pointer, self.dragging_words(copy)) {
            let pal = palette::current();
            let painter = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                self.id().with("ghost"),
            ));
            let galley = painter.layout_no_wrap(text, egui::FontId::proportional(13.0), pal.fg);
            let rect = Rect::from_min_size(
                pointer + Vec2::new(14.0, 10.0),
                galley.size() + Vec2::new(16.0, 8.0),
            );
            painter.rect_filled(rect, Radius::Inset.pt(), pal.panel);
            painter.rect_stroke(
                rect,
                Radius::Inset.pt(),
                Stroke::new(1.0, pal.edge),
                egui::StrokeKind::Inside,
            );
            painter.galley(rect.min + Vec2::new(8.0, 4.0), galley, pal.fg);
        }
        ui.ctx().request_repaint();
    }

    pub(super) fn paint_error(&mut self, ui: &mut Ui) {
        let Some(message) = self.failure() else {
            return;
        };
        let pal = palette::current();
        let area = ui.max_rect();
        let strip = Rect::from_min_max(
            egui::pos2(area.left(), area.bottom() - ROW_HEIGHT),
            area.max,
        );
        ui.painter().rect_filled(strip, 0.0, pal.danger_wash);
        Token::Metadata.paint(
            ui.painter(),
            egui::pos2(strip.left() + PAD, strip.center().y),
            Align2::LEFT_CENTER,
            message,
            pal.danger,
        );
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(500));
    }
}

impl Asked {
    /// Does it here: `tree` is the id of the tree.
    pub(super) fn give(self, ui: &Ui, tree: Id) {
        if self.focus {
            ui.memory_mut(|m| m.request_focus(tree));
        }
        if let Some(text) = self.copy {
            ui.ctx().copy_text(text);
        }
    }
}

pub(super) fn paint_chevron(ui: &Ui, rect: Rect, open: bool, color: Color32) {
    if crate::design::icons::no_icons() {
        return;
    }
    let c = rect.center();
    let s = 3.5;
    let points = if open {
        [
            c + Vec2::new(-s, -s / 2.0),
            c + Vec2::new(0.0, s / 2.0),
            c + Vec2::new(s, -s / 2.0),
        ]
    } else {
        [
            c + Vec2::new(-s / 2.0, -s),
            c + Vec2::new(s / 2.0, 0.0),
            c + Vec2::new(-s / 2.0, s),
        ]
    };
    ui.painter()
        .add(egui::Shape::line(points.to_vec(), Stroke::new(1.4, color)));
}
