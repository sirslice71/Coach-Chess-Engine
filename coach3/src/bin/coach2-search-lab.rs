//! Fixed-depth probe for the isolated Coach2 search port.
//!
//! Reads tab-separated jobs on stdin: `id<TAB>fen|startpos<TAB>uci moves<TAB>depth`
//! and prints one JSON object per job with the released search's observables.
//!
//! `--clock` reads `session<TAB>id<TAB>fen|startpos<TAB>uci moves<TAB>go tokens`
//! and prints the released clock policy's plan for each `go` without searching.
//! Consecutive rows with the same session share UCI session state.
//!
//! `--vclock` reads `id<TAB>fen|startpos<TAB>uci moves<TAB>go tokens<TAB>ms per node<TAB>clock base ms<TAB>hash MB`
//! and runs each `go` in a fresh UCI session with Telemetry on, on a test
//! clock that reads `base + nodes * ms per node`, as the released fallback
//! fixtures did. It prints the `go` output lines, the node count,
//! `partialAdoptions` and `stabilityFactor`.
use coach_engine::coach2_search::clock::{
    complexity_multiplier, tracked_full_move_number, ClockSession, ClockSettings, GoPlan, RootFacts,
};
use coach_engine::coach2_search::search::VirtualClock;
use coach_engine::coach2_search::uci::UciSession;
use coach_engine::coach2_search::{Options, Pos, Search, DEFAULT_HASH_MB};
use std::io::{self, BufRead, Write};

fn num(value: f64) -> String {
    if value.is_finite() {
        format!("{value}")
    } else {
        "null".to_string()
    }
}

fn opt(value: Option<f64>) -> String {
    value.map_or("null".to_string(), num)
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

fn clock_main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut current: Option<(String, ClockSession)> = None;
    for line in stdin.lock().lines() {
        let line = line.expect("stdin");
        let line = line.strip_suffix('\r').unwrap_or(&line);
        if line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 5 || !valid_id(fields[0]) || !valid_id(fields[1]) {
            eprintln!("expected session, id, fen, moves, go tokens: {line}");
            std::process::exit(2);
        }
        if current.as_ref().is_none_or(|(name, _)| name != fields[0]) {
            current = Some((
                fields[0].to_string(),
                ClockSession::new(ClockSettings::default()),
            ));
        }
        let session = &mut current.as_mut().expect("session").1;
        let fen = if fields[2] == "startpos" {
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
        } else {
            fields[2]
        };
        let mut pos = Pos::from_fen(fen).unwrap_or_else(|e| panic!("{}: {e:?}", fields[1]));
        let start_full: f64 = fen
            .split_whitespace()
            .nth(5)
            .and_then(|t| t.parse().ok())
            .unwrap_or_else(|| panic!("{}: fullmove field", fields[1]));
        let start_white = pos.white_to_move();
        let moves: Vec<&str> = fields[3].split_whitespace().collect();
        for mv in &moves {
            pos.apply_uci(mv)
                .unwrap_or_else(|e| panic!("{}: {e:?}", fields[1]));
        }
        let full = tracked_full_move_number(start_full, start_white, moves.len());
        let tokens: Vec<&str> = fields[4].split_whitespace().collect();
        let plan = session.plan(&pos, full, &tokens);
        let facts = RootFacts::from_pos(&pos, full);
        let own_time = tokens
            .iter()
            .position(|t| {
                *t == if facts.white_to_move {
                    "wtime"
                } else {
                    "btime"
                }
            })
            .and_then(|i| tokens.get(i + 1))
            .and_then(|t| coach_engine::coach2_search::clock::js_parse_int(t))
            .filter(|v| *v != 0.0)
            .unwrap_or(0.0);
        let (kind, depth, alloc, hard, soft, gate_min, gate_stop, mate) = match plan {
            GoPlan::NoLegalMoves => ("none", None, None, None, None, None, None, false),
            GoPlan::Unsupported => ("unsupported", None, None, None, None, None, None, false),
            GoPlan::Depth(d) => (
                "depth",
                Some(f64::from(d)),
                None,
                None,
                None,
                None,
                None,
                false,
            ),
            GoPlan::DepthOne { mate_in_one } => (
                "depth1",
                Some(1.0),
                None,
                None,
                None,
                None,
                None,
                mate_in_one,
            ),
            GoPlan::Clock {
                alloc,
                hard_ms,
                soft_ms,
                gate_min_clock_ms,
                gate_min_stop_ms,
                ..
            } => (
                "clock",
                Some(64.0),
                Some(alloc),
                Some(hard_ms),
                Some(soft_ms),
                Some(gate_min_clock_ms),
                gate_min_stop_ms,
                false,
            ),
            GoPlan::Movetime { alloc, hard_ms } => (
                "movetime",
                Some(64.0),
                Some(alloc),
                Some(hard_ms),
                None,
                None,
                None,
                false,
            ),
        };
        writeln!(
            out,
            "{{\"id\":\"{}\",\"plan\":\"{}\",\"depth\":{},\"alloc\":{},\"hard\":{},\"soft\":{},\"gateMin\":{},\"gateMinStop\":{},\"mateInOne\":{},\"fullmove\":{},\"material\":{},\"inCheck\":{},\"legal\":{},\"captures\":{},\"multiplier\":{},\"startClock\":{}}}",
            fields[1], kind, opt(depth), opt(alloc), opt(hard), opt(soft), opt(gate_min), opt(gate_stop), mate,
            num(full), num(facts.total_material), facts.in_check, num(facts.legal_move_count),
            num(facts.capture_count), num(complexity_multiplier(&facts, own_time)), num(session.game_start_clock_ms)
        )
        .expect("stdout");
    }
}

