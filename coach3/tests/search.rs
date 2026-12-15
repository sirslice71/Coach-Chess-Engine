use coach_engine::{
    position::{move_text, parse_move, Position},
    search::{score_from_tt, score_to_tt, Limits, Searcher, MATE, MATE_THRESHOLD},
    uci::legal_pv,
};
use std::{
    sync::{atomic::AtomicBool, Arc},
    time::Duration,
};

fn search(position: &Position, depth: u8) -> coach_engine::search::SearchResult {
    Searcher::new(1).search(
        position,
        Limits {
            depth,
            ..Limits::default()
        },
        Arc::new(AtomicBool::new(false)),
        |_| {},
    )
}

#[test]
fn finds_a_mate_and_every_pv_move_is_legal() {
    let position = Position::from_fen("7k/8/5KQ1/8/8/8/8/8 w - - 0 1").unwrap();
    let before = position.board().clone();
    let result = search(&position, 3);
    assert_eq!(result.score, MATE - 1);
    assert_eq!(result.depth, 3);
    assert!(legal_pv(position.board(), &result.pv));
    let mut child = before.clone();
    child.play(result.best_move.unwrap());
    assert!(!child.checkers().is_empty());
    assert!(!child.generate_moves(|_| true));
    assert_eq!(position.board(), &before);
}

#[test]
fn mate_in_two_and_forced_loss_have_correct_distance_and_complete_pvs() {
    for (fen, depth, expected) in [
        ("7k/8/5K2/8/5Q2/8/8/8 w - - 0 1", 3, MATE - 3),
        ("7k/8/5K1Q/8/8/8/8/8 b - - 0 1", 2, -MATE + 2),
    ] {
        let position = Position::from_fen(fen).unwrap();
        let shallower = search(&position, depth - 1);
        assert!(
            shallower.score.abs() < MATE_THRESHOLD,
            "mate reported a depth early: {fen}"
        );
        let result = search(&position, depth);
        assert_eq!(result.score, expected, "{fen}");
        assert_eq!(result.pv.len(), depth as usize);
        let mut board = position.board().clone();
        for mv in result.pv {
            assert!(board.is_legal(mv));
            board.play(mv);
        }
        assert!(!board.checkers().is_empty());
        assert!(coach_engine::position::MoveList::new(&board).is_empty());
    }
}

#[test]
fn no_legal_move_returns_mate_or_stalemate_and_mate_precedes_rule50() {
    let mated = Position::from_fen("7k/6Q1/6K1/8/8/8/8/8 b - - 100 1").unwrap();
    let result = search(&mated, 3);
    assert!(result.best_move.is_none());
    assert_eq!(result.score, -MATE);
    let stale = Position::from_fen("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1").unwrap();
    let result = search(&stale, 3);
    assert!(result.best_move.is_none());
    assert_eq!(result.score, 0);
}

#[test]
fn captures_a_free_queen() {
    let position = Position::from_fen("4k3/8/8/8/8/8/q7/R3K3 w Q - 0 1").unwrap();
    let result = search(&position, 3);
    assert_eq!(
        move_text(position.board(), result.best_move.unwrap()),
        "a1a2"
    );
    assert!(result.score > 400);
}

#[test]
fn root_filter_and_empty_filter_do_not_leak_tt_choices() {
    let position = Position::default();
    let mut searcher = Searcher::new(1);
    for text in ["a2a3", "h2h3", "e2e4"] {
        let allowed = parse_move(position.board(), text).unwrap();
        let result = searcher.search(
            &position,
            Limits {
                depth: 3,
                root_moves: Some(vec![allowed]),
                ..Limits::default()
            },
            Arc::new(AtomicBool::new(false)),
            |_| {},
        );
        assert_eq!(result.best_move, Some(allowed));
        assert!(legal_pv(position.board(), &result.pv));
    }
    let result = searcher.search(
        &position,
        Limits {
            root_moves: Some(vec![]),
            ..Limits::default()
        },
        Arc::new(AtomicBool::new(false)),
        |_| {},
    );
    assert!(result.best_move.is_none());
}

#[test]
fn node_and_expired_time_limits_return_a_legal_fallback() {
    let position = Position::default();
    for limits in [
        Limits {
            nodes: Some(0),
            ..Limits::default()
        },
        Limits {
            nodes: Some(200),
            ..Limits::default()
        },
        Limits {
            hard_time: Some(Duration::ZERO),
            ..Limits::default()
        },
    ] {
        let cap = limits.nodes;
        let result =
            Searcher::new(1).search(&position, limits, Arc::new(AtomicBool::new(false)), |_| {});
        assert!(position.board().is_legal(result.best_move.unwrap()));
        if let Some(cap) = cap {
            assert!(result.nodes <= cap);
        }
    }
}

#[test]
fn immediate_stop_preserves_root_and_returns_legal_move() {
    let position = Position::default();
    let result = Searcher::new(1).search(
        &position,
        Limits::default(),
        Arc::new(AtomicBool::new(true)),
        |_| {},
    );
    assert_eq!(result.depth, 0);
    assert!(position.board().is_legal(result.best_move.unwrap()));
    assert_eq!(position.board(), &cozy_chess::Board::default());
}

#[test]
fn tt_scores_distinguish_rule50_rights_and_game_history() {
    let ordinary = Position::from_fen("7k/8/8/8/8/8/8/R3K3 w - - 0 1").unwrap();
    let near_draw = Position::from_fen("7k/8/8/8/8/8/8/R3K3 w - - 99 1").unwrap();
    assert_eq!(ordinary.board().hash(), near_draw.board().hash());
    let mut searcher = Searcher::new(1);
    let run = |s: &mut Searcher, p: &Position| {
        s.search(
            p,
            Limits {
                depth: 3,
                ..Limits::default()
            },
            Arc::new(AtomicBool::new(false)),
            |_| {},
        )
    };
    assert!(run(&mut searcher, &ordinary).score > 400);
    assert_eq!(run(&mut searcher, &near_draw).score, 0);
    let mut repeated = Position::default();
    for _ in 0..2 {
        for mv in ["g1f3", "g8f6", "f3g1", "f6g8"] {
            repeated.play_uci(mv).unwrap();
        }
    }
    assert_eq!(run(&mut searcher, &repeated).score, 0);
}

#[test]
fn mate_tt_normalization_roundtrips_for_both_signs() {
    for score in [
        MATE - 7,
        -MATE + 7,
        MATE_THRESHOLD,
        -MATE_THRESHOLD,
        0,
        123,
        -456,
    ] {
        for ply in [0, 1, 6, 50] {
            assert_eq!(score_from_tt(score_to_tt(score, ply), ply), score);
        }
    }
}

#[test]
fn default_depth_results_are_repeatable_and_return_legal_pvs() {
    let position = Position::default();
    let a = search(&position, 3);
    let b = search(&position, 3);
    assert_eq!(a.best_move, b.best_move);
    assert_eq!(a.score, b.score);
    assert_eq!(a.nodes, b.nodes);
    assert!(legal_pv(position.board(), &a.pv));
}
