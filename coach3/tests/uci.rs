use coach_engine::{
    position::parse_move,
    uci::{parse_go, parse_position},
};
use cozy_chess::Board;
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

struct Engine {
    child: Child,
    input: Option<ChildStdin>,
    lines: Receiver<String>,
    reader: Option<JoinHandle<()>>,
}
impl Engine {
    fn new() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_coach"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let stdout = child.stdout.take().unwrap();
        let (tx, lines) = mpsc::channel();
        let reader = thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                if let Ok(line) = line {
                    if tx.send(line).is_err() {
                        break;
                    }
                } else {
                    break;
                }
            }
        });
        Self {
            child,
            input,
            lines,
            reader: Some(reader),
        }
    }
    fn send(&mut self, command: &str) {
        writeln!(self.input.as_mut().unwrap(), "{command}").unwrap();
        self.input.as_mut().unwrap().flush().unwrap();
    }
    fn until(&self, prefix: &str) -> Vec<String> {
        let deadline = Instant::now() + Duration::from_secs(15);
        let mut seen = Vec::new();
        loop {
            let line = self
                .lines
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .unwrap_or_else(|e| panic!("waiting for {prefix}: {e}; received {seen:?}"));
            let done = line.starts_with(prefix);
            seen.push(line);
            if done {
                return seen;
            }
        }
    }
    fn best(&self) -> String {
        self.until("bestmove ")
            .last()
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .to_owned()
    }
    fn wait_exit(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                assert!(status.success());
                break;
            }
            assert!(Instant::now() < deadline, "engine failed to exit");
            thread::sleep(Duration::from_millis(10));
        }
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        self.input.take();
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

#[test]
fn handshake_options_and_ready_are_standard_uci() {
    let mut engine = Engine::new();
    engine.send("uci");
    let lines = engine.until("uciok");
    let name = format!("id name Coach {}", env!("CARGO_PKG_VERSION"));
    assert!(lines.iter().any(|l| *l == name));
    assert!(lines.iter().any(|l| l == "id author Sir Slice"));
    assert!(lines
        .iter()
        .any(|l| l.contains("Threads type spin default 1 min 1 max 1")));
    engine.send("setoption name Hash value 1");
    engine.send("setoption name Clear Hash");
    engine.send("isready");
    engine.until("readyok");
    engine.send("quit");
    engine.wait_exit();
}

#[test]
fn fixed_depth_search_has_legal_bestmove_and_search_info() {
    let mut engine = Engine::new();
    engine.send("position startpos moves e2e4 e7e5");
    engine.send("go depth 3");
    let lines = engine.until("bestmove ");
    assert!(lines.iter().any(|l| l.starts_with("info depth 3 score ")));
    let position = parse_position(&["startpos", "moves", "e2e4", "e7e5"]).unwrap();
    let best = lines.last().unwrap().split_whitespace().nth(1).unwrap();
    assert!(parse_move(position.board(), best).is_ok());
}

#[test]
fn ready_and_stop_work_while_search_runs_and_quit_joins_worker() {
    let mut engine = Engine::new();
    engine.send("go infinite");
    engine.until("info depth 1 ");
    engine.send("isready");
    engine.until("readyok");
    engine.send("stop");
    assert!(parse_move(&Board::default(), &engine.best()).is_ok());
    engine.send("quit");
    engine.wait_exit();
}

#[test]
fn quit_during_search_and_stdin_eof_both_exit_cleanly() {
    for eof in [false, true] {
        let mut engine = Engine::new();
        engine.send("go infinite");
        engine.until("info depth 1 ");
        if eof {
            engine.input.take();
        } else {
            engine.send("quit");
        }
        engine.wait_exit();
    }
}

