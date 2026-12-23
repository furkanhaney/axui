//! Cards over the page that it does not wait on: a notice in its corner, and
//! what a window asks before it closes with work unsaved.
use super::brush::Brush;
use super::core::{id, layer, Core};
use super::pane::Pane;
use super::said::Role;
use crate::app::close_guard::{CloseChoice, ClosePrompt};
use crate::app::hosted::backend::{Control, Nest, Parts, Words};
use crate::app::hosted::{Notice, Place};
use crate::components::ChipKind;
use crate::design::geometry::{Pad, Radius};
use crate::design::{palette, typography::Token};
use crate::surface::{Ink, Rect};
use std::time::Duration;

/// Shows notices at the bottom right of what the panels leave, the last at the
/// bottom, as many as there is height for. Answers which was sent away.
pub fn stack(core: &Core, notices: &[Notice<'_>]) -> Option<usize> {
    const APART: f32 = 6.0;
    let (mut away, mut below) = (None, 0.0);
    for (index, one) in notices.iter().enumerate().rev() {
        if notice(core, one, below) {
            away = Some(index);
        }
        if one.remaining != Some(Duration::ZERO) {
            let own = id(0, ("notice", one.id));
            below += core.with(|s| s.measured(own).map_or(0.0, |sizes| sizes[1])) + APART;
        }
    }
    away
}

/// One of them, `below` over the corner. Answers whether it was sent away.
fn notice(core: &Core, notice: &Notice<'_>, below: f32) -> bool {
    /// Between the notice and the page's edges.
    const MARGIN: f32 = 12.0;
    const WIDEST: f32 = 420.0;
    let (window, free) = core.with(|s| (s.window(), s.free));
    let page = if free.width > 0.0 && free.height > 0.0 {
        free
    } else {
        window
    }
    .inset(MARGIN);
    let over = notice.remaining == Some(Duration::ZERO);
    if over || page.width < 48.0 || page.height - below < 32.0 {
        return false;
    }
    if let Some(remaining) = notice.remaining {
        core.with(|s| s.again(remaining));
    }
    let place = Place::BottomRight(
        window.right() - page.right(),
        window.bottom() - page.bottom() + below,
    );
    let width = page.width.min(WIDEST);
    let own = id(0, ("notice", notice.id));
    let mut away = false;
    core.floating(own, layer::TIP, window, place, &mut |pane| {
        let mut card = |parts: &mut dyn Parts| {
            if let Some(error) = notice.error {
                parts.words(Words::Styled(Token::Metadata, Some(Ink::DANGER)), error);
            }
            parts.words(Words::Styled(Token::Metadata, None), notice.message);
            parts.nest(Nest::Trailing, &mut |parts| {
                let dismiss = Control::Act {
                    label: notice.dismiss,
                    name: notice.dismiss,
                    kind: ChipKind::Neutral,
                };
                away |= parts.press(dismiss).clicked;
            });
        };
        pane.flow.room.width = width;
        let pad = (f32::from(Pad::Panel.pt()), f32::from(Pad::Snug.pt()));
        let ground = |brush: &Brush<'_>, rect: Rect| ground(brush, rect, notice.error.is_some());
        // By its name it is read out as it comes.
        let name = match notice.error {
            Some(error) => format!("{error}: {}", notice.message),
            None => notice.message.to_owned(),
        };
        core.with(|s| s.call(own, &name));
        pane.tell(own, |said| {
            said.role = Some(Role::Status);
            said.live = true;
        });
        pane.grounded(pad, true, &ground, &mut card);
    });
    away
}

fn ground(brush: &Brush<'_>, rect: Rect, error: bool) {
    let pal = palette::current();
    let (fill, edge) = if error {
        (pal.danger_wash, pal.danger_edge)
    } else {
        (pal.panel, pal.edge)
    };
    let radius = Radius::Surface.pt();
    brush.fill(rect, radius, fill);
    brush.outline(rect, radius, 1.0, edge);
}

/// Asks in the middle of the window. Answers what was chosen.
pub fn close_question(core: &Core, prompt: &ClosePrompt<'_>) -> Option<CloseChoice> {
    /// Between the question and its answers.
    const APART: f32 = 12.0;
    let window = core.with(|s| s.window());
    let middle = window.center();
    let layer = core.with(|s| {
        s.sheets += 1;
        layer::SHEET + s.sheets - 1
    });
    let mut chosen = None;
    let own = id(0, "close question");
    core.floating(
        own,
        layer,
        window,
        Place::Centred(middle),
        &mut |pane: &mut Pane<'_>| {
            core.with(|s| s.call(own, prompt.title()));
            pane.tell(own, |said| said.role = Some(Role::Dialog));
            pane.lay(Nest::Popup(f32::from(Pad::Dialog.pt())), &mut |parts| {
                parts.words(Words::Styled(Token::CardTitle, None), prompt.title());
                if let Some(detail) = prompt.detail_line() {
                    parts.space(f32::from(Pad::Tight.pt()));
                    parts.words(Words::Styled(Token::Metadata, Some(Ink::DIM)), detail);
                }
                parts.space(APART);
                parts.nest(Nest::Row, &mut |parts| {
                    for (i, (meaning, label)) in prompt.choices().enumerate() {
                        if i > 0 {
                            parts.space(f32::from(Pad::Snug.pt()));
                        }
                        let selected = prompt.is_primary(meaning);
                        if parts.press(Control::Tab { label, selected }).clicked {
                            chosen = Some(meaning);
                        }
                    }
                });
            });
        },
    );
    chosen
}
