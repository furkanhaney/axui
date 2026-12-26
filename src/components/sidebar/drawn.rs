//! What of `sidebar` is drawn with egui, for apps written to egui itself.
use super::*;
use crate::design::icons::Icon;
use egui::{Key, Modifiers, Sense};

/// The rows of a sidebar, filled by the app inside [`Sidebar::show`].
pub struct SidebarRows<'u, T> {
    pub(super) ui: &'u mut egui::Ui,
    pub(super) mode: SidebarMode,
    pub(super) selected: T,
    pub(super) clicked: Option<T>,
    pub(super) rows: Vec<(T, egui::Response)>,
}

impl<T: Copy + PartialEq> SidebarRows<'_, T> {
    /// One place. Each row of a sidebar needs its own icon (debug builds check).
    /// Answers the row's response, for hover or a context menu; `None` while the
    /// sidebar is hidden and draws no rows.
    pub fn item(&mut self, value: T, label: &str, icon: Icon) -> Option<egui::Response> {
        if self.mode == SidebarMode::Hidden {
            return None;
        }
        let response = crate::components::nav_item_icon_collapsible_response(
            self.ui,
            label,
            Some(icon),
            self.selected == value,
            0.0,
            self.mode == SidebarMode::Icons,
        );
        if response.clicked() {
            self.clicked = Some(value);
        }
        self.rows.push((value, response.clone()));
        Some(response)
    }

    /// One of a list of like things (drives, documents), where an icon says
    /// what KIND a row is and may repeat, and `indent` (in points) nests a row
    /// under its parent. The distinct-icon rule of [`Self::item`] is for a
    /// rail of places, not for this.
    pub fn entry(
        &mut self,
        value: T,
        label: &str,
        icon: Icon,
        indent: f32,
    ) -> Option<egui::Response> {
        if self.mode == SidebarMode::Hidden {
            return None;
        }
        let icons = self.mode == SidebarMode::Icons;
        let response = super::super::row(
            self.ui,
            label,
            Some(icon),
            self.selected == value,
            if icons { 0.0 } else { indent },
            if icons {
                super::super::RowKind::CollapsedNav
            } else {
                super::super::RowKind::List
            },
        );
        if response.clicked() {
            self.clicked = Some(value);
        }
        self.rows.push((value, response.clone()));
        Some(response)
    }

    /// A quiet line where rows would be ("Reading devices…", "No devices
    /// match"). Shown with labels only.
    pub fn empty(&mut self, text: &str) {
        if self.mode != SidebarMode::Open {
            return;
        }
        let pal = crate::design::palette::current();
        egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(12, 10))
            .show(self.ui, |ui| {
                ui.label(crate::design::typography::Token::Metadata.rich(text, pal));
            });
    }

    /// Up and Down (and Home, End) move between rows once one has keyboard
    /// focus, choosing the row they land on, as a list of tabs does.
    fn arrows(&mut self) {
        let Some(at) = self.rows.iter().position(|(_, r)| r.has_focus()) else {
            return;
        };
        let last = self.rows.len() - 1;
        let to = self.ui.input_mut(|input| {
            if input.consume_key(Modifiers::NONE, Key::ArrowDown) {
                Some((at + 1).min(last))
            } else if input.consume_key(Modifiers::NONE, Key::ArrowUp) {
                Some(at.saturating_sub(1))
            } else if input.consume_key(Modifiers::NONE, Key::Home) {
                Some(0)
            } else if input.consume_key(Modifiers::NONE, Key::End) {
                Some(last)
            } else {
                None
            }
        });
        if let Some(to) = to {
            let (value, response) = &self.rows[to];
            response.request_focus();
            self.clicked = Some(*value);
        }
    }
}

impl<'a> Sidebar<'a> {
    /// The sidebar as a left panel of the whole context, as apps draw it.
    pub fn show<T: Copy + PartialEq>(
        self,
        ctx: &egui::Context,
        selected: T,
        rows: impl FnOnce(&mut SidebarRows<'_, T>),
    ) -> SidebarResponse<T> {
        let shown = self
            .pane()
            .show(ctx, |ui, mode| self.contents(ui, mode, selected, rows));
        self.answer(shown)
    }

    /// The sidebar as a left panel inside a `Ui` (a gallery preview).
    pub fn show_inside<T: Copy + PartialEq>(
        self,
        ui: &mut egui::Ui,
        selected: T,
        rows: impl FnOnce(&mut SidebarRows<'_, T>),
    ) -> SidebarResponse<T> {
        let shown = self
            .pane()
            .show_inside(ui, |ui, mode| self.contents(ui, mode, selected, rows));
        self.answer(shown)
    }

    /// The rows, and the empty part of the rail, which also offers the modes.
    pub(super) fn contents<T: Copy + PartialEq>(
        &self,
        ui: &mut egui::Ui,
        mode: SidebarMode,
        selected: T,
        rows: impl FnOnce(&mut SidebarRows<'_, T>),
    ) -> (Option<T>, Option<SidebarMode>) {
        // Registered first, so the rows and the edge sit above it.
        let background = ui.interact(
            ui.max_rect(),
            egui::Id::new(("kit.sidebar.background", self.key)),
            Sense::CLICK,
        );
        // A thin bar that floats over the rows and shows on hover, not a solid
        // track that narrows every row and clips its label.
        ui.style_mut().spacing.scroll = egui::style::ScrollStyle::floating();
        let clicked = egui::ScrollArea::vertical()
            .id_salt(("kit.sidebar.scroll", self.key))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut list = SidebarRows {
                    ui,
                    mode,
                    selected,
                    clicked: None,
                    rows: Vec::new(),
                };
                rows(&mut list);
                list.arrows();
                list.clicked
            })
            .inner;
        (clicked, self.pane().offer_modes(&background))
    }
}

impl<'a> Sidebar<'a> {
    pub(super) fn answer<T>(
        &self,
        shown: crate::components::pane::PaneShown<(Option<T>, Option<SidebarMode>)>,
    ) -> SidebarResponse<T> {
        let (clicked, chosen) = shown.inner.unwrap_or((None, None));
        SidebarResponse {
            clicked,
            mode: chosen.unwrap_or(shown.mode),
        }
    }
}
