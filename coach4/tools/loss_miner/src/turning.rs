//! Turning points of Coach's lost games (`loss_miner --turning-points`).
//!
//! For every game Coach lost, a UCI reference engine (Stockfish) scores each
//! position from Coach's first own move to the end at a small node count.
//! The Coach move after which Coach's expected score fell most is the turning
//! point; that move's before and after positions are scored again at a larger
//! node count, with the reference's best move. One row per lost game goes to a
//! CSV file and an EPD test set, and a summary by opponent and phase is printed.

use super::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

struct Opts {
    pgns: Vec<PathBuf>,
    prefixes: Vec<String>,
    engine: String,
    quick_nodes: u64,
    deep_nodes: u64,
    jobs: usize,
    hash_mb: usize,
    csv: PathBuf,
    epd: PathBuf,
    summary: Option<PathBuf>,
    max_games: Option<usize>,
    blunder_drop: f64,
}

/// A lost game, with where it came from.
struct LostGame {
    file: String,
    index: usize,
    game: PgnGame,
    coach: Color,
    coach_name: String,
    opponent: String,
}

#[derive(Clone, Debug)]
struct Row {
    file: String,
    index: usize,
    round: String,
    coach_name: String,
    opponent: String,
    coach_color: &'static str,
    ply: usize,
    move_number: u32,
    phase: &'static str,
    fen: String,
    played_san: String,
    played_uci: String,
    best_san: String,
    best_uci: String,
    before: Score,
    after: Score,
    exp_before: f64,
    exp_after: f64,
    drop: f64,
    kind: &'static str,
    time_left: Option<f64>,
    time_used: Option<f64>,
    coach_own: String,
}

/// A score from Coach's point of view.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Score {
    Cp(i32),
    /// Mate in n moves: positive when Coach mates, negative when Coach is mated.
    Mate(i32),
}

impl Score {
    fn text(self) -> String {
        match self {
            Score::Cp(cp) => cp.to_string(),
            Score::Mate(m) if m >= 0 => format!("M{m}"),
            Score::Mate(m) => format!("-M{}", -m),
        }
    }
    fn negate(self) -> Self {
        match self {
            Score::Cp(cp) => Score::Cp(-cp),
            Score::Mate(m) => Score::Mate(-m),
        }
    }
}

/// Coach's expected score (win 1, draw 0.5) from a reference score. Stockfish
/// 19's normalised centipawns put about a 50% win chance at +100, so a logistic
/// with a 250 cp scale (+100 gives 0.72, +300 gives 0.94) is used.
fn expected(s: Score) -> f64 {
    match s {
        Score::Cp(cp) => 1.0 / (1.0 + 10f64.powf(-(cp as f64) / 250.0)),
        Score::Mate(m) if m > 0 => 1.0,
        Score::Mate(m) if m < 0 => 0.0,
        // "mate 0": the side to move is mated.
        Score::Mate(_) => 0.0,
    }
}

fn usage() -> String {
    "usage: loss_miner --turning-points (--pgn FILE | --pgn-dir DIR)... --engine STOCKFISH.exe \
     [--coach-prefix coach] [--coach-prefix clocklead-] [--quick-nodes 150000] [--deep-nodes 3000000] \
     [--jobs 8] [--hash 64] [--csv turning-points.csv] [--epd turning-points.epd] [--summary summary.txt] \
     [--max-games N] [--blunder-drop 0.15]"
        .to_string()
}

fn find_pgns(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    let mut entries: Vec<_> = fs::read_dir(dir)?.filter_map(Result::ok).collect();
    entries.sort_by_key(|e| e.path());
    for e in entries {
        let p = e.path();
        if p.is_dir() {
            find_pgns(&p, out)?;
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pgn")) {
            // The 2-game clock checks (check.pgn) are not part of a match.
            if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("check.pgn")) {
                continue;
            }
            out.push(p);
        }
    }
    Ok(())
}

