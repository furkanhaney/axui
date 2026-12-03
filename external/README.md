# Text shaping dependency

`cosmic-text/` contains the published 0.14.2 crate under MIT OR Apache-2.0.
Its `Cargo.toml` substitutes `uax14-linebreak = 0.1.0` for the upstream
line-break dependency under the existing alias. Its `.gitattributes` disables
upstream LFS filters so Git consumers receive the actual asset bytes.

Source archive information and original hashes are recorded in
`cosmic-text-upstream.json`. The substitution keeps layout and `axui-text`
on the same line-breaking rules. Replacing it with upstream 0.14.2 fails
`wraps_use_the_platform_breaker` in `text-core/tests/layout.rs`.

Resolve this path dependency before publishing to crates.io. Preserve the
upstream license files and notices.
