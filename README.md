# Axui

A Rust design system for desktop apps, with shared controls, palettes, icons, typography,
Unicode text editing, and optional application hosting.

Requires Rust 1.89 or later. Axui is distributed as one crate.

## Use

```toml
[dependencies]
axui = "0.1"
```

Enable `app` for the desktop and browser application runner:

```toml
axui = { version = "0.2", features = ["app"] }
```

## Features

- `egui` (on by default): the desktop drawn by egui, and the components for apps written
  to egui itself.
- `own-backend`: Axui's own window, text and drawing. An app written to `app::hosted` runs
  on either. With `default-features = false` and this, egui and eframe are not built at all.
  With both, this one is used, and `AXUI_BACKEND=egui` goes back to egui when the app starts.
- `app`: application runner, window hosting, and screenshot harness.
- `cjk`: Simplified Chinese fallback from the system fonts (Noto Sans CJK, Source Han
  Sans, PingFang or Microsoft YaHei) for interfaces offering that language.
- `accesskit`: accessibility integration.
- `shaped-text`: additional Indic shaping support.
- `wgpu`: the application's optional wgpu rendering backend; enables `app`.

## Source

- `src/design/`: palettes, icons, typography, geometry, motion, and themes.
- `src/components/`: controls, panels, navigation, data displays, and overlays.
- `src/text/`: Unicode controls, translated interface strings, and numeral formatting.
- `src/app/`: application hosting, lifecycle, preferences, and platform integration.
- `src/testing/`: accessibility inspection, interaction witnesses, and acceptance tools.
- `assets/`: bundled fonts and their licenses.
- `external/`: the private, adapted cosmic-text backend and its licenses.
- `tests/`: integration tests.

## Development

```sh
cargo test --workspace --locked
cargo test --locked --all-features
cargo test --locked --no-default-features --features app,own-backend,accesskit,storage
```

## License

Project source is MIT licensed; see [LICENSE](LICENSE). Bundled fonts and
third-party source retain their own licenses. See [NOTICE](NOTICE) and the
license files beside those assets and dependencies.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for development checks and contribution
guidance. The [license scope](NOTICE) and [trademark policy](TRADEMARK.md)
cover source and project branding respectively.

## Fonts

Small interface fonts are bundled. Applications provide CJK and color emoji
fonts when needed, using the same bytes for egui and Unicode text controls:

```no_run
let ctx = egui::Context::default();
axui::design::typography::install_fonts_with_fallbacks(
    &ctx,
    [std::fs::read("CJK.otf")?, std::fs::read("Emoji.ttf")?],
);
# Ok::<(), std::io::Error>(())
```

Call before the first frame. Reinstalling fonts invalidates cached Unicode
layouts. Large font fixtures in this repository are excluded from the crate.
