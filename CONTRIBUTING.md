# Contributing to Axui

Contributions should address a concrete consumer need, preserve existing
behavior unless the change is intentional, and include evidence appropriate
to the change. Discuss substantial API or architecture changes in an issue
before implementing them. Small fixes can go directly to a pull request.

## Development

Use Rust 1.89 or later. From the repository root:

```sh
cargo fmt --all --check
cargo test --workspace --locked
cargo test --locked --no-default-features
cargo test --locked --features shaped-text
cargo check --locked --features app
```

Run checks relevant to the changed feature and platform. Report exact commands,
failures, ignored tests, and any platform behavior you could not verify.
Compilation alone does not verify window behavior or accessibility.

Keep reusable UI behavior in the library and application-specific policy in
its consumer. Preserve original Unicode strings, grapheme-safe editing, and
consistency between measurement, hit testing, and painting. Changes to text
behavior need the `tests/unicode_*` conformance and layout tests.

## Source organization

Keep design tokens in `src/design/`, reusable UI in `src/components/`, text
adapters in `src/text/`, application services in `src/app/`, and inspection
and test harnesses in `src/testing/`. `src/prelude.rs` collects the common
public vocabulary. Keep private unit tests beside the module they exercise;
put tests using only public APIs in the top-level `tests/` directory.

## Pull requests

Explain the problem, resulting behavior, validation, and remaining limits.
Preserve third-party attribution. Keep credentials, private data, generated
build output, and unrelated changes out of contributions.

Agent-assisted contributions are welcome. The contributor remains accountable
for the result. Describe material agent assistance, human review, and actual
verification; do not submit private prompts or transcripts.

## Licensing

Submit only material you have the right to contribute. Contributions are
accepted under the project's [MIT license](LICENSE). Third-party materials
retain their own terms; see [NOTICE](NOTICE). Project branding is covered by
the separate [trademark policy](TRADEMARK.md).
