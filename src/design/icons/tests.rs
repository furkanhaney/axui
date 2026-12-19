use super::*;

#[test]
fn every_vector_icon_and_orb_state_produces_paint_shapes() {
    let _lock = crate::testing::SWITCH_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let icons = [
        Icon::Box,
        Icon::Point,
        Icon::Hand,
        Icon::Paint,
        Icon::Erase,
        Icon::Polygon,
        Icon::ZoomIn,
        Icon::ZoomOut,
        Icon::Rotate,
        Icon::Grid,
        Icon::Back,
        Icon::Forward,
        Icon::Complete,
        Icon::Reset,
        Icon::Close,
        Icon::Clear,
        Icon::Queue,
        Icon::Copy,
        Icon::Cut,
        Icon::Paste,
        Icon::Swap,
        Icon::Polyline,
        Icon::Ellipse,
        Icon::Pen,
        Icon::TypeT,
        Icon::FlipH,
        Icon::FlipV,
        Icon::Select,
        Icon::Classify,
        Icon::Wand,
        Icon::Sparkle,
        Icon::Image,
        Icon::TextDoc,
        Icon::File,
        Icon::Axe,
        Icon::Video,
        Icon::Audio,
        Icon::House,
        Icon::Lock,
        Icon::Folder,
        Icon::Cube,
        Icon::Checklist,
        Icon::Tag,
        Icon::Flag,
        Icon::Modules,
        Icon::Chip,
        Icon::Cpu,
        Icon::Memory,
        Icon::Gpu,
        Icon::Disk,
        Icon::Nvme,
        Icon::Sata,
        Icon::Layers,
        Icon::Gear,
        Icon::Stats,
        Icon::Sidebar,
        Icon::Union,
        Icon::Difference,
        Icon::Intersect,
        Icon::SetOps,
        Icon::Weld,
        Icon::MoveTo,
        Icon::More,
        Icon::Camera,
        Icon::Speaker,
        Icon::Mute,
        Icon::Eye,
        Icon::Microphone,
        Icon::Cards,
        Icon::Cloud,
        Icon::Pulse,
        Icon::Gauge,
        Icon::PanelExpand,
        Icon::SortAsc,
        Icon::SortDesc,
        Icon::ArrowUp,
        Icon::ArrowDown,
        Icon::Delete,
        Icon::Search,
        Icon::Language,
        Icon::Dice,
        Icon::Gem,
        Icon::Plus,
        Icon::Keyboard,
        Icon::Calculator,
        Icon::Person,
        Icon::Clock,
        Icon::Heart,
        Icon::Log,
        Icon::Keycap,
        Icon::Play,
        Icon::Pause,
        Icon::Nonogram,
        Icon::Dots,
        Icon::Scale,
        Icon::Undescribed,
    ];
    let ctx = egui::Context::default();
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                for (i, icon) in icons.into_iter().enumerate() {
                    let x = (i % 8) as f32 * 40.0;
                    let y = (i / 8) as f32 * 40.0;
                    draw_icon(
                        ui.painter(),
                        Rect::from_min_size(Pos2::new(x, y), Vec2::splat(32.0)),
                        icon,
                        Color32::WHITE,
                    );
                }
                draw_brandmark_anim(
                    ui.painter(),
                    Rect::from_min_size(Pos2::new(400.0, 10.0), Vec2::splat(64.0)),
                    &OrbPaint::default(),
                );
                draw_brandmark_anim(
                    ui.painter(),
                    Rect::from_min_size(Pos2::new(480.0, 10.0), Vec2::splat(64.0)),
                    &OrbPaint {
                        accent: DEVELOPMENT_BRAND_ACCENT,
                        body: DEVELOPMENT_BRAND_BODY,
                        spin_phase: std::f32::consts::FRAC_PI_2,
                        bright: 2.0,
                        ring: Some((0.5, 2.0)),
                        wake: 0.35,
                        dirty: 2.0,
                        dirty_flash: 2.0,
                    },
                );
            });
        },
    );
    assert!(output.shapes.len() > icons.len());
}

/// At a tiny draw size the outermost latitude parallels shrink to a sliver under 1px and
/// are skipped entirely (a stroked ellipse that thin reads as noise, not a globe line) --
/// the brandmark must still paint cleanly at that size instead of drawing degenerate arcs.
#[test]
fn brandmark_skips_degenerate_latitude_lines_at_a_tiny_draw_size() {
    let ctx = egui::Context::default();
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(40.0, 40.0))),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                draw_brandmark_anim(
                    ui.painter(),
                    Rect::from_min_size(Pos2::new(2.0, 2.0), Vec2::splat(3.0)),
                    &OrbPaint::default(),
                );
            });
        },
    );
    assert!(
        !output.shapes.is_empty(),
        "even the degenerate-latitude size must still paint the orb body"
    );
}

