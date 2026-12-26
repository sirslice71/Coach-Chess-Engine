//! Only called after Backend's runtime AVX2 check and slice-length checks.
#[cfg(target_arch = "x86")]
use std::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

#[target_feature(enable = "avx2")]
pub(super) unsafe fn update<const S: usize, const A: usize>(
    out: &mut [i16],
    prev: &[i16],
    subs: [&[i16]; S],
    adds: [&[i16]; A],
) {
    // SAFETY: caller checked CPU and every length; loadu/storeu require no
    // alignment, and each vector lies entirely within the checked slices.
    unsafe {
        let mut i = 0;
        while i + 16 <= out.len() {
            let mut x = _mm256_loadu_si256(prev.as_ptr().add(i).cast());
            for col in subs {
                x = _mm256_sub_epi16(x, _mm256_loadu_si256(col.as_ptr().add(i).cast()));
            }
            for col in adds {
                x = _mm256_add_epi16(x, _mm256_loadu_si256(col.as_ptr().add(i).cast()));
            }
            _mm256_storeu_si256(out.as_mut_ptr().add(i).cast(), x);
            i += 16;
        }
        for j in i..out.len() {
            let mut x = prev[j];
            for col in subs {
                x = x.wrapping_sub(col[j]);
            }
            for col in adds {
                x = x.wrapping_add(col[j]);
            }
            out[j] = x;
        }
    }
}

#[target_feature(enable = "avx2")]
pub(super) unsafe fn inplace<const S: usize, const A: usize>(
    acc: &mut [i16],
    subs: [&[i16]; S],
    adds: [&[i16]; A],
) {
    // SAFETY: checked lengths and CPU; no overlapping Rust mutable borrows.
    unsafe {
        let mut i = 0;
        while i + 16 <= acc.len() {
            let mut x = _mm256_loadu_si256(acc.as_ptr().add(i).cast());
            for col in subs {
                x = _mm256_sub_epi16(x, _mm256_loadu_si256(col.as_ptr().add(i).cast()));
            }
            for col in adds {
                x = _mm256_add_epi16(x, _mm256_loadu_si256(col.as_ptr().add(i).cast()));
            }
            _mm256_storeu_si256(acc.as_mut_ptr().add(i).cast(), x);
            i += 16;
        }
        for (j, x) in acc.iter_mut().enumerate().skip(i) {
            for col in subs {
                *x = x.wrapping_sub(col[j]);
            }
            for col in adds {
                *x = x.wrapping_add(col[j]);
            }
        }
    }
}

#[target_feature(enable = "avx2")]
unsafe fn sum_i64(x: __m256i) -> i64 {
    let halves = _mm_add_epi64(_mm256_castsi256_si128(x), _mm256_extracti128_si256::<1>(x));
    let sum = _mm_add_epi64(halves, _mm_unpackhi_epi64(halves, halves));
    #[cfg(target_arch = "x86_64")]
    {
        _mm_cvtsi128_si64(sum)
    }
    #[cfg(target_arch = "x86")]
    {
        let lo = _mm_cvtsi128_si32(sum) as u32 as u64;
        let hi = _mm_extract_epi32::<1>(sum) as u32 as u64;
        (lo | (hi << 32)) as i64
    }
}

#[target_feature(enable = "avx2")]
pub(super) unsafe fn dot_pair_small(us: &[i16], them: &[i16], w_us: &[i16], w_them: &[i16]) -> i64 {
    // SAFETY: caller checked CPU/lengths and |w|<=127. y*w fits i16.
    // Per i32 lane, at most 256 terms of 255^2*127 = 2,114,092,800
    // fit signed i32 (1024 hidden lanes from both perspectives per block).
    // Widen each block before accumulating across the whole network.
    unsafe {
        let zero = _mm256_setzero_si256();
        let cap = _mm256_set1_epi16(255);
        let mut total = zero;
        let mut i = 0;
        while i + 16 <= us.len() {
            let end = (i + 1024).min(us.len() / 16 * 16);
            let mut block = zero;
            while i < end {
                let a = _mm256_min_epi16(
                    cap,
                    _mm256_max_epi16(zero, _mm256_loadu_si256(us.as_ptr().add(i).cast())),
                );
                let b = _mm256_min_epi16(
                    cap,
                    _mm256_max_epi16(zero, _mm256_loadu_si256(them.as_ptr().add(i).cast())),
                );
                let aw = _mm256_mullo_epi16(a, _mm256_loadu_si256(w_us.as_ptr().add(i).cast()));
                let bw = _mm256_mullo_epi16(b, _mm256_loadu_si256(w_them.as_ptr().add(i).cast()));
                let pair = _mm256_add_epi32(_mm256_madd_epi16(aw, a), _mm256_madd_epi16(bw, b));
                block = _mm256_add_epi32(block, pair);
                i += 16;
            }
            let lo = _mm256_cvtepi32_epi64(_mm256_castsi256_si128(block));
            let hi = _mm256_cvtepi32_epi64(_mm256_extracti128_si256::<1>(block));
            total = _mm256_add_epi64(total, _mm256_add_epi64(lo, hi));
        }
        sum_i64(total)
            + super::scalar_dot(&us[i..], &w_us[i..])
            + super::scalar_dot(&them[i..], &w_them[i..])
    }
}

