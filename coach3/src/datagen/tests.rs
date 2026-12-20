use super::*;
use bulletformat::{BulletFormat, ChessBoard};

fn test_config() -> Config {
    Config {
        net: PathBuf::new(),
        book: PathBuf::new(),
        stockfish: PathBuf::new(),
        out: PathBuf::new(),
        threads: 2,
        games: 2,
        nodes: 128,
        sf_nodes: 128,
        seed: 9182,
        hash: 1,
        max_plies: 96,
        win_cp: 1500,
        win_plies: 8,
        draw_cp: 10,
        draw_plies: 4,
        adjudicate_after: 32,
        weight_disagreement: false,
        disagreement_cp: 200,
    }
}

#[test]
fn bullet_parser_round_trip_preserves_white_score_result_and_board() {
    for fen in [
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1",
        "4k3/8/8/8/8/8/8/4K3 w - - 0 1",
    ] {
        for score in [-1000, 0, 123] {
            for result in 0..=2 {
                let line = bullet_line(fen, score, result).unwrap();
                let parsed: ChessBoard = line.parse().unwrap();
                let pos = Pos::from_fen(fen).unwrap();
                let sign = pos.side_sign();
                assert_eq!(i32::from(parsed.score()), sign * score);
                let expected = if sign == 1 { result } else { 2 - result };
                assert_eq!(parsed.result_idx(), expected as usize);
                let board = pos.board();
                let mut bbs = [0; 8];
                bbs[0] = board.colors(cozy_chess::Color::White).0;
                bbs[1] = board.colors(cozy_chess::Color::Black).0;
                for p in cozy_chess::Piece::ALL {
                    bbs[2 + p as usize] = board.pieces(p).0;
                }
                let raw = ChessBoard::from_raw(
                    bbs,
                    usize::from(!pos.white_to_move()),
                    score as i16,
                    result as f32 / 2.0,
                )
                .unwrap();
                assert_eq!(parsed, raw);
                let restored = Pos::from_fen(line.split('|').next().unwrap().trim()).unwrap();
                assert_eq!(restored.board(), board);
            }
        }
    }
}

#[test]
fn quiet_filter_excludes_check_capture_promotion_previous_tactical_and_mate() {
    let pos = Pos::startpos();
    let mv = pos.find_uci("e2e4").unwrap();
    assert!(quiet_sample(&pos, &mv, false, 100, 1));
    assert!(!quiet_sample(&pos, &mv, true, 100, 1));
    assert!(!quiet_sample(&pos, &mv, false, 90_000, 1));
    assert!(!quiet_sample(&pos, &mv, false, -99_999, 1));
    assert!(!quiet_sample(&pos, &mv, false, 0, 0));
    let mut p = Pos::startpos();
    for m in ["e2e4", "d7d5"] {
        p.apply_uci(m).unwrap();
    }
    assert!(!quiet_sample(&p, &p.find_uci("e4d5").unwrap(), false, 0, 1));
    let p = Pos::from_fen("4k3/P7/8/8/8/8/8/4K3 w - - 0 1").unwrap();
    assert!(!quiet_sample(
        &p,
        &p.find_uci("a7a8q").unwrap(),
        false,
        0,
        1
    ));
    let p = Pos::from_fen("4k3/8/8/8/8/8/4r3/4K3 w - - 0 1").unwrap();
    assert!(p.in_check());
    assert!(!quiet_sample(&p, &p.legal_moves()[0], false, 0, 1));
}

#[test]
fn hard_nodes_count_interior_and_quiescence_and_do_not_leak_to_normal_search() {
    for budget in [1, 32, 128, 1000] {
        let mut search = Search::new(Pos::startpos(), 1);
        let out = search.best_move_nodes(budget);
        assert!(out.stats.nodes + out.stats.leaf_nodes <= budget);
        let mv = out.best.unwrap();
        assert!(search.pos.find_uci(&mv.uci()).is_some());
        let limited_then_normal = search.best_move(1, &crate::coach2_search::Options::default());
        assert_ne!(limited_then_normal.stop_reason, "nodes");
    }
}

#[test]
fn complete_selfplay_replays_legally_and_retains_only_quiet_samples() {
    let net =
        Arc::new(Network::from_bytes(&vec![0; crate::nnue::unpadded_len(16)], "test").unwrap());
    let book = vec![
        "e2e4 e7e5 g1f3 b8c6 f1b5 a7a6 b5a4 g8f6 e1g1 f8e7 f1e1 b7b5 a4b3 d7d6 c2c3 e8g8"
            .split_whitespace()
            .map(str::to_string)
            .collect(),
    ];
    let c = test_config();
    let stop = AtomicBool::new(false);
    for id in 0..4 {
        let played = game(&c, &book, net.clone(), id, &stop).unwrap();
        assert!((4..=8).contains(&played.random_plies));
        let mut replay = Pos::startpos();
        for mv in &played.moves {
            replay.apply_uci(mv).unwrap();
        }
        for row in played.samples {
            let p = Pos::from_fen(&row.fen).unwrap();
            assert!(!p.in_check());
            let mv = p.find_uci(&row.mv).unwrap();
            assert!(!mv.is_capture() && !mv.is_promotion() && !mv.is_castle());
            assert!(row.nodes <= c.nodes);
        }
        if played.reason == "unresolved-cap" {
            assert!(played.result.is_none());
        }
    }
}

#[test]
fn teacher_parser_uses_stm_score_ignores_bounds_and_marks_mates() {
    let l = uci::parse_label(&[
        "info depth 1 score cp -42 nodes 123".into(),
        "info depth 2 score cp 900 lowerbound nodes 300".into(),
        "bestmove e2e4".into(),
    ])
    .unwrap();
    assert_eq!(l.cp_stm, Some(-42));
    assert_eq!(l.nodes, 300);
    let l = uci::parse_label(&["info depth 4 score mate -2 nodes 500".into()]).unwrap();
    assert!(l.cp_stm.is_none());
    assert!(uci::parse_label(&["bestmove e2e4".into()]).is_err());
}

#[test]
fn invalid_targets_and_missing_arguments_fail_closed() {
    assert!(bullet_line(&Pos::startpos().board().to_string(), 10_001, 1).is_err());
    assert!(bullet_line(&Pos::startpos().board().to_string(), 0, 3).is_err());
    assert!(Config::from_args(vec!["--nodes".into()]).is_err());
    assert!(Config::from_args(vec!["--unknown".into(), "a".into()]).is_err());
}

#[path = "../../../coach4/trainer/src/text_data.rs"]
mod text_data;

#[test]
fn actual_trainer_adapter_streams_bullet_text_and_cleans_staging() {
    let dir = std::env::temp_dir().join(format!(
        "coach-datagen-text-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let file = dir.join("test.txt");
    let lines = [
        bullet_line(&Pos::startpos().board().to_string(), 42, 2).unwrap(),
        bullet_line(
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1",
            -77,
            0,
        )
        .unwrap(),
    ];
    fs::write(&file, lines.join("\n")).unwrap();
    let path;
    {
        let prepared = text_data::PreparedText::new(&[file.to_str().unwrap()]);
        path = PathBuf::from(&prepared.files[0]);
        assert_eq!(fs::metadata(&path).unwrap().len(), 64);
        let mut got = Vec::new();
        bulletformat::DataLoader::<ChessBoard>::new(&path, 1)
            .unwrap()
            .map_positions(|row| got.push(row.score()));
        got.sort();
        assert_eq!(got, vec![42, 77]);
    }
    assert!(!path.exists());
    fs::remove_dir_all(dir).unwrap();
}
