//! Coach4 self-play plus independent Stockfish relabelling. No engine defaults change.
mod audit;
mod pgn;
mod runtime;
mod score_units;
mod store;
mod uci;

use crate::{
    coach2_search::{pos::JsMove, Pos, Search},
    nnue::Network,
};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
fn error(message: impl Into<String>) -> Box<dyn Error + Send + Sync> {
    std::io::Error::other(message.into()).into()
}

#[derive(Clone, Debug)]
pub struct Config {
    pub pgn: Option<PathBuf>,
    pub minutes: Option<f64>,
    pub max_positions: Option<u64>,
    pub bench: bool,
    pub resume: bool,
    pub explicit: HashSet<String>,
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
    pub disagreement_wdl: i32,
    pub label_scale: f64,
}

fn resolved_net(best_file: &Path) -> Result<PathBuf> {
    let data = fs::read_to_string(best_file)
        .map_err(|e| error(format!("Cannot read BEST_NET {}: {e}", best_file.display())))?;
    let name = data
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .ok_or_else(|| error(format!("BEST_NET {} has no net path", best_file.display())))?
        .trim_matches('"');
    let parent = best_file.parent().unwrap_or(Path::new("."));
    let source = parent
        .parent()
        .and_then(Path::parent)
        .unwrap_or(Path::new("."));
    for p in [
        parent.join(name),
        PathBuf::from(name),
        source.join(name),
        source.join("coach4/trainer").join(name),
        Path::new("coach4/trainer").join(name),
    ] {
        if p.is_file() {
            return p
                .canonicalize()
                .map_err(|e| error(format!("Cannot resolve net {}: {e}", p.display())));
        }
    }
    Err(error(format!(
        "BEST_NET {}: net not found: {name}",
        best_file.display()
    )))
}