/// Draw the orb once and return every colour it actually painted: stroke colours for the
/// wireframe, fill colours for the body and rings. The brandmark takes no arguments it can
/// report back, so the painted shapes ARE its output and the only place its promises are
/// observable.
fn orb_paint_colours(orb: &OrbPaint) -> (Vec<Color32>, Vec<Color32>) {
    let ctx = egui::Context::default();
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(128.0, 128.0))),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                draw_brandmark_anim(
                    ui.painter(),
                    Rect::from_min_size(Pos2::new(8.0, 8.0), Vec2::splat(64.0)),
                    orb,
                );
            });
        },
    );
    let mut strokes = Vec::new();
    let mut fills = Vec::new();
    for clipped in &output.shapes {
        match &clipped.shape {
            egui::Shape::Path(path) => {
                // A `PathShape`'s stroke carries a `ColorMode`, not a plain colour: it can be
                // a solid ink or a UV gradient. The brandmark only ever paints solid, and a
                // gradient appearing here would be a change worth noticing, so match rather
                // than unwrap.
                if let egui::epaint::ColorMode::Solid(color) = path.stroke.color {
                    if path.stroke.width > 0.0 {
                        strokes.push(color);
                    }
                }
                if path.fill != Color32::TRANSPARENT {
                    fills.push(path.fill);
                }
            }
            egui::Shape::Circle(circle) => {
                if circle.stroke.width > 0.0 {
                    strokes.push(circle.stroke.color);
                }
                if circle.fill != Color32::TRANSPARENT {
                    fills.push(circle.fill);
                }
            }
            _ => {}
        }
    }
    (strokes, fills)
}

/// `dirty` is the orb's one piece of BAD NEWS: the doc calls it the at-risk warm tint, a
/// static hold crossfading the channel teal to amber, and the file's own comment says "the
/// state readout is the CROSSFADE between them". It is how a user learns their data is at
/// risk without reading anything.
///
/// `lerp_col` is tested; that it is APPLIED was not. Replace the crossfade with
/// `let accent = o.accent;` and the whole suite stays green — measured, 13 passed — while
/// the warning silently never appears in any app again. Same shape as `modal_scrim` over
/// `scrim_of`: the helper is witnessed, the use of it is not.
#[test]
fn the_orb_crossfades_to_amber_as_dirty_rises() {
    let calm = OrbPaint {
        dirty: 0.0,
        ..Default::default()
    };
    let at_risk = OrbPaint {
        dirty: 1.0,
        ..Default::default()
    };
    let (calm_strokes, _) = orb_paint_colours(&calm);
    let (risk_strokes, _) = orb_paint_colours(&at_risk);
    assert!(
        !calm_strokes.is_empty() && !risk_strokes.is_empty(),
        "the orb must paint a wireframe in both states"
    );
    // Redness is the readable direction of the fade: amber is far redder than the teal.
    let redness =
        |v: &[Color32]| v.iter().map(|c| u32::from(c.r())).sum::<u32>() as f32 / v.len() as f32;
    assert!(
        redness(&risk_strokes) > redness(&calm_strokes) + 40.0,
        "at dirty=1 the wireframe must read warm: calm r={:.0}, at-risk r={:.0}",
        redness(&calm_strokes),
        redness(&risk_strokes)
    );
    // And it is a FADE, not a switch: half-way must sit strictly between the two ends.
    let (half_strokes, _) = orb_paint_colours(&OrbPaint {
        dirty: 0.5,
        ..Default::default()
    });
    let (calm_r, half_r, risk_r) = (
        redness(&calm_strokes),
        redness(&half_strokes),
        redness(&risk_strokes),
    );
    assert!(
        half_r > calm_r && half_r < risk_r,
        "dirty=0.5 must land between the endpoints: {calm_r:.0} < {half_r:.0} < {risk_r:.0}"
    );
}

/// `wake` is the sweep that brings the orb to life: 1.0 fully awake, 0.0 asleep, and the
/// source ties it to the parallels' alpha by a published formula —
/// `dim_a = round((165 + 90 * bright) * wake)`. Hardcode `let wake = 1.0` and the suite
/// stays green (measured, 13 passed) while the orb can never sleep: the animation the
/// launcher opens with simply stops existing, and no gate notices.
///
/// Asserted against that formula rather than against numbers read off today's output, so a
/// changed constant moves the expectation too. The meridians are painted at full alpha and
/// are deliberately not part of this: `wake` drives the parallels, and asserting on the
/// brightest stroke in the frame would have measured the wrong thing — it reads 255 at every
/// wake, including asleep.
#[test]
fn wake_drives_the_parallel_alpha_by_its_published_formula() {
    // `OrbPaint::default()` is the resting globe: bright = 0, so the formula is 165 * wake.
    const RESTING_DIM: f32 = 165.0;
    let dim_alphas = |wake: f32| {
        let (strokes, _) = orb_paint_colours(&OrbPaint {
            wake,
            ..Default::default()
        });
        let mut dim: Vec<u8> = strokes
            .iter()
            .map(egui::Color32::a)
            .filter(|&a| a < u8::MAX)
            .collect();
        dim.sort_unstable();
        dim.dedup();
        dim
    };
    assert!(
        dim_alphas(0.0).is_empty(),
        "a fully asleep orb paints no dimmed parallels at all, got {:?}",
        dim_alphas(0.0)
    );
    for wake in [0.25f32, 0.5, 0.75, 1.0] {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the source computes the same clamped round into a u8"
        )]
        let expected = (RESTING_DIM * wake).round() as u8;
        assert_eq!(
            dim_alphas(wake),
            vec![expected],
            "at wake={wake} the parallels must carry alpha {expected} = round(165 * wake)"
        );
    }
}