fn parse_opts(args: Vec<String>) -> Result<Opts, String> {
    let mut o = Opts {
        pgns: Vec::new(),
        prefixes: Vec::new(),
        engine: String::new(),
        quick_nodes: 150_000,
        deep_nodes: 3_000_000,
        jobs: 8,
        hash_mb: 64,
        csv: PathBuf::from("turning-points.csv"),
        epd: PathBuf::from("turning-points.epd"),
        summary: None,
        max_games: None,
        blunder_drop: 0.15,
    };
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        let mut val = |name: &str| it.next().ok_or_else(|| format!("missing value for {name}"));
        match a.as_str() {
            "--pgn" => o.pgns.push(PathBuf::from(val("--pgn")?)),
            "--pgn-dir" => {
                let d = PathBuf::from(val("--pgn-dir")?);
                if d.is_dir() {
                    find_pgns(&d, &mut o.pgns).map_err(|e| format!("{}: {e}", d.display()))?;
                } else {
                    eprintln!("Note: {} is not a folder; skipped.", d.display());
                }
            }
            "--coach-prefix" => o.prefixes.push(val("--coach-prefix")?.to_ascii_lowercase()),
            "--engine" => o.engine = val("--engine")?,
            "--quick-nodes" => o.quick_nodes = val("--quick-nodes")?.parse().map_err(|e| format!("--quick-nodes: {e}"))?,
            "--deep-nodes" => o.deep_nodes = val("--deep-nodes")?.parse().map_err(|e| format!("--deep-nodes: {e}"))?,
            "--jobs" => o.jobs = val("--jobs")?.parse().map_err(|e| format!("--jobs: {e}"))?,
            "--hash" => o.hash_mb = val("--hash")?.parse().map_err(|e| format!("--hash: {e}"))?,
            "--csv" => o.csv = PathBuf::from(val("--csv")?),
            "--epd" => o.epd = PathBuf::from(val("--epd")?),
            "--summary" => o.summary = Some(PathBuf::from(val("--summary")?)),
            "--max-games" => o.max_games = Some(val("--max-games")?.parse().map_err(|e| format!("--max-games: {e}"))?),
            "--blunder-drop" => o.blunder_drop = val("--blunder-drop")?.parse().map_err(|e| format!("--blunder-drop: {e}"))?,
            other => return Err(format!("unknown flag {other}\n{}", usage())),
        }
    }
    if o.pgns.is_empty() {
        return Err(format!("no PGN files given or found\n{}", usage()));
    }
    if o.engine.is_empty() {
        return Err(format!("--engine is required\n{}", usage()));
    }
    if o.prefixes.is_empty() {
        o.prefixes = vec!["coach".to_string(), "clocklead-".to_string()];
    }
    o.jobs = o.jobs.max(1);
    Ok(o)
}

fn is_coach(name: &str, prefixes: &[String]) -> bool {
    let n = name.to_ascii_lowercase();
    prefixes.iter().any(|p| n.starts_with(p.as_str()))
}

/// The game, if Coach played exactly one side and lost.
fn lost_game(file: &str, index: usize, g: PgnGame, prefixes: &[String]) -> Option<LostGame> {
    let w = is_coach(&g.white, prefixes);
    let b = is_coach(&g.black, prefixes);
    if w == b {
        return None;
    }
    let (coach, lost) = if w { (Color::White, g.result == "0-1") } else { (Color::Black, g.result == "1-0") };
    if !lost {
        return None;
    }
    let (coach_name, opponent) = if w { (g.white.clone(), g.black.clone()) } else { (g.black.clone(), g.white.clone()) };
    Some(LostGame { file: file.to_string(), index, game: g, coach, coach_name, opponent })
}

fn is_book(comment: &Option<String>) -> bool {
    comment.as_deref().is_some_and(|c| c.to_ascii_lowercase().contains("book"))
}

/// Seconds used, from a fastchess comment such as "{+0.31/14 0.212s}".
fn time_used(comment: &Option<String>) -> Option<f64> {
    let c = comment.as_deref()?;
    let inner = c.trim().trim_start_matches('{').trim_end_matches('}');
    inner
        .split_whitespace()
        .filter_map(|t| t.strip_suffix('s'))
        .filter_map(|t| t.parse::<f64>().ok())
        .next_back()
}

