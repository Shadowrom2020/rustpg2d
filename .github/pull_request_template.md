## What and why

<!-- What does this change, and why? Link issues with "Fixes #123". -->

## Branch

- [ ] `feature/<name>` or `bugfix/<name>` into `master`
- [ ] `release/X.Y.Z` into `master` (version bump in Cargo.toml + CHANGELOG section only; merging it publishes the release)

## How it was tested

<!-- Scripted game / editor runs (RUSTPG2D_AUTOPLAY, RUSTPG2D_STUDIO_SCRIPT), screenshots, unit tests. -->

## Checklist

- [ ] `cargo build --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace` pass
- [ ] CHANGELOG.md (*Unreleased*), the manual (Documentation/manual/; every script function in 08-scripting.md) and README.md highlights updated where users see a change
- [ ] Old maps, definitions and save games still load (new enum variants appended, new fields have serde defaults)
- [ ] Example assets that changed are in `crates/editor/assets/starter_library/` too, identical (`cargo test` checks it: `starter_library_has_every_example_asset` in `crates/editor-core/tests/content.rs`), and `cargo run -p rustpg2d-editor-core --example starter_history` ran after the starter library changed
