# Bundled fonts

`manifest.json` records upstream sources, payload hashes, and licenses for the
bundled font families. `noto-unicode/manifest.json` records additional Arabic,
Hebrew, and emoji assets. Preserve the license and copyright files alongside
the fonts when redistributing them.

Inter is the primary interface face; JetBrains Mono is the monospace face.
The `cjk` feature adds the CJK fallback. Indic, Arabic, Hebrew, and emoji
fallback faces support the shared Unicode controls.

The build script copies the required faces into Cargo's output directory.
`ATLAS_FONT_DIR` can override the bundled font directory. Font coverage and
text behavior are exercised by the text-core and UI text tests.
