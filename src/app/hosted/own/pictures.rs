//! An app's own images and meshes, kept as the rasteriser wants them for as
//! long as the app keeps them.
use super::brush::{overlap, Brush};
use super::cards;
use super::colors;
use super::facets::{Corner, Facets};
use super::pane::Pane;
use super::raster::{around, Picture, View};
use crate::app::hosted::backend::{Said, Spot};
use crate::app::hosted::{Image, Laid, Mesh};
use crate::components::no_thumbnails;
use crate::design::geometry::Radius;
use crate::design::{palette, typography::Token};
use crate::surface::Rect;
use std::sync::Arc;

pub const WHOLE: Rect = Rect {
    x: 0.0,
    y: 0.0,
    width: 1.0,
    height: 1.0,
};

pub fn picture_of(image: &Image) -> Arc<Picture> {
    let mut kept = image.kept();
    let known = kept.as_ref().and_then(|(version, picture)| {
        let picture = picture.downcast_ref::<Arc<Picture>>()?;
        (*version == image.version()).then(|| picture.clone())
    });
    known.unwrap_or_else(|| {
        let (width, height) = image.size();
        let mut picture = Picture::new(width, height, image.hand_over().into_owned());
        picture.crisp = image.is_crisp();
        picture.reduced = image.is_reduced();
        let picture = Arc::new(picture);
        *kept = Some((image.version(), Box::new(picture.clone())));
        picture
    })
}

pub fn image(pane: &Pane<'_>, rect: Rect, image: &Image, part: Rect, radius: f32) {
    pane.brush().picture(rect, picture_of(image), part, radius);
}
pub fn laid(pane: &Pane<'_>, rect: Rect, image: &Image, laid: Laid) {
    let mut brush = pane.brush();
    brush.strength *= f32::from(laid.opacity) / 255.0;
    let [from, right, below] = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)].map(|at| laid.shows(at));
    let view = View {
        from,
        across: (right.0 - from.0, right.1 - from.1),
        down: (below.0 - from.0, below.1 - from.1),
    };
    brush.viewed(rect, picture_of(image), view, 0.0);
}

/// The size of all of `image` when it is as large as fits in `room`.
fn fitted(image: &Image, room: (f32, f32)) -> (f32, f32) {
    let (width, height) = image.size();
    let (width, height) = (width as f32, height as f32);
    let times = (room.0 / width).min(room.1 / height);
    (width * times, height * times)
}
/// All of `image` in the middle of `room`, as large as fits.
pub fn whole(brush: &Brush<'_>, room: Rect, image: &Image) {
    let (width, height) = fitted(image, (room.width, room.height));
    let place = Rect::centered(room.center(), width, height);
    brush.picture(place, picture_of(image), WHOLE, Radius::Inset.pt());
}

/// A tip with a picture under its title, fitted in a square of `side`.
pub fn tip(pane: &Pane<'_>, rect: Rect, title: &str, image: &Image, side: f32) {
    let seen = overlap(rect, pane.clip);
    pane.core.with(|s| {
        if s.over(seen).is_none() {
            return;
        }
        s.tip(rect, title);
        if s.tip.as_ref().is_some_and(|(of, _)| *of == rect) {
            s.tip_shows = Some((rect, picture_of(image), fitted(image, (side, side))));
        }
    });
}

/// A button with a small picture on it, or a letter until there is one.
pub fn thumbnail(
    pane: &mut Pane<'_>,
    rect: Rect,
    name: &str,
    shown: Option<&Image>,
    initial: char,
) -> bool {
    let spot = Spot::Over { rect, tooltip: "" };
    let row = cards::painted(pane, &spot, name, Said::Button, &mut |_, _, _| {});
    let pal = palette::current();
    let brush = pane.brush();
    let radius = Radius::Surface.pt();
    let hidden = no_thumbnails();
    if let Some(shown) = shown.filter(|_| !hidden) {
        image(pane, rect, shown, WHOLE, radius);
    } else {
        brush.fill(rect, radius, pal.accent_soft);
        if !hidden {
            let letter = initial.to_uppercase().to_string();
            let middle = super::brush::MIDDLE;
            brush.text(
                rect.center(),
                middle,
                Token::SectionTitle,
                &letter,
                pal.accent,
            );
        }
    }
    let ring = if row.pointed { pal.accent } else { pal.edge };
    brush.outline(rect.inset(-0.5), radius, 1.0, ring);
    row.clicked
}

/// A mesh in pixels, and what it was made for.
struct Ready {
    theme: u8,
    scale: f32,
    facets: Arc<Facets>,
}

pub fn mesh(pane: &Pane<'_>, within: Rect, mesh: &Mesh, wearing: Option<&Image>) {
    let worn = wearing.map(picture_of);
    let theme = palette::current_theme();
    let scale = pane.core.with(|s| s.scale);
    let mut kept = mesh.kept();
    let same = |ready: &&Ready| {
        let wears = match (&ready.facets.picture, &worn) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        ready.theme == theme && ready.scale == scale && wears
    };
    let known = kept.as_ref().and_then(|kept| kept.downcast_ref::<Ready>());
    let known = known.filter(same).map(|ready| ready.facets.clone());
    let facets = known.unwrap_or_else(|| {
        let size = worn.as_ref().map_or((0.0, 0.0), |picture| {
            (picture.width as f32, picture.height as f32)
        });
        let corner = |corner: &crate::app::hosted::Corner| Corner {
            at: (corner.at.x * scale, corner.at.y * scale),
            paint: colors::paint(colors::of(corner.ink)),
            on: (corner.on.x * size.0, corner.on.y * size.1),
        };
        let corners: Vec<Corner> = mesh.corners().iter().map(corner).collect();
        let points: Vec<_> = corners.iter().map(|corner| corner.at).collect();
        let facets = Arc::new(Facets {
            corners,
            triangles: mesh.triangles().to_vec(),
            picture: worn,
            bounds: around(&points, 1.0),
        });
        *kept = Some(Box::new(Ready {
            theme,
            scale,
            facets: facets.clone(),
        }));
        facets
    });
    pane.brush().within(within).facets(facets);
}