fn parse_tc(tc: &str) -> Option<(f64, f64)> {
    let (base, inc) = tc.split_once('+')?;
    Some((base.trim().parse().ok()?, inc.trim().parse().ok()?))
}

fn phase_of(pos: &Position, ply: usize) -> &'static str {
    let mut phase = 0;
    for p in pos.board.iter().flatten() {
        phase += match p.kind {
            PieceKind::Knight | PieceKind::Bishop => 1,
            PieceKind::Rook => 2,
            PieceKind::Queen => 4,
            _ => 0,
        };
    }
    if phase <= 8 {
        "endgame"
    } else if ply < 30 && phase >= 20 {
        "opening"
    } else {
        "middlegame"
    }
}

fn uci_of(m: Move) -> String {
    let mut s = format!("{}{}", sq_to_alg(m.from), sq_to_alg(m.to));
    if let Some(p) = m.promo {
        s.push(match p {
            PieceKind::Queen => 'q',
            PieceKind::Rook => 'r',
            PieceKind::Bishop => 'b',
            _ => 'n',
        });
    }
    s
}

fn move_from_uci(pos: &Position, uci: &str) -> Option<Move> {
    generate_legal_moves(pos).into_iter().find(|m| uci_of(*m) == uci)
}

fn letter(k: PieceKind) -> &'static str {
    match k {
        PieceKind::Knight => "N",
        PieceKind::Bishop => "B",
        PieceKind::Rook => "R",
        PieceKind::Queen => "Q",
        PieceKind::King => "K",
        PieceKind::Pawn => "",
    }
}

/// Standard algebraic notation of a legal move.
fn to_san(pos: &Position, m: Move) -> String {
    let Some(piece) = pos.board[m.from as usize] else { return uci_of(m) };
    let mut s = String::new();
    if m.is_castle {
        s.push_str(if m.to % 8 == 6 { "O-O" } else { "O-O-O" });
    } else {
        let capture = pos.board[m.to as usize].is_some() || m.is_ep;
        if piece.kind == PieceKind::Pawn {
            if capture {
                s.push_str(&sq_to_alg(m.from)[0..1]);
            }
        } else {
            s.push_str(letter(piece.kind));
            let others: Vec<Move> = generate_legal_moves(pos)
                .into_iter()
                .filter(|o| o.to == m.to && o.from != m.from && pos.board[o.from as usize].map(|p| p.kind) == Some(piece.kind))
                .collect();
            if !others.is_empty() {
                let same_file = others.iter().any(|o| o.from % 8 == m.from % 8);
                let same_rank = others.iter().any(|o| o.from / 8 == m.from / 8);
                let from = sq_to_alg(m.from);
                if !same_file {
                    s.push_str(&from[0..1]);
                } else if !same_rank {
                    s.push_str(&from[1..2]);
                } else {
                    s.push_str(&from);
                }
            }
        }
        if capture {
            s.push('x');
        }
        s.push_str(&sq_to_alg(m.to));
        if let Some(p) = m.promo {
            s.push('=');
            s.push_str(letter(p));
        }
    }
    let next = apply_move(pos, m);
    if in_check(&next, next.side) {
        s.push(if generate_legal_moves(&next).is_empty() { '#' } else { '+' });
    }
    s
}

