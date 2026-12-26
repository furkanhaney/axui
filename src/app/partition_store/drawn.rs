//! What of `partition_store` is drawn with egui, for apps written to egui itself.
use super::*;



/// The standard decode: the prefix [`sites_for_edge`] deserves, soft, long side at `edge`.
#[must_use]
pub fn standard_render(part: &Partition, edge: usize) -> egui::ColorImage {
    let (w, h) = fit_edge(part, edge);
    let k = sites_for_edge(edge).min(part.sites.len());
    part.render_soft(k, w, h, STANDARD.softness)
}
