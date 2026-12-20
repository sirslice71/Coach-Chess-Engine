//! Coach4 self-play plus independent Stockfish relabelling. No engine defaults change.
mod uci;

use crate::{
    coach2_search::{pos::JsMove, Pos, Search},
    nnue::Network,
};
use std::{
    collections::HashMap,
    error::Error,
    fs::{self, File, OpenOptions},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use uci::Teacher;

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
fn error(message: impl Into<String>) -> Box<dyn Error + Send + Sync> {
    std::io::Error::other(message.into()).into()
}

#[derive(Clone, Debug)]
pub struct Config {
    pub net: PathBuf,
    pub book: PathBuf,
    pub stockfish: PathBuf,
    pub out: PathBuf,
    pub threads: usize,
    pub games: u64,
    pub nodes: u64,
    pub sf_nodes: u64,
    pub seed: u64,
    pub hash: usize,
    pub max_plies: usize,
    pub win_cp: i32,
    pub win_plies: usize,
    pub draw_cp: i32,
    pub draw_plies: usize,
    pub adjudicate_after: usize,
    pub weight_disagreement: bool,
    pub disagreement_cp: i32,
}

fn resolved_net(best_file: &Path) -> Result<PathBuf> {
    let data = fs::read_to_string(best_file)?;
    let name = data
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .ok_or_else(|| error("BEST_NET.txt has no net path"))?
        .trim_matches('"');
    let parent = best_file.parent().unwrap_or(Path::new("."));
    let source = parent
        .parent()
        .and_then(Path::parent)
        .unwrap_or(Path::new("."));
    for p in [
        PathBuf::from(name),
        parent.join(name),
        source.join(name),
        source.join("coach4/trainer").join(name),
        Path::new("coach4/trainer").join(name),
    ] {
        if p.is_file() {
            return Ok(p.canonicalize()?);
        }
    }
    Err(error(format!("BEST_NET.txt net not found: {name}")))
}

impl Config {
    pub fn parse() -> Result<Self> {
        Self::from_args(std::env::args().skip(1).collect())
    }
    fn from_args(args: Vec<String>) -> Result<Self> {
        let allowed = [
            "--net",
            "--best-net",
            "--book",
            "--stockfish",
            "--out",
            "--threads",
            "--games",
            "--nodes",
            "--sf-nodes",
            "--seed",
            "--hash",
            "--max-plies",
            "--win-cp",
            "--win-plies",
            "--draw-cp",
            "--draw-plies",
            "--adjudicate-after",
            "--disagreement-cp",
        ];
        let mut map = HashMap::new();
        let mut weighted = false;
        let mut it = args.into_iter();
        while let Some(flag) = it.next() {
            if flag == "--weight-disagreement" {
                weighted = true;
                continue;
            }
            if !allowed.contains(&flag.as_str()) {
                return Err(error(format!("Unknown argument {flag}")));
            }
            let value = it
                .next()
                .ok_or_else(|| error(format!("Missing value for {flag}")))?;
            if value.starts_with("--") {
                return Err(error(format!("Missing value for {flag}")));
            }
            if map.insert(flag.clone(), value).is_some() {
                return Err(error(format!("Duplicate argument {flag}")));
            }
        }
        let value =
            |key: &str, default: &str| map.get(key).cloned().unwrap_or_else(|| default.into());
        let net = match map.get("--net") {
            Some(n) => PathBuf::from(n).canonicalize()?,
            None => resolved_net(Path::new(&value("--best-net", "coach4/pack/BEST_NET.txt")))?,
        };
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let c = Self {
            net,
            book: value("--book", r"G:\nnue-data\8moves_v3.pgn").into(),
            stockfish: value("--stockfish", "stockfish").into(),
            out: value("--out", &format!(r"G:\nnue-data\selfplay\run-{stamp}")).into(),
            threads: value("--threads", "18").parse()?,
            games: value("--games", "1000").parse()?,
            nodes: value("--nodes", "5000").parse()?,
            sf_nodes: value("--sf-nodes", "50000").parse()?,
            seed: match map.get("--seed") {
                Some(v) => v.parse()?,
                None => stamp as u64,
            },
            hash: value("--hash", "16").parse()?,
            max_plies: value("--max-plies", "512").parse()?,
            win_cp: value("--win-cp", "1500").parse()?,
            win_plies: value("--win-plies", "8").parse()?,
            draw_cp: value("--draw-cp", "10").parse()?,
            draw_plies: value("--draw-plies", "24").parse()?,
            adjudicate_after: value("--adjudicate-after", "80").parse()?,
            weight_disagreement: weighted,
            disagreement_cp: value("--disagreement-cp", "200").parse()?,
        };
        if !(1..=256).contains(&c.threads)
            || c.games == 0
            || c.nodes == 0
            || c.sf_nodes == 0
            || !(1..=256).contains(&c.hash)
            || !(32..=4096).contains(&c.max_plies)
            || c.win_cp <= 0
            || c.win_plies == 0
            || c.draw_cp < 0
            || c.draw_cp >= c.win_cp
            || c.draw_plies == 0
            || c.disagreement_cp <= 0
        {
            return Err(error("Invalid positive budget/thread/adjudication setting"));
        }
        Ok(c)
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    fn index(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn load_book(path: &Path) -> Result<Vec<Vec<String>>> {
    // The established python-chess PGN parser handles SAN, tags and comments.
    // A .uci file from the same helper can be used without Python at runtime.
    let text = if path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("pgn"))
    {
        let helper = Path::new("coach4/datagen/prepare_book.py");
        let done = Command::new("python").arg(helper).arg(path).output()?;
        if !done.status.success() {
            return Err(error(String::from_utf8_lossy(&done.stderr).into_owned()));
        }
        String::from_utf8(done.stdout)?
    } else {
        fs::read_to_string(path)?
    };
    let mut lines = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let moves: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        if moves.len() != 16 {
            return Err(error(
                "Book lines must contain exactly16 legal standard-start plies",
            ));
        }
        let mut pos = Pos::startpos();
        for mv in &moves {
            pos.apply_uci(mv).map_err(|e| error(e.0))?;
        }
        if !pos.has_legal_move() || pos.is_rule_draw() {
            return Err(error("Book line already terminal"));
        }
        lines.push(moves);
    }
    if lines.is_empty() {
        return Err(error("Empty opening book"));
    }
    Ok(lines)
}

pub fn quiet_sample(pos: &Pos, mv: &JsMove, previous_tactical: bool, cp: i32, depth: i32) -> bool {
    !previous_tactical
        && !pos.in_check()
        && !mv.is_capture()
        && !mv.is_promotion()
        && !mv.is_castle()
        && cp.abs() < 90_000
        && depth > 0
}

struct Sample {
    fen: String,
    mv: String,
    ply: usize,
    coach: i32,
    nodes: u64,
}

struct Game {
    samples: Vec<Sample>,
    result: Option<u8>,
    reason: &'static str,
    line: usize,
    random_plies: usize,
    moves: Vec<String>,
    visited_nodes: u64,
}

fn game(
    c: &Config,
    book: &[Vec<String>],
    net: Arc<Network>,
    id: u64,
    stop: &AtomicBool,
) -> Result<Game> {
    let mut rng = Rng(c.seed ^ id.wrapping_mul(0xd1342543de82ef95));
    let mut start = None;
    for _ in 0..128 {
        let line = rng.index(book.len());
        let random_plies = 4 + rng.index(5);
        let mut pos = Pos::startpos();
        let mut moves = book[line].clone();
        for mv in &moves {
            pos.apply_uci(mv).map_err(|e| error(e.0))?;
        }
        let mut previous_tactical = false;
        let mut valid = true;
        for _ in 0..random_plies {
            let legal = pos.legal_moves();
            if legal.is_empty() || pos.is_rule_draw() {
                valid = false;
                break;
            }
            let mv = legal[rng.index(legal.len())];
            previous_tactical = mv.is_capture() || mv.is_promotion();
            moves.push(mv.uci());
            pos.make(&mv);
        }
        if valid && pos.has_legal_move() && !pos.is_rule_draw() {
            start = Some((pos, moves, line, random_plies, previous_tactical));
            break;
        }
    }
    let (pos, mut moves, line, actual_random, mut previous_tactical) =
        start.ok_or_else(|| error("No nonterminal randomized opening after128 attempts"))?;
    let mut search = Search::new(pos, c.hash);
    search.set_network(Some(net));
    let mut samples = Vec::new();
    let (mut win_sign, mut win_count, mut draw_count) = (0, 0, 0);
    let mut visited_nodes = 0;
    let (result, reason) = loop {
        if stop.load(Ordering::Relaxed) {
            return Err(error("Stopped after another worker failed"));
        }
        if !search.pos.has_legal_move() {
            let result = if search.pos.in_check() {
                if search.pos.white_to_move() {
                    0
                } else {
                    2
                }
            } else {
                1
            };
            break (
                Some(result),
                if search.pos.in_check() {
                    "checkmate"
                } else {
                    "stalemate"
                },
            );
        }
        if search.pos.is_rule_draw() {
            break (Some(1), "rule-draw");
        }
        if moves.len() >= c.max_plies {
            break (None, "unresolved-cap");
        }
        let out = search.best_move_nodes(c.nodes);
        let used = out.stats.nodes + out.stats.leaf_nodes;
        if used > c.nodes {
            return Err(error("Coach exceeded hard node budget"));
        }
        visited_nodes += used;
        let mv = out
            .best
            .ok_or_else(|| error("No move in nonterminal game"))?;
        if !search.pos.legal_moves().iter().any(|m| m.key() == mv.key()) {
            return Err(error("Coach returned illegal move"));
        }
        let cp = out.score; // SearchResult is White-relative, NOT side-to-move.
        if quiet_sample(&search.pos, &mv, previous_tactical, cp, out.completed_depth) {
            samples.push(Sample {
                fen: search.pos.board().to_string(),
                mv: mv.uci(),
                ply: moves.len(),
                coach: cp,
                nodes: used,
            });
        }
        previous_tactical = mv.is_capture() || mv.is_promotion();
        search.pos.make(&mv);
        moves.push(mv.uci());
        // Check actual endings next iteration before any heuristic adjudication.
        if !search.pos.has_legal_move() || search.pos.is_rule_draw() {
            continue;
        }
        if out.completed_depth > 0 && moves.len() >= c.adjudicate_after && cp.abs() < 90_000 {
            let sign = cp.signum();
            if cp.abs() >= c.win_cp {
                if win_sign == sign {
                    win_count += 1;
                } else {
                    win_sign = sign;
                    win_count = 1;
                }
            } else {
                win_count = 0;
            }
            if cp.abs() <= c.draw_cp {
                draw_count += 1;
            } else {
                draw_count = 0;
            }
            if win_count >= c.win_plies {
                break (Some(if sign > 0 { 2 } else { 0 }), "adjudicated-win");
            }
            if draw_count >= c.draw_plies {
                break (Some(1), "adjudicated-draw");
            }
        }
    };
    Ok(Game {
        samples,
        result,
        reason,
        line,
        random_plies: actual_random,
        moves,
        visited_nodes,
    })
}

#[derive(Default, Clone, Debug)]
struct Counts {
    games: u64,
    resolved: u64,
    unresolved: u64,
    positions: u64,
    written: u64,
    teacher_mates: u64,
    score_filtered: u64,
    histogram: [u64; 5],
    coach_nodes: u64,
    sf_nodes: u64,
}
impl Counts {
    fn add(&mut self, b: &Self) {
        self.games += b.games;
        self.resolved += b.resolved;
        self.unresolved += b.unresolved;
        self.positions += b.positions;
        self.written += b.written;
        self.teacher_mates += b.teacher_mates;
        self.score_filtered += b.score_filtered;
        self.coach_nodes += b.coach_nodes;
        self.sf_nodes += b.sf_nodes;
        for (a, v) in self.histogram.iter_mut().zip(b.histogram) {
            *a += v;
        }
    }
}
fn bucket(cp: i32) -> usize {
    match cp {
        0..=49 => 0,
        50..=99 => 1,
        100..=199 => 2,
        200..=399 => 3,
        _ => 4,
    }
}
fn result_string(result: u8) -> &'static str {
    ["0.0", "0.5", "1.0"][result as usize]
}

pub fn bullet_line(fen: &str, score_white: i32, result_white: u8) -> Result<String> {
    Pos::from_fen(fen).map_err(|e| error(e.0))?;
    if score_white.abs() > 10_000 || result_white > 2 {
        return Err(error("Invalid training target"));
    }
    Ok(format!(
        "{fen} | {score_white} | {}",
        result_string(result_white)
    ))
}

fn new_writer(path: PathBuf) -> Result<BufWriter<File>> {
    Ok(BufWriter::new(
        OpenOptions::new().write(true).create_new(true).open(path)?,
    ))
}

fn worker(
    c: &Config,
    book: &[Vec<String>],
    net: Arc<Network>,
    worker_id: usize,
    next: &AtomicU64,
    stop: &AtomicBool,
    sender: mpsc::SyncSender<Counts>,
) -> Result<()> {
    let mut teacher = Teacher::new(&c.stockfish, c.hash)?;
    fs::write(
        c.out.join(format!("teacher-{worker_id:02}.txt")),
        &teacher.name,
    )?;
    let mut text = new_writer(c.out.join(format!("positions-{worker_id:02}.txt")))?;
    let mut side = new_writer(c.out.join(format!("scores-{worker_id:02}.tsv")))?;
    let mut games = new_writer(c.out.join(format!("games-{worker_id:02}.tsv")))?;
    writeln!(side,"game_id\tply\tfen\tmove\tcoach_cp_white\tstockfish_cp_white\tresult_white\tweight\tcoach_nodes\tsf_nodes")?;
    writeln!(
        games,
        "game_id\tresult_white\treason\tbook_line\trandom_plies\tmoves"
    )?;
    loop {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let id = next.fetch_add(1, Ordering::Relaxed);
        if id >= c.games {
            break;
        }
        let played = game(c, book, net.clone(), id, stop)?;
        let mut count = Counts {
            games: 1,
            coach_nodes: played.visited_nodes,
            ..Counts::default()
        };
        writeln!(
            games,
            "{id}\t{}\t{}\t{}\t{}\t{}",
            played.result.map(result_string).unwrap_or("*"),
            played.reason,
            played.line,
            played.random_plies,
            played.moves.join(" ")
        )?;
        if let Some(result) = played.result {
            count.resolved = 1;
            for row in played.samples {
                let label = teacher.label(&row.fen, c.sf_nodes)?;
                count.sf_nodes += label.nodes;
                let Some(cp_stm) = label.cp_stm else {
                    count.teacher_mates += 1;
                    continue;
                };
                let white = row.fen.split_whitespace().nth(1) == Some("w");
                let sf = if white { cp_stm } else { -cp_stm };
                if sf.abs() > 10_000 {
                    count.score_filtered += 1;
                    continue;
                }
                let delta = (row.coach - sf).abs();
                let weight = if c.weight_disagreement && delta >= c.disagreement_cp {
                    2
                } else {
                    1
                };
                let line = bullet_line(&row.fen, sf, result)?;
                for _ in 0..weight {
                    writeln!(text, "{line}")?;
                }
                writeln!(
                    side,
                    "{id}\t{}\t{}\t{}\t{}\t{sf}\t{}\t{weight}\t{}\t{}",
                    row.ply,
                    row.fen,
                    row.mv,
                    row.coach,
                    result_string(result),
                    row.nodes,
                    label.nodes
                )?;
                count.positions += 1;
                count.written += weight;
                count.histogram[bucket(delta)] += 1;
            }
        } else {
            count.unresolved = 1;
        }
        // Only completed, fully labelled games are durable progress.
        text.flush()?;
        side.flush()?;
        games.flush()?;
        sender
            .send(count)
            .map_err(|_| error("Progress channel closed"))?;
    }
    Ok(())
}

fn stats(c: &Counts, seconds: f64, ok: bool) -> String {
    format!("{{\"complete\":{ok},\"games\":{},\"resolved_games\":{},\"unresolved_games\":{},\"positions\":{},\"weighted_rows\":{},\"teacher_mates_skipped\":{},\"score_filtered\":{},\"histogram_0_49_50_99_100_199_200_399_400plus\":{:?},\"coach_nodes\":{},\"sf_nodes\":{},\"seconds\":{seconds:.6},\"positions_per_hour\":{:.2}}}",
        c.games,c.resolved,c.unresolved,c.positions,c.written,c.teacher_mates,c.score_filtered,c.histogram,c.coach_nodes,c.sf_nodes,3600.0*c.positions as f64/seconds.max(0.001))
}

pub fn run(c: Config) -> Result<()> {
    let start = Instant::now();
    let book = Arc::new(load_book(&c.book)?);
    let net_bytes = fs::read(&c.net)?;
    let net =
        Arc::new(Network::from_bytes(&net_bytes, "datagen-best-net").map_err(|e| error(e.0))?);
    fs::create_dir_all(&c.out)?;
    // A run is never appended/relabelled under new settings.
    let _guard = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(c.out.join("INCOMPLETE"))?;
    if fs::read_dir(&c.out)?.count() != 1 {
        return Err(error("Output directory must be empty/new"));
    }
    fs::write(c.out.join("net.snapshot.bin"), net_bytes)?;
    fs::write(
        c.out.join("CONFIG.txt"),
        format!(
            "{c:#?}\nbase={}\n",
            option_env!("COACH_DATAGEN_COMMIT").unwrap_or("unrecorded")
        ),
    )?;
    let c = Arc::new(c);
    let next = Arc::new(AtomicU64::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let (sender, receiver) = mpsc::sync_channel(c.threads * 2);
    let mut handles = Vec::new();
    for worker_id in 0..c.threads.min(c.games as usize) {
        let (c, book, net, next, stop, sender) = (
            c.clone(),
            book.clone(),
            net.clone(),
            next.clone(),
            stop.clone(),
            sender.clone(),
        );
        handles.push(thread::spawn(move || {
            let result = worker(&c, &book, net, worker_id, &next, &stop, sender);
            if result.is_err() {
                stop.store(true, Ordering::Relaxed);
            }
            result
        }));
    }
    drop(sender);
    let mut total = Counts::default();
    let mut last = Instant::now();
    for count in receiver {
        total.add(&count);
        if last.elapsed() >= Duration::from_secs(30) {
            println!(
                "DATAGEN_STATS {}",
                stats(&total, start.elapsed().as_secs_f64(), false)
            );
            last = Instant::now();
        }
    }
    let mut failure = None;
    for handle in handles {
        match handle.join() {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                failure = Some(e);
            }
            Err(_) => {
                failure = Some(error("Worker panicked"));
            }
        }
    }
    let ok = failure.is_none() && total.games == c.games;
    let final_stats = stats(&total, start.elapsed().as_secs_f64(), ok);
    fs::write(c.out.join("stats.json"), &final_stats)?;
    println!("DATAGEN_STATS {final_stats}");
    if let Some(e) = failure {
        return Err(e);
    }
    if !ok {
        return Err(error("Not all requested games completed"));
    }
    fs::write(
        c.out.join("COMPLETE"),
        "All requested games completed; see unresolved_games before training.\n",
    )?;
    drop(_guard);
    fs::remove_file(c.out.join("INCOMPLETE"))?;
    Ok(())
}

#[cfg(test)]
mod tests;