/// One search: the score from the side to move and the best move.
fn analyse(eng: &mut UciEngine, pos: &Position, nodes: u64) -> Result<(RefScore, String), String> {
    eng.send(&format!("position fen {}", to_fen(pos))).map_err(|e| e.to_string())?;
    eng.send(&format!("go nodes {nodes}")).map_err(|e| e.to_string())?;
    let deadline = Instant::now() + Duration::from_secs(180);
    let mut last = RefScore::Cp(0);
    loop {
        let rem = deadline.saturating_duration_since(Instant::now());
        if rem.is_zero() {
            let _ = eng.send("stop");
            eng.drain_until_bestmove(Duration::from_secs(2));
            return Err("reference engine timeout".to_string());
        }
        let Ok(line) = eng.rx.recv_timeout(rem) else {
            return Err("reference engine stopped answering".to_string());
        };
        let t = line.trim();
        if t.starts_with("info ") && !t.contains(" lowerbound") && !t.contains(" upperbound") {
            let toks: Vec<&str> = t.split_whitespace().collect();
            for i in 0..toks.len().saturating_sub(2) {
                if toks[i] == "score" {
                    if toks[i + 1] == "cp" {
                        if let Ok(v) = toks[i + 2].parse::<i32>() {
                            last = RefScore::Cp(v);
                        }
                    } else if toks[i + 1] == "mate" {
                        if let Ok(v) = toks[i + 2].parse::<i32>() {
                            last = RefScore::Mate(v);
                        }
                    }
                }
            }
        } else if let Some(rest) = t.strip_prefix("bestmove") {
            return Ok((last, rest.split_whitespace().next().unwrap_or("").to_string()));
        }
    }
}

fn new_game(eng: &mut UciEngine) -> Result<(), String> {
    eng.send("ucinewgame").map_err(|e| e.to_string())?;
    eng.send("isready").map_err(|e| e.to_string())?;
    eng.wait_for("readyok", Duration::from_secs(30)).map_err(|e| e.to_string())
}

/// The score of a position from Coach's point of view, with the best move.
fn coach_score(eng: &mut UciEngine, pos: &Position, coach: Color, nodes: u64, restarts: &mut usize) -> Result<(Score, String), String> {
    if generate_legal_moves(pos).is_empty() {
        // Game over on the board: checkmate (the side to move lost) or stalemate.
        let s = if !in_check(pos, pos.side) {
            Score::Cp(0)
        } else if pos.side == coach {
            Score::Cp(-10_000)
        } else {
            Score::Cp(10_000)
        };
        return Ok((s, String::new()));
    }
    let r = match analyse(eng, pos, nodes) {
        Ok(r) => r,
        Err(_) => {
            *restarts += 1;
            eng.restart()?;
            new_game(eng)?;
            analyse(eng, pos, nodes)?
        }
    };
    let stm = match r.0 {
        RefScore::Cp(cp) => Score::Cp(cp),
        RefScore::Mate(m) => Score::Mate(m),
    };
    Ok((if pos.side == coach { stm } else { stm.negate() }, r.1))
}

struct Ply {
    pos: Position,
    mv: Move,
    san: String,
    book: bool,
    used: Option<f64>,
    own: Option<ScoreComment>,
}

/// Plays the game through; None if a move does not parse.
fn replay(g: &PgnGame) -> Option<(Vec<Ply>, Position)> {
    let mut pos = match &g.fen_tag {
        Some(f) => parse_fen(f).ok()?,
        None => startpos(),
    };
    let mut plies = Vec::new();
    for m in &g.moves {
        let mv = resolve_san_move(&pos, &m.san).ok()?;
        let next = apply_move(&pos, mv);
        plies.push(Ply { pos: pos.clone(), mv, san: m.san.clone(), book: is_book(&m.comment), used: time_used(&m.comment), own: m.score });
        pos = next;
    }
    Some((plies, pos))
}

