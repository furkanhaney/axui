//! What of `file_icons` is drawn with egui, for apps written to egui itself.
use super::*;
use crate::design::icons::draw_icon;
use crate::design::icons::no_icons;
use crate::design::typography::ATLAS_PRIMARY_SEMIBOLD;
use egui::{Align2, Color32, FontFamily, FontId, Painter, Rect, Vec2};
use std::sync::Arc;

impl FileIcon {
    /// Draw the mark centred in `rect`, sized to its shorter side. Like
    /// every icon it draws nothing in the no-icons harness mode.
    pub fn paint(self, painter: &Painter, rect: Rect, palette: &Palette) {
        self.paint_in(painter, rect, self.color(palette));
    }

    /// Draw in a given color: greyed for a dimmed row, say.
    pub fn paint_in(self, painter: &Painter, rect: Rect, color: Color32) {
        let side = rect.width().min(rect.height());
        let square = Rect::from_center_size(rect.center(), Vec2::splat(side));
        match self.mark {
            FileMark::Icon(icon) => draw_icon(painter, square, icon, color),
            FileMark::Badge(text) => {
                if no_icons() {
                    return;
                }
                let scale = Self::badge_scale(text);
                painter.text(
                    square.center(),
                    Align2::CENTER_CENTER,
                    text,
                    FontId::new(
                        side * scale,
                        FontFamily::Name(Arc::<str>::from(ATLAS_PRIMARY_SEMIBOLD)),
                    ),
                    color,
                );
            }
        }
    }
}
