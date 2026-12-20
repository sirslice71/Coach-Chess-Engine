use super::*;
use bulletformat::{BulletFormat, ChessBoard};

fn test_config() -> Config {
    Config {
        pgn: None,
        minutes: None,
        max_positions: None,
        bench: false,
        resume: false,
        explicit: HashSet::new(),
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
        disagreement_wdl: 10,
        label_scale: 1.0,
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
        let played = game(&c, &book, net.clone(), id, &stop, |_| Ok(true)).unwrap();
        assert!((0..=2).contains(&played.random_plies));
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
        "info depth 1 score cp -42 wdl 200 500 300 nodes 123".into(),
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
    fs::write(dir.join("COMPLETE"), "complete").unwrap();
    fs::write(
        dir.join("metadata.json"),
        r#"{"schema":3,"score_units":"wdl-logit-400-cap-1000-v1"}"#,
    )
    .unwrap();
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

fn temp_dataset(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "coach-datagen-{name}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}
fn finished(id: u64, key: u64) -> store::Finished {
    let pos = Pos::startpos();
    store::Finished {
        id,
        game: Game {
            start_sf_white: 0,
            sampling_stop_ply: None,
            coach_after: Vec::new(),
            samples: Vec::new(),
            result: Some(1),
            reason: "test",
            line: 0,
            random_plies: 4,
            moves: vec!["e2e4".into()],
            visited_nodes: 1,
            coach_ms: 1.0,
            searches: 1,
        },
        annotations: Vec::new(),
        rows: vec![store::Labelled {
            sample: Sample {
                key,
                fen: pos.board().to_string(),
                mv: "e2e4".into(),
                ply: 20,
                coach: 10,
                nodes: 1,
            },
            sf: 20,
            raw_sf: 10,
            wdl_white: [512, 1, 487],
            sf_nodes: 1,
        }],
        counts: store::Counts {
            games: 1,
            resolved_games: 1,
            ..store::Counts::default()
        },
    }
}
#[test]
fn stop_limits_and_interrupt_are_graceful_dispatch_conditions() {
    let mut c = test_config();
    c.minutes = Some(0.5);
    assert_eq!(runtime::limit_reason(&c, false, 29.0, 0), None);
    assert_eq!(runtime::limit_reason(&c, false, 30.0, 0), Some("minutes"));
    c.minutes = None;
    c.max_positions = Some(10);
    assert_eq!(
        runtime::limit_reason(&c, false, 0.0, 10),
        Some("max-positions")
    );
    assert_eq!(runtime::limit_reason(&c, true, 0.0, 0), Some("ctrl-c"));
}
#[test]
fn resume_dedupes_appends_restores_policy_and_rejects_changed_net_or_teacher() {
    let path = temp_dataset("resume");
    let mut c = test_config();
    c.out = path.clone();
    c.weight_disagreement = true;
    let book = vec![vec!["test-book".into()]];
    {
        let mut data =
            store::Dataset::open(&mut c, &book, b"netA", "Stockfish 19", "teacherHash").unwrap();
        data.commit(finished(0, 123), 1.0).unwrap();
        data.commit(finished(1, 123), 2.0).unwrap();
        assert_eq!(data.counts.positions, 1);
        assert_eq!(data.counts.dedupe_skipped, 1);
        data.finish(2.0, &serde_json::json!({"complete":true}))
            .unwrap();
    }
    c.resume = true;
    c.weight_disagreement = false;
    {
        let mut data =
            store::Dataset::open(&mut c, &book, b"netA", "Stockfish 19", "teacherHash").unwrap();
        assert!(c.weight_disagreement);
        assert_eq!(data.counts.games, 2);
        assert_eq!(data.next_game_id, 2);
        data.commit(finished(2, 456), 3.0).unwrap();
        assert_eq!(data.counts.positions, 2);
        assert_eq!(data.counts.games, 3);
        data.commit(finished(3, 123), 3.1).unwrap();
        assert_eq!(data.counts.dedupe_skipped, 2);
        assert_eq!(data.counts.positions, 2);
        data.finish(3.1, &serde_json::json!({"complete":true}))
            .unwrap();
    }
    let before = fs::read(path.join("positions-00.txt")).unwrap();
    assert!(store::Dataset::open(&mut c, &book, b"netB", "Stockfish 19", "teacherHash").is_err());
    assert!(store::Dataset::open(&mut c, &book, b"netA", "Stockfish 19", "changedHash").is_err());
    assert_eq!(fs::read(path.join("positions-00.txt")).unwrap(), before);
    assert!(path.join("COMPLETE").exists());
    fs::remove_dir_all(path).unwrap();
}
#[test]
fn checkpoint_discards_uncommitted_tail_and_excludes_concurrent_writers() {
    use std::io::Write;
    let path = temp_dataset("tail");
    let mut c = test_config();
    c.out = path.clone();
    let book = vec![];
    {
        let mut data =
            store::Dataset::open(&mut c, &book, b"netA", "Stockfish 19", "teacher").unwrap();
        data.commit(finished(0, 1), 1.0).unwrap();
        let mut second = c.clone();
        second.resume = true;
        assert!(
            store::Dataset::open(&mut second, &book, b"netA", "Stockfish 19", "teacher").is_err()
        );
    }
    let good = fs::metadata(path.join("positions-00.txt")).unwrap().len();
    fs::OpenOptions::new()
        .append(true)
        .open(path.join("positions-00.txt"))
        .unwrap()
        .write_all(b"uncommitted tail")
        .unwrap();
    c.resume = true;
    {
        let data = store::Dataset::open(&mut c, &book, b"netA", "Stockfish 19", "teacher").unwrap();
        assert_eq!(data.counts.positions, 1);
        assert_eq!(
            fs::metadata(path.join("positions-00.txt")).unwrap().len(),
            good
        );
    }
    fs::remove_dir_all(path).unwrap();
}
#[test]
fn teacher_version_and_functional_sha256_are_exact() {
    assert!(uci::is_stockfish19("Stockfish 19"));
    for wrong in [
        "Stockfish 17.1",
        "Stockfish 190",
        "Stockfish 18",
        "Other 19",
    ] {
        assert!(!uci::is_stockfish19(wrong));
    }
    assert_eq!(
        store::sha(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}
#[test]
fn timed_bench_and_resume_args_inherit_sensible_limits() {
    let path = temp_dataset("args");
    fs::create_dir(&path).unwrap();
    let net = path.join("net.bin");
    fs::write(&net, b"net").unwrap();
    let args = vec![
        "--net".into(),
        net.to_str().unwrap().into(),
        "--bench".into(),
        "5".into(),
    ];
    let c = Config::from_args(args).unwrap();
    assert!(c.bench);
    assert_eq!(c.minutes, Some(5.0));
    assert_eq!(c.threads, 18);
    assert_eq!(c.games, u64::MAX);
    let c = Config::from_args(vec![
        "--net".into(),
        net.to_str().unwrap().into(),
        "--resume".into(),
        path.to_str().unwrap().into(),
        "--max-positions".into(),
        "50".into(),
    ])
    .unwrap();
    assert!(c.resume);
    assert_eq!(c.max_positions, Some(50));
    assert_eq!(c.book, path.join("book.snapshot.uci"));
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn pgn_comments_are_white_relative_for_cp_and_mate() {
    let label = uci::Label {
        wdl_stm: Some([500, 0, 500]),
        cp_stm: Some(35),
        mate_stm: None,
        nodes: 1,
    };
    assert_eq!(pgn::sf_score(&label, true), "+0.35");
    assert_eq!(pgn::sf_score(&label, false), "-0.35");
    let label = uci::Label {
        wdl_stm: None,
        cp_stm: None,
        mate_stm: Some(-2),
        nodes: 1,
    };
    assert_eq!(pgn::sf_score(&label, false), "#2");
    assert_eq!(pgn::cp(-20), "-0.20");
    assert_eq!(pgn::cp(-100000), "#-0");
}

#[test]
fn best_net_resolves_beside_selection_file_before_working_directory() {
    let root = temp_dataset("best-precedence");
    fs::create_dir(&root).unwrap();
    let unique = format!(
        "coach-net-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let cwd = std::env::current_dir().unwrap().join(&unique);
    fs::create_dir(&cwd).unwrap();
    fs::write(cwd.join("net.bin"), b"wrong cwd net").unwrap();
    let sibling = root.join(&unique);
    fs::create_dir(&sibling).unwrap();
    fs::write(sibling.join("net.bin"), b"correct sibling net").unwrap();
    let best = root.join("BEST_NET.txt");
    fs::write(&best, format!("{unique}/net.bin\n")).unwrap();
    assert_eq!(
        fs::read(resolved_net(&best).unwrap()).unwrap(),
        b"correct sibling net"
    );
    fs::remove_dir_all(cwd).unwrap();
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn refused_new_run_preserves_complete_without_adding_incomplete() {
    let path = temp_dataset("refused-rerun");
    let mut c = test_config();
    c.out = path.clone();
    {
        let mut data =
            store::Dataset::open(&mut c, &[], b"net", "Stockfish 19", "teacher").unwrap();
        data.finish(0.0, &serde_json::json!({"complete":true}))
            .unwrap();
    }
    assert!(store::Dataset::open(&mut c, &[], b"net", "Stockfish 19", "teacher").is_err());
    assert!(path.join("COMPLETE").is_file());
    assert!(!path.join("INCOMPLETE").exists());
    fs::remove_dir_all(path).unwrap();
}
#[test]
fn trainer_rejects_missing_complete_and_conflicting_markers() {
    for (complete, incomplete) in [(false, false), (false, true), (true, true)] {
        let path = temp_dataset("trainer-markers");
        fs::create_dir(&path).unwrap();
        let file = path.join("positions.txt");
        fs::write(
            path.join("metadata.json"),
            r#"{"schema":3,"score_units":"wdl-logit-400-cap-1000-v1"}"#,
        )
        .unwrap();
        fs::write(
            &file,
            bullet_line(&Pos::startpos().board().to_string(), 0, 1).unwrap(),
        )
        .unwrap();
        if complete {
            fs::write(path.join("COMPLETE"), "yes").unwrap();
        }
        if incomplete {
            fs::write(path.join("INCOMPLETE"), "yes").unwrap();
        }
        let result =
            std::panic::catch_unwind(|| text_data::PreparedText::new(&[file.to_str().unwrap()]));
        assert!(result.is_err());
        assert!(!fs::read_dir(&path).unwrap().any(|e| {
            e.unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".bullet-stage")
        }));
        fs::remove_dir_all(path).unwrap();
    }
}
#[test]
fn explicit_no_weight_is_not_silently_overridden_on_resume() {
    let path = temp_dataset("no-weight");
    fs::create_dir(&path).unwrap();
    let net = path.join("net.bin");
    fs::write(&net, b"net").unwrap();
    let c = Config::from_args(vec![
        "--net".into(),
        net.to_str().unwrap().into(),
        "--no-weight".into(),
    ])
    .unwrap();
    assert!(!c.weight_disagreement);
    assert!(c.explicit.contains("--weight-disagreement"));
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn progress_eta_uses_session_rate_and_earliest_dispatch_limit() {
    let mut c = test_config();
    c.minutes = Some(2.0);
    c.max_positions = Some(100);
    let line = runtime::progress_line(&c, 60.0, 90, 30, 2, 2, false);
    assert!(line.contains("positions/hour=1800.0"));
    assert!(line.contains("20s to dispatch limit"));
    c.minutes = None;
    assert!(runtime::progress_line(&c, 60.0, 0, 0, 0, 2, false).contains("unknown"));
    c.minutes = Some(2.0);
    assert!(runtime::progress_line(&c, 60.0, 0, 0, 0, 2, false).contains("60s"));
    assert!(runtime::progress_line(&c, 130.0, 90, 30, 2, 2, true).contains("draining; 0s"));
}
#[test]
fn summary_formats_complete_and_incomplete_in_the_same_pasteable_block() {
    let mut report = serde_json::json!({"complete":true,"positions":12,"games":2,
        "net_sha256":"net","stockfish_name":"Stockfish 19","stockfish_sha256":"teacher"});
    let text = runtime::summary_text(&report);
    assert!(text.contains("Status: COMPLETE"));
    assert!(text.contains("Unique positions: 12"));
    assert!(text.contains("Stockfish SHA-256: teacher"));
    assert!(text.contains("PGN: disabled"));
    report["complete"] = false.into();
    assert!(runtime::summary_text(&report).contains("Status: INCOMPLETE"));
}

#[test]
fn stop_file_uses_graceful_dispatch_stop() {
    let path = temp_dataset("stop-file");
    fs::create_dir(&path).unwrap();
    let mut c = test_config();
    c.out = path.clone();
    assert_eq!(runtime::limit_reason(&c, false, 0.0, 0), None);
    fs::write(path.join("STOP"), "").unwrap();
    assert_eq!(runtime::limit_reason(&c, false, 0.0, 0), Some("stop-file"));
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn refused_nonempty_new_run_does_not_create_lock_file() {
    let path = temp_dataset("no-refused-lock");
    fs::create_dir(&path).unwrap();
    fs::write(path.join("keep.txt"), b"user data").unwrap();
    let mut c = test_config();
    c.out = path.clone();
    assert!(store::Dataset::open(&mut c, &[], b"net", "Stockfish 19", "teacher").is_err());
    assert!(!path.join(".datagen.lock").exists());
    assert_eq!(fs::read_dir(&path).unwrap().count(), 1);
    fs::remove_dir_all(path).unwrap();
}
#[test]
fn refused_resume_checks_all_lengths_before_truncating_any_tail() {
    use std::io::Write;
    let names = [
        "positions-00.txt",
        "scores-00.tsv",
        "games-00.tsv",
        "zobrist.bin",
    ];
    for short_index in 1..4 {
        let path = temp_dataset("short-resume");
        let mut c = test_config();
        c.out = path.clone();
        {
            let mut data =
                store::Dataset::open(&mut c, &[], b"net", "Stockfish 19", "teacher").unwrap();
            data.commit(finished(0, 123), 1.0).unwrap();
            data.finish(1.0, &serde_json::json!({"complete":true}))
                .unwrap();
        }
        fs::OpenOptions::new()
            .append(true)
            .open(path.join(names[0]))
            .unwrap()
            .write_all(b"uncommitted tail")
            .unwrap();
        let short = fs::OpenOptions::new()
            .write(true)
            .open(path.join(names[short_index]))
            .unwrap();
        short.set_len(short.metadata().unwrap().len() - 1).unwrap();
        drop(short);
        let before: Vec<_> = names
            .iter()
            .map(|name| fs::read(path.join(name)).unwrap())
            .collect();
        c.resume = true;
        let result = store::Dataset::open(&mut c, &[], b"net", "Stockfish 19", "teacher");
        assert!(result.is_err());
        drop(result);
        for (name, bytes) in names.iter().zip(before) {
            assert_eq!(fs::read(path.join(name)).unwrap(), bytes);
        }
        assert!(path.join("COMPLETE").exists());
        assert!(!path.join("INCOMPLETE").exists());
        fs::remove_dir_all(path).unwrap();
    }
}
#[test]
fn worker_skips_local_and_already_committed_keys_before_labelling() {
    let shared = std::sync::RwLock::new(std::collections::HashSet::from([9]));
    let mut local = std::collections::HashSet::new();
    let mut labels = 0;
    for key in [1, 1, 9, 2, 1, 2] {
        if runtime::first_sample(key, &mut local, &shared).unwrap() {
            labels += 1;
        }
    }
    assert_eq!(labels, 2);
}
#[test]
fn missing_net_errors_identify_the_selected_file() {
    let path = temp_dataset("missing-net");
    let result = Config::from_args(vec!["--net".into(), path.to_string_lossy().into_owned()]);
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains(&path.to_string_lossy().into_owned())
    );
    assert!(
        resolved_net(&path)
            .unwrap_err()
            .to_string()
            .contains(&path.to_string_lossy().into_owned())
    );
}

#[test]
fn resume_weight_refusal_names_the_flag_actually_supplied() {
    for enabled in [true, false] {
        let path = temp_dataset("weight-flag-name");
        let mut c = test_config();
        c.out = path.clone();
        c.weight_disagreement = enabled;
        {
            let mut data =
                store::Dataset::open(&mut c, &[], b"net", "Stockfish 19", "teacher").unwrap();
            data.finish(0.0, &serde_json::json!({"complete":true}))
                .unwrap();
        }
        c.resume = true;
        c.weight_disagreement = !enabled;
        let flag = if enabled {
            "--no-weight"
        } else {
            "--weight-disagreement"
        };
        c.explicit.insert("--weight-disagreement".into());
        if enabled {
            c.explicit.insert("--no-weight".into());
        }
        let error = store::Dataset::open(&mut c, &[], b"net", "Stockfish 19", "teacher")
            .err()
            .unwrap()
            .to_string();
        assert!(error.contains(&format!("mismatch: {flag};")));
        assert!(path.join("COMPLETE").exists());
        assert!(!path.join("INCOMPLETE").exists());
        fs::remove_dir_all(path).unwrap();
    }
}

#[test]
fn wdl_logit_mapping_cap_symmetry_and_weight_boundaries() {
    assert_eq!(score_units::from_wdl([0, 1000, 0]), 0);
    assert_eq!(score_units::from_wdl([1000, 0, 0]), 1000);
    assert_eq!(score_units::from_wdl([0, 0, 1000]), -1000);
    for w in 0..=1000 {
        assert_eq!(
            score_units::from_wdl([w, 0, 1000 - w]),
            -score_units::from_wdl([1000 - w, 0, w])
        );
    }
    assert!((score_units::chance(400) - 0.7310585786).abs() < 1e-9);
    assert_eq!(score_units::chance(1000), score_units::chance(99999));
    assert_eq!(score_units::bucket(10.0), 1);
    assert_eq!(score_units::bucket(10.00001), 2);
}
#[test]
fn wdl_required_and_malformed_or_stale_rows_rejected() {
    for line in [
        "info score cp 12 nodes 2",
        "info score cp 12 wdl 1 2 3 nodes 2",
        "info score cp 12 wdl -1 501 500 nodes 2",
    ] {
        assert!(uci::parse_label(&[line.into()]).is_err());
    }
    let label = uci::parse_label(&["info score cp 12 wdl 300 500 200 nodes 2".into()]).unwrap();
    assert_eq!(label.wdl_stm, Some([300, 500, 200]));
}
#[test]
fn schema_two_text_and_resume_are_refused_without_mutating_data() {
    let path = temp_dataset("old-schema");
    let mut c = test_config();
    c.out = path.clone();
    {
        let mut data =
            store::Dataset::open(&mut c, &[], b"net", "Stockfish 19", "teacher").unwrap();
        data.commit(finished(0, 123), 1.0).unwrap();
        data.finish(1.0, &serde_json::json!({"complete":true}))
            .unwrap();
    }
    let meta_path = path.join("metadata.json");
    let mut meta: serde_json::Value =
        serde_json::from_slice(&fs::read(&meta_path).unwrap()).unwrap();
    meta["schema"] = 2.into();
    fs::write(&meta_path, serde_json::to_vec(&meta).unwrap()).unwrap();
    let before = fs::read(path.join("positions-00.txt")).unwrap();
    c.resume = true;
    assert!(store::Dataset::open(&mut c, &[], b"net", "Stockfish 19", "teacher").is_err());
    let input = path.join("positions-00.txt");
    assert!(
        std::panic::catch_unwind(|| text_data::PreparedText::new(&[input.to_str().unwrap()]))
            .is_err()
    );
    assert_eq!(fs::read(&input).unwrap(), before);
    assert!(path.join("COMPLETE").exists());
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn annotation_cache_reuses_real_repeated_positions_and_is_per_game() {
    let mut position = Pos::startpos();
    let key = position.hash();
    let mut cache = std::collections::HashMap::new();
    let mut queries = 0;
    let label = runtime::cached_annotation(key, &mut cache, || {
        queries += 1;
        Ok(uci::Label {
            cp_stm: Some(25),
            wdl_stm: Some([400, 300, 300]),
            mate_stm: None,
            nodes: 50000,
        })
    })
    .unwrap();
    for mv in ["g1f3", "g8f6", "f3g1", "f6g8"] {
        position.apply_uci(mv).unwrap();
    }
    assert_eq!(position.hash(), key);
    let repeated = runtime::cached_annotation(position.hash(), &mut cache, || {
        panic!("Repeated annotation must not query Stockfish");
    })
    .unwrap();
    assert_eq!(queries, 1);
    assert_eq!(label.cp_stm, repeated.cp_stm);
    assert_eq!(label.wdl_stm, repeated.wdl_stm);
    position.apply_uci("g1f3").unwrap();
    assert_ne!(position.hash(), key);
    runtime::cached_annotation(position.hash(), &mut cache, || {
        queries += 1;
        Ok(label.clone())
    })
    .unwrap();
    assert_eq!(queries, 2);
    let mut next_game = std::collections::HashMap::new();
    runtime::cached_annotation(key, &mut next_game, || {
        queries += 1;
        Ok(label.clone())
    })
    .unwrap();
    assert_eq!(queries, 3);
}
#[test]
fn failed_annotation_queries_are_not_cached() {
    let mut cache = std::collections::HashMap::new();
    assert!(runtime::cached_annotation(1, &mut cache, || Err(error("failed teacher"))).is_err());
    assert!(cache.is_empty());
}

#[test]
fn label_scale_is_opt_in_validated_and_reproduces_default_labels() {
    for w in 0..=1000 {
        assert_eq!(
            score_units::from_wdl([w, 0, 1000 - w]),
            score_units::from_wdl_scaled([w, 0, 1000 - w], 1.0)
        );
    }
    assert_eq!(score_units::from_wdl_scaled([750, 0, 250], 0.5), 220);
    assert_eq!(
        score_units::chance_scaled(200, 0.5),
        score_units::chance(400)
    );
    let path = temp_dataset("label-scale-args");
    fs::create_dir(&path).unwrap();
    let net = path.join("net.bin");
    fs::write(&net, b"net").unwrap();
    for bad in ["0", "-1", "NaN", "inf", "101"] {
        assert!(
            Config::from_args(vec![
                "--net".into(),
                net.to_string_lossy().into_owned(),
                "--label-scale".into(),
                bad.into()
            ])
            .is_err()
        );
    }
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn default_disagreement_is_identical_to_explicit_unit_scale() {
    assert_eq!(
        score_units::disagreement(200, 20),
        score_units::disagreement_scaled(200, 20, 1.0)
    );
}

#[test]
fn trainer_accepts_explicit_raw_relabel_cap_and_rejects_invalid_map() {
    let path = temp_dataset("raw-label-trainer");
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join("COMPLETE"), "complete").unwrap();
    let file = path.join("positions-00.txt");
    fs::write(&file, format!("{} | 1500 | 0.5\n", Pos::startpos().board())).unwrap();
    let mut meta = serde_json::json!({
        "schema":3,"score_units":"raw-sf-calibrated-to-leela-cap-v1",
        "relabelled_training_only":true,"policy":{"label_scale":1.0},
        "label_transform":{"input":"raw_stockfish_cp_white","output":"leela_cp",
            "mode":"monotone","cap":2500,
            "knots":[{"input_cp":-999,"leela_cp":-2000},
                     {"input_cp":999,"leela_cp":2000}]}
    });
    fs::write(
        path.join("metadata.json"),
        serde_json::to_vec(&meta).unwrap(),
    )
    .unwrap();
    drop(text_data::PreparedText::new(&[file.to_str().unwrap()]));
    meta["label_transform"]["knots"][1]["leela_cp"] = serde_json::json!(-3000);
    fs::write(
        path.join("metadata.json"),
        serde_json::to_vec(&meta).unwrap(),
    )
    .unwrap();
    assert!(
        std::panic::catch_unwind(|| text_data::PreparedText::new(&[file.to_str().unwrap()]))
            .is_err()
    );
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn cap_report_uses_only_committed_rows_and_prints_percent() {
    let path = temp_dataset("cap-report");
    fs::create_dir_all(&path).unwrap();
    let committed = "stockfish_cp_white\tother\n1000\tx\n17\ty\n";
    fs::write(
        path.join("scores-00.tsv"),
        format!("{committed}-1000\tuncommitted\n"),
    )
    .unwrap();
    fs::write(
        path.join("checkpoint.json"),
        serde_json::to_vec(&serde_json::json!({"lengths":[0,committed.len(),0,0]})).unwrap(),
    )
    .unwrap();
    assert_eq!(runtime::label_cap_counts(&path, 1000).unwrap(), (1, 2));
    assert!(
        runtime::summary_text(&serde_json::json!({"label_cap_share":0.5}))
            .contains("Share of rows at label cap: 50.000000%")
    );
    fs::remove_dir_all(path).unwrap();
}
