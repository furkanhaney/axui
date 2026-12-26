//! What of `close_guard` is drawn with egui, for apps written to egui itself.
use super::*;
use crate::design::geometry::Pad;
use crate::design::typography::Token;

impl CloseGuard {
    /// Read this frame's close request. When the window is `dirty` and the guard has
    /// not been told to [`Self::allow`], the request is cancelled at the viewport and the
    /// card is armed. Call once per frame, before drawing.
    pub fn intercept(&mut self, ctx: &egui::Context, dirty: bool) {
        let requested = ctx.input(|input| input.viewport().close_requested())
            || ctx.viewport(|viewport| viewport.commands.contains(&egui::ViewportCommand::Close));
        if !requested {
            return;
        }
        if dirty && !self.allowed {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.armed = true;
        }
    }

    /// Let the window go: mark the work answered for and send the viewport's close.
    /// Sent once — a second call after the first is a no-op, since the close is already
    /// on its way and a repeated command would only race the shutdown.
    pub fn allow(&mut self, ctx: &egui::Context) {
        self.armed = false;
        if self.allowed {
            return;
        }
        self.allowed = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// Draw the card while armed and report the chip that was clicked this frame. Draws
    /// nothing and returns `None` while disarmed, so it is safe to call every frame.
    pub fn show(&mut self, ctx: &egui::Context, prompt: &ClosePrompt<'_>) -> Option<CloseChoice> {
        if !self.armed {
            return None;
        }
        let clicked = close_guard_card(ctx, prompt);
        clicked.and_then(|choice| self.resolve(choice))
    }
}

/// The card's frame: the popup surface on the panel ground with dialog padding — the
/// recipe Text and Console both arrived at, taken from the tokens they were reading.
pub fn close_guard_frame(style: &egui::Style) -> egui::Frame {
    egui::Frame::popup(style)
        .fill(crate::design::palette::current().panel)
        .inner_margin(Pad::Dialog.all())
}

/// Paint the card centred over everything and return the chip clicked this frame.
///
/// Free-standing so a caller that keeps its own dirty state machine (Text's
/// New / Open / Close pending set) can still draw the family's card.
#[must_use]
pub fn close_guard_card(ctx: &egui::Context, prompt: &ClosePrompt<'_>) -> Option<CloseChoice> {
    let colors = crate::design::palette::current();
    let mut clicked = None;
    egui::Area::new(egui::Id::new(CARD_ID))
        .sense(egui::Sense::hover())
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            close_guard_frame(ui.style()).show(ui, |ui| {
                ui.label(Token::CardTitle.rich(prompt.title(), colors));
                if let Some(detail) = prompt.detail_line() {
                    ui.add_space(f32::from(Pad::Tight.pt()));
                    ui.label(Token::Metadata.rich(detail, colors).color(colors.fg_dim));
                }
                ui.add_space(CHOICES_GAP);
                ui.horizontal(|ui| {
                    let mut first = true;
                    for (meaning, label) in prompt.choices() {
                        if !first {
                            ui.add_space(f32::from(Pad::Snug.pt()));
                        }
                        first = false;
                        if crate::components::band_chip(ui, label, prompt.is_primary(meaning)) {
                            clicked = Some(meaning);
                        }
                    }
                });
            });
        });
    clicked
}

/// The card's identity: one per window, so a second armed guard in the same context is
/// a bug that egui's id clash warning reports rather than a second card.
pub(super) const CARD_ID: &str = "kit.close_guard";

/// The breath between the question and its answers.
pub(super) const CHOICES_GAP: f32 = 12.0;
