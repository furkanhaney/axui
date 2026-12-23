//! Nonmodal feedback over a page or pane: bounded, dismissible notification stacks.
//!
//! The app owns the queue and expiry clock. This component owns placement, styling,
//! wrapping, scrolling and the repaint deadline. It never dims the page, takes focus,
//! consumes Escape, or treats an outside click as dismissal.
use crate::design::typography::Token;
use egui::{Align2, Context, Id, Rect, Vec2};
use std::time::Duration;

#[derive(Clone, Copy, Debug)]
pub enum Corner {
    TopRight,
    BottomRight,
}

/// Caller-localized visible and accessible wording; the component has no language policy.
#[derive(Clone, Copy)]
pub struct Labels<'a> {
    pub dismiss: crate::components::labels::Secondary<'a>,
    pub error: &'a str,
}

/// One notification, in display order. IDs must remain stable while it is shown.
pub struct Toast<'a> {
    pub id: Id,
    pub message: &'a str,
    pub error: bool,
    /// Time left on the caller's clock; zero suppresses painting, None stays until dismissed.
    pub remaining: Option<Duration>,
}

#[derive(Default)]
pub struct Response {
    pub dismissed: Vec<Id>,
    pub rect: Option<Rect>,
}

/// Show a stack inside `bounds`. Messages wrap; an overflowing stack scrolls.
/// Notification controls sit above page/modal content but only occupy their own rectangle.
pub fn show(
    ctx: &Context,
    id: Id,
    bounds: Rect,
    corner: Corner,
    labels: Labels<'_>,
    toasts: &[Toast<'_>],
) -> Response {
    let available = bounds.intersect(ctx.content_rect()).shrink(12.0);
    if available.width() < 48.0 || available.height() < 32.0 {
        return Response::default();
    }
    let active: Vec<_> = toasts
        .iter()
        .filter(|toast| toast.remaining != Some(Duration::ZERO))
        .collect();
    if active.is_empty() {
        return Response::default();
    }
    if let Some(deadline) = active.iter().filter_map(|toast| toast.remaining).min() {
        ctx.request_repaint_after(deadline);
    }
    let width = available.width().min(420.0);
    let (pivot, position) = match corner {
        Corner::TopRight => (Align2::RIGHT_TOP, available.right_top()),
        Corner::BottomRight => (Align2::RIGHT_BOTTOM, available.right_bottom()),
    };
    let mut response = Response::default();
    let shown = egui::Area::new(id)
        .sense(egui::Sense::hover())
        .order(egui::Order::Tooltip)
        .pivot(pivot)
        .fixed_pos(position)
        .movable(false)
        .constrain_to(available)
        .default_size(Vec2::new(width, available.height()))
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.set_max_height(available.height());
            crate::components::scroll::ScrollArea::vertical()
                .id_salt(id.with("scroll"))
                .max_height(available.height())
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for toast in active {
                        ui.push_id(toast.id, |ui| {
                            crate::components::panel::notification_toast(toast.error).show(
                                ui,
                                |ui| {
                                    ui.set_width(
                                        (width - 24.0 - ui.spacing().scroll.allocated_width())
                                            .max(1.0),
                                    );
                                    let palette = crate::design::palette::current();
                                    if toast.error {
                                        ui.label(
                                            Token::Metadata
                                                .rich(labels.error, palette)
                                                .color(palette.danger),
                                        );
                                    }
                                    #[cfg(feature = "accesskit")]
                                    ctx.accesskit_node_builder(toast.id.with("status"), |node| {
                                        node.set_role(egui::accesskit::Role::Status);
                                        node.set_label(if toast.error {
                                            format!("{}: {}", labels.error, toast.message)
                                        } else {
                                            toast.message.to_owned()
                                        });
                                        node.set_live(egui::accesskit::Live::Polite);
                                        node.set_live_atomic();
                                    });
                                    ui.add(
                                        egui::Label::new(
                                            Token::Metadata.rich(toast.message, palette),
                                        )
                                        .wrap(),
                                    );
                                    // A horizontal dismissal row must not claim the scroll
                                    // viewport's remaining height through `with_layout`.
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(
                                            ui.available_width(),
                                            ui.spacing().interact_size.y,
                                        ),
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .button(
                                                    Token::Control.rich(labels.dismiss.0, palette),
                                                )
                                                .clicked()
                                            {
                                                response.dismissed.push(toast.id);
                                            }
                                        },
                                    );
                                },
                            );
                        });
                        ui.add_space(6.0);
                    }
                });
        });
    response.rect = Some(shown.response.rect);
    response
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