#[test]
fn infinite_search_waits_for_stop_even_after_a_depth_limit_completes() {
    let mut engine = Engine::new();
    engine.send("go infinite depth 1");
    engine.until("info depth 1 ");
    assert!(matches!(
        engine.lines.recv_timeout(Duration::from_millis(50)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ));
    engine.send("stop");
    assert!(parse_move(&Board::default(), &engine.best()).is_ok());
}

#[test]
fn searchmoves_filters_illegal_entries_and_empty_list_is_safe() {
    let mut engine = Engine::new();
    for command in [
        "go depth 3 searchmoves a2a3 e2e5 z9z9",
        "go searchmoves a2a3 depth 2",
    ] {
        engine.send(command);
        assert_eq!(engine.best(), "a2a3");
    }
    engine.send("go depth 2 searchmoves e2e5");
    assert_eq!(engine.best(), "0000");
}

#[test]
fn standard_castling_notation_is_used_in_both_directions() {
    let mut engine = Engine::new();
    for mv in ["e1g1", "e1c1"] {
        engine.send("position fen r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1");
        engine.send(&format!("go depth 2 searchmoves {mv}"));
        assert_eq!(engine.best(), mv);
    }
    engine.send("position fen r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1 moves e1g1");
    engine.send("d");
    assert!(engine
        .until("info string fen ")
        .last()
        .unwrap()
        .contains("R4RK1"));
}

#[test]
fn invalid_position_is_transactional_but_go_is_fail_closed_until_recovery() {
    let mut engine = Engine::new();
    engine.send("position startpos moves e2e4 e7e5");
    engine.send("position startpos moves d2d4 e7e9");
    engine.until("info string position rejected:");
    engine.send("d");
    engine.until("info string no valid position;");
    for command in ["go depth 2", "go nodes nonsense", "go ponder"] {
        engine.send(command);
        let lines = engine.until("bestmove ");
        assert_eq!(lines.last().unwrap(), "bestmove 0000");
        assert!(!lines.iter().any(|line| line.starts_with("info depth ")));
    }
    engine.send("setoption name Clear Hash");
    engine.send("setoption name Hash value 1");
    engine.send("isready");
    engine.until("readyok");
    engine.send("go depth 1");
    assert_eq!(engine.best(), "0000");
    engine.send("position startpos moves d2d4");
    engine.send("go depth 2");
    let p = parse_position(&["startpos", "moves", "d2d4"]).unwrap();
    assert!(parse_move(p.board(), &engine.best()).is_ok());
    engine.send("position fen 8/8/8/8/8/8/8/8 w - - 0 1");
    engine.until("info string position rejected:");
    engine.send("ucinewgame");
    engine.send("go depth 1");
    assert!(parse_move(&Board::default(), &engine.best()).is_ok());
}

#[test]
fn terminal_position_returns_0000_without_panicking() {
    let mut engine = Engine::new();
    engine.send("position fen 7k/6Q1/6K1/8/8/8/8/8 b - - 0 1");
    engine.send("go depth 3");
    assert_eq!(engine.best(), "0000");
}

#[test]
fn fixed_movetime_and_clock_search_terminate() {
    let mut engine = Engine::new();
    for command in ["go movetime 30", "go wtime 1000 btime 1000 winc 0 binc 0"] {
        let start = Instant::now();
        engine.send(command);
        assert!(parse_move(&Board::default(), &engine.best()).is_ok());
        assert!(start.elapsed() < Duration::from_secs(3));
    }
}

#[test]
fn parsing_limits_preserves_units_side_to_move_and_safety() {
    let board = Board::default();
    let limits = parse_go(&["movetime", "250"], &board, 25).unwrap();
    let expected = if cfg!(feature = "movetime-overhead") {
        225
    } else {
        250
    };
    assert_eq!(limits.hard_time, Some(Duration::from_millis(expected)));
    assert!(limits.soft_time.is_none());
    let limits = parse_go(
        &[
            "wtime",
            "10000",
            "btime",
            "100",
            "winc",
            "100",
            "movestogo",
            "10",
        ],
        &board,
        25,
    )
    .unwrap();
    assert!(limits.hard_time.unwrap() <= Duration::from_millis(9965));
    assert!(limits.soft_time.unwrap() <= limits.hard_time.unwrap());
    assert!(limits.hard_time.unwrap() > Duration::from_millis(100));
    assert!(parse_go(&["depth"], &board, 25).is_err());
    assert!(parse_go(&["mate", "2"], &board, 25).is_err());
    assert!(parse_go(&["depth", "-1"], &board, 25).is_err());
}

#[test]
fn fixed_movetime_reserve_is_opt_in_saturating_and_isolated() {
    let board = Board::default();
    for requested in [0_u64, 1, 10, 25, 26, 250, 1000, u64::MAX] {
        for overhead in [0_u64, 25, 150, 1000, u64::MAX] {
            let text = requested.to_string();
            let limits = parse_go(&["movetime", &text], &board, overhead).unwrap();
            let expected = if cfg!(feature = "movetime-overhead") {
                requested.saturating_sub(overhead)
            } else {
                requested
            };
            assert_eq!(limits.hard_time, Some(Duration::from_millis(expected)));
            assert!(limits.soft_time.is_none());
            assert!(!limits.wait_for_stop);
        }
    }
    let limits = parse_go(&["depth", "4", "nodes", "123"], &board, 1000).unwrap();
    assert_eq!(limits.depth, 4);
    assert_eq!(limits.nodes, Some(123));
    assert!(limits.hard_time.is_none());
    assert!(limits.soft_time.is_none());
    let limits = parse_go(&["infinite", "movetime", "1000"], &board, 25).unwrap();
    assert!(limits.wait_for_stop);
    assert!(limits.hard_time.is_none());
    assert!(limits.soft_time.is_none());
    let limits = parse_go(&["wtime", "10000", "movestogo", "10"], &board, 25).unwrap();
    assert_eq!(limits.soft_time, Some(Duration::from_millis(996)));
    assert_eq!(limits.hard_time, Some(Duration::from_millis(1993)));
}

#[test]
fn exhausted_movetime_reserve_still_returns_a_legal_move_and_exits() {
    let mut engine = Engine::new();
    engine.send("setoption name Move Overhead value 1000");
    for command in ["go movetime 0", "go movetime 1", "go movetime 10"] {
        engine.send(command);
        assert!(parse_move(&Board::default(), &engine.best()).is_ok());
    }
    engine.send("quit");
    engine.wait_exit();
}

#[test]
fn repeated_launch_search_quit_leaves_no_engine_process() {
    for _ in 0..5 {
        let mut engine = Engine::new();
        engine.send("go depth 1");
        engine.best();
        engine.send("quit");
        engine.wait_exit();
    }
}

#[test]
fn high_halfmove_fens_use_the_requested_position_and_preserve_displayed_counter() {
    let mut engine = Engine::new();
    for clock in [101_u64, 120, 150, 1000, u64::MAX] {
        let fen = format!("8/8/8/8/8/5K1k/8/7R b - - {clock} 80");
        engine.send(&format!("position fen {fen}"));
        engine.send("d");
        assert_eq!(
            engine.until("info string fen ").last().unwrap(),
            &format!("info string fen {fen}")
        );
        engine.send("go depth 2");
        assert_eq!(engine.best(), "0000");
    }
    let fen = "4k3/8/8/8/8/8/8/R3K3 w - - 120 90";
    engine.send(&format!("position fen {fen}"));
    engine.send("go depth 2");
    let normalized: Board = "4k3/8/8/8/8/8/8/R3K3 w - - 100 90".parse().unwrap();
    assert!(parse_move(&normalized, &engine.best()).is_ok());
    engine.send(&format!("position fen {fen} moves a1a2"));
    engine.send("d");
    let displayed = engine.until("info string fen ");
    assert!(displayed.last().unwrap().contains("121 90"));
}

#[test]
fn rejected_position_during_search_stops_old_worker_and_requires_recovery() {
    let mut engine = Engine::new();
    engine.send("position startpos");
    engine.send("go infinite");
    engine.until("info depth 1 ");
    engine.send("position fen 8/8/8/8/8/8/8/8 w - - 0 1");
    let lines = engine.until("info string position rejected:");
    assert_eq!(
        lines
            .iter()
            .filter(|line| line.starts_with("bestmove "))
            .count(),
        1
    );
    engine.send("go infinite");
    assert_eq!(engine.best(), "0000");
    engine.send("position startpos");
    engine.send("go depth 1");
    assert!(parse_move(&Board::default(), &engine.best()).is_ok());
}

#[test]
fn high_counter_normalization_does_not_make_illegal_positions_valid() {
    let mut engine = Engine::new();
    for fen in [
        "8/8/8/8/8/8/8/8 w - - 101 1",
        "7k/8/5QK1/8/8/8/8/8 w - - 120 1",
        "r3k2r/p1ppqpb1/bn2pnp1/2pPN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 101 1",
        "4k3/8/8/8/8/8/8/R3K3 w - - 18446744073709551616 1",
    ] {
        engine.send(&format!("position fen {fen}"));
        engine.until("info string position rejected:");
        engine.send("go depth 1");
        assert_eq!(engine.best(), "0000");
    }
}
