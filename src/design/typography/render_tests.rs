//! Pixel-level acceptance checks for the semantic typography tokens.
//!
//! These tests lay out the real bundled faces through egui, consume egui's
//! generated font atlas, tessellate the resulting shapes, and rasterize those
//! triangles into an RGBA capture. Contrast is measured from the capture's
//! actual background and glyph pixels rather than from palette constants.

use std::collections::HashMap;

use egui::{Color32, Pos2, Rect};

use super::{
    assert_wcag_1_4_3, composite_over_opaque, install_fonts, wcag_1_4_3_required_ratio,
    TextContrastExpectation, Token, ALL_TOKENS,
};

const SCREEN_W: f32 = 640.0;
const SCREEN_H: f32 = 320.0;
const FIXTURE: &str = "Atlas · İı şğ çöü · áéíóú ñ · ✓";

struct ThemeReset;

impl Drop for ThemeReset {
    fn drop(&mut self) {
        crate::design::palette::set_current_theme(0);
    }
}

// Serializes access to the process-global `palette::CURRENT_THEME` atomic across this
// crate's own tests (there is exactly one theme-touching test today, but the lock is
// the same discipline the app binary's `atlas::test_env::ENV_LOCK` uses for its own
// globals — see docs/... "Atlas test isolation"). This crate has no env-var-rewriting
// concern of its own, so it gets a private lock rather than a dependency back on the
// binary crate.
static THEME_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

struct CpuTexture {
    width: usize,
    height: usize,
    pixels: Vec<Color32>,
}

fn apply_texture_delta(
    textures: &mut HashMap<egui::TextureId, CpuTexture>,
    id: egui::TextureId,
    delta: &egui::epaint::ImageDelta,
) {
    let [width, height] = delta.image.size();
    let pixels = match &delta.image {
        egui::ImageData::Color(image) => image.pixels.clone(),
    };
    match delta.pos {
        None => {
            textures.insert(
                id,
                CpuTexture {
                    width,
                    height,
                    pixels,
                },
            );
        }
        Some([offset_x, offset_y]) => {
            let texture = textures
                .get_mut(&id)
                .unwrap_or_else(|| panic!("partial update for missing texture {id:?}"));
            for y in 0..height {
                for x in 0..width {
                    let dst_x = offset_x + x;
                    let dst_y = offset_y + y;
                    if dst_x < texture.width && dst_y < texture.height {
                        texture.pixels[dst_y * texture.width + dst_x] = pixels[y * width + x];
                    }
                }
            }
        }
    }
}

fn edge(a: Pos2, b: Pos2, c: Pos2) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn scale_pos(pos: Pos2, pixels_per_point: f32) -> Pos2 {
    Pos2::new(pos.x * pixels_per_point, pos.y * pixels_per_point)
}

fn scale_rect(rect: Rect, pixels_per_point: f32) -> Rect {
    Rect::from_min_max(
        scale_pos(rect.min, pixels_per_point),
        scale_pos(rect.max, pixels_per_point),
    )
}

