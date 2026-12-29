//! Extra `palette.rs` coverage split into its own file to keep `palette.rs` under the file-size
//! ceiling — mounted the same way `dial.rs` mounts `dial_tests.rs`. `use super::*` reaches every
//! private item exactly as if this text still lived inline in `palette.rs`.

use super::*;

#[test]
fn application_fallback_icons_keep_distinct_chromatic_identity() {
    let names = ["Edit", "Melody", "Settings", "Store", "Factors"];
    let colors: Vec<_> = names
        .iter()
        .map(|name| application_icon_ink(name))
        .collect();
    for (index, color) in colors.iter().enumerate() {
        assert!(color.r() != color.g() || color.g() != color.b());
        assert!(!colors[..index].contains(color));
    }
}

#[cfg(feature = "egui")]
#[derive(Clone, Copy)]
enum RenderedState {
    PrimaryButton,
    SelectedToggle,
    Slider,
    DangerNotice,
}

#[cfg(feature = "egui")]
fn rendered_kit_colours(theme: u8, state: RenderedState) -> Vec<Color32> {
    let context = egui::Context::default();
    crate::design::typography::install_fonts(&context);
    let mut level = 50.0_f32;
    let output = context.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(640.0, 360.0),
            )),
            ..Default::default()
        },
        |ctx| {
            set_current_theme(theme);
            ctx.set_visuals(visuals(theme));
            egui::CentralPanel::default().show(ctx, |ui| {
                if matches!(state, RenderedState::DangerNotice) {
                    crate::components::panel::danger_well().show(ui, |ui| {
                        ui.allocate_space(egui::vec2(100.0, 20.0));
                    });
                } else {
                    egui::Frame::NONE
                        .fill(palette(theme).panel)
                        .show(ui, |ui| match state {
                            RenderedState::PrimaryButton => {
                                crate::components::button_primary(ui, 120.0, "Save");
                            }
                            RenderedState::SelectedToggle => {
                                crate::components::settings::toggle_chip(ui, "Grid", true);
                            }
                            RenderedState::Slider => {
                                crate::components::slider(
                                    ui,
                                    crate::components::labels::A11y("Volume"),
                                    &mut level,
                                    0.0..=100.0,
                                    "%",
                                );
                            }
                            RenderedState::DangerNotice => unreachable!(),
                        });
                }
            });
        },
    );
    let colours = output
        .shapes
        .into_iter()
        .flat_map(|clipped| match clipped.shape {
            egui::Shape::Rect(rect) => vec![rect.fill, rect.stroke.color],
            egui::Shape::Circle(circle) => vec![circle.fill, circle.stroke.color],
            egui::Shape::LineSegment { stroke, .. } => vec![stroke.color],
            _ => Vec::new(),
        })
        .collect();
    set_current_theme(0);
    colours
}

#[test]
fn wcag_1_4_11_non_text_contrast_matrix_is_green() {
    for (theme, palette) in [
        ("dark", &DARK),
        ("light", &LIGHT),
        ("deep", &DEEP),
        ("forest", &FOREST),
        ("deep-light", &DEEP_LIGHT),
        ("forest-light", &FOREST_LIGHT),
        ("rose", &ROSE),
        ("rose-light", &ROSE_LIGHT),
        ("cosmic", &COSMIC),
        ("cosmic-light", &COSMIC_LIGHT),
    ] {
        let faults = non_text_contrast_faults(&non_text_contrast_matrix(palette));
        assert!(
            faults.is_empty(),
            "WCAG 2.2 SC 1.4.11 matrix failed for {theme}: {faults:#?}"
        );
    }
}

