//! What of `pane` is drawn with egui, for apps written to egui itself.
use super::*;
use crate::components::menu::{self, Item};
use egui::{Id, Pos2, Rect, Sense, Stroke};

impl<'a> Pane<'a> {
    /// The pane as a panel of the whole context, as apps draw it. The contents
    /// are drawn unless the pane is hidden, and are told the mode.
    pub fn show<R>(
        self,
        ctx: &egui::Context,
        contents: impl FnOnce(&mut egui::Ui, PaneMode) -> R,
    ) -> PaneShown<R> {
        let panel = self.panel(ctx);
        panel.show(ctx, |ui| self.body(ui, contents)).inner
    }

    /// The pane as a panel inside a `Ui` (a gallery preview).
    pub fn show_inside<R>(
        self,
        ui: &mut egui::Ui,
        contents: impl FnOnce(&mut egui::Ui, PaneMode) -> R,
    ) -> PaneShown<R> {
        let panel = self.panel(ui.ctx());
        panel.show_inside(ui, |ui| self.body(ui, contents)).inner
    }

    /// Offer the role's modes as a right-click menu on `response` (the pane
    /// offers it on its own edge and strip). Answers the mode chosen, if any.
    pub fn offer_modes(&self, response: &egui::Response) -> Option<PaneMode> {
        let path = self.path();
        let mut layout = current(self.spec, &path);
        let now = layout.mode(self.key);
        let modes = self.spec.modes();
        let items: Vec<Item<'_>> = modes
            .iter()
            .map(|m| Item::Toggle {
                id: m.menu_id(),
                label: self.spec.label(*m),
                on: *m == now,
            })
            .collect();
        let chosen = menu::context(response, &items)?;
        let mode = modes.into_iter().find(|m| m.menu_id() == chosen)?;
        change_mode(&path, &mut layout, self.key, mode);
        Some(mode)
    }

    pub(super) fn id(&self) -> Id {
        Id::new(("kit.pane", self.spec.role, self.key))
    }

    pub(super) fn panel(&self, ctx: &egui::Context) -> egui::SidePanel {
        let id = self.id();
        let layout = load(self.spec, &self.path(), ctx.input(|i| i.time));
        let drag: Option<PaneDrag> = ctx.data(|d| d.get_temp(id.with("drag")));
        let (mode, width) = match drag {
            Some(drag) => (drag.mode, drag.width),
            None => (layout.mode(self.key), layout.width),
        };
        let target = self.spec.panel_width(mode, width).round();
        // Only a change of mode seen happening eases: a snap during a drag, or
        // a choice from the menu. Everything else is shown at once: a pointer
        // resizing the edge, and above all a width changed while this pane was
        // out of sight (in another app). Coming back to an app must show it at
        // the width it now has, not stretch it there (owner, 2026-12-12).
        let pass = ctx.cumulative_pass_nr();
        let last: Option<(u64, PaneMode)> = ctx.data(|d| d.get_temp(id.with("shown")));
        let ease = matches!(last, Some((at, was)) if at + 1 >= pass && was != mode);
        ctx.data_mut(|d| d.insert_temp(id.with("shown"), (pass, mode)));
        // With no ease, egui still answers the old value on the frame the target
        // changes; it is called anyway so a later ease starts from here.
        let eased =
            ctx.animate_value_with_time(id.with("width"), target, if ease { 0.12 } else { 0.0 });
        let shown = if ease { eased } else { target };
        let pal = crate::design::palette::current();
        let panel = match self.spec.side {
            Side::Left => egui::SidePanel::left(id),
            Side::Right => egui::SidePanel::right(id),
        };
        panel
            .resizable(false)
            .show_separator_line(false)
            .exact_width(shown)
            .frame(egui::Frame::NONE.fill(pal.bg))
    }

