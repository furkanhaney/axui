//! What running every app on this backend turned up, one test each.
use super::list::Shape;
use super::raster::Mask;
use super::tests::Bench;
use crate::app::hosted::{Edge, Place};
use crate::design::typography::Token;
use crate::surface::{Ink, Pictures as _};
use std::rc::Rc;

/// The text drawn with these words.
fn mask(bench: &Bench, words: &str) -> Rc<Mask> {
    let items = bench.items();
    let found = items.iter().find_map(|item| match &item.shape {
        Shape::Text(mask, _, said) if **said == *words => Some(mask.clone()),
        _ => None,
    });
    found.unwrap_or_else(|| panic!("nothing says {words:?}"))
}

/// Pages paints its panels a ground of its own.
#[test]
fn the_line_beside_a_strip_goes_over_what_is_in_it() {
    let mut bench = Bench::new();
    for _ in 0..3 {
        bench.frame(&[], |ctx| {
            ctx.band("tools", Edge::Top, |ui| {
                let seen = ui.visible();
                ui.paint(seen, &mut |canvas| canvas.fill(seen, 0.0, Ink::PAGE));
                ui.label("Tools");
            });
        });
    }
    let items = bench.items();
    let last = items.last().map(|item| &item.shape);
    assert!(matches!(last, Some(Shape::Line(..))), "{last:?}");
}

/// Factors fits its map to the room it is first shown in, and keeps the fit.
#[test]
fn the_page_has_its_room_from_the_first_time() {
    let mut bench = Bench::new();
    let mut tops = Vec::new();
    for _ in 0..3 {
        bench.frame(&[], |ctx| {
            ctx.action_bar("actions", |ui| {
                ui.button(80.0, "Go");
            });
            ctx.band("tools", Edge::Top, |ui| ui.label("Tools"));
            ctx.body(false, |ui| tops.push(ui.visible().y));
        });
    }
    assert!(
        tops[0] > 50.0 && tops.iter().all(|&y| y == tops[0]),
        "{tops:?}"
    );
}

/// Gemdoku's panel of tools for its maker, which has a rule in it.
#[test]
fn a_floating_part_is_no_wider_than_its_words() {
    let mut bench = Bench::new();
    let mut widths = Vec::new();
    for _ in 0..5 {
        bench.frame(&[], |ctx| {
            ctx.floating("about", Place::TopLeft(10.0, 10.0), |ui| {
                ui.label("A few words");
                ui.separator();
                ui.row(|ui| {
                    ui.label("One");
                    ui.trailing(|ui| ui.label("Two"));
                });
                widths.push(ui.width());
            });
        });
    }
    let words = bench.named("A few words").rect;
    let far = bench.named("Two").rect;
    assert!(!bench.out.unsettled);
    assert!((far.right() - words.right()).abs() < 1.0, "{far:?}");
    assert_eq!(widths.last(), Some(&words.width));
}

#[test]
fn wrapped_words_are_centred_row_by_row() {
    let words = "Many words on the first row and then few";
    let mut bench = Bench::new();
    bench.page(&[], false, |ui| {
        ui.region(210.0, 200.0, |ui| ui.centered(|ui| ui.label(words)));
    });
    let mask = mask(&bench, words);
    let row = Token::Body.spec().size as usize;
    let rows = mask.height / row;
    assert!(rows > 1);
    let line = mask.height / rows;
    let sides = |row: usize| {
        let cover = &mask.cover[row * line * mask.width..(row + 1) * line * mask.width];
        let inked = |x: &usize| cover.iter().skip(*x).step_by(mask.width).any(|&c| c > 0);
        let mut all = (0..mask.width).filter(inked);
        let first = all.next().unwrap_or(0);
        (first, mask.width - 1 - all.next_back().unwrap_or(first))
    };
    let (left, right) = sides(rows - 1);
    assert!(left > 10 && left.abs_diff(right) <= 3, "{left} {right}");
}

/// Characters lists letters that no font here has.
#[test]
fn a_letter_no_font_has_is_a_plain_box() {
    let mut bench = Bench::new();
    bench.page(&[], false, |ui| {
        ui.label("\u{E123}");
        ui.label("\u{25FB}");
    });
    let (none, plain) = (mask(&bench, "\u{E123}"), mask(&bench, "\u{25FB}"));
    assert!(plain.cover.iter().any(|&c| c > 0));
    assert_eq!(none.cover, plain.cover);
}
