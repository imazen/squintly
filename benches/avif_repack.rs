use squintly::variant_gen::repack_avif_planes_to_rgba;
use zenbench::prelude::*;

fn make_strided_plane(w: u32, h: u32, stride: usize, channels: usize) -> Vec<u8> {
    let mut raw = vec![0u8; stride * (h as usize)];
    for y in 0..(h as usize) {
        for x in 0..(w as usize) {
            for c in 0..channels {
                raw[y * stride + x * channels + c] =
                    ((x.wrapping_mul(17) ^ y.wrapping_mul(31) ^ (c * 53)) & 0xff) as u8;
            }
        }
    }
    raw
}

fn bench_avif_repack(suite: &mut Suite) {
    let is_smoke = cfg!(debug_assertions) || std::env::args().any(|arg| arg == "--test");
    if is_smoke {
        // Asymmetric hybrid/3D-V-Cache CPUs refuse pinned benchmark placement
        // when `cargo test --all-targets` runs the bench binary in `--test`
        // smoke mode. Keep strict placement for real release benchmarks.
        suite.cpu_policy(zenbench::platform::CpuPolicy::Unrestricted);
    }
    let (w, h) = (1920u32, 1080u32);
    for (label, channels, pad) in [
        ("rgb8_1080p", 3usize, 64usize),
        ("luma8_1080p", 1, 64),
        ("rgba8_1080p", 4, 64),
    ] {
        let stride = (w as usize) * channels + pad;
        let raw: &'static [u8] =
            Box::leak(make_strided_plane(w, h, stride, channels).into_boxed_slice());
        let expected_len = (w as usize) * (h as usize) * 4;
        assert_eq!(
            repack_avif_planes_to_rgba(raw, w, h, stride, channels)
                .unwrap()
                .len(),
            expected_len
        );
        suite.group(format!("avif_repack/{label}"), |g| {
            g.throughput(Throughput::Elements((w as u64) * (h as u64)));
            g.throughput_unit("px");
            if cfg!(debug_assertions) || std::env::args().any(|arg| arg == "--test") {
                let c = g.config();
                c.min_rounds(1).max_rounds(1);
                c.warmup_time(std::time::Duration::ZERO);
                c.min_iterations = 1;
                c.max_iterations = 1;
            }
            g.bench("repack", move |b| {
                b.iter(|| {
                    zenbench::black_box(
                        repack_avif_planes_to_rgba(raw, w, h, stride, channels).unwrap(),
                    )
                })
            });
        });
    }
}

zenbench::main!(bench_avif_repack);
