//! Exact integer NNUE kernels. Unsafe architecture code is isolated here;
//! Coach's main crate retains `forbid(unsafe_code)`.
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
mod avx2;

/// The AVX2 flag is private: safe callers cannot bypass CPU detection.
#[derive(Clone, Copy, Debug)]
pub struct Backend {
    avx2: bool,
}

impl Backend {
    /// Validate once when loading a net, not during every forward pass.
    /// Keep this bound shared with the release-safe kernel preconditions.
    pub fn assert_weight_bounds(weights: &[i16], small: bool) {
        assert!(
            weights.iter().all(|&w| i32::from(w).abs() <= 4096),
            "NNUE dot output weight exceeds 4096"
        );
        assert!(
            !small || weights.iter().all(|&w| (-127..=127).contains(&w)),
            "NNUE small dot output weight exceeds 127"
        );
    }

    pub const fn scalar() -> Self {
        Self { avx2: false }
    }

    pub fn detect() -> Self {
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        {
            Self {
                avx2: std::is_x86_feature_detected!("avx2"),
            }
        }
        #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
        Self::scalar()
    }

    pub fn name(self) -> &'static str {
        if self.avx2 {
            "avx2"
        } else {
            "scalar"
        }
    }

    pub const fn is_avx2(self) -> bool {
        self.avx2
    }

    /// Wrapping i16 feature arithmetic, exactly as the scalar engine.
    #[inline]
    pub fn update<const S: usize, const A: usize>(
        self,
        out: &mut [i16],
        prev: &[i16],
        subs: [&[i16]; S],
        adds: [&[i16]; A],
    ) {
        assert_eq!(out.len(), prev.len());
        for col in subs.iter().chain(adds.iter()) {
            assert_eq!(col.len(), out.len());
        }
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        if self.avx2 {
            // SAFETY: only detect() enables this flag. Every slice covers the
            // checked common length; the kernel handles the unaligned tail.
            unsafe { avx2::update(out, prev, subs, adds) };
            return;
        }
        for (i, value) in out.iter_mut().enumerate() {
            let mut x = prev[i];
            for col in subs {
                x = x.wrapping_sub(col[i]);
            }
            for col in adds {
                x = x.wrapping_add(col[i]);
            }
            *value = x;
        }
    }

    #[inline]
    pub fn inplace<const S: usize, const A: usize>(
        self,
        acc: &mut [i16],
        subs: [&[i16]; S],
        adds: [&[i16]; A],
    ) {
        for col in subs.iter().chain(adds.iter()) {
            assert_eq!(col.len(), acc.len());
        }
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        if self.avx2 {
            // SAFETY: runtime detection and checked lengths as above; Rust's
            // exclusive acc borrow prevents aliasing with feature columns.
            unsafe { avx2::inplace(acc, subs, adds) };
            return;
        }
        for (i, value) in acc.iter_mut().enumerate() {
            for col in subs {
                *value = value.wrapping_sub(col[i]);
            }
            for col in adds {
                *value = value.wrapping_add(col[i]);
            }
        }
    }

    /// Exact sum(clamp(acc, 0, 255)^2 * weight), with i64 accumulation.
    /// The wide path supports all net weights accepted by Coach (+/-4096).
    pub fn dot(self, acc: &[i16], weights: &[i16], small: bool) -> i64 {
        assert_eq!(acc.len(), weights.len());
        // Validate once at net load in Coach. These debug assertions also
        // protect standalone callers/tests from violating the arithmetic bound.
        debug_assert!(weights.iter().all(|&w| i32::from(w).abs() <= 4096));
        debug_assert!(!small || weights.iter().all(|&w| (-127..=127).contains(&w)));
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        if self.avx2 {
            // SAFETY: runtime AVX2 check; equal slice lengths. Small-weight
            // use is a documented precondition, established at net load.
            return unsafe {
                if small {
                    avx2::dot_small(acc, weights)
                } else {
                    avx2::dot_wide(acc, weights)
                }
            };
        }
        scalar_dot(acc, weights)
    }

    /// Two perspectives with output weights [us, them], no activation buffer.
    /// The same once-at-net-load weight bounds as dot() apply.
    pub fn dot_pair(self, us: &[i16], them: &[i16], weights: &[i16], small: bool) -> i64 {
        assert_eq!(us.len(), them.len());
        assert_eq!(weights.len(), 2 * us.len());
        debug_assert!(weights.iter().all(|&w| i32::from(w).abs() <= 4096));
        debug_assert!(!small || weights.iter().all(|&w| (-127..=127).contains(&w)));
        let (w_us, w_them) = weights.split_at(us.len());
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        if self.avx2 {
            // SAFETY: runtime detection, equal checked lengths and validated
            // weight bounds; kernels handle unaligned vectors and scalar tails.
            return unsafe {
                if small {
                    avx2::dot_pair_small(us, them, w_us, w_them)
                } else {
                    avx2::dot_pair_wide(us, them, w_us, w_them)
                }
            };
        }
        scalar_dot(us, w_us) + scalar_dot(them, w_them)
    }
}

fn scalar_dot(acc: &[i16], weights: &[i16]) -> i64 {
    acc.iter()
        .zip(weights)
        .map(|(&x, &w)| {
            let y = i64::from(x.clamp(0, 255));
            y * y * i64::from(w)
        })
        .sum()
}
