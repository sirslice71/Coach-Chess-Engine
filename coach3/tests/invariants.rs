use coach_engine::{
    fixtures,
    position::{evaluate, move_text, parse_move, perft, MoveList, Position},
    search::{Limits, Searcher},
    uci::legal_pv,
};
use cozy_chess::{Board, Color, Move, Piece, Rank, Square};
use std::{
    collections::BTreeSet,
    sync::{atomic::AtomicBool, Arc},
};

fn flip_square(square: Square) -> Square {
    Square::new(square.file(), Rank::ALL[7 - square.rank() as usize])
}

fn flip_move(mv: Move) -> Move {
    Move {
        from: flip_square(mv.from),
        to: flip_square(mv.to),
        promotion: mv.promotion,
    }
}

// Rank reflection plus color/turn exchange preserves orthodox chess rules.
fn flip_board(board: &Board) -> Board {
    let fen = board.to_string();
    let fields: Vec<_> = fen.split_whitespace().collect();
    let placement = fields[0]
        .split('/')
        .rev()
        .map(|rank| {
            rank.chars()
                .map(|c| {
                    if c.is_ascii_uppercase() {
                        c.to_ascii_lowercase()
                    } else {
                        c.to_ascii_uppercase()
                    }
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("/");
    let mut rights = String::new();
    for (before, after) in [('k', 'K'), ('q', 'Q'), ('K', 'k'), ('Q', 'q')] {
        if fields[2].contains(before) {
            rights.push(after);
        }
    }
    if rights.is_empty() {
        rights.push('-');
    }
    let ep = if fields[3] == "-" {
        "-".to_owned()
    } else {
        flip_square(fields[3].parse().unwrap()).to_string()
    };
    format!(
        "{placement} {} {rights} {ep} {} {}",
        if board.side_to_move() == Color::White {
            "b"
        } else {
            "w"
        },
        fields[4],
        fields[5]
    )
    .parse()
    .unwrap()
}

fn assert_flip_invariants(board: &Board) {
    let flipped = flip_board(board);
    assert_eq!(flip_board(&flipped), *board);
    assert_eq!(evaluate(board), evaluate(&flipped), "{board}");
    let mapped: BTreeSet<_> = MoveList::new(board)
        .as_slice()
        .iter()
        .map(|&mv| flip_move(mv).to_string())
        .collect();
    let actual: BTreeSet<_> = MoveList::new(&flipped)
        .as_slice()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(mapped, actual, "legal moves differ after flip: {board}");
}

#[test]
fn fixture_flips_preserve_evaluation_legal_moves_and_shallow_perft() {
    for fixture in fixtures::suite() {
        let position = fixture.position().unwrap();
        let board = position.board();
        assert_flip_invariants(board);
        assert_eq!(
            perft(board, 2),
            perft(&flip_board(board), 2),
            "{}",
            fixture.id
        );
    }
}

#[test]
fn seeded_walks_preserve_move_roundtrips_bitboards_and_complete_undo_history() {
    for initial_seed in [1u64, 7, 42, 20261214, 0x123456789abcdef, u64::MAX] {
        let mut seed = initial_seed;
        let mut position = Position::default();
        let mut snapshots = Vec::new();
        for ply in 0..64 {
            let board = position.board();
            let moves = MoveList::new(board);
            let mut unique = BTreeSet::new();
            for &mv in moves.as_slice() {
                assert!(board.is_legal(mv));
                let text = move_text(board, mv);
                assert!(unique.insert(text.clone()), "duplicate legal move: {text}");
                assert_eq!(parse_move(board, &text).unwrap(), mv);
            }
            for color in [Color::White, Color::Black] {
                assert_eq!(board.colored_pieces(color, Piece::King).len(), 1);
            }
            assert!((board.colors(Color::White) & board.colors(Color::Black)).is_empty());
            assert_eq!(
                board.colors(Color::White) | board.colors(Color::Black),
                board.occupied()
            );
            if ply % 8 == 0 {
                assert_flip_invariants(board);
            }
            if moves.is_empty() {
                break;
            }
            snapshots.push((
                board.clone(),
                position.history_keys(),
                position.is_threefold(),
            ));
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let mv = moves.as_slice()[seed as usize % moves.len()];
            position.play_uci(&move_text(board, mv)).unwrap();
            let rebuilt: Board = position.board().to_string().parse().unwrap();
            assert_eq!(*position.board(), rebuilt);
            assert_eq!(position.board().hash(), rebuilt.hash());
        }
        assert!(snapshots.len() >= 16, "seed {initial_seed}");
        for (board, history, repeated) in snapshots.into_iter().rev() {
            assert!(position.undo());
            assert_eq!(*position.board(), board);
            assert_eq!(position.history_keys(), history);
            assert_eq!(position.is_threefold(), repeated);
        }
        assert_eq!(*position.board(), Board::default());
        assert!(!position.undo());
    }
}

#[test]
fn rejected_moves_do_not_change_board_or_repetition_history() {
    let mut position = Position::default();
    for _ in 0..2 {
        for text in ["g1f3", "g8f6", "f3g1", "f6g8"] {
            position.play_uci(text).unwrap();
        }
    }
    assert!(position.is_threefold());
    let before = position.board().clone();
    let history = position.history_keys();
    for text in ["", "0000", "z9z9", "e2e5", "e7e5", "e2e4q", "e1g1"] {
        assert!(position.play_uci(text).is_err(), "accepted {text:?}");
        assert_eq!(*position.board(), before);
        assert_eq!(position.history_keys(), history);
        assert!(position.is_threefold());
    }
    assert!(position.undo());
    assert!(!position.is_threefold());
    assert_eq!(position.history_keys().len(), history.len() - 1);
}

#[test]
fn black_special_moves_and_rook_capture_restore_full_state_on_undo() {
    for (fen, text, expected_placement) in [
        (
            "r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 7 12",
            "e8g8",
            "r4rk1/8/8/8/8/8/8/R3K2R",
        ),
        (
            "r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 7 12",
            "e8c8",
            "2kr3r/8/8/8/8/8/8/R3K2R",
        ),
        (
            "7k/8/8/8/8/8/p7/1R2K3 b - - 0 1",
            "a2b1n",
            "7k/8/8/8/8/8/8/1n2K3",
        ),
        (
            "4k3/8/8/8/3pP3/8/8/4K3 b - e3 0 1",
            "d4e3",
            "4k3/8/8/8/8/4p3/8/4K3",
        ),
        (
            "r3k3/1P6/8/8/8/8/8/4K3 w q - 0 1",
            "b7a8q",
            "Q3k3/8/8/8/8/8/8/4K3",
        ),
    ] {
        let mut position = Position::from_fen(fen).unwrap();
        let before = position.board().clone();
        let history = position.history_keys();
        position.play_uci(text).unwrap();
        let after = position.board().to_string();
        assert_eq!(after.split_whitespace().next().unwrap(), expected_placement);
        if text == "b7a8q" {
            assert_eq!(after.split_whitespace().nth(2), Some("-"));
        }
        assert!(position.undo());
        assert_eq!(*position.board(), before);
        assert_eq!(position.history_keys(), history);
        assert!(!position.undo());
    }
}

#[test]
fn single_root_search_scores_are_color_symmetric_and_preserve_input() {
    for fixture in fixtures::suite().take(12) {
        let board = fixture.position().unwrap().board().clone();
        let Some(&allowed) = MoveList::new(&board).as_slice().first() else {
            continue;
        };
        let flipped = flip_board(&board);
        let mut scores = Vec::new();
        for (board, root) in [(&board, allowed), (&flipped, flip_move(allowed))] {
            // Both inputs deliberately start with FEN-only history.
            let position = Position::from_fen(&board.to_string()).unwrap();
            let before = position.history_keys();
            let result = Searcher::new(1).search(
                &position,
                Limits {
                    depth: 2,
                    root_moves: Some(vec![root]),
                    ..Limits::default()
                },
                Arc::new(AtomicBool::new(false)),
                |_| {},
            );
            assert_eq!(result.depth, 2, "{}", fixture.id);
            assert_eq!(result.best_move, Some(root));
            assert!(legal_pv(board, &result.pv));
            assert_eq!(*position.board(), *board);
            assert_eq!(position.history_keys(), before);
            scores.push(result.score);
        }
        assert_eq!(scores[0], scores[1], "{}", fixture.id);
    }
}
