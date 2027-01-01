This is github.com/dkaraush/tinyasr, Apache License 2.0 (relicensed upstream on 2026-12-29).
Changed for Dictagram: src/file.rs, src/session.rs and Cargo.toml.
Also changed: ln, sin, cos, atan, exp and pow go through the `libm` crate (src/fbank.rs, kernels.rs, model.rs,
tinypar.rs, zapformer.rs, lid/mod.rs), so that every system computes the same bits. The system's own differ in the
last one, which was enough to turn a comma into a period on Linux. `tests/same_math.rs` in the app guards this;
keep it passing after an update from upstream.