fn mine_game(lg: &LostGame, o: &Opts, eng: &mut UciEngine, restarts: &mut usize) -> Result<Option<Row>, String> {
    let Some((plies, last_pos)) = replay(&lg.game) else { return Err("a move did not parse".to_string()) };
    let coach_moves: Vec<usize> = (0..plies.len()).filter(|&i| plies[i].pos.side == lg.coach && !plies[i].book).collect();
    let Some(&first) = coach_moves.first() else { return Ok(None) };
    // Coach's clock before each of its own moves.
    let tc = lg.game.tags.get("TimeControl").and_then(|t| parse_tc(t));
    let mut clock = std::collections::HashMap::new();
    if let Some((base, inc)) = tc {
        let mut left = base;
        for &k in &coach_moves {
            clock.insert(k, left);
            left = left - plies[k].used.unwrap_or(0.0) + inc;
        }
    }
    new_game(eng)?;
    // Quick scores of every position from Coach's first own move to the end.
    let mut quick: Vec<Score> = Vec::with_capacity(plies.len() + 1 - first);
    for p in &plies[first..] {
        quick.push(coach_score(eng, &p.pos, lg.coach, o.quick_nodes, restarts)?.0);
    }
    quick.push(coach_score(eng, &last_pos, lg.coach, o.quick_nodes, restarts)?.0);
    let at = |i: usize| quick[i - first];
    let mut best: Option<(usize, f64)> = None;
    let mut best_alive: Option<(usize, f64)> = None;
    for &k in &coach_moves {
        let d = expected(at(k)) - expected(at(k + 1));
        if !matches!(best, Some((_, bd)) if d <= bd) {
            best = Some((k, d));
        }
        if expected(at(k)) >= 0.2 && !matches!(best_alive, Some((_, bd)) if d <= bd) {
            best_alive = Some((k, d));
        }
    }
    let (k, lost_early) = match best_alive {
        Some((k, _)) => (k, false),
        None => (best.map(|b| b.0).unwrap_or(first), true),
    };
    // A deeper look at the chosen move.
    let after_pos = if k + 1 < plies.len() { plies[k + 1].pos.clone() } else { last_pos.clone() };
    let (before, best_uci) = coach_score(eng, &plies[k].pos, lg.coach, o.deep_nodes, restarts)?;
    let (after, _) = coach_score(eng, &after_pos, lg.coach, o.deep_nodes, restarts)?;
    let (eb, ea) = (expected(before), expected(after));
    let drop = eb - ea;
    let played_uci = uci_of(plies[k].mv);
    let best_move = move_from_uci(&plies[k].pos, &best_uci);
    let kind = if lost_early {
        "lost before Coach's first move"
    } else if best_uci == played_uci || drop < 0.05 {
        "no clear mistake"
    } else if drop >= o.blunder_drop {
        "blunder"
    } else {
        "gradual"
    };
    let own = match plies[k].own {
        Some(ScoreComment::Cp(cp)) => cp.to_string(),
        Some(ScoreComment::Mate(m)) if m >= 0 => format!("M{m}"),
        Some(ScoreComment::Mate(m)) => format!("-M{}", -m),
        None => String::new(),
    };
    Ok(Some(Row {
        file: lg.file.clone(),
        index: lg.index,
        round: lg.game.tags.get("Round").cloned().unwrap_or_default(),
        coach_name: lg.coach_name.clone(),
        opponent: lg.opponent.clone(),
        coach_color: if lg.coach == Color::White { "white" } else { "black" },
        ply: k + 1,
        move_number: plies[k].pos.fullmove,
        phase: phase_of(&plies[k].pos, k),
        fen: to_fen(&plies[k].pos),
        played_san: plies[k].san.clone(),
        played_uci,
        best_san: best_move.map(|m| to_san(&plies[k].pos, m)).unwrap_or_default(),
        best_uci,
        before,
        after,
        exp_before: eb,
        exp_after: ea,
        drop,
        kind,
        time_left: clock.get(&k).copied(),
        time_used: plies[k].used,
        coach_own: own,
    }))
}

