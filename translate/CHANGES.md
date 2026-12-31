# Vendored tinytranslate

Source: https://github.com/dkaraush/tinytranslate, commit `7a5531ca12c0712394664dd7dc9f94d888c9a6c5`
(crate 0.2.0, pack format TTPACK03). Code and models are Apache-2.0, see `LICENSE`.

## Changes

- `Cargo.toml`: only the `rlib` crate type, and no release profile (the app's own applies).
- `src/`: unchanged.

The model packs are not stored here. Dictagram downloads them from the same commit and checks
each against its git object id (`src/translate_packs.rs`).

To update: copy `src/` from the new commit, regenerate `src/translate_packs.rs`, run
`cargo test` and read the Persian and English results before releasing.