/// The globe's body is the CHANNEL IDENTITY — teal/blue for stable, green for the
/// continuously-updated development build — and the source says plainly that it is
/// "carried through, not authored here". Substituting the stable constant for the
/// caller's `body` leaves the suite green (measured, 13 passed) and makes every
/// development build wear the stable mark, which is the one thing this colour exists to
/// prevent.
#[test]
fn the_globe_body_is_the_callers_channel_and_the_two_channels_differ() {
    let body_of = |body| {
        let (_, fills) = orb_paint_colours(&OrbPaint {
            body,
            ..Default::default()
        });
        fills
    };
    let stable = body_of(STABLE_BRAND_BODY);
    let development = body_of(DEVELOPMENT_BRAND_BODY);
    assert!(
        stable.contains(&STABLE_BRAND_BODY),
        "the stable body colour must actually be painted, got {stable:?}"
    );
    assert!(
        development.contains(&DEVELOPMENT_BRAND_BODY),
        "a development caller's body must be painted, not the stable one: {development:?}"
    );
    assert_ne!(
        STABLE_BRAND_BODY, DEVELOPMENT_BRAND_BODY,
        "the two channels must be distinguishable at a glance, or the mark says nothing"
    );
}

#[test]
fn brand_color_interpolation_clamps_to_its_endpoints() {
    let teal = Color32::from_rgb(0x4a, 0xe0, 0xcd);
    let amber = Color32::from_rgb(0xf0, 0x9a, 0x3c);
    assert_eq!(lerp_col(teal, amber, -1.0), teal);
    assert_eq!(lerp_col(teal, amber, 2.0), amber);
}

#[test]
fn no_icons_switch_suppresses_drawing() {
    let _lock = crate::testing::SWITCH_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    set_no_icons(true);
    assert!(no_icons());
    set_no_icons(false);
    assert!(!no_icons());
}

/// Every icon in the catalog, so a centring sweep cannot silently skip the one that was
/// just added. Kept beside the tests that walk it rather than exported: the runtime has no
/// use for a list of every glyph, and a `pub` one would be a new API surface to maintain.
/// `ALL_ICONS` is a HAND-WRITTEN list, and two tests below iterate it to prove no icon is
/// off-centre or paints outside its box. A hand-written list of an enum's variants is a
/// witness with a hole in it the moment somebody adds a variant: the tests keep passing,
/// having quietly stopped covering the new icon, and nothing says so.
///
/// It had already happened. Found 2026-09-14 during the identity wave: the list was short
/// three variants — `Ellipse`, `Pen` and `TypeT` — so for as long as they had existed, the
/// centring and bounds tests had never once looked at them. They pass now that they are
/// looked at; the omission was an oversight, not a suppression.
///
/// So the coverage is itself witnessed now. `ALL_ICONS_FOR_IDENTITY` is built complete and is
/// what the distinctness sweep uses; this pins the hand-written list against it, so the next
/// variant somebody adds fails here until it is listed in both.
#[test]
fn the_hand_written_icon_list_covers_every_variant() {
    let listed: std::collections::BTreeSet<&str> = ALL_ICONS.iter().map(|&(_, n)| n).collect();
    assert_eq!(
        listed.len(),
        ALL_ICONS.len(),
        "ALL_ICONS names a variant twice"
    );
    let complete: std::collections::BTreeSet<&str> =
        ALL_ICONS_FOR_IDENTITY.iter().map(|&(_, n)| n).collect();
    let missing: Vec<&&str> = complete.difference(&listed).collect();
    assert!(
        missing.is_empty(),
        "these variants exist but the centring and bounds tests never see them: {missing:?}"
    );
}