#[cfg(feature = "egui")]
#[test]
fn wcag_1_4_11_matrix_colours_are_emitted_by_real_kit_paint() {
    for (theme, palette) in [
        ("dark", &DARK),
        ("light", &LIGHT),
        ("deep", &DEEP),
        ("forest", &FOREST),
        ("deep-light", &DEEP_LIGHT),
        ("forest-light", &FOREST_LIGHT),
        ("rose", &ROSE),
        ("rose-light", &ROSE_LIGHT),
        ("cosmic", &COSMIC),
        ("cosmic-light", &COSMIC_LIGHT),
    ] {
        let theme_id = match theme {
            "dark" => 0,
            "light" => 1,
            "deep" => 2,
            "forest" => 3,
            "deep-light" => 4,
            "forest-light" => 5,
            "rose" => 6,
            "rose-light" => 7,
            "cosmic" => 8,
            "cosmic-light" => 9,
            _ => unreachable!(),
        };
        let matrix = non_text_contrast_matrix(palette);
        let specimens = [
            (
                RenderedState::PrimaryButton,
                &[
                    "primary button ring against accent wash",
                    "primary button ring against panel",
                ] as &[&str],
            ),
            (
                RenderedState::SelectedToggle,
                &["selected toggle ring against accent wash"] as &[&str],
            ),
            (
                RenderedState::Slider,
                &["slider knob against slider track"] as &[&str],
            ),
            (
                RenderedState::DangerNotice,
                &["danger notice edge against danger wash"] as &[&str],
            ),
        ];
        for (rendered, names) in specimens {
            let painted = rendered_kit_colours(theme_id, rendered);
            for name in names {
                let state = matrix
                    .iter()
                    .find(|state| state.name == *name)
                    .unwrap_or_else(|| panic!("matrix has no state named {name:?}"));
                assert!(
                    painted.contains(&state.foreground),
                    "{theme}: rendered {name} foreground {:?} never reached its own egui shape",
                    state.foreground
                );
                assert!(
                    painted.contains(&state.background),
                    "{theme}: rendered {name} background {:?} never reached its own egui shape",
                    state.background
                );
            }
        }
    }
}

#[test]
#[should_panic(expected = "WCAG 1.4.11")]
fn wcag_1_4_11_rejects_a_component_state_below_three_to_one() {
    assert_wcag_1_4_11(
        &[NonTextContrastState::required(
            "deliberate low-contrast component boundary",
            Color32::from_gray(0x30),
            Color32::from_gray(0x20),
        )],
        "deliberate red witness",
    );
}

#[test]
fn wcag_1_4_11_exceptions_are_explicit_and_do_not_hide_bad_essential_evidence() {
    let states = [
        NonTextContrastState::inactive(
            "disabled export",
            Color32::from_gray(0x31),
            Color32::from_gray(0x20),
        ),
        NonTextContrastState::user_agent_control(
            "platform title bar",
            Color32::from_gray(0x31),
            Color32::from_gray(0x20),
        ),
        NonTextContrastState::essential(
            "map location marker",
            Color32::from_gray(0x31),
            Color32::from_gray(0x20),
            "the exact data location is the essential presentation",
        ),
        NonTextContrastState::essential(
            "unreviewed essential state",
            Color32::from_gray(0x31),
            Color32::from_gray(0x20),
            "",
        ),
    ];
    let faults = non_text_contrast_faults(&states);
    assert_eq!(faults.len(), 1, "only the unexplained waiver should fail");
    assert!(faults[0].contains("nonempty reason"));
}