/// CPU-rasterize egui's already tessellated primitives. This deliberately
/// follows the same premultiplied-alpha over operation used by the shader.
fn rasterize(
    primitives: &[egui::epaint::ClippedPrimitive],
    textures: &HashMap<egui::TextureId, CpuTexture>,
    pixels_per_point: f32,
    width: usize,
    height: usize,
    background: Color32,
) -> Vec<u8> {
    let mut capture = vec![0_u8; width * height * 4];
    for pixel in capture.chunks_exact_mut(4) {
        pixel.copy_from_slice(&background.to_array());
    }
    for primitive in primitives {
        let egui::epaint::Primitive::Mesh(mesh) = &primitive.primitive else {
            continue;
        };
        let texture = textures.get(&mesh.texture_id);
        let clip = scale_rect(primitive.clip_rect, pixels_per_point);
        for triangle in mesh.indices.chunks_exact(3) {
            let source = [
                &mesh.vertices[triangle[0] as usize],
                &mesh.vertices[triangle[1] as usize],
                &mesh.vertices[triangle[2] as usize],
            ];
            let positions = [
                scale_pos(source[0].pos, pixels_per_point),
                scale_pos(source[1].pos, pixels_per_point),
                scale_pos(source[2].pos, pixels_per_point),
            ];
            let area = edge(positions[0], positions[1], positions[2]);
            if area.abs() < f32::EPSILON {
                continue;
            }
            let colors = source.map(|vertex| vertex.color.to_array());
            let bounds_width = positions
                .iter()
                .map(|pos| pos.x)
                .fold(f32::NEG_INFINITY, f32::max)
                - positions
                    .iter()
                    .map(|pos| pos.x)
                    .fold(f32::INFINITY, f32::min);
            let bounds_height = positions
                .iter()
                .map(|pos| pos.y)
                .fold(f32::NEG_INFINITY, f32::max)
                - positions
                    .iter()
                    .map(|pos| pos.y)
                    .fold(f32::INFINITY, f32::min);
            if colors.iter().all(|color| *color == background.to_array())
                && bounds_width * bounds_height > width as f32 * height as f32 * 0.4
            {
                // CentralPanel's two opaque background triangles are already
                // represented exactly by the prefilled capture. Avoid walking
                // every pixel twice; all glyph meshes still rasterize normally.
                continue;
            }
            let min_x = positions
                .iter()
                .map(|pos| pos.x)
                .fold(f32::INFINITY, f32::min)
                .max(clip.left())
                .floor()
                .max(0.0) as usize;
            let max_x = positions
                .iter()
                .map(|pos| pos.x)
                .fold(f32::NEG_INFINITY, f32::max)
                .min(clip.right())
                .ceil()
                .min(width as f32) as usize;
            let min_y = positions
                .iter()
                .map(|pos| pos.y)
                .fold(f32::INFINITY, f32::min)
                .max(clip.top())
                .floor()
                .max(0.0) as usize;
            let max_y = positions
                .iter()
                .map(|pos| pos.y)
                .fold(f32::NEG_INFINITY, f32::max)
                .min(clip.bottom())
                .ceil()
                .min(height as f32) as usize;

            for y in min_y..max_y {
                for x in min_x..max_x {
                    let point = Pos2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let weights = [
                        edge(positions[1], positions[2], point),
                        edge(positions[2], positions[0], point),
                        edge(positions[0], positions[1], point),
                    ];
                    let inside = if area > 0.0 {
                        weights.iter().all(|weight| *weight >= 0.0)
                    } else {
                        weights.iter().all(|weight| *weight <= 0.0)
                    };
                    if !inside {
                        continue;
                    }
                    let barycentric = [weights[0] / area, weights[1] / area, weights[2] / area];
                    let mut rgba = [0.0_f32; 4];
                    for channel in 0..4 {
                        rgba[channel] = (0..3)
                            .map(|index| barycentric[index] * f32::from(colors[index][channel]))
                            .sum();
                    }
                    if let Some(texture) = texture {
                        let u = (0..3)
                            .map(|index| barycentric[index] * source[index].uv.x)
                            .sum::<f32>()
                            .clamp(0.0, 1.0);
                        let v = (0..3)
                            .map(|index| barycentric[index] * source[index].uv.y)
                            .sum::<f32>()
                            .clamp(0.0, 1.0);
                        let tx = ((u * texture.width as f32) as usize).min(texture.width - 1);
                        let ty = ((v * texture.height as f32) as usize).min(texture.height - 1);
                        let texel = texture.pixels[ty * texture.width + tx].to_array();
                        for channel in 0..4 {
                            rgba[channel] *= f32::from(texel[channel]) / 255.0;
                        }
                    }

                    let offset = (y * width + x) * 4;
                    let inverse_alpha = 1.0 - rgba[3] / 255.0;
                    for channel in 0..4 {
                        capture[offset + channel] =
                            (rgba[channel] + f32::from(capture[offset + channel]) * inverse_alpha)
                                .round()
                                .clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
    }
    capture
}

fn linear_channel(value: u8) -> f32 {
    let value = f32::from(value) / 255.0;
    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(rgb: [u8; 3]) -> f32 {
    0.2126 * linear_channel(rgb[0])
        + 0.7152 * linear_channel(rgb[1])
        + 0.0722 * linear_channel(rgb[2])
}

fn contrast(a: [u8; 3], b: [u8; 3]) -> f32 {
    let (bright, dark) = {
        let a = luminance(a);
        let b = luminance(b);
        (a.max(b), a.min(b))
    };
    (bright + 0.05) / (dark + 0.05)
}

fn crop_bounds(rect: Rect, pixels_per_point: f32, width: usize, height: usize) -> [usize; 4] {
    let rect = scale_rect(rect, pixels_per_point);
    [
        rect.left().floor().max(0.0) as usize,
        rect.top().floor().max(0.0) as usize,
        rect.right().ceil().min(width as f32) as usize,
        rect.bottom().ceil().min(height as f32) as usize,
    ]
}

/// Return the strongest fully rendered glyph-to-background contrast in one
/// label crop. The modal RGB value is the captured panel background; the
/// strongest glyph pixel represents the token's effective foreground after
/// atlas sampling and premultiplied blending.
fn measured_contrast(
    capture: &[u8],
    width: usize,
    height: usize,
    rect: Rect,
    pixels_per_point: f32,
    required: f32,
) -> (f32, usize, usize) {
    let [min_x, min_y, max_x, max_y] = crop_bounds(rect, pixels_per_point, width, height);
    let mut histogram = HashMap::<[u8; 3], usize>::new();
    let mut pixels = Vec::new();
    for y in min_y..max_y {
        for x in min_x..max_x {
            let offset = (y * width + x) * 4;
            let rgb = [capture[offset], capture[offset + 1], capture[offset + 2]];
            *histogram.entry(rgb).or_default() += 1;
            pixels.push(rgb);
        }
    }
    let background = histogram
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(rgb, _)| rgb)
        .expect("label crop must contain pixels");
    let glyph_pixels: Vec<_> = pixels
        .into_iter()
        .filter(|rgb| *rgb != background)
        .collect();
    let ratios: Vec<_> = glyph_pixels
        .iter()
        .map(|rgb| contrast(*rgb, background))
        .collect();
    let ratio = ratios.iter().copied().fold(1.0_f32, f32::max);
    let passing_pixels = ratios.iter().filter(|ratio| **ratio >= required).count();
    (ratio, glyph_pixels.len(), passing_pixels)
}

fn expected_token_pair(
    token: Token,
    palette: &crate::design::palette::Palette,
) -> TextContrastExpectation<'static> {
    TextContrastExpectation::new(
        token.name(),
        token,
        token.color(palette),
        palette.panel,
        token.spec().size,
    )
}

#[test]
fn rendered_typography_tokens_pass_wcag_1_4_3_across_the_theme_and_zoom_matrix() {
    let _lock = THEME_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _veil_lock = super::tests::VEIL_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _theme_reset = ThemeReset;

    for theme in crate::design::theme::Theme::ALL.map(crate::design::theme::Theme::id) {
        crate::design::palette::set_current_theme(theme);
        let palette = crate::design::palette::current();
        for zoom in [1.0_f32, 1.5, 2.0] {
            let context = egui::Context::default();
            install_fonts(&context);
            context.set_zoom_factor(zoom);
            let mut rows = Vec::new();
            let output = context.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        Pos2::ZERO,
                        egui::vec2(SCREEN_W, SCREEN_H),
                    )),
                    ..Default::default()
                },
                |context| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE.fill(palette.panel))
                        .show(context, |ui| {
                            for token in ALL_TOKENS {
                                let response = ui.add(
                                    egui::Label::new(token.rich(FIXTURE, palette))
                                        .wrap_mode(egui::TextWrapMode::Extend),
                                );
                                rows.push((token, response.rect));
                            }
                        });
                },
            );
            let pixels_per_point = output.pixels_per_point;
            let width = (SCREEN_W * pixels_per_point).ceil() as usize;
            let height = (SCREEN_H * pixels_per_point).ceil() as usize;
            let mut textures = HashMap::new();
            for (id, delta) in &output.textures_delta.set {
                apply_texture_delta(&mut textures, *id, delta);
            }
            let primitives = context.tessellate(output.shapes, pixels_per_point);
            let capture = rasterize(
                &primitives,
                &textures,
                pixels_per_point,
                width,
                height,
                palette.panel,
            );
            let expected: Vec<_> = ALL_TOKENS
                .iter()
                .copied()
                .map(|token| expected_token_pair(token, palette))
                .collect();
            assert_wcag_1_4_3(
                &expected,
                &format!("Kit typography tokens · theme {theme} · zoom {zoom:.1}"),
            );
            for ((token, rect), expected) in rows.iter().copied().zip(expected) {
                let required =
                    wcag_1_4_3_required_ratio(expected.authored_css_px, token.spec().weight);
                let (ratio, glyph_pixels, passing_pixels) =
                    measured_contrast(&capture, width, height, rect, pixels_per_point, required);
                eprintln!(
                    "typography contrast: theme={theme} zoom={zoom:.1} token={} ratio={ratio:.2}:1 pixels={glyph_pixels} core={passing_pixels}",
                    token.name()
                );
                assert!(
                    glyph_pixels >= 4,
                    "{} produced no measurable rendered glyph core at {zoom:.1}x in theme {theme}",
                    token.name()
                );
                assert!(
                    ratio >= required,
                    "{} rendered at {ratio:.2}:1, below {required:.1}:1 at {zoom:.1}x in theme {theme}",
                    token.name()
                );
                assert!(
                    passing_pixels >= 4,
                    "{} has only {passing_pixels} rendered glyph-core pixels at or above {required:.1}:1 at {zoom:.1}x in theme {theme}",
                    token.name()
                );
            }
        }
    }
}

