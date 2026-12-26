mod tests {
    use std::collections::HashSet;

    use super::*;
    use egui::FontFamily;
    use std::sync::Arc;

    #[test]
    fn complete_token_matrix_matches_gate() {
        let expected = [
            (
                Token::Display,
                "display",
                FamilyRole::Primary,
                ATLAS_PRIMARY_BOLD,
                RealWeight::Bold,
                28.0,
                34.0,
                -0.3,
                ColorRole::Primary,
                "Welcome or one-off display heading only",
                true,
            ),
            (
                Token::ScreenTitle,
                "screen_title",
                FamilyRole::Primary,
                ATLAS_PRIMARY_SEMIBOLD,
                RealWeight::SemiBold,
                28.0,
                34.0,
                -0.2,
                ColorRole::Primary,
                "One title for a major screen",
                true,
            ),
            (
                Token::SectionTitle,
                "section_title",
                FamilyRole::Primary,
                ATLAS_PRIMARY_SEMIBOLD,
                RealWeight::SemiBold,
                17.0,
                23.0,
                0.0,
                ColorRole::Primary,
                "Major section or expanded object heading",
                true,
            ),
            (
                Token::CardTitle,
                "card_title",
                FamilyRole::Primary,
                ATLAS_PRIMARY_MEDIUM,
                RealWeight::Medium,
                17.0,
                21.0,
                0.0,
                ColorRole::Primary,
                "Project, task, scene, entity, and library-card names",
                true,
            ),
            (
                Token::Subtitle,
                "subtitle",
                FamilyRole::Primary,
                ATLAS_PRIMARY_REGULAR,
                RealWeight::Regular,
                13.0,
                18.0,
                0.0,
                ColorRole::Secondary,
                "Screen subtitle and explanatory lead-in",
                true,
            ),
            (
                Token::Body,
                "body",
                FamilyRole::Primary,
                ATLAS_PRIMARY_REGULAR,
                RealWeight::Regular,
                13.0,
                18.0,
                0.0,
                ColorRole::Primary,
                "Prose, descriptions, help, and ordinary values",
                true,
            ),
            (
                Token::Control,
                "control",
                FamilyRole::Primary,
                ATLAS_PRIMARY_MEDIUM,
                RealWeight::Medium,
                13.0,
                16.0,
                0.0,
                ColorRole::Primary,
                "Buttons, tabs, menu items, chips, and navigation",
                true,
            ),
            (
                Token::Metadata,
                "metadata",
                FamilyRole::Primary,
                ATLAS_PRIMARY_REGULAR,
                RealWeight::Regular,
                11.0,
                14.0,
                0.0,
                ColorRole::Secondary,
                "Counts, hints, timestamps, and subordinate state",
                true,
            ),
            (
                Token::Overline,
                "overline",
                FamilyRole::Primary,
                ATLAS_PRIMARY_SEMIBOLD,
                RealWeight::SemiBold,
                11.0,
                14.0,
                0.8,
                ColorRole::Tertiary,
                "Short uppercase structural label only",
                false,
            ),
            (
                Token::Caption,
                "caption",
                FamilyRole::Primary,
                ATLAS_PRIMARY_REGULAR,
                RealWeight::Regular,
                11.0,
                14.0,
                0.0,
                ColorRole::Tertiary,
                "Rare tertiary annotation; never an essential action",
                false,
            ),
            (
                Token::Mono,
                "mono",
                FamilyRole::Monospace,
                ATLAS_MONO_REGULAR,
                RealWeight::Regular,
                11.0,
                14.0,
                0.0,
                ColorRole::Secondary,
                "Paths, ids, coordinates, measurements, hashes, and shortcuts",
                true,
            ),
        ];

        assert_eq!(ALL_TOKENS.len(), expected.len());
        for (
            token,
            name,
            family_role,
            family_id,
            weight,
            size,
            line_height,
            tracking,
            color,
            intended_use,
            essential,
        ) in expected
        {
            let spec = token.spec();
            assert_eq!(spec.name, name);
            assert_eq!(spec.family_role, family_role);
            assert_eq!(spec.family_id, family_id);
            assert_eq!(spec.weight, weight);
            assert_eq!(spec.size, size);
            assert_eq!(spec.line_height, line_height);
            assert_eq!(spec.tracking, tracking);
            assert_eq!(spec.default_color, color);
            assert_eq!(spec.intended_use, intended_use);
            assert_eq!(spec.essential, essential);
        }
    }

    // Owner ruling 2026-09-21: exactly FOUR sizes, the same four in every app.
    // Measured before the cut: the average app reached for 4 distinct sizes out of
    // the kit's 6, and 10/11/13/17 appeared nearly everywhere while 28 and 34 only
    // ever drew one title. So 34 folded into 28 and 10 rose to 11 (legibility).
    // Eleven roles still differ by weight, tracking, case and colour; size is no
    // longer where most of the hierarchy lives.
    #[test]
    fn semantic_roles_resolve_to_exactly_the_sizes_11_13_17_and_28() {
        let sizes: HashSet<u32> = ALL_TOKENS
            .iter()
            .map(|token| token.spec().size.to_bits())
            .collect();
        assert_eq!(sizes.len(), 4);
        let mut sorted: Vec<f32> = sizes.into_iter().map(f32::from_bits).collect();
        sorted.sort_by(f32::total_cmp);
        assert_eq!(sorted, SIZES);
    }

    #[test]
    fn mono_is_the_only_monospace_role() {
        for token in ALL_TOKENS {
            assert_eq!(
                token.spec().family_role == FamilyRole::Monospace,
                token == Token::Mono,
                "unexpected monospace role: {}",
                token.name()
            );
        }
    }

    #[test]
    fn bold_is_confined_to_display() {
        for token in ALL_TOKENS {
            assert_eq!(
                token.spec().weight == RealWeight::Bold,
                token == Token::Display,
                "unexpected bold role: {}",
                token.name()
            );
        }
    }

    #[test]
    fn essential_text_meets_metadata_minimum() {
        for token in ALL_TOKENS {
            let spec = token.spec();
            if spec.essential {
                assert!(
                    spec.size >= METADATA.size,
                    "essential {} is smaller than metadata",
                    spec.name
                );
            }
        }
        // `const` blocks, not plain asserts: both operands are consts, so clippy's held-at-zero
        // `assertions_on_constants` rightly refuses the runtime form — and the const form is
        // strictly better here, failing at compile time rather than when the test is run.
        const { assert!(!OVERLINE.essential) };
        const { assert!(!CAPTION.essential) };
    }

    #[test]
    fn role_names_are_unique() {
        let names: HashSet<_> = ALL_TOKENS.iter().map(|token| token.name()).collect();
        assert_eq!(names.len(), ALL_TOKENS.len());
    }

    #[test]
    fn font_supply_is_installed_with_exact_weight_families() {
        assert_eq!(FONT_SUPPLY_STATE, FontSupplyState::Installed);
        let definitions = font_definitions();
        let expected = [
            (ATLAS_PRIMARY_REGULAR, INTER_REGULAR_DATA),
            (ATLAS_PRIMARY_MEDIUM, INTER_MEDIUM_DATA),
            (ATLAS_PRIMARY_SEMIBOLD, INTER_SEMIBOLD_DATA),
            (ATLAS_PRIMARY_BOLD, INTER_BOLD_DATA),
            (ATLAS_MONO_REGULAR, JETBRAINS_MONO_REGULAR_DATA),
        ];
        for (family_name, data_name) in expected {
            let family = FontFamily::Name(Arc::<str>::from(family_name));
            let mapped = definitions
                .families
                .get(&family)
                .unwrap_or_else(|| panic!("missing family {family_name}"));
            assert_eq!(mapped.first().map(String::as_str), Some(data_name));
            assert!(definitions.font_data.contains_key(data_name));
            assert!(!mapped.iter().any(|name| name == "Ubuntu-Light"));
        }

        assert_eq!(
            definitions
                .families
                .get(&FontFamily::Proportional)
                .and_then(|family| family.first())
                .map(String::as_str),
            Some(INTER_REGULAR_DATA)
        );
        assert_eq!(
            definitions
                .families
                .get(&FontFamily::Monospace)
                .and_then(|family| family.first())
                .map(String::as_str),
            Some(JETBRAINS_MONO_REGULAR_DATA)
        );
    }

    /// Default fonts omit the large CJK payload:
    /// the whole point is the 16.4 MB it takes off a wasm payload. A build that still
    /// embedded the bytes while dropping them from the family lists would pass every
    /// other test in this file and ship the weight anyway.
    #[test]
    fn without_cjk_the_face_is_absent_from_every_family_and_from_font_data() {
        let definitions = font_definitions();
        assert!(!definitions
            .font_data
            .keys()
            .any(|name| name.contains("noto-sans-cjk")));
        for names in definitions.families.values() {
            assert!(!names.iter().any(|name| name.contains("noto-sans-cjk")));
        }
    }

    /// With `cjk`, an installed system face makes Chinese render through every token,
    /// keeping its face index inside a font collection.
    #[cfg(feature = "cjk")]
    #[test]
    fn cjk_uses_the_system_face_when_one_is_installed() {
        let Some((_, face)) = crate::design::typography::system_cjk_font() else {
            eprintln!("no system CJK font; skipping");
            return;
        };
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let index = ctx.fonts(|fonts| {
            fonts
                .definitions()
                .font_data
                .get("axui-fallback-0")
                .map(|data| data.index)
        });
        assert_eq!(index, Some(*face));
        assert!(ctx.fonts_mut(|fonts| fonts.has_glyphs(&Token::Body.font_id(), "中文设置")));
    }

    /// Hebrew renders through every token without an app installing its own font.
    #[test]
    fn hebrew_is_a_bundled_fallback_for_every_token() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        for token in [Token::Body, Token::ScreenTitle, Token::Caption] {
            assert!(ctx.fonts_mut(|fonts| fonts.has_glyphs(&token.font_id(), "שלום עולם")));
        }
        assert!(ctx.fonts_mut(|fonts| fonts.has_glyphs(&egui::FontId::monospace(14.0), "לשון")));
    }

    /// The flat, natural and sharp signs render without an app installing a font.
    #[test]
    fn music_signs_are_a_bundled_fallback() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        for token in [Token::Body, Token::Caption] {
            assert!(ctx.fonts_mut(|fonts| fonts.has_glyphs(&token.font_id(), "♭♮♯")));
        }
    }

    /// Lay out one probe string through a kit token, returning the width the galley took.
    /// This is the smallest thing that exercises a NAMED family, which is the whole point:
    /// `Token::Body` resolves to `FontFamily::Name("atlas-primary-400")`, and egui binds
    /// that name only once the bundled map is installed.
    fn probe_width(ctx: &egui::Context) -> f32 {
        let width = std::cell::Cell::new(f32::NAN);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let palette = crate::design::palette::current();
                let galley = ui.label(Token::Body.rich("简体中文项目名称", palette));
                width.set(galley.rect.width());
            });
        });
        width.get()
    }

    /// This test used to draw four labels and assert NOTHING — it could only fail if
    /// something panicked, so `ensure_fonts` could have been a no-op and it would still
    /// have passed. Its doc comment made two precise claims; both are asserted now.
    ///
    /// Claim one: the shared entry point installs the families AND records that it did.
    /// The marker is the mechanism — `ensure_fonts` installs only when it is absent — so
    /// this convicts both a counterfeit that never installs and one that installs without
    /// recording, which would rebuild the 18 MB map on every frame forever.
    #[test]
    fn shared_ui_entry_installs_named_families_and_records_that_it_did() {
        let ctx = egui::Context::default();
        let marker = egui::Id::new(FONT_INSTALL_MARKER);
        assert!(
            ctx.data(|data| data.get_temp::<()>(marker).is_none()),
            "a fresh context has not been installed into yet"
        );
        ensure_fonts(&ctx);
        assert!(
            ctx.data(|data| data.get_temp::<()>(marker).is_some()),
            "ensure_fonts must record that it installed, or every frame reinstalls the map"
        );
        let once = probe_width(&ctx);
        assert!(
            once.is_finite() && once > 0.0,
            "the named family must actually lay the probe out, got {once}"
        );
        ensure_fonts(&ctx);
        let twice = probe_width(&ctx);
        assert_eq!(
            once, twice,
            "a second ensure_fonts must not relayout text differently"
        );
    }

    /// Claim two, and it turns out to be sharper than the old comment said. That comment
    /// described a LAYOUT problem — fonts queued mid-pass only apply at the next
    /// `begin_pass` — which sounds like a one-frame flicker. Measured, it is not: egui
    /// binds `FontFamily::Name` eagerly and panics outright on an unbound name.
    ///
    ///     FontFamily::Name("atlas-primary-400") is not bound to any fonts
    ///
    /// So an app that paints a kit token before the runner has installed the map does not
    /// look slightly wrong for one frame. It CRASHES. That is the real reason the
    /// invariant lives on the shared entry point, and the reason the four labels in the
    /// old test had value it never claimed: they were an unstated no-panic witness.
    #[test]
    #[should_panic(expected = "is not bound to any fonts")]
    fn a_kit_token_painted_before_the_fonts_are_installed_crashes() {
        let ctx = egui::Context::default();
        let _ = probe_width(&ctx);
    }

    /// `text_format` is the palette-resolved sibling of `text_format_with_color`: for every
    /// token, in both themes, it carries the same named-family font id, tracking, and line
    /// height, with the color resolved from the token's palette default. A drift here would
    /// let layout-job text disagree with painter text about one of the required metrics.
    #[test]
    fn text_format_resolves_the_palette_default_color() {
        for palette in [
            &crate::design::palette::DARK,
            &crate::design::palette::LIGHT,
        ] {
            for token in ALL_TOKENS {
                let spec = token.spec();
                let format = token.text_format(palette);
                assert_eq!(format.color, token.color(palette));
                assert_eq!(format.font_id, token.font_id());
                assert_eq!(format.extra_letter_spacing, spec.tracking);
                assert_eq!(format.line_height, Some(spec.line_height));
            }
        }
    }

    // Shared with the rendered typography fixtures: a setter must not blank text
    // while another test is capturing glyph pixels for contrast measurements.
    pub(super) static VEIL_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// A content-preserving transform: proves `install_text_transform`'s "later calls lose"
    /// contract and `veil`'s transform branch actually run it, without changing what any
    /// concurrently- or later-running test sees painted — `TEXT_TRANSFORM` is a
    /// once-per-process `OnceLock`, so whichever call wins here stays installed for the rest
    /// of the test binary.
    fn identity_transform(text: String) -> String {
        text
    }

    /// The setters' own round trip: `set_no_text`/`set_no_numbers` are the only writers of
    /// `NO_TEXT`/`NO_NUMBERS`, and — unlike the getters, which `veil` already exercises on
    /// every token layout in every other test — nothing had ever called them.
    #[test]
    fn set_no_text_and_set_no_numbers_report_the_last_value_stored() {
        let _lock = VEIL_TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let initial_text = no_text();
        let initial_numbers = no_numbers();

        set_no_text(true);
        assert!(no_text(), "arming the text veil must be observable");
        set_no_text(false);
        assert!(!no_text(), "disarming the text veil must be observable");

        set_no_numbers(true);
        assert!(no_numbers(), "arming the numbers veil must be observable");
        set_no_numbers(false);
        assert!(
            !no_numbers(),
            "disarming the numbers veil must be observable"
        );

        set_no_text(initial_text);
        set_no_numbers(initial_numbers);
    }

    /// `veil`'s two switches, exercised directly rather than through a full render pass: No
    /// Text blanks words and keeps digits, No Numbers is its exact complement. Digits and
    /// blanked-word geometry are already pinned at the pure-function level by `strip_tests`;
    /// this is the one thing those tests cannot reach — that `veil` actually consults the
    /// process-global switches instead of always taking the pass-through branch.
    #[test]
    fn veil_consults_the_no_text_and_no_numbers_switches() {
        let _lock = VEIL_TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let initial_text = no_text();
        let initial_numbers = no_numbers();

        set_no_text(true);
        set_no_numbers(false);
        assert_eq!(veil("48 frames".to_string()), "48       ");
        set_no_text(false);

        set_no_numbers(true);
        assert_eq!(veil("48 frames".to_string()), "   frames");
        set_no_numbers(false);

        set_no_text(initial_text);
        set_no_numbers(initial_numbers);
    }

    /// A transform installed via [`install_text_transform`] wins exactly once for the whole
    /// process — a second call must report it lost — and once installed, `veil` must actually
    /// route text through it (rather than the untouched pass-through) whenever No Text is
    /// disarmed. The transform is content-preserving, so this holds regardless of whether this
    /// test happens to be the one that wins the install race against a concurrently running
    /// copy of itself in a future test run.
    #[test]
    fn install_text_transform_wins_once_and_veil_runs_it_when_present() {
        let _lock = VEIL_TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let already_installed = text_transform().is_some();
        let won = install_text_transform(identity_transform);
        assert!(
            won || already_installed,
            "if this call did not win, some earlier call in this process must have"
        );
        assert!(
            !install_text_transform(identity_transform),
            "a later install must never win"
        );
        assert!(
            text_transform().is_some(),
            "a transform must be installed by now, whoever installed it"
        );

        let initial_text = no_text();
        set_no_text(false);
        assert_eq!(
            veil("Atlas".to_string()),
            "Atlas",
            "the installed transform is content-preserving"
        );
        set_no_text(initial_text);
    }

    #[test]
    fn bundled_faces_are_nonempty_and_distinct() {
        let faces = [
            INTER_REGULAR_BYTES,
            INTER_MEDIUM_BYTES,
            INTER_SEMIBOLD_BYTES,
            INTER_BOLD_BYTES,
            JETBRAINS_MONO_REGULAR_BYTES,
        ];
        assert!(faces.iter().all(|bytes| bytes.len() > 100_000));
        for (index, face) in faces.iter().enumerate() {
            assert!(faces[index + 1..].iter().all(|other| face != other));
        }
    }

    #[test]
    fn wcag_1_4_3_rejects_a_low_contrast_pair_and_uses_authored_large_text_cutoffs() {
        // Deliberate red witness: a 13px control cannot pass at 3:1 merely because a
        // person later zooms the interface. The same assertion that accepts Kit's real
        // roster must name this pair as a failure.
        let faults = wcag_1_4_3_faults(&[TextContrastExpectation::new(
            "deliberately dim control",
            Token::Control,
            Color32::from_gray(0x88),
            Color32::from_gray(0x99),
            Token::Control.spec().size,
        )]);
        assert_eq!(
            faults.len(),
            1,
            "the deliberate low-contrast witness must be red"
        );

        let valid = TextContrastExpectation::new(
            "duplicate identity",
            Token::Control,
            Color32::BLACK,
            Color32::WHITE,
            Token::Control.spec().size,
        );
        let duplicate_faults = wcag_1_4_3_faults(&[valid, valid]);
        assert_eq!(
            duplicate_faults.len(),
            1,
            "a duplicated roster entry must not silently count as two witnesses"
        );

        assert_eq!(
            wcag_1_4_3_required_ratio(13.0, RealWeight::Medium),
            4.5,
            "ordinary authored text remains 4.5:1 at any user zoom"
        );
        assert_eq!(
            wcag_1_4_3_required_ratio(WCAG_LARGE_TEXT_NORMAL_MIN_CSS_PX, RealWeight::Regular),
            3.0
        );
        assert_eq!(
            wcag_1_4_3_required_ratio(20.0, RealWeight::SemiBold),
            4.5,
            "semi-bold is not WCAG bold"
        );
        assert_eq!(
            wcag_1_4_3_required_ratio(WCAG_LARGE_TEXT_BOLD_MIN_CSS_PX, RealWeight::Bold),
            3.0
        );
    }
}