/// Shared by the `install_host_palette`/`install_host_palettes` tests in this module:
/// `HOST_PALETTES` is process-global, so tests that register agree on these ids and
/// pointers; one id never gets two palettes.
const SHARED_HOST_ID: u8 = 0x70;
const SHARED_HOST_ID_2: u8 = 0x71;
static SHARED_HOST: Palette = Palette {
    bg: Color32::from_rgb(1, 2, 3),
    panel: Color32::from_rgb(4, 5, 6),
    well: Color32::from_rgb(7, 8, 9),
    edge: Color32::from_rgb(10, 11, 12),
    fg: Color32::from_rgb(13, 14, 15),
    fg_dim: Color32::from_rgb(16, 17, 18),
    fg_faint: Color32::from_rgb(19, 20, 21),
    accent: Color32::from_rgb(22, 23, 24),
    accent_soft: Color32::from_rgb(25, 26, 27),
    ok: Color32::from_rgb(28, 29, 30),
    danger: Color32::from_rgb(31, 32, 33),
    danger_fill: Color32::from_rgb(34, 35, 36),
    danger_wash: Color32::from_rgb(37, 38, 39),
    danger_edge: Color32::from_rgb(40, 41, 42),
    warn: Color32::from_rgb(43, 44, 45),
    on_accent: Color32::from_rgb(46, 47, 48),
    star: Color32::from_rgb(49, 50, 51),
    is_light: false,
};
/// A second host palette, distinct field-for-field from `SHARED_HOST` and registered under a
/// different id — this is what proves `install_host_palettes` really is a many-theme registry
/// (the doc comment's whole reason for existing as a slice rather than a single pair) and not
/// just a single pair with room left over that nothing ever fills.
static SHARED_HOST_2: Palette = Palette {
    bg: Color32::from_rgb(101, 102, 103),
    panel: Color32::from_rgb(104, 105, 106),
    well: Color32::from_rgb(107, 108, 109),
    edge: Color32::from_rgb(110, 111, 112),
    fg: Color32::from_rgb(113, 114, 115),
    fg_dim: Color32::from_rgb(116, 117, 118),
    fg_faint: Color32::from_rgb(119, 120, 121),
    accent: Color32::from_rgb(122, 123, 124),
    accent_soft: Color32::from_rgb(125, 126, 127),
    ok: Color32::from_rgb(128, 129, 130),
    danger: Color32::from_rgb(131, 132, 133),
    danger_fill: Color32::from_rgb(134, 135, 136),
    danger_wash: Color32::from_rgb(137, 138, 139),
    danger_edge: Color32::from_rgb(140, 141, 142),
    warn: Color32::from_rgb(143, 144, 145),
    on_accent: Color32::from_rgb(146, 147, 148),
    star: Color32::from_rgb(149, 150, 151),
    is_light: true,
};
static SHARED_HOST_SET: [(u8, &Palette); 2] = [
    (SHARED_HOST_ID, &SHARED_HOST),
    (SHARED_HOST_ID_2, &SHARED_HOST_2),
];

fn tokens(p: &Palette) -> [Color32; 17] {
    [
        p.bg,
        p.panel,
        p.well,
        p.edge,
        p.fg,
        p.fg_dim,
        p.fg_faint,
        p.accent,
        p.accent_soft,
        p.ok,
        p.danger,
        p.danger_fill,
        p.danger_wash,
        p.danger_edge,
        p.warn,
        p.on_accent,
        p.star,
    ]
}

/// A host registering MULTIPLE ids in one `install_host_palettes` call — the capability the
/// doc comment says a slice buys over a single `(u8, &Palette)` pair — really does make every
/// one of them independently retrievable from `current`'s underlying `palette(id)`, and still
/// leaves Studio's own built-in ids untouched. A specimen that only ever wired up the FIRST
/// pair (e.g. kept the old single-pair behaviour and silently dropped the rest of the slice)
/// would pass a single-id test like this file used to have; it fails here because the second
/// id's tokens are asserted independently, against its OWN distinct palette.
#[test]
fn a_host_palette_batch_registers_every_id_independently() {
    // The registration list may expire; the registry owns its copy.
    {
        let local_set = SHARED_HOST_SET.to_vec();
        install_host_palettes(&local_set);
    }
    assert!(std::ptr::eq(palette(SHARED_HOST_ID), &SHARED_HOST));
    assert!(std::ptr::eq(palette(SHARED_HOST_ID_2), &SHARED_HOST_2));
    assert_eq!(tokens(palette(SHARED_HOST_ID)), tokens(&SHARED_HOST));
    assert_eq!(tokens(palette(SHARED_HOST_ID_2)), tokens(&SHARED_HOST_2));
    // The two hosts are not each other and not a built-in — a specimen that resolved every
    // unknown id to the same slot (e.g. always the first pair) would collapse this.
    assert_ne!(
        tokens(palette(SHARED_HOST_ID)),
        tokens(palette(SHARED_HOST_ID_2))
    );
    assert_eq!(tokens(palette(0)), tokens(&DARK));
    assert_eq!(tokens(palette(1)), tokens(&LIGHT));
    assert_eq!(tokens(palette(2)), tokens(&DEEP));
    // An id nobody registered still falls back to dark, batch or no batch.
    assert_eq!(tokens(palette(0x6f)), tokens(&DARK));

    // Repeating the exact same batch (same ids, same pointers) is the documented idempotent
    // path startup helpers rely on — it must not panic.
    install_host_palettes(&SHARED_HOST_SET);
    assert!(std::ptr::eq(palette(SHARED_HOST_ID), &SHARED_HOST));
    assert!(std::ptr::eq(palette(SHARED_HOST_ID_2), &SHARED_HOST_2));
}