fn csv_field(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn opt_secs(v: Option<f64>) -> String {
    v.map(|x| format!("{x:.2}")).unwrap_or_default()
}

pub(crate) fn run(args: Vec<String>) -> Result<(), Box<dyn std::error::Error>> {
    let o = parse_opts(args)?;
    // The reference engine's name, checked once before any work.
    let probe = UciEngine::spawn_with_hash(&o.engine, 1, o.hash_mb).map_err(|e| format!("could not start {}: {e}", o.engine))?;
    let id_name = probe.id_name.clone();
    let mut probe = probe;
    probe.kill_and_wait();
    println!("Reference engine: {id_name} ({})", o.engine);

    let mut games: Vec<LostGame> = Vec::new();
    let mut read = 0usize;
    for path in &o.pgns {
        let name = path.display().to_string();
        let f = fs::File::open(path).map_err(|e| format!("{name}: {e}"))?;
        let mut index = 0usize;
        stream_pgn_games(BufReader::new(f), |g| {
            index += 1;
            read += 1;
            if let Some(lg) = lost_game(&name, index, g, &o.prefixes) {
                games.push(lg);
            }
        })?;
    }
    if let Some(n) = o.max_games {
        games.truncate(n);
    }
    println!("{} PGN files, {read} games, {} lost by Coach.", o.pgns.len(), games.len());
    if games.is_empty() {
        return Err("no games lost by Coach in these PGNs (check --coach-prefix)".into());
    }

    let games = Arc::new(games);
    let next = Arc::new(AtomicUsize::new(0));
    let done = Arc::new(AtomicUsize::new(0));
    let results: Arc<Mutex<Vec<Option<Row>>>> = Arc::new(Mutex::new(vec![None; games.len()]));
    let failures = Arc::new(Mutex::new(Vec::<String>::new()));
    let restarts_total = Arc::new(AtomicUsize::new(0));
    let start = Instant::now();
    let mut handles = Vec::new();
    for _ in 0..o.jobs.min(games.len()) {
        let (games, next, done, results, failures, restarts_total) =
            (games.clone(), next.clone(), done.clone(), results.clone(), failures.clone(), restarts_total.clone());
        let engine = o.engine.clone();
        let (quick_nodes, deep_nodes, hash_mb, blunder_drop) = (o.quick_nodes, o.deep_nodes, o.hash_mb, o.blunder_drop);
        handles.push(thread::spawn(move || {
            let local = Opts {
                pgns: Vec::new(),
                prefixes: Vec::new(),
                engine: engine.clone(),
                quick_nodes,
                deep_nodes,
                jobs: 1,
                hash_mb,
                csv: PathBuf::new(),
                epd: PathBuf::new(),
                summary: None,
                max_games: None,
                blunder_drop,
            };
            let mut eng = match UciEngine::spawn_with_hash(&engine, 1, hash_mb) {
                Ok(e) => e,
                Err(e) => {
                    failures.lock().unwrap().push(format!("could not start the reference engine: {e}"));
                    return;
                }
            };
            loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                if i >= games.len() {
                    break;
                }
                let mut restarts = 0usize;
                match mine_game(&games[i], &local, &mut eng, &mut restarts) {
                    Ok(row) => results.lock().unwrap()[i] = row,
                    Err(e) => failures.lock().unwrap().push(format!("{} game {}: {e}", games[i].file, games[i].index)),
                }
                restarts_total.fetch_add(restarts, Ordering::SeqCst);
                done.fetch_add(1, Ordering::SeqCst);
            }
            eng.kill_and_wait();
        }));
    }
    let total = games.len();
    let mut last_print = Instant::now();
    while handles.iter().any(|h| !h.is_finished()) {
        thread::sleep(Duration::from_millis(500));
        if last_print.elapsed() >= Duration::from_secs(30) {
            last_print = Instant::now();
            let d = done.load(Ordering::SeqCst);
            let secs = start.elapsed().as_secs_f64();
            let eta = if d > 0 { secs / d as f64 * (total - d) as f64 / 60.0 } else { 0.0 };
            println!("  {d} of {total} games ({:.0} min so far, about {:.0} min left)", secs / 60.0, eta);
        }
    }
    for h in handles {
        let _ = h.join();
    }

    let rows: Vec<Row> = results.lock().unwrap().iter().flatten().cloned().collect();
    // CSV
    if let Some(dir) = o.csv.parent() {
        if !dir.as_os_str().is_empty() {
            fs::create_dir_all(dir)?;
        }
    }
    let mut w = BufWriter::new(fs::File::create(&o.csv)?);
    writeln!(
        w,
        "file,game,round,coach,opponent,coach_color,ply,move_number,phase,fen,played_san,played_uci,sf_best_san,sf_best_uci,\
         sf_before_coach_view,sf_after_coach_view,expected_before,expected_after,expected_drop,kind,coach_time_left_s,coach_time_used_s,coach_own_score"
    )?;
    for r in &rows {
        let fields = [
            csv_field(&r.file),
            r.index.to_string(),
            csv_field(&r.round),
            csv_field(&r.coach_name),
            csv_field(&r.opponent),
            r.coach_color.to_string(),
            r.ply.to_string(),
            r.move_number.to_string(),
            r.phase.to_string(),
            csv_field(&r.fen),
            csv_field(&r.played_san),
            r.played_uci.clone(),
            csv_field(&r.best_san),
            r.best_uci.clone(),
            r.before.text(),
            r.after.text(),
            format!("{:.3}", r.exp_before),
            format!("{:.3}", r.exp_after),
            format!("{:.3}", r.drop),
            csv_field(r.kind),
            opt_secs(r.time_left),
            opt_secs(r.time_used),
            csv_field(&r.coach_own),
        ];
        writeln!(w, "{}", fields.join(","))?;
    }
    w.flush()?;
    // EPD: the positions with a real mistake, the reference's move as "bm".
    if let Some(dir) = o.epd.parent() {
        if !dir.as_os_str().is_empty() {
            fs::create_dir_all(dir)?;
        }
    }
    let mut e = BufWriter::new(fs::File::create(&o.epd)?);
    let mut epd_count = 0usize;
    for (n, r) in rows.iter().enumerate() {
        if r.kind != "blunder" && r.kind != "gradual" {
            continue;
        }
        if r.best_san.is_empty() {
            continue;
        }
        let epd4: Vec<&str> = r.fen.split_whitespace().take(4).collect();
        writeln!(
            e,
            "{} bm {}; id \"loss.{:05}\"; c0 \"played {}, expected score {:.2} to {:.2}, vs {}, {}\";",
            epd4.join(" "),
            r.best_san,
            n + 1,
            r.played_san,
            r.exp_before,
            r.exp_after,
            r.opponent.replace('"', "'"),
            r.phase
        )?;
        epd_count += 1;
    }
    e.flush()?;

    // Summary
    let mut s = Vec::new();
    s.push(format!(
        "Turning points of Coach's lost games: {} games lost, {} rows, {} in the EPD set. Reference: {id_name}, {} nodes per position, {} at the turning point.",
        total,
        rows.len(),
        epd_count,
        o.quick_nodes,
        o.deep_nodes
    ));
    s.push(format!("Time: {:.0} min, {} engine restarts.", start.elapsed().as_secs_f64() / 60.0, restarts_total.load(Ordering::SeqCst)));
    let mut kinds: Vec<(&str, usize)> = Vec::new();
    for k in ["blunder", "gradual", "no clear mistake", "lost before Coach's first move"] {
        kinds.push((k, rows.iter().filter(|r| r.kind == k).count()));
    }
    s.push(format!("Kinds: {}", kinds.iter().map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", ")));
    s.push(String::new());
    s.push("By opponent (games lost, blunders, average drop in expected score, Coach's average clock at the turning point):".to_string());
    let mut opps: Vec<String> = rows.iter().map(|r| r.opponent.clone()).collect();
    opps.sort();
    opps.dedup();
    for op in &opps {
        let rs: Vec<&Row> = rows.iter().filter(|r| &r.opponent == op).collect();
        let blunders = rs.iter().filter(|r| r.kind == "blunder").count();
        let avg_drop = rs.iter().map(|r| r.drop).sum::<f64>() / rs.len() as f64;
        let clocks: Vec<f64> = rs.iter().filter_map(|r| r.time_left).collect();
        let clock = if clocks.is_empty() { "-".to_string() } else { format!("{:.1} s", clocks.iter().sum::<f64>() / clocks.len() as f64) };
        s.push(format!("  {op}: {} lost, {blunders} blunders, average drop {avg_drop:.2}, clock {clock}", rs.len()));
    }
    s.push(String::new());
    s.push("By phase of the turning point:".to_string());
    for ph in ["opening", "middlegame", "endgame"] {
        let rs: Vec<&Row> = rows.iter().filter(|r| r.phase == ph).collect();
        let blunders = rs.iter().filter(|r| r.kind == "blunder").count();
        s.push(format!("  {ph}: {} games, {blunders} blunders", rs.len()));
    }
    let low_clock = rows.iter().filter(|r| r.time_left.is_some_and(|t| t < 1.0)).count();
    s.push(format!("Turning points with Coach under 1 second on its clock: {low_clock}"));
    let fails = failures.lock().unwrap().clone();
    if !fails.is_empty() {
        s.push(format!("Games not read ({}): {}", fails.len(), fails.iter().take(5).cloned().collect::<Vec<_>>().join("; ")));
    }
    s.push(format!("CSV: {}", o.csv.display()));
    s.push(format!("EPD: {}", o.epd.display()));
    for line in &s {
        println!("{line}");
    }
    if let Some(p) = &o.summary {
        fs::write(p, s.join("\n") + "\n")?;
    }
    Ok(())
}

