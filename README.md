# Axui

A Rust design system for egui, with shared controls, palettes, icons, typography,
Unicode text editing, and optional application hosting.

Requires Rust 1.89 or later. This source tree is being prepared for the first
public release; the crates are not yet configured for publication.

## Use locally

```toml
[dependencies]
axui = { path = "path/to/axui" }
```

Enable `app` for the desktop and browser application runner:

```toml
axui = { path = "path/to/axui", features = ["app"] }
```

## Features

- `cjk` (default): bundle the CJK fallback font. Disable default features to omit it.
- `app`: application runner, window hosting, and screenshot harness.
- `accesskit`: accessibility integration.
- `shaped-text`: additional Indic shaping support.
- `wgpu`: the application's optional wgpu rendering backend; enables `app`.

## Workspace

- `src/design/`: palettes, icons, typography, geometry, motion, and themes.
- `src/components/`: controls, panels, navigation, data displays, and overlays.
- `src/text/`: Unicode controls, translated interface strings, and numeral formatting.
- `src/app/`: application hosting, lifecycle, preferences, and platform integration.
- `src/testing/`: accessibility inspection, interaction witnesses, and acceptance tools.
- `text-core/`: renderer-independent Unicode text algorithms, editing, and layout.
- `assets/`: bundled fonts and their licenses.
- `external/`: the local `cosmic-text` dependency used by the text core.
- `tests/`: integration tests.

## Development

```sh
cargo test --workspace --locked
cargo test --locked --no-default-features
cargo test --locked --features app
```

## License

Project source is MIT licensed; see [LICENSE](LICENSE). Bundled fonts and
third-party source retain their own licenses. See [NOTICE](NOTICE) and the
license files beside those assets and dependencies.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for development checks and contribution
guidance. The [license scope](NOTICE) and [trademark policy](TRADEMARK.md)
cover source and project branding respectively.

## Development status

Crates.io publication is disabled while the first release is prepared. The
text engine currently uses a vendored `cosmic-text` dependency to preserve the
Unicode line-breaking behavior covered by the text-core tests.

The current test baseline includes a failing shortcuts-guide test and an
intermittent Dome socket-test failure. These remain open; the repository is
not presented as a finished 0.1 release.