/// Several apps in one process (Mosaic hosts many) each add their own ids, and a
/// registration of part of a set already there is harmless.
#[test]
fn a_second_app_adds_its_own_palettes_beside_the_first() {
    static OTHER_APP: [(u8, &Palette); 1] = [(0x60, &SHARED_HOST_2)];
    install_host_palettes(&SHARED_HOST_SET);
    install_host_palettes(&OTHER_APP);
    install_host_palette(SHARED_HOST_ID, &SHARED_HOST);
    assert!(std::ptr::eq(palette(0x60), &SHARED_HOST_2));
    assert!(std::ptr::eq(palette(SHARED_HOST_ID), &SHARED_HOST));
}

/// Giving an id a second, different palette is a programming error: a theme id must
/// have one stable meaning for the whole process.
#[test]
#[should_panic(expected = "already means another palette")]
fn a_conflicting_second_host_palette_registration_panics() {
    install_host_palettes(&SHARED_HOST_SET);
    install_host_palette(SHARED_HOST_ID, &SHARED_HOST_2);
}

/// `install_host_palettes` validates every id in the batch BEFORE it ever touches
/// `HOST_PALETTES`, so this panics the same way no matter what any other test in this binary
/// has already registered — it is safe to run in any order, unlike a "happy path" install.
/// 15 is the last reserved built-in id: the boundary is `theme > BUILT_IN_LAST`, and only a
/// value sitting exactly on that closed edge would catch a specimen that widened the accepted
/// range by one (which would let a host silently take a built-in id).
#[test]
#[should_panic(expected = "must not overlap the built-in ids 0..=15")]
fn install_host_palette_rejects_the_last_built_in_id() {
    install_host_palette(BUILT_IN_LAST, &SHARED_HOST);
}

/// Ids from 128 up belong to theme files (`theme::user`); a host may not take one.
#[test]
#[should_panic(expected = "host palette ids stop below 128")]
fn install_host_palette_rejects_a_theme_file_id() {
    install_host_palette(crate::design::theme::user::USER_FIRST, &SHARED_HOST);
}

/// The other half of the same pre-`HOST_PALETTES` validation: two pairs in ONE batch sharing
/// an id. Every other test in this module registers ids through a batch where every id is
/// distinct, so the intra-batch loop's `!palettes[..index].iter().any(...)` duplicate check
/// has otherwise never been exercised with a real duplicate. Also safe in any test order,
/// for the same reason as `install_host_palette_rejects_the_last_built_in_id`.
static DUPLICATE_ID_BATCH: [(u8, &Palette); 2] = [(0x73, &SHARED_HOST), (0x73, &SHARED_HOST)];

#[test]
#[should_panic(expected = "registered twice")]
fn install_host_palettes_rejects_a_duplicate_id_within_one_batch() {
    install_host_palettes(&DUPLICATE_ID_BATCH);
}

