use super::*;

fn compare(pos: &Pos, mv: &JsMove) {
    let expected = reference::exchange(pos, mv);
    assert_eq!(
        swap::<false>(pos, mv, 0),
        expected,
        "{} {}",
        pos.board(),
        mv.uci()
    );
    for threshold in [
        i32::MIN,
        -1000,
        -300,
        -1,
        0,
        1,
        300,
        1000,
        expected - 1,
        expected,
        expected + 1,
        i32::MAX,
    ] {
        assert_eq!(
            swap::<true>(pos, mv, threshold) >= threshold,
            expected >= threshold,
            "{} {} threshold {threshold}",
            pos.board(),
            mv.uci()
        );
    }
}

#[test]
fn swaps_preserve_xrays_pins_kings_promotion_en_passant_and_ties() {
    for fen in [
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "r2q1rk1/pP1p2pp/Q4n2/bbp1p3/Np6/1B3NBn/pPPP1PPP/R3K2R b KQ - 0 1",
        "n1n5/PPPk4/8/8/8/8/4Kppp/5N1N b - - 0 1",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        "k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
        "4k3/8/8/8/3pP3/8/8/4K3 b - e3 0 1",
        "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1",
    ] {
        let pos = Pos::from_fen(fen).unwrap();
        for mv in pos.legal_moves() {
            compare(&pos, &mv);
        }
    }
}

#[test]
fn deterministic_position_walks_match_full_reference_and_thresholds() {
    let mut seed = 0x4e4e_5545_u64;
    for _ in 0..8 {
        let mut pos = Pos::startpos();
        for _ in 0..48 {
            let moves = pos.legal_moves();
            if moves.is_empty() {
                break;
            }
            for mv in &moves {
                compare(&pos, mv);
            }
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            pos.make(&moves[seed as usize % moves.len()]);
        }
    }
}
