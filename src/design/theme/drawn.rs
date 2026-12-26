//! What of `theme` is drawn with egui, for apps written to egui itself.
use super::*;
use crate::design::palette;

impl Theme {
    /// `set_current_theme` + `set_visuals`, in one call — the pair every app kept
    /// splitting across two lines (and could desynchronize: the kit's components
    /// read the palette global, egui's own widgets paint from the context's
    /// visuals; only together do they change theme).
    pub fn apply(self, ctx: &egui::Context) {
        palette::set_current_theme(self.id());
        ctx.set_visuals(palette::visuals(self.id()));
    }
}