#[target_feature(enable = "avx2")]
pub(super) unsafe fn dot_pair_wide(us: &[i16], them: &[i16], w_us: &[i16], w_them: &[i16]) -> i64 {
    // SAFETY: checked lengths/CPU and |w|<=4096. Each i32 lane receives
    // eight terms at most: 8*255^2*4096=2,130,739,200 (32 hidden lanes
    // from both perspectives), then widens to i64. No activation buffers.
    unsafe {
        let zero = _mm256_setzero_si256();
        let cap = _mm256_set1_epi32(255);
        let mut total = zero;
        let mut i = 0;
        while i + 8 <= us.len() {
            let end = (i + 32).min(us.len() / 8 * 8);
            let mut block = zero;
            while i < end {
                let a = _mm256_min_epi32(
                    cap,
                    _mm256_max_epi32(
                        zero,
                        _mm256_cvtepi16_epi32(_mm_loadu_si128(us.as_ptr().add(i).cast())),
                    ),
                );
                let b = _mm256_min_epi32(
                    cap,
                    _mm256_max_epi32(
                        zero,
                        _mm256_cvtepi16_epi32(_mm_loadu_si128(them.as_ptr().add(i).cast())),
                    ),
                );
                let aw = _mm256_cvtepi16_epi32(_mm_loadu_si128(w_us.as_ptr().add(i).cast()));
                let bw = _mm256_cvtepi16_epi32(_mm_loadu_si128(w_them.as_ptr().add(i).cast()));
                let pair = _mm256_add_epi32(
                    _mm256_mullo_epi32(_mm256_mullo_epi32(a, aw), a),
                    _mm256_mullo_epi32(_mm256_mullo_epi32(b, bw), b),
                );
                block = _mm256_add_epi32(block, pair);
                i += 8;
            }
            let lo = _mm256_cvtepi32_epi64(_mm256_castsi256_si128(block));
            let hi = _mm256_cvtepi32_epi64(_mm256_extracti128_si256::<1>(block));
            total = _mm256_add_epi64(total, _mm256_add_epi64(lo, hi));
        }
        sum_i64(total)
            + super::scalar_dot(&us[i..], &w_us[i..])
            + super::scalar_dot(&them[i..], &w_them[i..])
    }
}

#[target_feature(enable = "avx2")]
pub(super) unsafe fn dot_small(acc: &[i16], weights: &[i16]) -> i64 {
    // SAFETY: equal lengths and detected CPU. Small weights satisfy |w|<=127,
    // so y*w fits i16 and every 128-term block fits i32. Widen before adding
    // blocks so even MAX_HIDDEN cannot overflow an i32 accumulator.
    unsafe {
        let zero = _mm256_setzero_si256();
        let cap = _mm256_set1_epi16(255);
        let mut total = zero;
        let mut i = 0;
        while i + 16 <= acc.len() {
            let end = (i + 128).min(acc.len() / 16 * 16);
            let mut block = zero;
            while i < end {
                let y = _mm256_min_epi16(
                    cap,
                    _mm256_max_epi16(zero, _mm256_loadu_si256(acc.as_ptr().add(i).cast())),
                );
                let w = _mm256_loadu_si256(weights.as_ptr().add(i).cast());
                let yw = _mm256_mullo_epi16(y, w);
                block = _mm256_add_epi32(block, _mm256_madd_epi16(yw, y));
                i += 16;
            }
            let lo = _mm256_cvtepi32_epi64(_mm256_castsi256_si128(block));
            let hi = _mm256_cvtepi32_epi64(_mm256_extracti128_si256::<1>(block));
            total = _mm256_add_epi64(total, _mm256_add_epi64(lo, hi));
        }
        sum_i64(total) + super::scalar_dot(&acc[i..], &weights[i..])
    }
}

#[target_feature(enable = "avx2")]
pub(super) unsafe fn dot_wide(acc: &[i16], weights: &[i16]) -> i64 {
    // SAFETY: checked lengths/CPU. |y*y*w| <= 255^2*4096 < 2^31;
    // each product is widened to i64 before accumulation across the width.
    unsafe {
        let zero = _mm256_setzero_si256();
        let cap = _mm256_set1_epi32(255);
        let mut total = zero;
        let mut i = 0;
        while i + 8 <= acc.len() {
            let a = _mm256_cvtepi16_epi32(_mm_loadu_si128(acc.as_ptr().add(i).cast()));
            let w = _mm256_cvtepi16_epi32(_mm_loadu_si128(weights.as_ptr().add(i).cast()));
            let y = _mm256_min_epi32(cap, _mm256_max_epi32(zero, a));
            let prod = _mm256_mullo_epi32(_mm256_mullo_epi32(y, w), y);
            let lo = _mm256_cvtepi32_epi64(_mm256_castsi256_si128(prod));
            let hi = _mm256_cvtepi32_epi64(_mm256_extracti128_si256::<1>(prod));
            total = _mm256_add_epi64(total, _mm256_add_epi64(lo, hi));
            i += 8;
        }
        sum_i64(total) + super::scalar_dot(&acc[i..], &weights[i..])
    }
}