const ALL_ICONS: &[(Icon, &str)] = &[
    (Icon::Axe, "Axe"),
    (Icon::Gem, "Gem"),
    (Icon::Box, "Box"),
    (Icon::Point, "Point"),
    (Icon::Hand, "Hand"),
    (Icon::Paint, "Paint"),
    (Icon::Erase, "Erase"),
    (Icon::Polygon, "Polygon"),
    (Icon::ZoomIn, "ZoomIn"),
    (Icon::ZoomOut, "ZoomOut"),
    (Icon::Rotate, "Rotate"),
    (Icon::Grid, "Grid"),
    (Icon::Image, "Image"),
    (Icon::TextDoc, "TextDoc"),
    (Icon::File, "File"),
    (Icon::Video, "Video"),
    (Icon::Audio, "Audio"),
    (Icon::Back, "Back"),
    (Icon::Forward, "Forward"),
    (Icon::Complete, "Complete"),
    (Icon::Reset, "Reset"),
    (Icon::Close, "Close"),
    (Icon::Clear, "Clear"),
    (Icon::Queue, "Queue"),
    (Icon::Copy, "Copy"),
    (Icon::Cut, "Cut"),
    (Icon::Paste, "Paste"),
    (Icon::Swap, "Swap"),
    (Icon::Polyline, "Polyline"),
    (Icon::FlipH, "FlipH"),
    (Icon::FlipV, "FlipV"),
    (Icon::Select, "Select"),
    (Icon::Classify, "Classify"),
    (Icon::Wand, "Wand"),
    (Icon::Sparkle, "Sparkle"),
    (Icon::House, "House"),
    (Icon::Lock, "Lock"),
    (Icon::Folder, "Folder"),
    (Icon::Cube, "Cube"),
    (Icon::Checklist, "Checklist"),
    (Icon::SortAsc, "SortAsc"),
    (Icon::SortDesc, "SortDesc"),
    (Icon::ArrowUp, "ArrowUp"),
    (Icon::ArrowDown, "ArrowDown"),
    (Icon::Tag, "Tag"),
    (Icon::Flag, "Flag"),
    (Icon::Modules, "Modules"),
    (Icon::Chip, "Chip"),
    (Icon::Cpu, "Cpu"),
    (Icon::Memory, "Memory"),
    (Icon::Gpu, "Gpu"),
    (Icon::Disk, "Disk"),
    (Icon::Nvme, "Nvme"),
    (Icon::Sata, "Sata"),
    (Icon::Layers, "Layers"),
    (Icon::Gear, "Gear"),
    (Icon::Stats, "Stats"),
    (Icon::Sidebar, "Sidebar"),
    (Icon::Union, "Union"),
    (Icon::Difference, "Difference"),
    (Icon::Intersect, "Intersect"),
    (Icon::SetOps, "SetOps"),
    (Icon::Weld, "Weld"),
    (Icon::Delete, "Delete"),
    (Icon::MoveTo, "MoveTo"),
    (Icon::More, "More"),
    (Icon::Search, "Search"),
    (Icon::Language, "Language"),
    (Icon::Camera, "Camera"),
    (Icon::Speaker, "Speaker"),
    (Icon::Mute, "Mute"),
    (Icon::Eye, "Eye"),
    (Icon::Microphone, "Microphone"),
    (Icon::Cards, "Cards"),
    (Icon::Cloud, "Cloud"),
    (Icon::Pulse, "Pulse"),
    (Icon::Gauge, "Gauge"),
    (Icon::PanelExpand, "PanelExpand"),
    (Icon::Dice, "Dice"),
    (Icon::Plus, "Plus"),
    (Icon::Keyboard, "Keyboard"),
    (Icon::Calculator, "Calculator"),
    (Icon::Person, "Person"),
    (Icon::Clock, "Clock"),
    (Icon::Heart, "Heart"),
    (Icon::Log, "Log"),
    (Icon::Keycap, "Keycap"),
    (Icon::Play, "Play"),
    (Icon::Pause, "Pause"),
    (Icon::Nonogram, "Nonogram"),
    (Icon::Dots, "Dots"),
    (Icon::Scale, "Scale"),
    (Icon::Undescribed, "Undescribed"),
    (Icon::Ellipse, "Ellipse"),
    (Icon::Pen, "Pen"),
    (Icon::TypeT, "TypeT"),
];

/// An icon's ink, in 24-box coordinates: the box runs 0..24 on both axes.
///
/// Measured from the tessellated vertices rather than from `Shape::visual_bounding_rect`,
/// which is deliberately conservative — it pads every shape by half a stroke on all four
/// sides, including the ends of an open line, where the tessellator emits a butt cap and no
/// ink actually goes. That padding is the difference between "flush to the edge" and
/// "1 unit outside it", so a containment test built on it would report glyphs that are fine
/// and mis-size the ones that are not. Drawn at 240 px so a unit is 10 px and antialias
/// feathering lands around 0.05 of a unit.
fn ink_box(icon: Icon) -> Rect {
    const BOX: f32 = 240.0;
    let ctx = egui::Context::default();
    let rect = Rect::from_min_size(Pos2::new(120.0, 120.0), Vec2::splat(BOX));
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(900.0))),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                draw_icon(ui.painter(), rect, icon, Color32::WHITE);
            });
        },
    );
    let mut ink = Rect::NOTHING;
    for primitive in &ctx.tessellate(output.shapes, 1.0) {
        let egui::epaint::Primitive::Mesh(mesh) = &primitive.primitive else {
            continue;
        };
        for vertex in &mesh.vertices {
            // The panel's own background is tessellated alongside the glyph and covers the
            // whole screen; nothing this glyph paints is far outside the box it was given.
            if (vertex.pos.x - rect.center().x).abs() <= BOX * 0.7 {
                ink.extend_with(vertex.pos);
            }
        }
    }
    assert!(ink.is_positive(), "icon painted nothing to measure");
    let scale = 24.0 / BOX;
    Rect::from_min_max(
        ((ink.min - rect.min) * scale).to_pos2(),
        ((ink.max - rect.min) * scale).to_pos2(),
    )
}

/// The offset of an icon's ink centre from the centre of its box, in 24-box units.
fn ink_offset(icon: Icon) -> Vec2 {
    ink_box(icon).center() - Pos2::new(12.0, 12.0)
}

/// The padlock sits in the middle of its box.
///
/// Pinned on its own because it is the glyph that failed: its ink used to run y 6.5..20.5 in
/// a box whose centre is 12, so it rode 1.5 low — a padlock resting on the floor of every
/// button that drew one, most visibly in a small square one where the surrounding ring makes
/// the gap measurable by eye. A padlock is symmetric about both axes, so unlike the glyphs
/// the sweep below tolerates, there is nothing here for an offset to be compensating for and
/// the target really is dead centre.
#[test]
fn the_padlock_is_centred_in_its_box() {
    let offset = ink_offset(Icon::Lock);
    assert!(
        offset.x.abs() < 0.01 && offset.y.abs() < 0.01,
        "Lock ink is off centre by {offset:?} (24-box units)"
    );
}

