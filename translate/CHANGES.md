# Vendored tinytranslate

Source: https://github.com/dkaraush/tinytranslate, commit `7a5531ca12c0712394664dd7dc9f94d888c9a6c5`
(crate 0.2.0, pack format TTPACK03). Code and models are Apache-2.0, see `LICENSE`.

## Changes

- `Cargo.toml`: only the `rlib` crate type, and no release profile (the app's own applies).
- `src/kernels.rs`, `src/model.rs`: ln, sin, cos, exp and pow go through the `libm` crate, and the x86 sigmoid and
  softmax use the `fast_exp` that ARM already used, so that every system translates alike. `tests/same_math.rs` in the
  app guards this.

The model packs are not stored here. Dictagram downloads them from the same commit and checks
each against its git object id (`src/translate_packs.rs`).

To update: copy `src/` from the new commit, regenerate `src/translate_packs.rs`, run
`cargo test` and read the Persian and English results before releasing.