fn vclock_main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let line = line.expect("stdin");
        let line = line.strip_suffix('\r').unwrap_or(&line);
        if line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 7 || !valid_id(fields[0]) {
            eprintln!(
                "expected id, fen, moves, go tokens, ms per node, clock base, hash MB: {line}"
            );
            std::process::exit(2);
        }
        let parse = |i: usize| -> f64 {
            fields[i]
                .parse()
                .unwrap_or_else(|_| panic!("{}: field {i}", fields[0]))
        };
        let hash_mb: usize = fields[6].parse().expect("hash MB");
        let mut session = UciSession::new(hash_mb);
        let position = if fields[2].trim().is_empty() {
            format!("position fen {}", fields[1])
        } else {
            format!("position fen {} moves {}", fields[1], fields[2])
        };
        let mut setup = Vec::new();
        for command in [
            "uci",
            "setoption name OpeningVariety value false",
            "setoption name Telemetry value true",
            // The released clock: clock-lead off (it is on by default in coach2-uci now).
            "setoption name ClockLeadExtension value false",
            "isready",
            "ucinewgame",
            position.as_str(),
        ] {
            setup.extend(session.handle_line(command));
        }
        if setup.iter().any(|l| l.starts_with("bestmove")) {
            panic!("{}: setup refused: {setup:?}", fields[0]);
        }
        session.virtual_clock = Some(VirtualClock {
            base_ms: parse(5),
            ms_per_node: parse(4),
        });
        let lines = session.handle_line(&format!("go {}", fields[3]));
        let search = session.search();
        let lines: Vec<String> = lines.iter().map(|l| format!("\"{l}\"")).collect();
        writeln!(
            out,
            "{{\"id\":\"{}\",\"lines\":[{}],\"nodes\":{},\"partialAdoptions\":{},\"stabilityFactor\":{}}}",
            fields[0],
            lines.join(","),
            search.stats.nodes,
            search.stats.partial_adoptions,
            opt(search.stability_factor)
        )
        .expect("stdout");
    }
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--clock") => {
            clock_main();
            return;
        }
        Some("--vclock") => {
            vclock_main();
            return;
        }
        _ => {}
    }
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let line = line.expect("stdin");
        let line = line.strip_suffix('\r').unwrap_or(&line);
        if line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 4 {
            eprintln!("expected 4 tab-separated fields: {line}");
            std::process::exit(2);
        }
        if !fields[0]
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        {
            eprintln!(
                "job ids may only use letters, digits, '_', '.' and '-': {}",
                fields[0]
            );
            std::process::exit(2);
        }
        let mut pos = if fields[1] == "startpos" {
            Pos::startpos()
        } else {
            Pos::from_fen(fields[1]).unwrap_or_else(|e| panic!("{}: {e:?}", fields[0]))
        };
        for mv in fields[2].split_whitespace() {
            pos.apply_uci(mv)
                .unwrap_or_else(|e| panic!("{}: {e:?}", fields[0]));
        }
        let depth: i32 = fields[3].parse().expect("depth");
        let mut search = Search::new(pos, DEFAULT_HASH_MB);
        let r = search.best_move(depth, &Options::default());
        let s = r.stats;
        let pv: Vec<String> = r.pv.iter().map(|m| format!("\"{}\"", m.uci())).collect();
        let root: Vec<String> = r
            .root_moves
            .iter()
            .map(|m| {
                let bound = m
                    .bound
                    .map_or("null".to_string(), |b| format!("\"{}\"", b.name()));
                format!("[\"{}\",{},{}]", m.mv.uci(), m.score, bound)
            })
            .collect();
        let best = r
            .best
            .map_or("null".to_string(), |m| format!("\"{}\"", m.uci()));
        writeln!(
            out,
            "{{\"id\":\"{}\",\"best\":{},\"score\":{},\"depth\":{},\"nodes\":{},\"leafNodes\":{},\"cutoffs\":{},\"pv\":[{}],\"root\":[{}],\"stop\":\"{}\",\"stats\":{{\"nullCutoffs\":{},\"lmr\":{},\"see\":{},\"lmp\":{},\"rfp\":{},\"se\":{},\"qtt\":{},\"asp\":{}}}}}",
            fields[0], best, r.score, r.completed_depth, s.nodes, s.leaf_nodes, s.cutoffs,
            pv.join(","), root.join(","), r.stop_reason, s.null_cutoffs, s.lmr_reductions,
            s.see_prunes, s.late_move_prunes, s.reverse_futility_cutoffs, s.singular_tests,
            s.qtt_hits, s.aspiration_researches
        )
        .expect("stdout");
    }
}