/// More palettes than ids: each reads back while it is worn, the same one keeps its id,
/// and the ids registered by an app are left alone.
#[test]
fn a_lent_id_names_its_palette_and_the_oldest_comes_back() {
    install_host_palettes(&SHARED_HOST_SET);
    let many: &'static [Palette] = Box::leak(vec![SHARED_HOST_2; 200].into_boxed_slice());
    let first = lend(&many[0]);
    assert_eq!(first, lend(&many[0]));
    for one in many {
        let id = lend(one);
        assert!((LENT_FIRST..crate::design::theme::user::USER_FIRST).contains(&id));
        assert!(id != SHARED_HOST_ID && id != SHARED_HOST_ID_2);
        assert!(std::ptr::eq(palette(id), one));
        assert_eq!(lend(one), id);
    }
    // the first gave its id up long ago, and gets one again when it is worn
    assert!(std::ptr::eq(palette(lend(&many[0])), &many[0]));
    assert!(std::ptr::eq(palette(SHARED_HOST_ID), &SHARED_HOST));
}

/// `visuals` bridges the kit's own surface roles onto egui's stock `Visuals`, starting
/// from egui's light/dark base per theme id and clearing both shadow layers so the kit's
/// own fill/edge carries elevation instead of a contradictory stock shadow.
#[cfg(feature = "egui")]
#[test]
fn visuals_carries_the_kit_surfaces_onto_stock_egui_visuals() {
    let dark = visuals(0);
    assert_eq!(dark.panel_fill, DARK.bg);
    assert_eq!(dark.window_fill, DARK.panel);
    assert_eq!(dark.extreme_bg_color, DARK.well);
    assert_eq!(dark.popup_shadow, egui::epaint::Shadow::NONE);
    assert_eq!(dark.window_shadow, egui::epaint::Shadow::NONE);
    assert!(dark.dark_mode);

    let light = visuals(1);
    assert_eq!(light.panel_fill, LIGHT.bg);
    assert_eq!(light.window_fill, LIGHT.panel);
    assert_eq!(light.extreme_bg_color, LIGHT.well);
    assert_eq!(light.popup_shadow, egui::epaint::Shadow::NONE);
    assert_eq!(light.window_shadow, egui::epaint::Shadow::NONE);
    assert!(!light.dark_mode);

    // Deep is not the built-in Light id, so it starts from egui's dark base like Dark does.
    let deep = visuals(2);
    assert_eq!(deep.panel_fill, DEEP.bg);
    assert!(deep.dark_mode);
}

/// # An app's own palette is a host palette layered on the kit theme, never a copied theme.
///
/// A host never forks `palette.rs`; it registers colours through
/// `install_host_palette[s]` and everything else stays the kit's own —
/// `visuals`' choice of base `egui::Visuals` and its shadow policy are
/// unaffected by which palette is active, built-in or host. Only the
/// palette's own colours are patched in ("layered on"). This is the same
/// contract `visuals_carries_the_kit_surfaces_onto_stock_egui_visuals` proves
/// for the built-in ids, extended to a genuinely host-registered one.
#[cfg(feature = "egui")]
#[test]
fn a_host_palette_is_layered_on_the_kit_theme_not_a_copied_theme() {
    install_host_palettes(&SHARED_HOST_SET);
    let visuals = visuals(SHARED_HOST_ID);
    // the host's own colours are really used ("layered on")
    assert_eq!(visuals.panel_fill, SHARED_HOST.bg);
    assert_eq!(visuals.window_fill, SHARED_HOST.panel);
    assert_eq!(visuals.extreme_bg_color, SHARED_HOST.well);
    assert_eq!(visuals.dark_mode, !SHARED_HOST.is_light);
    // the kit's own base decisions are untouched by the host ("never copied")
    assert_eq!(visuals.popup_shadow, egui::epaint::Shadow::NONE);
    assert_eq!(visuals.window_shadow, egui::epaint::Shadow::NONE);
}

