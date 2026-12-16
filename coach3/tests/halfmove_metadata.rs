use coach_engine::position::{repetition_key, Position};

#[test]
fn actual_halfmove_metadata_roundtrips_without_changing_the_legal_board() {
    for clock in [0_u64, 99, 100, 101, 120, 150, 1000, u64::MAX] {
        let fen = format!("4k3/8/8/8/8/8/8/R3K3 w - - {clock} 90");
        let p = Position::from_fen(&fen).unwrap();
        assert_eq!(p.halfmove_clock(), clock);
        assert_eq!(p.fen(), fen);
        assert_eq!(u64::from(p.board().halfmove_clock()), clock.min(100));
        let reimport = Position::from_fen(&p.fen()).unwrap();
        assert_eq!(repetition_key(p.board()), repetition_key(reimport.board()));
    }
}
#[test]
fn raw_clock_tracks_quiets_resetting_moves_castling_and_undo() {
    for (fen, mv, expected) in [
        ("4k3/8/8/8/8/8/8/R3K3 w - - 99 90", "a1a2", 100),
        ("4k3/8/8/8/8/8/8/R3K3 w - - 120 90", "a1a2", 121),
        ("4k3/8/8/8/8/8/P7/4K3 w - - 120 90", "a2a3", 0),
        ("4k3/8/8/8/8/8/b7/R3K3 w - - 120 90", "a1a2", 0),
        ("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 120 90", "e1g1", 121),
    ] {
        let mut p = Position::from_fen(fen).unwrap();
        let before = p.board().clone();
        p.play_uci(mv).unwrap();
        assert_eq!(p.halfmove_clock(), expected);
        let cloned = p.clone();
        assert_eq!(cloned.fen(), p.fen());
        assert!(p.undo());
        assert_eq!(p.board(), &before);
        assert_eq!(p.fen(), fen);
    }
}
#[test]
fn overflow_and_illegal_moves_are_transactional_but_a_reset_is_still_possible() {
    let fen = format!("4k3/8/8/8/8/8/P7/R3K3 w - - {} 90", u64::MAX);
    let mut p = Position::from_fen(&fen).unwrap();
    assert!(p.play_uci("a1b1").is_err());
    assert_eq!(p.fen(), fen);
    assert!(p.play_uci("a2a5").is_err());
    assert_eq!(p.fen(), fen);
    assert_eq!(p.history_keys().len(), 1);
    p.play_uci("a2a3").unwrap();
    assert_eq!(p.halfmove_clock(), 0);
    assert!(p.undo());
    assert_eq!(p.fen(), fen);
}