impl Config {
    pub fn parse() -> Result<Self> {
        let args = command_args()?;
        Self::from_args(args)
    }
    fn from_args(args: Vec<String>) -> Result<Self> {
        let allowed = [
            "--pgn",
            "--minutes",
            "--max-positions",
            "--bench",
            "--resume",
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
            "--disagreement-wdl",
            "--label-scale",
        ];
        let mut map = HashMap::new();
        let mut weighted = false;
        let mut weight_explicit = None;
        let mut it = args.into_iter();
        while let Some(flag) = it.next() {
            if flag == "--weight-disagreement" || flag == "--no-weight" {
                let enabled = flag == "--weight-disagreement";
                if weight_explicit.is_some_and(|previous| previous != enabled) {
                    return Err(error(
                        "Choose --weight-disagreement or --no-weight, not both",
                    ));
                }
                weighted = enabled;
                weight_explicit = Some(enabled);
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
            Some(n) => PathBuf::from(n)
                .canonicalize()
                .map_err(|e| error(format!("Cannot resolve net {n}: {e}")))?,
            None => resolved_net(Path::new(&value("--best-net", "coach4/pack/BEST_NET.txt")))?,
        };
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        if map.contains_key("--bench") && map.contains_key("--minutes") {
            return Err(error("Choose --bench or --minutes, not both"));
        }
        if map.contains_key("--resume") && map.contains_key("--out") {
            return Err(error(
                "--resume supplies the existing output folder; omit --out",
            ));
        }
        let minutes = map
            .get("--bench")
            .or_else(|| map.get("--minutes"))
            .map(|v| v.parse::<f64>())
            .transpose()?;
        let max_positions = map
            .get("--max-positions")
            .map(|v| v.parse::<u64>())
            .transpose()?;
        if minutes.is_some_and(|v| !v.is_finite() || v <= 0.0 || v > 525600.0)
            || max_positions == Some(0)
        {
            return Err(error("Minutes/max-positions must be finite and positive"));
        }
        let out: PathBuf = map
            .get("--resume")
            .cloned()
            .unwrap_or_else(|| value("--out", &format!(r"G:\nnue-data\selfplay\run-{stamp}")))
            .into();
        let mut explicit: HashSet<String> = map.keys().cloned().collect();
        if weight_explicit.is_some() {
            explicit.insert("--weight-disagreement".into());
        }
        if weight_explicit == Some(false) {
            explicit.insert("--no-weight".into());
        }
        let c = Self {
            pgn: map.get("--pgn").map(PathBuf::from),
            minutes,
            max_positions,
            bench: map.contains_key("--bench"),
            resume: map.contains_key("--resume"),
            explicit,
            net,
            book: if map.contains_key("--resume") && !map.contains_key("--book") {
                out.join("book.snapshot.uci")
            } else {
                value("--book", r"G:\nnue-data\8moves_v3.pgn").into()
            },
            stockfish: value("--stockfish", "stockfish").into(),
            out,
            threads: value("--threads", "18").parse()?,
            games: value(
                "--games",
                if minutes.is_some() || max_positions.is_some() {
                    "18446744073709551615"
                } else {
                    "1000"
                },
            )
            .parse()?,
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
            disagreement_wdl: value("--disagreement-wdl", "10").parse()?,
            label_scale: value("--label-scale", "1").parse()?,
        };
        if !c.label_scale.is_finite() || !(0.01..=100.0).contains(&c.label_scale) {
            return Err(error("--label-scale must be finite and within 0.01..100"));
        }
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
            || !(0..=100).contains(&c.disagreement_wdl)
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
                "Book lines must contain exactly 16 legal standard-start plies",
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
    key: u64,
    fen: String,
    mv: String,
    ply: usize,
    coach: i32,
    nodes: u64,
}

struct Game {
    start_sf_white: i32,
    sampling_stop_ply: Option<usize>,
    samples: Vec<Sample>,
    coach_after: Vec<Option<i32>>,
    result: Option<u8>,
    reason: &'static str,
    line: usize,
    random_plies: usize,
    moves: Vec<String>,
    visited_nodes: u64,
    coach_ms: f64,
    searches: u64,
}

fn game(
    c: &Config,
    book: &[Vec<String>],
    net: Arc<Network>,
    id: u64,
    stop: &AtomicBool,
    mut start_ok: impl FnMut(&Pos) -> Result<bool>,
) -> Result<Game> {
    let mut rng = Rng(c.seed ^ id.wrapping_mul(0xd1342543de82ef95));
    let mut start = None;
    for _ in 0..128 {
        let line = rng.index(book.len());
        let random_plies = rng.index(3);
        let mut pos = Pos::startpos();
        let mut moves = book[line].clone();
        let mut previous_tactical = false;
        for mv in &moves {
            let legal = pos.find_uci(mv).ok_or_else(|| error("Illegal book move"))?;
            previous_tactical = legal.is_capture() || legal.is_promotion();
            pos.apply_uci(mv).map_err(|e| error(e.0))?;
        }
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
        if valid && pos.has_legal_move() && !pos.is_rule_draw() && start_ok(&pos)? {
            start = Some((pos, moves, line, random_plies, previous_tactical));
            break;
        }
    }
    let (pos, mut moves, line, actual_random, mut previous_tactical) =
        start.ok_or_else(|| error("No nonterminal randomized opening after 128 attempts"))?;
    let mut search = Search::new(pos, c.hash);
    search.set_network(Some(net));
    let mut samples = Vec::new();
    let mut coach_after = vec![None; moves.len()];
    let (mut win_sign, mut win_count, mut draw_count) = (0, 0, 0);
    let mut visited_nodes = 0;
    let mut coach_ms = 0.0;
    let mut searches = 0;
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
        let timer = Instant::now();
        let out = search.best_move_nodes(c.nodes);
        coach_ms += timer.elapsed().as_secs_f64() * 1000.0;
        searches += 1;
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
        if let Some(previous) = coach_after.last_mut() {
            *previous = Some(cp);
        }
        if quiet_sample(&search.pos, &mv, previous_tactical, cp, out.completed_depth) {
            samples.push(Sample {
                key: search.pos.hash(),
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
        coach_after.push(None);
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
        start_sf_white: 0,
        sampling_stop_ply: None,
        samples,
        coach_after,
        result,
        reason,
        line,
        random_plies: actual_random,
        moves,
        visited_nodes,
        coach_ms,
        searches,
    })
}

fn result_string(result: u8) -> &'static str {
    ["0.0", "0.5", "1.0"][result as usize]
}

pub fn bullet_line(fen: &str, score_white: i32, result_white: u8) -> Result<String> {
    Pos::from_fen(fen).map_err(|e| error(e.0))?;
    if score_white.abs() > score_units::CAP || result_white > 2 {
        return Err(error("Invalid training target"));
    }
    Ok(format!(
        "{fen} | {score_white} | {}",
        result_string(result_white)
    ))
}

pub fn run(c: Config) -> Result<()> {
    runtime::run(c)
}

fn command_args() -> Result<Vec<String>> {
    match std::env::var("COACH_DATAGEN_ARGS") {
        Ok(json) => Ok(serde_json::from_str(&json)?),
        Err(_) => Ok(std::env::args().skip(1).collect()),
    }
}
pub fn run_cli() -> Result<()> {
    let args = command_args()?;
    if args.first().is_some_and(|a| a == "--audit-teacher") {
        return audit::run(&args);
    }
    if args.iter().any(|a| a == "--leela-scale-audit") {
        let exe = std::env::current_exe()?;
        let beside = exe.parent().unwrap_or(Path::new("."));
        let helper = [
            beside.join("leela_scale_audit.py"),
            PathBuf::from("coach4/datagen/leela_scale_audit.py"),
        ]
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| {
            error("Cannot find leela_scale_audit.py beside executable or in repository")
        })?;
        let status = Command::new("python")
            .arg(helper)
            .env("COACH_AUDIT_DATAGEN", &exe)
            .args(args)
            .status()?;
        if !status.success() {
            return Err(error(
                "Leela scale audit failed; no training data was changed",
            ));
        }
        Ok(())
    } else {
        runtime::run(Config::from_args(args)?)
    }
}

#[cfg(test)]
mod tests;