#[cfg(test)]
mod turning_tests {
    use super::*;

    #[test]
    fn san_of_common_moves() {
        let pos = startpos();
        let m = move_from_uci(&pos, "g1f3").unwrap();
        assert_eq!(to_san(&pos, m), "Nf3");
        let pos = parse_fen("r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3").unwrap();
        let m = move_from_uci(&pos, "f1b5").unwrap();
        assert_eq!(to_san(&pos, m), "Bb5");
        // Scholar's mate.
        let pos = parse_fen("r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 4 4").unwrap();
        let m = move_from_uci(&pos, "h5f7").unwrap();
        assert_eq!(to_san(&pos, m), "Qxf7#");
        // Two knights can reach d2: the file tells them apart.
        let pos = parse_fen("4k3/8/8/8/8/5N2/8/1N2K3 w - - 0 1").unwrap();
        let m = move_from_uci(&pos, "b1d2").unwrap();
        assert_eq!(to_san(&pos, m), "Nbd2");
        let pos = parse_fen("4k3/P7/8/8/8/8/8/4K3 w - - 0 1").unwrap();
        let m = move_from_uci(&pos, "a7a8q").unwrap();
        assert_eq!(to_san(&pos, m), "a8=Q+");
    }

    #[test]
    fn fastchess_comments() {
        assert_eq!(time_used(&Some("{+0.31/14 0.212s}".to_string())), Some(0.212));
        assert_eq!(time_used(&Some("{book}".to_string())), None);
        assert!(is_book(&Some("{book}".to_string())));
        assert_eq!(parse_tc("8+0.1"), Some((8.0, 0.1)));
    }

