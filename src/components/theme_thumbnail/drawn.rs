//! What of `theme_thumbnail` is drawn with egui, for apps written to egui itself.
use super::*;

/// A window in the theme, in shapes alone (text at this size would be noise): a tab strip
/// with the accent tab, a sidebar with the chosen row, a heading and its line, a card with
/// a switch and a progress bar, and the primary and secondary buttons.
pub fn paint(painter: &egui::Painter, rect: egui::Rect, p: &Palette) {
    let size = rect.size();
    let place = area(rect.left(), rect.top(), size.x, size.y);
    paint_on(
        &mut crate::components::painting::Painting(painter.clone()),
        place,
        p,
    );
}
