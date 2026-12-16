//! Normative chess-rule boundaries,not defective Coach2 search-score snapshots.
use coach_engine::{
    position::{insufficient_material, parse_move, repetition_key, MoveList, Position},
    search::{Limits, Searcher, MATE},
    uci::legal_pv,
};
use std::sync::{atomic::AtomicBool, Arc};

#[test]
fn mate_inside_tree_precedes_rule50_on_the_hundredth_halfmove() {
    let mut searcher = Searcher::new(1);
    for clock in [0, 99] {
        let p = Position::from_fen(&format!("7k/5Q2/6K1/8/8/8/8/8 w - - {clock} 120")).unwrap();
        let before = p.board().clone();
        for root in ["f7e8", "f7f8", "f7g7"] {
            let mv = parse_move(p.board(), root).unwrap();
            for depth in [1, 3] {
                let result = searcher.search(
                    &p,
                    Limits {
                        depth,
                        root_moves: Some(vec![mv]),
                        ..Limits::default()
                    },
                    Arc::new(AtomicBool::new(false)),
                    |_| {},
                );
                assert_eq!(
                    result.score,
                    MATE - 1,
                    "clock={clock} root={root} depth={depth}"
                );
                assert_eq!(result.best_move, Some(mv));
                assert!(legal_pv(p.board(), &result.pv));
                let mut child = before.clone();
                child.play(mv);
                assert!(!child.checkers().is_empty() && MoveList::new(&child).is_empty());
                assert_eq!(child.halfmove_clock(), clock + 1);
                assert_eq!(p.board(), &before);
            }
        }
    }
}
#[test]
fn irrelevant_ep_history_counts_threefold_and_undo_removes_it() {
    let mut p = Position::default();
    for mv in [
        "e2e4", "e7e5", "g1f3", "g8f6", "f3g1", "f6g8", "g1f3", "g8f6", "f3g1", "f6g8",
    ] {
        p.play_uci(mv).unwrap();
    }
    let keys = p.history_keys();
    assert_eq!(keys[2], *keys.last().unwrap());
    assert!(p.is_threefold());
    assert!(p.undo());
    assert!(!p.is_threefold());
}
#[test]
fn relevant_ep_first_occurrence_is_distinct_until_three_without_ep() {
    let mut p = Position::from_fen("4k3/8/8/8/1p6/8/P7/4K3 w - - 0 1").unwrap();
    p.play_uci("a2a4").unwrap();
    assert!(parse_move(p.board(), "b4a3").is_ok());
    let first = repetition_key(p.board());
    for cycle in 0..3 {
        for mv in ["e8d8", "e1d1", "d8e8", "d1e1"] {
            p.play_uci(mv).unwrap();
        }
        assert_ne!(first, repetition_key(p.board()));
        assert_eq!(p.is_threefold(), cycle == 2);
    }
}
#[test]
fn pinned_illegal_ep_also_counts_in_full_threefold_history() {
    let mut p = Position::from_fen("k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 1").unwrap();
    assert!(parse_move(p.board(), "e5d6").is_err());
    let first = repetition_key(p.board());
    for cycle in 0..2 {
        for mv in ["e1d1", "a8b8", "d1e1", "b8a8"] {
            p.play_uci(mv).unwrap();
        }
        assert_eq!(first, repetition_key(p.board()));
        assert_eq!(p.is_threefold(), cycle == 1);
    }
}
#[test]
fn same_colour_bishops_static_bonus_does_not_override_search_dead_position() {
    let p = Position::from_fen("1B2k3/8/8/8/8/8/8/2B1K3 b - - 0 1").unwrap();
    assert!(insufficient_material(p.board()));
    let result = Searcher::new(1).search(
        &p,
        Limits {
            depth: 3,
            ..Limits::default()
        },
        Arc::new(AtomicBool::new(false)),
        |_| {},
    );
    assert_eq!(result.score, 0);
    assert!(legal_pv(p.board(), &result.pv));
}
#[test]
fn permissive_reference_king_capture_input_is_rejected_before_search() {
    assert!(Position::from_fen("7k/8/5QK1/8/8/8/8/8 w - - 0 1").is_err());
}