    #[test]
    fn lost_games_only() {
        let pgn = "[White \"clocklead-on\"]\n[Black \"Mantissa\"]\n[Result \"0-1\"]\n\n1. e4 {book} e5 {book} 0-1\n\n\
                   [White \"Mantissa\"]\n[Black \"coach4-a7109845\"]\n[Result \"0-1\"]\n\n1. e4 e5 0-1\n\n\
                   [White \"tuned\"]\n[Black \"current\"]\n[Result \"1-0\"]\n\n1. e4 e5 1-0\n";
        let mut games = Vec::new();
        stream_pgn_games(BufReader::new(pgn.as_bytes()), |g| games.push(g)).unwrap();
        let prefixes = vec!["coach".to_string(), "clocklead-".to_string()];
        let lost: Vec<LostGame> = games.into_iter().enumerate().filter_map(|(i, g)| lost_game("x", i + 1, g, &prefixes)).collect();
        assert_eq!(lost.len(), 1);
        assert_eq!(lost[0].opponent, "Mantissa");
        assert_eq!(lost[0].coach, Color::White);
    }

    #[test]
    fn expected_score_shape() {
        assert!((expected(Score::Cp(0)) - 0.5).abs() < 1e-9);
        assert!(expected(Score::Cp(100)) > 0.7 && expected(Score::Cp(100)) < 0.75);
        assert_eq!(expected(Score::Mate(3)), 1.0);
        assert_eq!(expected(Score::Mate(-3)), 0.0);
    }
}
