// The harness's two functions, exported for bench.mjs.
#![allow(dead_code)]
#[path = "../../zcmp/src/braid.rs"]
mod braid;
#[path = "../../zcmp/src/chorba.rs"]
mod chorba;
use std::hint::black_box;
use std::sync::OnceLock;

static DATA: OnceLock<Vec<u8>> = OnceLock::new();

fn data() -> &'static [u8] {
    DATA.get_or_init(|| {
        let mut v = vec![0u8; (1 << 20) + 64];
        let mut s = 0x1234_5678_9abcu64 | 1;
        for b in v.iter_mut() {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            *b = (s >> 24) as u8;
        }
        v
    })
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

#[no_mangle]
pub extern "C" fn mismatches() -> u32 {
    let d = data();
    let mut bad = 0;
    for len in (0..3000usize).chain([65535, 65536, 65537, 262144]) {
        for (off, init) in [(0usize, 0u32), (1, 0xdead_beef), (3, !0), (7, 0x1234_5678)] {
            let s = &d[off..off + len];
            let want = bytewise(init, s);
            bad += (chorba::crc32_chorba(init, s) != want) as u32;
            if len >= 320 {
                bad += (chorba::crc32_fold(init, s) != want) as u32;
            }
        }
    }
    bad
}

fn run(f: fn(u32, &[u8]) -> u32, len: usize, iters: u32) -> u32 {
    let d = &data()[1..1 + len];
    let mut x = 0;
    for _ in 0..iters {
        x ^= f(black_box(0), black_box(d));
    }
    x
}

#[no_mangle]
pub extern "C" fn run_braid(len: usize, iters: u32) -> u32 {
    run(braid::crc32_braid::<5>, len, iters)
}
#[no_mangle]
pub extern "C" fn run_fold(len: usize, iters: u32) -> u32 {
    run(chorba::crc32_fold, len, iters)
}
