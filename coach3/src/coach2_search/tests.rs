//! Unit checks against values observed from released Coach2 v2.0.0
//! (efc9907e55ab2f4550b71d1cc767c6eb3c0932dd). The full node-for-node gate
//! lives in `scripts/verify_coach2_search.py`.
use super::pos::{
    FLAG_CAPTURE, FLAG_CASTLE_KING, FLAG_CASTLE_QUEEN, FLAG_EN_PASSANT, FLAG_PROMOTION,
};
use super::search::LMR_TABLE;
use super::Pos;
#[cfg(not(feature = "coach3-corrhist"))]
use super::{Options, Search, DEFAULT_HASH_MB};

fn pos(fen: &str, moves: &str) -> Pos {
    let mut pos = if fen == "startpos" {
        Pos::startpos()
    } else {
        Pos::from_fen(fen).expect("fen")
    };
    for mv in moves.split_whitespace() {
        pos.apply_uci(mv).expect("legal move");
    }
    pos
}

fn uci(moves: &[super::JsMove]) -> Vec<String> {
    moves.iter().map(|m| m.uci()).collect()
}

#[test]
fn lmr_table_matches_released_table() {
    let text = include_str!("../../tests/data/coach2-lmr-table.txt");
    let rows: Vec<Vec<i32>> = text
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split(' ').map(|v| v.parse().expect("int")).collect())
        .collect();
    assert_eq!(rows.len(), 64);
    for (d, row) in rows.iter().enumerate() {
        assert_eq!(row.as_slice(), LMR_TABLE[d].as_slice(), "depth {d}");
    }
}

#[test]
fn zobrist_keys_match_released_hashes() {
    let cases = [
        ("startpos", "", 0x726b_db2f_28c9_caa8_u64),
        ("startpos", "e2e4", 0xf0e0_1da3_99d4_8529),
        ("startpos", "e2e4 d7d5 e4e5 f7f5", 0x5ccb_9432_e7f5_a194),
        (
            "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1",
            "e1g1 e8c8",
            0xe815_93fd_1729_c7c8,
        ),
        (
            "8/P6k/8/8/8/8/8/K7 w - - 0 1",
            "a7a8n",
            0xe259_972a_c72b_51f4,
        ),
    ];
    for (fen, moves, want) in cases {
        assert_eq!(pos(fen, moves).hash(), want, "{fen} {moves}");
    }
}

#[test]
fn make_and_undo_restore_every_position_detail() {
    let mut p = pos("startpos", "e2e4 d7d5 e4e5 f7f5");
    let before = (p.hash(), p.halfmove(), p.legal_moves().len());
    for mv in p.legal_moves() {
        p.make(&mv);
        p.undo();
        assert_eq!(
            (p.hash(), p.halfmove(), p.legal_moves().len()),
            before,
            "{}",
            mv.uci()
        );
    }
    p.make_null();
    assert_ne!(p.hash(), before.0);
    p.undo_null();
    assert_eq!(p.hash(), before.0);
}

#[test]
fn moves_use_coach2_flags_and_castling_squares() {
    let ep = pos("startpos", "e2e4 a7a6 e4e5 d7d5");
    let capture = ep.find_uci("e5d6").expect("en passant");
    // Released movegen marks en passant with EN_PASSANT alone, not CAPTURE.
    assert_eq!(
        capture.flags & (FLAG_EN_PASSANT | FLAG_CAPTURE),
        FLAG_EN_PASSANT
    );
    assert!(capture.is_capture() && capture.is_en_passant());

    let castle = pos("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1", "");
    let short = castle.find_uci("e1g1").expect("short castle");
    let long = castle.find_uci("e1c1").expect("long castle");
    assert_ne!(short.flags & FLAG_CASTLE_KING, 0);
    assert_ne!(long.flags & FLAG_CASTLE_QUEEN, 0);

    let promo = pos("8/P6k/8/8/8/8/8/K7 w - - 0 1", "");
    let mut promotions: Vec<String> = uci(&promo.legal_moves())
        .into_iter()
        .filter(|m| m.starts_with("a7a8"))
        .collect();
    promotions.sort();
    assert_eq!(promotions, ["a7a8b", "a7a8n", "a7a8q", "a7a8r"]);
    assert!(promo
        .legal_moves()
        .iter()
        .filter(|m| m.uci().starts_with("a7a8"))
        .all(|m| m.flags & FLAG_PROMOTION != 0));
}

// Released node counts; correction history changes the search on purpose.
#[cfg(not(feature = "coach3-corrhist"))]
#[test]
fn startpos_depth_five_matches_released_search() {
    let mut search = Search::new(Pos::startpos(), DEFAULT_HASH_MB);
    let r = search.best_move(5, &Options::default());
    let s = r.stats;
    assert_eq!(r.best.map(|m| m.uci()).as_deref(), Some("d2d4"));
    assert_eq!(
        (r.score, r.completed_depth, r.stop_reason),
        (47, 5, "depth")
    );
    assert_eq!((s.nodes, s.leaf_nodes, s.cutoffs), (4607, 4647, 1109));
    assert_eq!(uci(&r.pv), ["d2d4", "d7d5", "g1f3", "g8f6", "b1c3"]);
    assert_eq!(r.root_moves.len(), 20);
    assert_eq!(
        (
            s.null_cutoffs,
            s.lmr_reductions,
            s.see_prunes,
            s.late_move_prunes
        ),
        (42, 120, 346, 15)
    );
    assert_eq!(
        (
            s.reverse_futility_cutoffs,
            s.singular_tests,
            s.qtt_hits,
            s.aspiration_researches
        ),
        (0, 0, 1235, 4)
    );
}

// Released node counts; correction history changes the search on purpose.
#[cfg(not(feature = "coach3-corrhist"))]
#[test]
fn singular_endgame_preserves_released_score_with_dead_material_cutoffs() {
    let mut search = Search::new(
        pos("r2k4/7b/2n5/3K4/1p6/8/1B4B1/8 w - - 2 34", ""),
        DEFAULT_HASH_MB,
    );
    let r = search.best_move(8, &Options::default());
    let s = r.stats;
    assert_eq!(r.best.map(|m| m.uci()).as_deref(), Some("d5c6"));
    assert_eq!((r.score, r.completed_depth), (-412, 8));
    // Dead-material leaves stop before evaluation: released counts were 42321/44413/8686.
    assert_eq!((s.nodes, s.leaf_nodes, s.cutoffs), (42318, 44395, 8682));
    assert_eq!(
        uci(&r.pv),
        ["d5c6", "a8a2", "b2f6", "d8e8", "c6c5", "a2g2", "c5b4", "e8f7", "f6e5"]
    );
    let last = r.root_moves.last().expect("root rows");
    assert_eq!((last.mv.uci(), last.score), ("d5d6".to_string(), -441));
    assert_eq!(
        (
            s.null_cutoffs,
            s.lmr_reductions,
            s.see_prunes,
            s.late_move_prunes,
            s.reverse_futility_cutoffs
        ),
        (781, 4677, 5377, 0, 2358)
    );
    assert_eq!(
        (s.singular_tests, s.qtt_hits, s.aspiration_researches),
        (52, 0, 2)
    );
}
