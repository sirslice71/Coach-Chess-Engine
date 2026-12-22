use super::tests::{random_net_bytes, FENS};
use super::*;
use crate::coach2_search::Pos;
use coach_nnue_kernels::Backend;

#[test]
fn wide_scalar_dot_includes_every_tail_and_extreme_weight() {
    for n in 0..=39 {
        let acc: Vec<i16> = (0..n)
            .map(|i| [-32768, -1, 0, 1, 254, 255, 32767][i % 7])
            .collect();
        for weight in [-4096i16, -127, 127, 4096] {
            let weights = vec![weight; n];
            let expected: i64 = acc
                .iter()
                .map(|&x| {
                    let y = i64::from(x.clamp(0, 255));
                    y * y * i64::from(weight)
                })
                .sum();
            assert_eq!(screlu_dot(&acc, &weights), expected, "length {n}");
        }
    }
}

#[test]
#[should_panic(expected = "at most 2 subs")]
fn pending_frame_refuses_excess_subs_in_release() {
    PendingFrame::new(&[(Color::White, Piece::Pawn, 0); 3], &[]);
}

#[test]
#[should_panic(expected = "at most 2 adds")]
fn pending_frame_refuses_excess_adds_in_release() {
    PendingFrame::new(&[], &[(Color::White, Piece::Pawn, 0); 3]);
}

#[cfg(feature = "coach4-nnue-profile")]
#[test]
fn profile_counter_counts_forward_calls_and_resets() {
    let net = Network::from_bytes(&random_net_bytes(16, 3), "counter").unwrap();
    profile_evals(true);
    net.evaluate_board(&Board::default());
    net.evaluate_board(&Board::default());
    assert_eq!(profile_evals(false), 2);
    assert_eq!(profile_evals(true), 2);
    assert_eq!(profile_evals(false), 0);
}

fn edge_net(hidden: usize, wide: bool, backend: Backend) -> Network {
    let mut bytes = random_net_bytes(hidden, 123);
    for (i, word) in bytes[..2 * (INPUTS + 1) * hidden]
        .chunks_exact_mut(2)
        .enumerate()
    {
        let value = [i16::MIN, i16::MAX, 32760, -32760, 7, -11][i % 6];
        word.copy_from_slice(&value.to_le_bytes());
    }
    if wide {
        let offset = 2 * (INPUTS + 1) * hidden;
        for (i, word) in bytes[offset..offset + 4 * hidden]
            .chunks_exact_mut(2)
            .enumerate()
        {
            word.copy_from_slice(&(if i % 3 == 0 { -4096i16 } else { 4096i16 }).to_le_bytes());
        }
    }
    let mut net = Network::from_bytes(&bytes, "edge").unwrap();
    net.kernels = backend;
    net
}

#[test]
fn simd_matches_scalar_for_both_views_full_widths_and_large_output_weights() {
    for hidden in [16, 32, 128, 1536, MAX_HIDDEN] {
        for wide in [false, true] {
            let scalar = edge_net(hidden, wide, Backend::scalar());
            let simd = edge_net(hidden, wide, Backend::detect());
            assert_eq!(scalar.small_output_weights, !wide);
            for fen in FENS {
                let board = Board::from_fen(fen, false).unwrap();
                let mut a = vec![0; 2 * hidden];
                let mut b = a.clone();
                scalar.refresh(&board, &mut a);
                simd.refresh(&board, &mut b);
                assert_eq!(a, b, "refresh {hidden} {wide} {fen}");
                for stm in [Color::White, Color::Black] {
                    assert_eq!(scalar.evaluate(&a, stm), simd.evaluate(&b, stm));
                }
                let mut a2 = a.clone();
                let mut b2 = b.clone();
                scalar.sub(&mut a2, Color::White, Piece::Knight, 6);
                simd.sub(&mut b2, Color::White, Piece::Knight, 6);
                scalar.add(&mut a2, Color::Black, Piece::Bishop, 42);
                simd.add(&mut b2, Color::Black, Piece::Bishop, 42);
                scalar.sub_add(&mut a2, Color::Black, Piece::Pawn, 52, 36);
                simd.sub_add(&mut b2, Color::Black, Piece::Pawn, 52, 36);
                assert_eq!(a2, b2, "add/sub/sub_add");
            }
        }
    }
}

#[test]
fn backend_default_respects_scalar_rollback_and_runtime_detection() {
    let net = Network::from_bytes(&random_net_bytes(16, 4), "backend").unwrap();
    assert_eq!(
        net.backend(),
        if cfg!(feature = "coach4-nnue-scalar") {
            "scalar"
        } else {
            Backend::detect().name()
        }
    );
}

#[test]
fn runtime_toggle_materializes_pending_frames_and_keeps_ancestors() {
    let net = Arc::new(edge_net(128, false, Backend::detect()));
    let mut stack = NnueStack::new(Arc::clone(&net));
    let mut board = Board::default();
    stack.push_refresh(&board);
    assert!(!stack.lazy());
    stack.set_lazy(true);
    stack.push_update(
        &[(Color::White, Piece::Pawn, 12)],
        &[(Color::White, Piece::Pawn, 28)],
    );
    board.play_unchecked("e2e4".parse().unwrap());
    assert_eq!(stack.pending_frames(), 1);
    // A fresh computed descendant must not hide pending ancestors at toggle.
    stack.push_refresh(&board);
    stack.set_lazy(false);
    stack.pop();
    assert_eq!(stack.pending_frames(), 0);
    let mut fresh = vec![0; 2 * net.hidden()];
    net.refresh(&board, &mut fresh);
    assert_eq!(stack.top(), fresh);
    stack.set_lazy(true);
    stack.push_null();
    stack.set_lazy(false);
    stack.pop();
    assert_eq!(stack.top(), fresh);
    stack.pop();
    assert_eq!(
        stack.evaluate(Color::White),
        net.evaluate_board(&Board::default())
    );
}

