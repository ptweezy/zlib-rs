// Times zlib-rs's `crc32_braid::<5>` against the fold (`crc32_fold`) on the same buffer.
// With the argument `q`, skips the correctness check and prints only `size braid fold` rows.
#![allow(dead_code)]
mod braid;
mod chorba;
use std::hint::black_box;
use std::time::Instant;

fn rng_fill(buf: &mut [u8], seed: u64) {
    let mut s = seed | 1;
    for b in buf.iter_mut() {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        *b = (s >> 24) as u8;
    }
}

fn bytewise(crc: u32, buf: &[u8]) -> u32 {
    let mut c = !crc;
    for &b in buf {
        c ^= b as u32;
        for _ in 0..8 {
            c = (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg());
        }
    }
    !c
}

#[inline(never)]
fn braid(crc: u32, buf: &[u8]) -> u32 {
    braid::crc32_braid::<5>(crc, buf)
}
#[inline(never)]
fn fold(crc: u32, buf: &[u8]) -> u32 {
    chorba::crc32_fold(crc, buf)
}

fn time(f: fn(u32, &[u8]) -> u32, data: &[u8]) -> f64 {
    let mut iters = 1u64;
    loop {
        let t = Instant::now();
        for _ in 0..iters {
            black_box(f(black_box(0), black_box(data)));
        }
        if t.elapsed().as_micros() > 3000 {
            break;
        }
        iters *= 2;
    }
    let mut best = f64::MAX;
    for _ in 0..31 {
        let t = Instant::now();
        for _ in 0..iters {
            black_box(f(black_box(0), black_box(data)));
        }
        best = best.min(t.elapsed().as_nanos() as f64 / iters as f64);
    }
    best
}

fn main() {
    if std::env::args().nth(1).as_deref() != Some("q") {
        let mut data = vec![0u8; 300_000];
        rng_fill(&mut data, 0x1234_5678_9abc);
        let mut n = 0;
        for len in (0..3000).chain([65535, 65536, 65537, 262144, 299_990]) {
            for (off, init) in [(0usize, 0u32), (1, 0xdead_beef), (3, !0), (7, 0x1234_5678)] {
                if off + len > data.len() {
                    continue;
                }
                let s = &data[off..off + len];
                let want = bytewise(init, s);
                assert_eq!(chorba::crc32_chorba(init, s), want, "len={len} off={off}");
                if len >= 320 {
                    assert_eq!(fold(init, s), want, "fold len={len} off={off}");
                }
                n += 1;
            }
        }
        println!("{n} cases match the bytewise CRC");
        return;
    }
    let sizes = [384usize, 512, 576, 640, 704, 768, 896, 1024, 1152, 1280, 1408, 1536, 2048, 4096, 16384, 65536, 1 << 20];
    for &size in &sizes {
        let mut buf = vec![0u8; size + 64];
        rng_fill(&mut buf, 0xc0ffee ^ size as u64);
        let d = &buf[1..1 + size];
        println!("{} {:.1} {:.1}", size, time(braid, d), time(fold, d));
    }
}
