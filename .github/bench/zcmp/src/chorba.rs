//! CRC-32 of long inputs by folding them with XORs, for targets without CRC instructions.

use crate::braid::crc32_braid;

// A CRC is the message's remainder modulo the CRC polynomial, over GF(2), so adding a multiple of
// that polynomial to the message doesn't change it. `x^300 + x^155 + x^117 + x^89 + 1` is such a
// multiple, and so is its eighth power, `x^2400 + x^1240 + x^936 + x^712 + 1`: squaring over GF(2)
// only doubles the exponents. Added with its top term on a byte, that one clears the byte and XORs
// it into the bytes 145, 183, 211 and 300 places after it. Doing so to every byte in turn leaves
//
//     t[i] = message[i] ^ t[i - 145] ^ t[i - 183] ^ t[i - 211] ^ t[i - 300]
//
// in place of byte `i`, and only the last 300 of those are left for the tables. No value depends
// on one less than 145 bytes back, so whole words are done at a time. The idea is from Sam
// Russell, "Chorba: A novel CRC32 implementation" (<https://arxiv.org/abs/2412.16398>), which
// zlib-ng also uses, with a larger buffer.

/// How far ahead, in bytes, a folded byte goes.
const TAPS: [usize; 4] = [145, 183, 211, 300];
/// The length of the ring that holds the last values of `t`: the furthest tap, in whole steps.
const LAP: usize = 320;
/// The shortest input that's folded. Below it the braid, which still finishes `LAP` bytes, wins
/// where the fold isn't vectorized, as in wasm32 without `simd128`.
const FOLD_MIN: usize = 640;

pub fn crc32_chorba(start: u32, buf: &[u8]) -> u32 {
    if buf.len() < FOLD_MIN {
        return crc32_braid::<5>(start, buf);
    }
    crc32_fold(start, buf)
}

/// Folds `msg` into the ring `t` from position `at` on, 32 bytes a step.
///
/// With `mirror`, each value is stored twice, `LAP` bytes apart. The value a tap reads is then at
/// `LAP + at - tap`, in the first copy if it's from the previous lap and in the second if it's
/// from this one, and the loop needs no other case. The four words of a step don't depend on
/// each other, so the compiler makes vectors of them where it can.
#[inline(never)]
fn fold(t: &mut [u8; 2 * LAP], msg: &[u8], mut at: usize, mirror: bool) {
    let word = |bytes: &[u8], i: usize| u64::from_ne_bytes(bytes[i..i + 8].try_into().unwrap());
    for step in msg.chunks_exact(32) {
        if at > LAP - 32 {
            at = 0;
        }
        let t = &mut t[at..][..LAP + 32];
        for i in [0, 8, 16, 24] {
            let mut x = word(step, i);
            for tap in TAPS {
                x ^= word(t, LAP + i - tap);
            }
            // The second copy first: in that order the loop is about 10% faster on Apple's cores.
            if mirror {
                t[LAP + i..LAP + i + 8].copy_from_slice(&x.to_ne_bytes());
            }
            t[i..i + 8].copy_from_slice(&x.to_ne_bytes());
        }
        at += 32;
    }
}

/// The ring, aligned so that no store to it is split between two cache lines or pages. Where the
/// stack puts it across two pages, the fold is otherwise up to 30% slower.
#[repr(align(64))]
struct Ring([u8; 2 * LAP]);

/// Folds the whole 32-byte steps of `buf`, all but the last `LAP` bytes of them, into those, and
/// finishes with the braid. Out of line, so that shorter inputs don't pay for the ring on the
/// stack.
///
/// `buf` has to be at least `LAP` bytes long: the ring ends up holding its last `LAP` bytes, and
/// with fewer, its zeros would come after them rather than before.
#[inline(never)]
pub fn crc32_fold(start: u32, buf: &[u8]) -> u32 {
    const _: () = assert!(FOLD_MIN >= LAP);
    let (buf, tail) = buf.split_at(buf.len() & !31);
    let (folded, rest) = buf.split_at(buf.len() - LAP);
    // Start partway around the ring, so that the fold ends where the ring does. The state belongs
    // in the first four bytes of the message; put where their furthest tap reads, it's XORed
    // into them on the first step.
    let t = &mut Ring([0; 2 * LAP]).0;
    let at = (LAP - folded.len() % LAP) % LAP;
    t[LAP + at - TAPS[3]..][..4].copy_from_slice(&(!start).to_le_bytes());
    fold(t, folded, at, true);
    // What the last lap carries into `rest` is one more lap, in which nothing is folded further:
    // the taps that would read this lap's values have to read zeros. They read the second copy,
    // so clear it and don't write it.
    t[LAP..].fill(0);
    fold(t, rest, 0, false);
    // The ring is now a message with the same CRC, from a zero state, as `buf` has from `start`.
    let crc = crc32_braid::<5>(!0, &t[..LAP]);
    crc32_braid::<5>(crc, tail)
}

