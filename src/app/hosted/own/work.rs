//! A picture that is worked on.
use super::core::Kind;
use super::pane::Pane;
use crate::app::hosted::Work;
use crate::surface::Rect;

pub fn target(pane: &mut Pane<'_>, rect: Rect, name: &str) -> Work {
    let (id, response) = pane.stand(rect, Kind::Target, name, false);
    pane.ring_over(rect, &response);
    pane.tell(id, |said| said.presses = true);
    if !pane.enabled {
        return Work::default();
    }
    let zoom = response.hover.map_or(1.0, |_| pane.core.with(|s| s.zoom));
    let wheel = pane.wheel(response.hover);
    let (pull, clicked, held) = pane.core.with(|s| {
        let (pull, clicked) = s.pull(id);
        (pull, clicked, s.holds(id))
    });
    Work {
        hover: response.hover,
        pressed: response.began,
        held,
        clicked,
        double_clicked: response.double && clicked.is_some(),
        pull,
        wheel: if zoom == 1.0 { wheel } else { 0.0 },
        zoom,
    }
}