/// Fixed identity hues (modality badges, Layers-panel legend) are exact literals, not
/// theme-derived — pin every one so a future edit cannot silently reshade a badge/legend
/// entry believing it is chrome.
#[test]
fn fixed_identity_hues_are_pinned_literals() {
    assert_eq!(modality_image_ink(), Color32::from_rgb(0x5a, 0xb8, 0xf2));
    assert_eq!(modality_text_ink(), Color32::from_rgb(0x7e, 0xd8, 0x9a));
    assert_eq!(modality_video_ink(), Color32::from_rgb(0xf2, 0x6a, 0xa8));
    assert_eq!(modality_audio_ink(), Color32::from_rgb(0xf0, 0xb4, 0x4a));
    assert_eq!(modality_mixed_ink(), Color32::from_rgb(0xb0, 0x8a, 0xf2));

    assert_eq!(
        layer_legend_point_ink(),
        Color32::from_rgb(0x7e, 0xe0, 0x8a)
    );
    assert_eq!(layer_legend_box_ink(), Color32::from_rgb(0x5a, 0xc8, 0xfa));
    assert_eq!(
        layer_legend_polygon_ink(),
        Color32::from_rgb(0xf0, 0xb4, 0x4a)
    );
    assert_eq!(
        layer_legend_paint_ink(),
        Color32::from_rgb(0x4a, 0xe0, 0xcd)
    );
    assert_eq!(
        layer_legend_partition_ink(),
        Color32::from_rgb(0xbf, 0x5a, 0xf2)
    );
    assert_eq!(
        layer_legend_image_ink(),
        Color32::from_rgb(0x8f, 0x9b, 0xb3)
    );
    assert_eq!(
        layer_legend_upscale_ink(),
        Color32::from_rgb(0x8a, 0xa8, 0xff)
    );

    // Identity, not chrome: unaffected by the active theme.
    set_current_theme(1);
    assert_eq!(modality_image_ink(), Color32::from_rgb(0x5a, 0xb8, 0xf2));
    set_current_theme(0);
}

#[test]
fn on_image_light_ink_is_exact_and_theme_invariant() {
    for theme in 0..3 {
        set_current_theme(theme);
        assert_eq!(on_image_light_ink().to_array(), [0xf0, 0xf0, 0xf0, 0xff]);
    }
    set_current_theme(0);
}

/// Every `gray_tier` band boundary, exactly on the edge — not a value safely in the middle of
/// a band. The existing coverage (`chrome_token_tests::gray_tier_maps_every_legacy_band_onto_its_token`
/// and `ink_tier_tests.rs`) only ever probes bytes well inside a band (0x2c, 0x77, 0x86, 0x98,
/// 0xd0 exactly on one side, never the pair straddling a line drawn one byte off). Moving a
/// range pattern's edge by one (`0x24..=0x5f` written as `0x25..=0x5f`) reclassifies exactly
/// one byte and nothing already asserted notices, because every existing assertion still
/// lands on the same side of the mistake. This pins both bytes of each boundary so a shifted
/// line fails here even when it fails nowhere else.
#[test]
fn gray_tier_boundaries_land_on_the_documented_byte() {
    for (name, p) in [("dark", &DARK), ("light", &LIGHT)] {
        // (last byte of the lower tier, first byte of the upper tier, lower token, upper token)
        let edges: [(u8, u8, Color32, Color32, &str); 5] = [
            (0x14, 0x15, p.well, p.panel, "well/panel"),
            (0x23, 0x24, p.panel, p.edge, "panel/edge"),
            (0x5f, 0x60, p.edge, p.fg_faint, "edge/fg_faint"),
            (0x97, 0x98, p.fg_faint, p.fg_dim, "fg_faint/fg_dim"),
            (0xcf, 0xd0, p.fg_dim, p.fg, "fg_dim/fg"),
        ];
        for (below, at, lower, upper, label) in edges {
            assert_eq!(
                gray_tier(p, below),
                lower,
                "{name} {label}: gray_tier({below:#04x}) should still be the LOWER tier"
            );
            assert_eq!(
                gray_tier(p, at),
                upper,
                "{name} {label}: gray_tier({at:#04x}) should already be the UPPER tier"
            );
        }
    }
}