    pub(super) fn body<R>(
        &self,
        ui: &mut egui::Ui,
        contents: impl FnOnce(&mut egui::Ui, PaneMode) -> R,
    ) -> PaneShown<R> {
        let id = self.id();
        let path = self.path();
        let mut layout = load(self.spec, &path, ui.input(|i| i.time));
        let drag: Option<PaneDrag> = ui.data(|d| d.get_temp(id.with("drag")));
        let mode = drag.map_or(layout.mode(self.key), |d| d.mode);
        let rect = ui.max_rect();
        let pal = crate::design::palette::current();

        let inner = (mode != PaneMode::Hidden).then(|| contents(ui, mode));

        // The divider, and the edge to grab: the inner edge, toward the content.
        let (edge_x, grab) = match self.spec.side {
            Side::Left => (
                rect.right(),
                Rect::from_min_max(Pos2::new(rect.right() - HANDLE, rect.top()), rect.max),
            ),
            Side::Right => (
                rect.left(),
                Rect::from_min_max(rect.min, Pos2::new(rect.left() + HANDLE, rect.bottom())),
            ),
        };
        // Hidden, the whole strip is the handle.
        let grab = if mode == PaneMode::Hidden { rect } else { grab };
        let handle = ui.interact(grab, id.with("edge"), Sense::CLICK | Sense::DRAG);
        let hot = handle.hovered() || handle.dragged();
        if hot {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        let line_x = match self.spec.side {
            Side::Left => edge_x - 0.5,
            Side::Right => edge_x + 0.5,
        };
        ui.painter().line_segment(
            [
                Pos2::new(line_x, rect.top()),
                Pos2::new(line_x, rect.bottom()),
            ],
            Stroke::new(
                if hot { 2.0 } else { 1.0 },
                if hot { pal.accent } else { pal.edge },
            ),
        );
        if mode == PaneMode::Hidden && !crate::design::icons::no_icons() {
            // An arrow pointing the way the pane comes out.
            let c = rect.center();
            let s = 3.5;
            let toward = match self.spec.side {
                Side::Left => 1.0,
                Side::Right => -1.0,
            };
            let tip = c + egui::vec2(toward * s / 2.0, 0.0);
            let back = c - egui::vec2(toward * s / 2.0, 0.0);
            ui.painter().add(egui::Shape::line(
                vec![back + egui::vec2(0.0, -s), tip, back + egui::vec2(0.0, s)],
                Stroke::new(1.5, if hot { pal.accent } else { pal.fg_dim }),
            ));
        }
        crate::components::a11y_label(&handle, &format!("Resize {}", self.spec.role));
        crate::components::told::a11y_splitter(&handle);
        let handle = if mode == PaneMode::Hidden {
            crate::components::tooltip(
                handle,
                &format!("Click or drag to show the {}", self.spec.role),
            )
        } else {
            handle
        };

        // Where the pointer wants the edge, measured from the outer edge.
        let desired = |pos: Pos2| match self.spec.side {
            Side::Left => pos.x - rect.left(),
            Side::Right => rect.right() - pos.x,
        };
        let mut mode_after = mode;
        if handle.drag_started() {
            let mut drag = PaneDrag::start(self.spec, mode, layout.width);
            if let Some(pos) = handle.interact_pointer_pos() {
                drag.to(desired(pos));
            }
            ui.data_mut(|d| d.insert_temp(id.with("drag"), drag));
        } else if handle.dragged() {
            if let (Some(mut drag), Some(pos)) = (drag, handle.interact_pointer_pos()) {
                drag.to(desired(pos));
                mode_after = drag.mode;
                ui.data_mut(|d| d.insert_temp(id.with("drag"), drag));
            }
        }
        if handle.drag_stopped() {
            if let Some(drag) = drag {
                ui.data_mut(|d| d.remove::<PaneDrag>(id.with("drag")));
                mode_after = drag.mode;
                layout.width = drag.width;
                change_mode(&path, &mut layout, self.key, drag.mode);
            }
        }
        if mode == PaneMode::Hidden && handle.clicked() {
            mode_after = shown_again(&path, self.key);
            change_mode(&path, &mut layout, self.key, mode_after);
        }
        if let Some(chosen) = self.offer_modes(&handle) {
            mode_after = chosen;
        }
        PaneShown {
            inner,
            mode: mode_after,
        }
    }
}