/// No glyph is grossly off centre.
///
/// The ceiling is 2 of 24 units rather than zero on purpose. Ink-box centring is not always
/// the goal: a magnifying glass with a handle, or an arrow, is optically centred when its
/// ink box is slightly offset, and several icons here lean on that deliberately (Search and
/// the zooms sit +0.5/+0.5, Sparkle +1.25 in x). Forcing those to zero would make them look
/// worse. What this catches is the other thing — a glyph whose coordinates were laid out
/// against the wrong baseline, which is how the padlock came to be 1.5 low. Anything past 2
/// units is that mistake, not a judgement call.
#[test]
fn no_icon_is_grossly_off_centre_in_its_box() {
    const CEILING: f32 = 2.0;
    let mut bad = Vec::new();
    for &(icon, name) in ALL_ICONS {
        let offset = ink_offset(icon);
        if offset.x.abs() > CEILING || offset.y.abs() > CEILING {
            bad.push(format!("{name} {offset:?}"));
        }
    }
    assert!(
        bad.is_empty(),
        "ink centre more than {CEILING} of 24 units from the box centre: {bad:?}"
    );
}

/// No glyph paints outside the box it was given.
///
/// `draw_icon` maps a 24x24 viewBox onto the caller's rect, so ink past 0 or 24 is ink past
/// the rect the caller allocated — it crowds whatever sits next to the icon, and inside a
/// bordered control it runs at the border. Nothing downstream can correct for it, because
/// the caller has no way to know a particular glyph is oversized.
///
/// `Icon::Disk` was the one that did: a platter of radius 7.5 about y 7 and y 17 put its top
/// rim at -0.5 and its bottom at 24.5, and the stroke carried each another unit, so it drew
/// 1.55 units past the rect at each end. It was the only one of the seventy-two, which is
/// what makes this an invariant worth asserting rather than a taste to argue about: the
/// other seventy-one keep a margin, and the median margin is 2.1 units.
///
/// The tolerance is for antialias feathering, which puts a partially covered vertex about
/// 0.05 of a unit past the geometry. `Icon::Audio` sits exactly on the line — its centre bar
/// is a full 24 units tall — and that is legal, if the tightest fit in the set.
#[test]
fn no_icon_paints_outside_its_own_box() {
    const FEATHER: f32 = 0.1;
    let mut escaping = Vec::new();
    for &(icon, name) in ALL_ICONS {
        let ink = ink_box(icon);
        let out = (-ink.left())
            .max(-ink.top())
            .max(ink.right() - 24.0)
            .max(ink.bottom() - 24.0);
        if out > FEATHER {
            escaping.push(format!("{name} by {out:.2}u"));
        }
    }
    assert!(
        escaping.is_empty(),
        "ink outside the 24-box every caller allocates: {escaping:?}"
    );
}

// ---------------------------------------------------------------------------------------
// Icon IDENTITY: no two distinct `Icon` variants may paint the same thing.
//
// Every witness above checks a GENERIC property -- something painted, painted in bounds,
// painted near centre. None of them check WHICH glyph came out. That gap is real: pasting
// `let icon = Icon::Box;` at the top of `draw_icon` collapses all 76 variants to the same
// rounded square, and the whole suite (485 tests) stays green, because "a shape was
// painted, in the right box" is still true of a square standing in for anything.
//
// The fix is to fingerprint what a variant actually paints -- shape kinds, alpha class
// (solid vs the boolean-op glyphs' ghosted source discs), and geometry quantised to the
// 24-box the catalog is drawn against -- and require that fingerprint be unique per
// variant, and unchanged when the draw size changes (so it is characterising the glyph,
// not the pixel grid).

