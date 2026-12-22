use coach_nnue_kernels::Backend;

#[test]
fn fused_perspectives_match_i128_at_overflow_boundaries_and_tails() {
    for n in [
        0, 1, 7, 8, 15, 16, 17, 31, 32, 33, 127, 128, 129, 1023, 1024, 1025, 1536, 4096,
    ] {
        for bound in [127i16, 4096] {
            for round in 0..8 {
                let a: Vec<_> = (0..n + 2)
                    .map(|i| [-32768, -1, 0, 1, 254, 255, 256, 32767][(i + round) % 8])
                    .collect();
                let b: Vec<_> = (0..n + 2)
                    .map(|i| [32767, 256, 255, 254, 1, 0, -1, -32768][(i + round) % 8])
                    .collect();
                for sign in [-1, 1] {
                    let weights = vec![sign * bound; 2 * n];
                    let (us, them) = (&a[1..n + 1], &b[1..n + 1]);
                    let oracle: i128 = us
                        .iter()
                        .chain(them)
                        .zip(&weights)
                        .map(|(&x, &w)| {
                            let y = i128::from(x.clamp(0, 255));
                            y * y * i128::from(w)
                        })
                        .sum();
                    for backend in [Backend::scalar(), Backend::detect()] {
                        assert_eq!(
                            i128::from(backend.dot_pair(us, them, &weights, bound == 127)),
                            oracle
                        );
                        assert_eq!(
                            i128::from(backend.dot_pair(us, them, &weights, false)),
                            oracle
                        );
                    }
                }
                let weights: Vec<_> = (0..2 * n)
                    .map(|i| if i % 3 == 0 { bound } else { -bound })
                    .collect();
                assert_eq!(
                    Backend::detect().dot_pair(&a[1..n + 1], &b[1..n + 1], &weights, bound == 127),
                    Backend::scalar().dot_pair(&a[1..n + 1], &b[1..n + 1], &weights, bound == 127)
                );
            }
        }
    }
    // Every lane at its maximum, beyond a full i32 block in both paths.
    for bound in [127i16, 4096] {
        let a = vec![32767; 4096];
        let w = vec![bound; 8192];
        assert_eq!(
            Backend::detect().dot_pair(&a, &a, &w, bound == 127),
            8192 * 255 * 255 * i64::from(bound)
        );
    }
}

#[test]
fn release_weight_validation_accepts_boundary_values() {
    Backend::assert_weight_bounds(&[-4096, 4096], false);
    Backend::assert_weight_bounds(&[-127, 127], true);
}

#[test]
#[should_panic(expected = "exceeds 4096")]
fn release_weight_validation_rejects_wide_overflow() {
    Backend::assert_weight_bounds(&[4097], false);
}

#[test]
#[should_panic(expected = "exceeds 127")]
fn release_weight_validation_rejects_small_overflow() {
    Backend::assert_weight_bounds(&[-128], true);
}

fn check_update<const S: usize, const A: usize>(
    prev: &[i16],
    subs: [&[i16]; S],
    adds: [&[i16]; A],
) {
    let mut expected = vec![0; prev.len()];
    let mut guarded = vec![12345; prev.len() + 2];
    Backend::scalar().update(&mut expected, prev, subs, adds);
    Backend::detect().update(&mut guarded[1..prev.len() + 1], prev, subs, adds);
    assert_eq!(&guarded[1..prev.len() + 1], expected);
    assert_eq!((guarded[0], guarded[prev.len() + 1]), (12345, 12345));
    let mut inplace = prev.to_vec();
    Backend::detect().inplace(&mut inplace, subs, adds);
    assert_eq!(inplace, expected);
}

#[test]
fn wrapping_features_unaligned_tails_and_all_delta_shapes() {
    let mut state = 0x1234_5678_9abc_def1u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state as i16
    };
    for n in [0, 1, 7, 8, 15, 16, 17, 31, 32, 127, 128, 129, 1536, 4096] {
        let mut make = || (0..n + 2).map(|_| next()).collect::<Vec<_>>();
        let (p, s0, s1, a0, a1) = (make(), make(), make(), make(), make());
        let (p, s0, s1, a0, a1) = (
            &p[1..n + 1],
            &s0[1..n + 1],
            &s1[1..n + 1],
            &a0[1..n + 1],
            &a1[1..n + 1],
        );
        check_update(p, [], []);
        check_update(p, [], [a0]);
        check_update(p, [s0], []);
        check_update(p, [s0], [a0]);
        check_update(p, [s0, s1], [a0]);
        check_update(p, [s0, s1], [a0, a1]);
    }
}

#[test]
fn clipped_output_small_and_wide_match_i128_oracle() {
    for n in [0, 1, 7, 8, 15, 16, 17, 127, 128, 129, 1536, 4096] {
        for bound in [127i16, 4096] {
            for round in 0..8 {
                let acc: Vec<_> = (0..n + 2)
                    .map(|i| [-32768, -1, 0, 1, 254, 255, 256, 32767][(i + round) % 8])
                    .collect();
                let weights: Vec<_> = (0..n + 2)
                    .map(|i| {
                        if round == 0 || (round != 1 && i % 3 == 0) {
                            bound
                        } else {
                            -bound
                        }
                    })
                    .collect();
                let a = &acc[1..n + 1];
                let w = &weights[1..n + 1];
                let expected: i128 = a
                    .iter()
                    .zip(w)
                    .map(|(&x, &wt)| {
                        let y = i128::from(x.clamp(0, 255));
                        y * y * i128::from(wt)
                    })
                    .sum();
                for backend in [Backend::scalar(), Backend::detect()] {
                    assert_eq!(i128::from(backend.dot(a, w, bound == 127)), expected);
                    assert_eq!(i128::from(backend.dot(a, w, false)), expected);
                }
            }
        }
    }
    let a = vec![i16::MAX; 4096];
    let w = vec![127; 4096];
    let expected = 4096i64 * 255 * 255 * 127;
    assert!(expected > i64::from(i32::MAX));
    assert_eq!(Backend::detect().dot(&a, &w, true), expected);
}

#[test]
#[should_panic]
fn refuses_bad_lengths_before_any_vector_load() {
    Backend::detect().update(&mut [0; 15], &[0; 16], [], []);
}

#[test]
fn runtime_selection_and_forced_scalar_are_independent() {
    assert!(!Backend::scalar().is_avx2());
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    assert_eq!(
        Backend::detect().is_avx2(),
        std::is_x86_feature_detected!("avx2")
    );
    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
    assert!(!Backend::detect().is_avx2());
}
