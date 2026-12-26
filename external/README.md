# Internal text backend

`cosmic-text/src/` derives from cosmic-text 0.14.2 (MIT OR Apache-2.0).
Original archive hashes are in `cosmic-text-upstream.json`.

Axui compiles it as a private module, not a separate Cargo package. Adaptations:
- Normalize formatting with rustfmt.
- Redirect crate-root paths to `crate::text::backend`.
- Fix configuration to the original `std` and `swash` features.
- Use `uax14-linebreak` 0.1.0 for Unicode 17 line breaks throughout.
- Omit file mmap promotion: Axui supplies owned in-memory fonts.
- Disable upstream unit-test modules and render public-crate examples as text.
  Axui's integration tests exercise Unicode conformance and layout instead.
- Keep shaped words (`shape_run_cache`), told apart by direction too, and let go
  of those out of use.
- Remove unused upstream assets, scripts, manifests and integration fixtures.

Preserve upstream license files and source headers. Upstream hashes describe
original inputs, not the adapted files. The line-break change is covered by
`tests/unicode_layout.rs::wraps_use_the_platform_breaker`.
