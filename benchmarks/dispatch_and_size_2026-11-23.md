# Binary Size, Optional Feature Gating, and Single-Pass AVIF Repacking — 2026-11-23

Measured on homogeneous AMD Ryzen 5 5600G (`r5600g`, Linux, pinned CPU `4`, `nice -n 19`, `flock`).

## Changes Applied
- Gated `fast-ssim2` behind opt-in Cargo feature `score = ["dep:fast-ssim2"]` and `[[bin]] name = "squintly-score" required-features = ["score"]` in [Cargo.toml](../Cargo.toml), enabling `lto = true` in `[profile.release]` so the default `squintly` binary drops `rav1d-safe`, `yuvxyb`, and `v_frame` scoring codegen unless `--features score` is enabled.
- Replaced per-row temporary allocations and multi-pass copying in [src/variant_gen.rs](../src/variant_gen.rs) with single-pass `repack_avif_planes_to_rgba` using `chunks_exact(3)` (MSRV `1.85` compliant), adding bounds checks and strided-row unit tests (`channels = 1, 3, 4`).
- Added [benches/avif_repack.rs](../benches/avif_repack.rs) (`zenbench`) exercising single-pass strided repacking at 1080p across `rgb8`, `luma8`, and `rgba8` layouts.

## Before vs After (`r5600g`)

| Metric | BEFORE | AFTER | Delta |
| --- | ---: | ---: | ---: |
| `target/release/squintly` binary | 19,399,288 B | 18,642,136 B | -757,152 B (-3.90%) |
| `.text` section (`size`) | 18,777,575 B | 18,090,422 B | -687,153 B (-3.66%) |
| `target/release/squintly-score --features score` | — | 9,243,184 B | compiles & links cleanly |
| `avif_repack` / `rgb8_1080p` | 5.7 ±0.4 ms (364 Mpx/s) | 2.1 ±0.2 ms (986 Mpx/s) | **2.71x faster** (-63.2%) |
| `avif_repack` / `luma8_1080p` | 9.1 ±0.1 ms (229 Mpx/s) | 1.9 ±0.2 ms (1.08 Gpx/s) | **4.79x faster** (-79.1%) |
| `avif_repack` / `rgba8_1080p` | 797.8 ±46.8 µs (2.60 Gpx/s) | 803.1 ±33.3 µs (2.58 Gpx/s) | -0.7% (flat) |

## Verification
- `cargo fmt --check -p squintly`: pass
- `cargo clippy --all-targets --features score -- -D warnings` & `cargo clippy --all-targets -- -D warnings`: pass (0 warnings)
- `cargo test --release --lib --bins --tests --features score`: pass (including `repack_avif_planes_to_rgba_strided_and_bounds`)
- `cargo test --release --lib --bins --tests` (default features, without `score`): pass
- Remote `r5600g` scratch cleaned after capture.
