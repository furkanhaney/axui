//! A colour, and what picks another: a square of its shades, a strip of hues
//! and the three numbers.
use super::brush::Brush;
use super::colors::{self, Hsv};
use super::controls::{focus_ring, say, warmth};
use super::core::{id, layer, Id, Kind};
use super::flow::Flow;
use super::menu;
use super::pane::Pane;
use super::raster::Picture;
use crate::app::hosted::backend::{Parts as _, Words};
use crate::components::color::{to_hex, SWATCH};
use crate::components::lerp_color;
use crate::design::geometry::{Pad, Radius};
use crate::design::palette;
use crate::surface::{Point, Rect};
use std::sync::Arc;
use std::time::Duration;

/// The square's side, and the strip's height.
const SIDE: f32 = 180.0;
const STRIP: f32 = 16.0;
const APART: f32 = 8.0;

/// Answers whether the colour changed.
pub fn color(pane: &mut Pane<'_>, label: &str, rgb: &mut [u8; 3]) -> bool {
    let [r, g, b] = *rgb;
    let mut rgba = [r, g, b, 255];
    let changed = swatch(pane, label, &mut rgba, true);
    rgb.copy_from_slice(&rgba[..3]);
    changed
}
/// [`color`] for one that may be seen through: only its four numbers.
pub fn see_through(pane: &mut Pane<'_>, label: &str, rgba: &mut [u8; 4]) -> bool {
    swatch(pane, label, rgba, false)
}

fn swatch(pane: &mut Pane<'_>, label: &str, rgba: &mut [u8; 4], opaque: bool) -> bool {
    let before = *rgba;
    let rect = pane.flow.place(SWATCH, SWATCH);
    let (own, response) = pane.sense(rect, Kind::Button, label, false);
    let t = warmth(pane, own, &response);
    let hex = to_hex(*rgba);
    say(pane, rect, &response, &format!("{label} {hex}"));
    let pal = palette::current();
    let brush = pane.brush();
    let radius = Radius::Inset.pt();
    let [r, g, b, a] = *rgba;
    if a < u8::MAX {
        checked(&brush, rect, radius);
    }
    let shown = palette::at_alpha(palette::color([r, g, b]), a);
    brush.fill(rect, radius, shown);
    let ring = lerp_color(pal.edge, pal.fg_dim, t);
    brush.outline(rect.inset(-1.0), radius + 1.0, 1.0, ring);
    focus_ring(&brush, rect, radius, &response);
    let core = pane.core;
    let open = core.with(|s| s.context.is_some_and(|(on, _)| on == own));
    pane.tell(own, |said| {
        said.value = Some(hex);
        // Its tooltip is both of these.
        said.about = None;
        said.open = Some(open);
    });
    if open {
        let away = menu::walk(core);
        let beside = core.on_layer(layer::MENU, || picker(pane, own, rect, rgba, opaque));
        if away || beside {
            core.with(|s| {
                s.context = None;
                s.kept.remove(&id(own, "hue"));
                s.again(Duration::ZERO);
            });
        }
    } else if response.activated() {
        core.with(|s| {
            s.context = Some((own, Point::new(rect.x, rect.bottom())));
            s.again(Duration::ZERO);
        });
    }
    *rgba != before
}

/// The squares that say something can be seen through.
fn checked(brush: &Brush<'_>, rect: Rect, radius: f32) {
    const SQUARE: f32 = 4.0;
    let pal = palette::current();
    brush.fill(rect, radius, pal.panel);
    let dark = palette::at_alpha(pal.fg, 36);
    let count = (SWATCH / SQUARE) as usize;
    for (row, column) in (0..count).flat_map(|r| (0..count).map(move |c| (r, c))) {
        if (row + column) % 2 == 0 {
            let square = Rect {
                x: rect.x + column as f32 * SQUARE,
                y: rect.y + row as f32 * SQUARE,
                width: SQUARE,
                height: SQUARE,
            };
            brush.fill(square, 0.0, dark);
        }
    }
}