/// Every `Icon` variant, enumerated directly against the catalog rather than reusing
/// `ALL_ICONS` above: that list turns out to be short three variants (`Ellipse`, `Pen`,
/// `TypeT`), a pre-existing gap this sweep surfaced but leaves alone since fixing the
/// centring tests' coverage is not what an identity sweep is for. An identity check that
/// silently skipped a glyph would be exactly the kind of blind spot this file exists to
/// close.
const ALL_ICONS_FOR_IDENTITY: &[(Icon, &str)] = &[
    (Icon::Axe, "Axe"),
    (Icon::Gem, "Gem"),
    (Icon::Box, "Box"),
    (Icon::Point, "Point"),
    (Icon::Hand, "Hand"),
    (Icon::Paint, "Paint"),
    (Icon::Erase, "Erase"),
    (Icon::Polygon, "Polygon"),
    (Icon::ZoomIn, "ZoomIn"),
    (Icon::ZoomOut, "ZoomOut"),
    (Icon::Rotate, "Rotate"),
    (Icon::Grid, "Grid"),
    (Icon::Image, "Image"),
    (Icon::TextDoc, "TextDoc"),
    (Icon::File, "File"),
    (Icon::Video, "Video"),
    (Icon::Audio, "Audio"),
    (Icon::Back, "Back"),
    (Icon::Forward, "Forward"),
    (Icon::Complete, "Complete"),
    (Icon::Reset, "Reset"),
    (Icon::Close, "Close"),
    (Icon::Clear, "Clear"),
    (Icon::Queue, "Queue"),
    (Icon::Copy, "Copy"),
    (Icon::Cut, "Cut"),
    (Icon::Paste, "Paste"),
    (Icon::Swap, "Swap"),
    (Icon::Polyline, "Polyline"),
    (Icon::Ellipse, "Ellipse"),
    (Icon::Pen, "Pen"),
    (Icon::TypeT, "TypeT"),
    (Icon::FlipH, "FlipH"),
    (Icon::FlipV, "FlipV"),
    (Icon::Select, "Select"),
    (Icon::Classify, "Classify"),
    (Icon::Wand, "Wand"),
    (Icon::Sparkle, "Sparkle"),
    (Icon::House, "House"),
    (Icon::Lock, "Lock"),
    (Icon::Folder, "Folder"),
    (Icon::Cube, "Cube"),
    (Icon::Checklist, "Checklist"),
    (Icon::SortAsc, "SortAsc"),
    (Icon::SortDesc, "SortDesc"),
    (Icon::ArrowUp, "ArrowUp"),
    (Icon::ArrowDown, "ArrowDown"),
    (Icon::Tag, "Tag"),
    (Icon::Flag, "Flag"),
    (Icon::Modules, "Modules"),
    (Icon::Chip, "Chip"),
    (Icon::Cpu, "Cpu"),
    (Icon::Memory, "Memory"),
    (Icon::Gpu, "Gpu"),
    (Icon::Disk, "Disk"),
    (Icon::Nvme, "Nvme"),
    (Icon::Sata, "Sata"),
    (Icon::Layers, "Layers"),
    (Icon::Gear, "Gear"),
    (Icon::Stats, "Stats"),
    (Icon::Sidebar, "Sidebar"),
    (Icon::Union, "Union"),
    (Icon::Difference, "Difference"),
    (Icon::Intersect, "Intersect"),
    (Icon::SetOps, "SetOps"),
    (Icon::Weld, "Weld"),
    (Icon::Delete, "Delete"),
    (Icon::MoveTo, "MoveTo"),
    (Icon::More, "More"),
    (Icon::Search, "Search"),
    (Icon::Language, "Language"),
    (Icon::Camera, "Camera"),
    (Icon::Speaker, "Speaker"),
    (Icon::Mute, "Mute"),
    (Icon::Eye, "Eye"),
    (Icon::Microphone, "Microphone"),
    (Icon::Cards, "Cards"),
    (Icon::Cloud, "Cloud"),
    (Icon::Pulse, "Pulse"),
    (Icon::Gauge, "Gauge"),
    (Icon::PanelExpand, "PanelExpand"),
    (Icon::Dice, "Dice"),
    (Icon::Plus, "Plus"),
    (Icon::Keyboard, "Keyboard"),
    (Icon::Calculator, "Calculator"),
    (Icon::Person, "Person"),
    (Icon::Clock, "Clock"),
    (Icon::Heart, "Heart"),
    (Icon::Log, "Log"),
    (Icon::Keycap, "Keycap"),
    (Icon::Play, "Play"),
    (Icon::Pause, "Pause"),
    (Icon::Nonogram, "Nonogram"),
    (Icon::Dots, "Dots"),
    (Icon::Scale, "Scale"),
    (Icon::Undescribed, "Undescribed"),
];

/// Quantisation bucket for a coordinate already expressed in 24-box units: a twentieth of a
/// unit. The affine map in `draw_icon` (screen rect -> 24-box) introduces only f32 rounding
/// noise at this scale -- many orders below a twentieth of a unit -- while the catalog itself
/// is laid out on whole, half and quarter units, so two genuinely different glyphs are never
/// this close by accident. Coarse enough to swallow the noise, far finer than any real gap.
fn quant(v: f32) -> i32 {
    (v * 20.0).round() as i32
}

/// Coarse opacity bucket (0..=7) used to tell a solid stroke/fill apart from the dimmed
/// "ghost" one the boolean-op icons (Union/Difference/Intersect) use for a source disc that
/// is present but not the result -- a real, deliberate visual distinction the fingerprint
/// would otherwise throw away.
fn alpha_class(c: Color32) -> u8 {
    c.a() / 32
}

/// One painted shape, reduced to its kind, its alpha class, and its geometry in 24-box
/// units. Two shapes that render identically on screen (same kind, same quantised position
/// and size, same opacity class) always produce the same token; two that don't, don't.
///
/// Endpoints of a line are sorted before formatting so the token depends on the segment, not
/// on which end `draw_icon`'s source happened to list first -- the fingerprint is meant to
/// catch a different GLYPH, not reward incidental argument order.
fn shape_token(shape: &egui::Shape, scale: f32, center: Pos2) -> String {
    let to_unit = |p: Pos2| -> (i32, i32) {
        (
            quant((p.x - center.x) / scale + 12.0),
            quant((p.y - center.y) / scale + 12.0),
        )
    };
    match shape {
        egui::Shape::LineSegment { points, stroke } => {
            let mut a = to_unit(points[0]);
            let mut b = to_unit(points[1]);
            if b < a {
                std::mem::swap(&mut a, &mut b);
            }
            format!("L{a:?}{b:?}s{}", alpha_class(stroke.color))
        }
        egui::Shape::Circle(c) => {
            format!(
                "C{:?}r{}s{}f{}",
                to_unit(c.center),
                quant(c.radius / scale),
                alpha_class(c.stroke.color),
                alpha_class(c.fill),
            )
        }
        egui::Shape::Rect(r) => {
            format!(
                "R{:?}{:?}cr{}s{}f{}",
                to_unit(r.rect.min),
                to_unit(r.rect.max),
                quant(f32::from(r.corner_radius.nw) / scale),
                alpha_class(r.stroke.color),
                alpha_class(r.fill),
            )
        }
        egui::Shape::Path(path) => {
            let pts: Vec<(i32, i32)> = path.points.iter().map(|&p| to_unit(p)).collect();
            let stroke_alpha = match &path.stroke.color {
                egui::epaint::ColorMode::Solid(c) => alpha_class(*c),
                egui::epaint::ColorMode::UV(_) => 0,
            };
            format!(
                "P{}{pts:?}s{stroke_alpha}f{}",
                if path.closed { "c" } else { "o" },
                alpha_class(path.fill),
            )
        }
        other => format!("?{other:?}"),
    }
}