#[test]
fn special_moves_undo_and_net_replacement_keep_exact_accumulators() {
    let net = Arc::new(edge_net(128, false, Backend::detect()));
    for lazy in [false, true] {
        for (fen, moves) in [
            (FENS[0], "e2e4 e7e5 g1f3 b8c6"),
            ("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1", "e1g1 e8c8"),
            ("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1", "e5d6"),
            ("1r2k3/P7/8/8/8/8/8/4K3 w - - 0 1", "a7b8n"),
            ("4k3/P7/8/8/8/8/8/4K3 w - - 0 1", "a7a8r"),
        ] {
            let mut pos = Pos::from_fen(fen).unwrap();
            pos.set_network(Some(Arc::clone(&net)));
            pos.set_nnue_lazy(lazy);
            for mv in moves.split_whitespace() {
                pos.apply_uci(mv).unwrap();
            }
            if lazy && !cfg!(debug_assertions) {
                assert!(pos.nnue().unwrap().pending_frames() > 0);
            }
            assert_eq!(pos.nnue_eval().unwrap(), net.evaluate_board(pos.board()));
            while pos.moves_made() > 0 {
                pos.undo();
                assert_eq!(pos.nnue_eval().unwrap(), net.evaluate_board(pos.board()));
            }
            pos.make_null();
            assert_eq!(pos.nnue_eval().unwrap(), net.evaluate_board(pos.board()));
            pos.undo_null();
            let other = Arc::new(edge_net(32, true, Backend::scalar()));
            pos.set_network(Some(Arc::clone(&other)));
            assert_eq!(pos.nnue_eval().unwrap(), other.evaluate_board(pos.board()));
            pos.set_network(None);
            assert!(pos.nnue_eval().is_none());
        }
    }
}

#[test]
fn lazy_walk_null_pop_reuse_clone_and_explicit_copy() {
    for backend in [Backend::scalar(), Backend::detect()] {
        let net = Arc::new(edge_net(32, false, backend));
        let start = Board::default();
        let mut board = start.clone();
        let mut stack = NnueStack::new(Arc::clone(&net));
        stack.push_refresh(&board);
        stack.set_lazy(true);
        for (text, sub, add) in [
            (
                "e2e4",
                (Color::White, Piece::Pawn, 12),
                (Color::White, Piece::Pawn, 28),
            ),
            (
                "e7e5",
                (Color::Black, Piece::Pawn, 52),
                (Color::Black, Piece::Pawn, 36),
            ),
            (
                "g1f3",
                (Color::White, Piece::Knight, 6),
                (Color::White, Piece::Knight, 21),
            ),
        ] {
            stack.push_update(&[sub], &[add]);
            let mv = text.parse().unwrap();
            assert!(board.is_legal(mv));
            board.play_unchecked(mv);
        }
        assert_eq!(stack.pending_frames(), 3);
        let mut cloned = stack.clone();
        assert_eq!(
            cloned.evaluate(board.side_to_move()),
            net.evaluate_board(&board)
        );
        assert_eq!(cloned.pending_frames(), 0);
        assert_eq!(
            stack.pending_frames(),
            3,
            "clone must not realize original frames"
        );
        stack.push_null();
        let null_board = board.null_move().unwrap();
        assert_eq!(stack.pending_frames(), 4);
        assert_eq!(
            stack.evaluate(null_board.side_to_move()),
            net.evaluate_board(&null_board)
        );
        stack.pop();
        stack.pop(); // undo the knight, reuse its slot for a different quiet
        board = start.clone();
        board.play_unchecked("e2e4".parse().unwrap());
        board.play_unchecked("e7e5".parse().unwrap());
        stack.push_update(
            &[(Color::White, Piece::Knight, 1)],
            &[(Color::White, Piece::Knight, 18)],
        );
        board.play_unchecked("b1c3".parse().unwrap());
        assert_eq!(stack.pending_frames(), 1);
        stack.push_copy(); // explicitly requested writable data must be current
        assert_eq!(stack.pending_frames(), 0);
        assert_eq!(
            stack.evaluate(board.side_to_move()),
            net.evaluate_board(&board)
        );
        stack.clear();
        stack.push_refresh(&start);
        stack.push_update(
            &[(Color::White, Piece::Pawn, 12)],
            &[(Color::White, Piece::Pawn, 28)],
        );
        stack.pop(); // discard an unevaluated branch
        stack.push_update(
            &[(Color::White, Piece::Pawn, 10)],
            &[(Color::White, Piece::Pawn, 26)],
        );
        let mut other = start.clone();
        other.play_unchecked("c2c4".parse().unwrap());
        assert_eq!(
            stack.evaluate(other.side_to_move()),
            net.evaluate_board(&other)
        );
    }
}