/// Answers whether the person pressed beside it.
fn picker(pane: &Pane<'_>, swatch: Id, under: Rect, rgba: &mut [u8; 4], opaque: bool) -> bool {
    let core = pane.core;
    let own = id(swatch, "picker");
    let pad = f32::from(Pad::Card.pt()) + 1.0;
    let window = core.with(|s| s.window());
    let mut outer = Pane::new(core, own, Flow::down(window), true);
    let (_, outside) = outer.sense(window, Kind::Ground, "", false);
    let height = core.with(|s| s.measured(own).map_or(0.0, |sizes| sizes[0]));
    let (width, height) = (SIDE + 2.0 * pad, height + 2.0 * pad);
    let fits = under.bottom() + 4.0 + height <= window.height;
    let rect = Rect {
        x: under.x.min(window.width - width).max(0.0),
        y: if fits {
            under.bottom() + 4.0
        } else {
            (under.y - 4.0 - height).max(0.0)
        },
        width,
        height,
    };
    let (ground, _) = outer.sense(rect, Kind::Ground, "Colour", false);
    let pal = palette::current();
    let brush = outer.brush();
    brush.fill(rect, Radius::Surface.pt(), pal.well);
    brush.outline(rect, Radius::Surface.pt(), 1.0, pal.edge);

    let room = Rect {
        height: f32::INFINITY,
        ..rect.inset(pad)
    };
    let mut inside = Pane::new(core, id(own, "inside"), Flow::down(room), true);
    inside.clip = window;
    core.inside(ground, || {
        inside.words(Words::Plain, &to_hex(*rgba));
        if opaque {
            let [r, g, b, a] = *rgba;
            let mut rgb = [r, g, b];
            shades(&mut inside, id(swatch, "hue"), &mut rgb);
            let [r, g, b] = rgb;
            *rgba = [r, g, b, a];
        }
        let names = ["Red", "Green", "Blue", "Alpha"];
        let count = if opaque { 3 } else { 4 };
        for (channel, name) in rgba.iter_mut().zip(names).take(count) {
            let mut value = i32::from(*channel);
            if inside.number(name, &mut value, (0, 255), "") {
                *channel = u8::try_from(value).unwrap_or(*channel);
            }
        }
    });
    let used = inside.flow.used().1;
    core.with(|s| s.measure(own, vec![used]));
    outside.held.is_some() || outside.activated()
}

/// The square goes from white to the hue across, and to black down; the strip
/// under it has the hues.
fn shades(pane: &mut Pane<'_>, kept: Id, rgb: &mut [u8; 3]) {
    let mut now = Hsv::of(*rgb);
    // A grey has no hue of its own, so the last one chosen is remembered.
    if let Some(hue) = pane.core.with(|s| s.kept.get(&kept).copied()) {
        let same = Hsv { hue, ..now };
        if same.rgb() == *rgb {
            now = same;
        }
    }
    let square = pane.flow.place(SIDE, SIDE);
    pane.flow.space(APART);
    let strip = pane.flow.place(SIDE, STRIP);
    pane.flow.space(APART);
    let mut chosen = None;
    if let Some((x, y)) = pick(pane, square, "Saturation and brightness") {
        chosen = Some(Hsv {
            saturation: x,
            value: 1.0 - y,
            ..now
        });
    }
    if let Some((x, _)) = pick(pane, strip, "Hue") {
        chosen = Some(Hsv { hue: x, ..now });
    }
    if let Some(chosen) = chosen {
        now = chosen;
        *rgb = chosen.rgb();
        pane.core.with(|s| s.kept.insert(kept, chosen.hue));
    }

    let brush = pane.brush();
    let corner = |saturation: f32, value: f32| Hsv {
        saturation,
        value,
        ..now
    };
    const FINE: usize = 32;
    let part = |i: usize| i as f32 / (FINE - 1) as f32;
    let all = (0..FINE * FINE).map(|i| corner(part(i % FINE), 1.0 - part(i / FINE)).rgb());
    stretch(&brush, square, (FINE, FINE), all.collect());
    let hue = |i: usize| Hsv {
        hue: part(i),
        saturation: 1.0,
        value: 1.0,
    };
    stretch(
        &brush,
        strip,
        (FINE, 1),
        (0..FINE).map(|i| hue(i).rgb()).collect(),
    );
    let at = Point::new(
        square.x + now.saturation * square.width,
        square.y + (1.0 - now.value) * square.height,
    );
    let on = Point::new(strip.x + now.hue * strip.width, strip.center().y);
    for (at, inside) in [(at, *rgb), (on, hue_only(now))] {
        brush.disc(at, 6.0, palette::color(inside));
        brush.ring(at, 6.0, 2.0, palette::color([255; 3]));
        brush.ring(at, 7.5, 1.0, palette::color([0; 3]));
    }
}

fn hue_only(now: Hsv) -> [u8; 3] {
    Hsv {
        saturation: 1.0,
        value: 1.0,
        ..now
    }
    .rgb()
}

/// Where in it the pointer holds, as fractions, wherever it went since.
fn pick(pane: &mut Pane<'_>, rect: Rect, name: &str) -> Option<(f32, f32)> {
    let (_, response) = pane.sense(rect, Kind::Picture, name, false);
    let at = response.drag.or(response.click)?;
    Some((
        ((at.x - rect.x) / rect.width).clamp(0.0, 1.0),
        ((at.y - rect.y) / rect.height).clamp(0.0, 1.0),
    ))
}

fn stretch(brush: &Brush<'_>, rect: Rect, (width, height): (usize, usize), pixels: Vec<[u8; 3]>) {
    let pixels = pixels.iter().map(|&[r, g, b]| [r, g, b, 255]);
    let picture = Picture::new(width, height, colors::pixels(pixels));
    let whole = Rect {
        x: 0.0,
        y: 0.0,
        width: 1.0,
        height: 1.0,
    };
    brush.picture(rect, Arc::new(picture), whole, 0.0);
}