/// Draw one icon in isolation -- straight onto a bare layer, no `CentralPanel`, no window
/// chrome -- so every shape that comes back was painted by `draw_icon` itself and not by
/// some frame's background fill. Returns the icon's fingerprint: its shapes' tokens, sorted
/// so the result does not depend on which order `draw_icon`'s `match` arm happened to call
/// `line`/`circle`/`poly` in, only on what those calls actually drew.
fn icon_fingerprint_at(icon: Icon, rect: Rect) -> Vec<String> {
    let ctx = egui::Context::default();
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
            ..Default::default()
        },
        |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("icon_identity_probe"),
            ));
            draw_icon(&painter, rect, icon, Color32::WHITE);
        },
    );
    let scale = rect.width().min(rect.height()) / 24.0;
    let center = rect.center();
    let mut tokens: Vec<String> = output
        .shapes
        .iter()
        .map(|cs| shape_token(&cs.shape, scale, center))
        .collect();
    tokens.sort();
    tokens
}

/// The fingerprint at a fixed, unremarkable draw size -- what the pairwise-distinctness and
/// named-anchor tests below compare.
fn icon_fingerprint(icon: Icon) -> Vec<String> {
    icon_fingerprint_at(
        icon,
        Rect::from_min_size(Pos2::new(100.0, 100.0), Vec2::splat(48.0)),
    )
}

/// CONTRACT: every `Icon` variant paints something no other variant paints. `draw_icon` is
/// the one entry point every toolbar in the family calls to turn a variant into pixels, so
/// if two variants fingerprint alike here, the running app cannot tell them apart either --
/// which is exactly what the planted specimen (`let icon = Icon::Box;` at the top of
/// `draw_icon`) did to all 76 at once while every pre-existing witness stayed green.
///
/// A counterfeit looks like a redesign that copy-pasted one match arm into another and never
/// changed it, or the wholesale substitution above. If this ever finds a genuine pre-existing
/// collision (two icons that really do paint alike today), the fix is not to force them apart
/// from a test file that owns no drawing code -- it is to replace this assertion with an
/// explicit named list of the known collisions, commented as debt, so the count can only go
/// down from here. At the time of writing there are none.
#[test]
fn every_icon_variant_paints_something_no_other_variant_paints() {
    let mut by_fingerprint: std::collections::HashMap<Vec<String>, Vec<&str>> =
        std::collections::HashMap::new();
    for &(icon, name) in ALL_ICONS_FOR_IDENTITY {
        by_fingerprint
            .entry(icon_fingerprint(icon))
            .or_default()
            .push(name);
    }
    let mut collisions: Vec<String> = by_fingerprint
        .values()
        .filter(|names| names.len() > 1)
        .map(|names| names.join(" == "))
        .collect();
    collisions.sort();
    assert!(
        collisions.is_empty(),
        "distinct Icon variants paint identically -- a counterfeit no witness above catches: {collisions:?}"
    );
}

/// CONTRACT: the fingerprint characterises the GLYPH, not the pixel grid it happened to be
/// drawn into. Every icon is drawn at a small on-screen size in a cramped toolbar and a large
/// one in a welcome-screen badge; both must read as the same glyph. Draw each variant into a
/// small rect and a rect ten times larger and require the same (sorted, quantised) token
/// list back -- if this failed, the distinctness test above would only be comparing icons
/// drawn at whatever size its own helper happens to use, which is not a claim about the
/// icons at all.
///
/// Both sizes are exact multiples of the 24-unit viewBox, at scales (2x and 10x) where every
/// corner radius the catalog actually uses (1.0, 2.0, 2.5 units) lands on a whole pixel with
/// no rounding. `RectShape::corner_radius` is stored as whole pixels (`CornerRadius` is
/// `u8`), so at an arbitrary size `draw_icon`'s `rect_stroke` calls round their corner radius
/// to the nearest pixel BEFORE this test ever sees it -- a real precision loss in epaint's
/// own representation (`Icon::Camera`'s 2.5-unit radius rounds to 3px at 1x scale but stays
/// exact at 2x and 10x), not in `draw_icon` or in this fingerprint, and orthogonal to icon
/// identity. These two sizes keep the test isolated to what it actually claims: the glyph is
/// the same shape at two scales.
#[test]
fn a_variant_fingerprints_the_same_at_a_small_and_a_large_draw_size() {
    let small = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::splat(48.0));
    let large = Rect::from_min_size(Pos2::new(200.0, 200.0), Vec2::splat(240.0));
    let mut mismatched = Vec::new();
    for &(icon, name) in ALL_ICONS_FOR_IDENTITY {
        let at_small = icon_fingerprint_at(icon, small);
        let at_large = icon_fingerprint_at(icon, large);
        if at_small != at_large {
            mismatched.push(name);
        }
    }
    assert!(
        mismatched.is_empty(),
        "fingerprint changed when the draw size changed -- it is measuring the pixel grid, not the glyph: {mismatched:?}"
    );
}