#[test]
fn rendered_kit_component_text_states_pass_wcag_1_4_3_across_the_theme_and_zoom_matrix() {
    let _lock = THEME_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _veil_lock = super::tests::VEIL_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _theme_reset = ThemeReset;

    for theme in crate::design::theme::Theme::ALL.map(crate::design::theme::Theme::id) {
        crate::design::palette::set_current_theme(theme);
        let palette = crate::design::palette::current();
        for zoom in [1.0_f32, 1.5, 2.0] {
            let context = egui::Context::default();
            install_fonts(&context);
            context.set_zoom_factor(zoom);
            let mut rows = Vec::new();
            let output = context.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        Pos2::ZERO,
                        egui::vec2(SCREEN_W, SCREEN_H),
                    )),
                    ..Default::default()
                },
                |context| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE.fill(palette.panel))
                        .show(context, |ui| {
                            let primary = crate::components::button_primary(ui, 150.0, "Publish");
                            rows.push((
                                primary.rect,
                                TextContrastExpectation::new(
                                    "primary button · rest",
                                    Token::Control,
                                    palette.fg,
                                    palette.accent_soft,
                                    Token::Control.spec().size,
                                ),
                            ));
                            let secondary =
                                crate::components::button_secondary(ui, 150.0, "Cancel");
                            rows.push((
                                secondary.rect,
                                TextContrastExpectation::new(
                                    "secondary button · rest",
                                    Token::Control,
                                    palette.fg,
                                    palette.well,
                                    Token::Control.spec().size,
                                ),
                            ));
                            let accent_on = crate::components::compact_state_button(
                                ui,
                                "A",
                                crate::components::labels::A11y("Accent active"),
                                crate::components::CompactStateButtonKind::Accent(true),
                            );
                            rows.push((
                                accent_on.rect,
                                TextContrastExpectation::new(
                                    "compact accent · active",
                                    Token::Control,
                                    crate::design::palette::gray_tier(palette, 0xe8),
                                    palette.accent_soft,
                                    Token::Control.spec().size,
                                ),
                            ));
                            let accent_off = crate::components::compact_state_button(
                                ui,
                                "A",
                                crate::components::labels::A11y("Accent inactive"),
                                crate::components::CompactStateButtonKind::Accent(false),
                            );
                            rows.push((
                                accent_off.rect,
                                TextContrastExpectation::new(
                                    "compact accent · inactive",
                                    Token::Control,
                                    palette.fg_dim,
                                    crate::design::palette::overstage_button(),
                                    Token::Control.spec().size,
                                ),
                            ));
                            let complete = crate::components::compact_state_button(
                                ui,
                                "A",
                                crate::components::labels::A11y("Complete"),
                                crate::components::CompactStateButtonKind::Completion(true),
                            );
                            rows.push((
                                complete.rect,
                                TextContrastExpectation::new(
                                    "compact completion · complete",
                                    Token::Control,
                                    palette.ok,
                                    composite_over_opaque(
                                        palette.ok.gamma_multiply(0.04),
                                        palette.panel,
                                    ),
                                    Token::Control.spec().size,
                                ),
                            ));
                            let incomplete = crate::components::compact_state_button(
                                ui,
                                "A",
                                crate::components::labels::A11y("Incomplete"),
                                crate::components::CompactStateButtonKind::Completion(false),
                            );
                            rows.push((
                                incomplete.rect,
                                TextContrastExpectation::new(
                                    "compact completion · incomplete",
                                    Token::Control,
                                    palette.fg_dim,
                                    crate::design::palette::overstage_button(),
                                    Token::Control.spec().size,
                                ),
                            ));
                        });
                },
            );
            let pixels_per_point = output.pixels_per_point;
            let width = (SCREEN_W * pixels_per_point).ceil() as usize;
            let height = (SCREEN_H * pixels_per_point).ceil() as usize;
            let mut textures = HashMap::new();
            for (id, delta) in &output.textures_delta.set {
                apply_texture_delta(&mut textures, *id, delta);
            }
            let primitives = context.tessellate(output.shapes, pixels_per_point);
            let capture = rasterize(
                &primitives,
                &textures,
                pixels_per_point,
                width,
                height,
                palette.panel,
            );
            let expected: Vec<_> = rows.iter().map(|(_, expected)| *expected).collect();
            assert_wcag_1_4_3(
                &expected,
                &format!("Kit controls · theme {theme} · zoom {zoom:.1}"),
            );
            for (rect, expected) in rows {
                let required = wcag_1_4_3_required_ratio(
                    expected.authored_css_px,
                    expected.token.spec().weight,
                );
                let (ratio, glyph_pixels, passing_pixels) =
                    measured_contrast(&capture, width, height, rect, pixels_per_point, required);
                assert!(
                    glyph_pixels >= 4 && passing_pixels >= 4 && ratio >= required,
                    "{} did not render its declared {:.1}:1 contrast at theme {theme} / zoom {zoom:.1}: measured {ratio:.2}:1 with {glyph_pixels} glyph pixels and {passing_pixels} core pixels",
                    expected.name,
                    required,
                );
            }
        }
    }
}
