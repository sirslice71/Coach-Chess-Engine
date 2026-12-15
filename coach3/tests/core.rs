use coach_engine::{
    bench::CORPUS,
    position::{
        evaluate, insufficient_material, is_tactical, move_text, parse_move, perft, repetition_key,
        MoveList, Position,
    },
};
use cozy_chess::{Board, Color, Piece};

#[test]
fn reference_perft_counts_cover_special_moves() {
    for &(id, fen, depth, expected) in &CORPUS {
        let board: Board = fen.parse().unwrap();
        assert_eq!(perft(&board, depth), expected, "{id} depth {depth}");
    }
}

#[test]
fn start_position_bitboards_and_perft_boundaries() {
    let board = Board::default();
    assert_eq!(board.occupied().len(), 32);
    assert_eq!(board.colored_pieces(Color::White, Piece::Pawn).len(), 8);
    for (depth, nodes) in [1, 20, 400, 8902, 197281].into_iter().enumerate() {
        assert_eq!(perft(&board, depth as u8), nodes);
    }
}

#[test]
fn standard_uci_castling_roundtrips_and_undo_restores_everything() {
    for text in ["e1g1", "e1c1"] {
        let mut position = Position::from_fen("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1").unwrap();
        let before = position.board().clone();
        let mv = parse_move(&before, text).unwrap();
        assert_eq!(move_text(&before, mv), text);
        assert!(
            !is_tactical(&before, mv),
            "castling must not capture our own rook"
        );
        position.play_uci(text).unwrap();
        assert!(position.undo());
        assert_eq!(position.board(), &before);
        assert!(!position.undo());
    }
}

#[test]
fn promotion_and_en_passant_moves_are_legal_and_reversible() {
    let mut promotion = Position::from_fen("7k/P7/8/8/8/8/8/4K3 w - - 0 1").unwrap();
    let before = promotion.board().clone();
    for suffix in ["q", "r", "b", "n"] {
        promotion.play_uci(&format!("a7a8{suffix}")).unwrap();
        assert!(promotion.undo());
        assert_eq!(promotion.board(), &before);
    }
    assert!(promotion.play_uci("a7a8").is_err());
    let mut ep = Position::from_fen("4k3/8/8/8/3pP3/8/8/4K3 b - e3 0 1").unwrap();
    let before = ep.board().clone();
    let mv = ep.play_uci("d4e3").unwrap();
    assert!(is_tactical(&before, mv));
    assert_eq!(ep.board().pieces(Piece::Pawn).len(), 1);
    ep.undo();
    assert_eq!(ep.board(), &before);
}

#[test]
fn pinned_en_passant_is_illegal_and_not_a_repetition_difference() {
    let with_ep = Position::from_fen("k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 1").unwrap();
    let without_ep = Position::from_fen("k3r3/8/8/3pP3/8/8/8/4K3 w - - 0 1").unwrap();
    assert!(parse_move(with_ep.board(), "e5d6").is_err());
    assert_eq!(
        repetition_key(with_ep.board()),
        repetition_key(without_ep.board())
    );
}

#[test]
fn repetition_distinguishes_only_relevant_en_passant() {
    let mut position = Position::default();
    position.play_uci("e2e4").unwrap();
    let no_ep =
        Position::from_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1").unwrap();
    assert_eq!(
        repetition_key(position.board()),
        repetition_key(no_ep.board())
    );
    let yes = Position::from_fen("4k3/8/8/8/3pP3/8/8/4K3 b - e3 0 1").unwrap();
    let no = Position::from_fen("4k3/8/8/8/3pP3/8/8/4K3 b - - 0 1").unwrap();
    assert_ne!(repetition_key(yes.board()), repetition_key(no.board()));
}

#[test]
fn threefold_requires_three_occurrences_and_undo_updates_it() {
    let mut position = Position::default();
    for cycle in 0..2 {
        for text in ["g1f3", "g8f6", "f3g1", "f6g8"] {
            position.play_uci(text).unwrap();
        }
        assert_eq!(position.is_threefold(), cycle == 1);
    }
    position.undo();
    assert!(!position.is_threefold());
}

#[test]
fn castling_rights_remain_part_of_repetition_identity() {
    let mut position = Position::from_fen("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1").unwrap();
    let original = repetition_key(position.board());
    for text in ["e1e2", "e8e7", "e2e1", "e7e8"] {
        position.play_uci(text).unwrap();
    }
    assert_ne!(repetition_key(position.board()), original);
}

#[test]
fn make_undo_and_exported_fen_agree_on_a_deterministic_legal_walk() {
    let mut position = Position::default();
    let mut snapshots = Vec::new();
    let mut seed = 0x123456789abcdefu64;
    for _ in 0..250 {
        let moves = MoveList::new(position.board());
        if moves.is_empty() {
            break;
        }
        snapshots.push(position.board().clone());
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let mv = moves.as_slice()[seed as usize % moves.len()];
        let text = move_text(position.board(), mv);
        position.play_uci(&text).unwrap();
        let rebuilt: Board = position.board().to_string().parse().unwrap();
        assert_eq!(position.board(), &rebuilt);
        assert_eq!(position.board().hash(), rebuilt.hash());
    }
    assert!(snapshots.len() >= 20);
    for expected in snapshots.into_iter().rev() {
        assert!(position.undo());
        assert_eq!(position.board(), &expected);
    }
    assert_eq!(position.board(), &Board::default());
}

#[test]
fn material_draw_detection_does_not_call_two_knights_dead() {
    for fen in [
        "7k/8/8/8/8/8/8/4K3 w - - 0 1",
        "7k/8/8/8/8/8/8/2B1K3 w - - 0 1",
        "7k/8/8/8/8/8/8/2N1K3 w - - 0 1",
    ] {
        assert!(insufficient_material(&fen.parse().unwrap()));
    }
    assert!(!insufficient_material(
        &"7k/8/8/8/8/8/8/1NN1K3 w - - 0 1".parse().unwrap()
    ));
}

#[test]
fn evaluation_is_exactly_symmetric_under_rank_color_and_turn_flip() {
    for &(_, fen, _, _) in &CORPUS {
        let fields: Vec<&str> = fen.split_whitespace().collect();
        let ranks = fields[0]
            .split('/')
            .rev()
            .map(|r| {
                r.chars()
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
        let rights = fields[2]
            .chars()
            .map(|c| {
                if c.is_ascii_uppercase() {
                    c.to_ascii_lowercase()
                } else {
                    c.to_ascii_uppercase()
                }
            })
            .collect::<String>();
        let ep = if fields[3] == "-" {
            "-".to_string()
        } else {
            format!(
                "{}{}",
                &fields[3][..1],
                9 - fields[3][1..].parse::<u8>().unwrap()
            )
        };
        let flipped: Board = format!(
            "{ranks} {} {rights} {ep} {} {}",
            if fields[1] == "w" { "b" } else { "w" },
            fields[4],
            fields[5]
        )
        .parse()
        .unwrap();
        assert_eq!(
            evaluate(&fen.parse().unwrap()),
            evaluate(&flipped),
            "side-to-move eval must be unchanged by full flip: {fen}"
        );
    }
}