/// Named anchor: `Box` paints exactly one shape, a single stroked rounded rectangle -- the
/// simplest glyph in the catalog. Pinning the shape count (not just "nonzero", which the
/// pre-existing witnesses already cover) catches the specimen at its most literal: the
/// specimen replaces every OTHER icon's paint with this one, so if `Box` itself ever stopped
/// being exactly one rectangle, the specimen's forgery would have nothing distinctive left to
/// borrow, and a silent redesign of `Box` is worth a deliberate look regardless.
#[test]
fn box_paints_exactly_one_rounded_rectangle() {
    let tokens = icon_fingerprint(Icon::Box);
    assert_eq!(
        tokens.len(),
        1,
        "Icon::Box should paint exactly one shape (a rounded rect stroke): {tokens:?}"
    );
    assert!(
        tokens[0].starts_with('R'),
        "Icon::Box's one shape should be a Rect token, got {:?}",
        tokens[0]
    );
}

/// Named anchor: `ZoomIn` and `ZoomOut` differ in exactly the way their names promise -- a
/// magnifying glass with a plus versus one with a minus. Both draw the same ring and the same
/// diagonal handle; `ZoomIn` additionally draws the vertical stroke of the plus that
/// `ZoomOut`'s minus lacks. So `ZoomIn` must paint one more shape than `ZoomOut`, and every
/// shape `ZoomOut` paints must also appear in `ZoomIn`'s fingerprint (their shared ring,
/// handle and horizontal bar) -- if a redesign ever made these two independent glyphs instead
/// of a shared base plus/minus, that is a deliberate act this test forces into the open.
#[test]
fn zoom_in_is_zoom_out_plus_the_vertical_stroke_of_the_plus() {
    let zoom_in = icon_fingerprint(Icon::ZoomIn);
    let zoom_out = icon_fingerprint(Icon::ZoomOut);
    assert_eq!(
        zoom_in.len(),
        zoom_out.len() + 1,
        "ZoomIn should paint exactly one more shape than ZoomOut (the plus's vertical stroke): ZoomIn={zoom_in:?} ZoomOut={zoom_out:?}"
    );
    let zoom_in_set: std::collections::HashSet<&String> = zoom_in.iter().collect();
    let missing: Vec<&String> = zoom_out
        .iter()
        .filter(|t| !zoom_in_set.contains(t))
        .collect();
    assert!(
        missing.is_empty(),
        "every shape ZoomOut paints (ring, handle, horizontal bar) should also appear in ZoomIn: missing {missing:?}"
    );
}

/// Named anchor: of the three boolean-op glyphs, `Difference` ghosts only ONE source disc
/// (the left one survives as the result's outline; the right one is consumed, taking a bite
/// out of the left, and is never drawn ghosted at all) while `Union` and `Intersect` each
/// ghost BOTH source discs (both survive into the result, whole). That is a real semantic
/// distinction -- which shape the operation "keeps" -- not an incidental drawing choice, and
/// it shows up as a ghosted-circle count: 1 for `Difference`, 2 for `Union` and `Intersect`.
#[test]
fn difference_ghosts_one_source_disc_where_union_and_intersect_ghost_both() {
    let ghost_circle_count = |icon: Icon| -> usize {
        icon_fingerprint(icon)
            .iter()
            .filter(|t| t.starts_with('C') && !t.ends_with("s7f0"))
            .count()
    };
    assert_eq!(
        ghost_circle_count(Icon::Difference),
        1,
        "Difference should ghost exactly one source disc"
    );
    assert_eq!(
        ghost_circle_count(Icon::Union),
        2,
        "Union should ghost both source discs"
    );
    assert_eq!(
        ghost_circle_count(Icon::Intersect),
        2,
        "Intersect should ghost both source discs"
    );
}

/// `Icon::ALL` is the one public list of every icon. It is checked against the
/// enum's own source, so a new variant fails here until it is listed (and both
/// hand-written lists above are pinned to it). Axe and Gem had slipped past
/// every list until this test existed.
#[test]
fn icon_all_lists_every_variant_once() {
    let source = include_str!("catalog.rs");
    let start = source.find("pub enum Icon {").expect("the enum");
    let body = &source[start..start + source[start..].find("\n}").expect("its end")];
    let declared: std::collections::BTreeSet<&str> = body
        .lines()
        .filter_map(|line| line.strip_prefix("    ")?.strip_suffix(','))
        .filter(|name| name.chars().next().is_some_and(char::is_uppercase))
        .collect();
    let listed: std::collections::BTreeSet<&str> = Icon::ALL.iter().map(|i| i.name()).collect();
    assert_eq!(listed.len(), Icon::ALL.len(), "Icon::ALL repeats a variant");
    assert_eq!(declared, listed, "Icon::ALL and the enum disagree");
    let identity: std::collections::BTreeSet<&str> =
        ALL_ICONS_FOR_IDENTITY.iter().map(|&(_, n)| n).collect();
    assert_eq!(
        identity, listed,
        "ALL_ICONS_FOR_IDENTITY fell behind Icon::ALL"
    );
}
