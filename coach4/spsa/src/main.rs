//! Coach 4.0 search re-tune: SPSA over the engine's `Tune_*` UCI options,
//! playing game pairs with fastchess (the same scheme as Fishtest's SPSA).
//!
//! Usage: coach4-spsa <config file>
//!
//! Config lines (`#` starts a note):
//!   engine <re-tune build exe>      net <EvalFile>       fastchess <exe>
//!   book <8moves_v3.pgn>            tc 8+0.08            concurrency 18
//!   pairs 18 (game pairs per round) games 40000 (whole run)
//!   hash 16                         work <folder for state and results>
//!   param <NAME> <c_end>            (one per setting; min, max and the
//!                                    starting value come from the engine)
//!
//! Each round: every setting moves by +c or -c at random; "plus" plays
//! "minus" for `pairs` game pairs; each setting then moves towards the side
//! that scored better. State is saved after every round in `work`, so the
//! run can be stopped (Ctrl+C) and started again. Results: TUNE-RESULTS.txt
//! and history.csv in `work`.
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

const ALPHA: f64 = 0.602;
const GAMMA: f64 = 0.101;
const R_END: f64 = 0.002;

struct Param {
    name: String,
    min: f64,
    max: f64,
    start: f64,
    c_end: f64,
    theta: f64,
}

struct Config {
    engine: PathBuf,
    net: Option<String>,
    fastchess: PathBuf,
    book: PathBuf,
    tc: String,
    concurrency: u32,
    pairs: u32,
    games: u64,
    hash: u32,
    work: PathBuf,
    params: Vec<(String, f64)>,
}

fn fail(msg: impl AsRef<str>) -> ! {
    eprintln!("coach4-spsa: {}", msg.as_ref());
    std::process::exit(1);
}

fn read_config(path: &Path) -> Config {
    let text = fs::read_to_string(path)
        .unwrap_or_else(|e| fail(format!("cannot read {}: {e}", path.display())));
    let mut kv: BTreeMap<String, String> = BTreeMap::new();
    let mut params = Vec::new();
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let (key, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let rest = rest.trim();
        if key == "param" {
            let mut it = rest.split_whitespace();
            let name = it
                .next()
                .unwrap_or_else(|| fail(format!("bad param line: {raw}")));
            let c: f64 = it
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or_else(|| fail(format!("bad param line: {raw}")));
            params.push((name.to_string(), c));
        } else {
            kv.insert(key.to_string(), rest.to_string());
        }
    }
    let get = |k: &str| {
        kv.get(k)
            .cloned()
            .unwrap_or_else(|| fail(format!("config has no {k} line")))
    };
    let num = |k: &str, d: u64| {
        kv.get(k).map_or(d, |v| {
            v.parse().unwrap_or_else(|_| fail(format!("bad {k}: {v}")))
        })
    };
    if params.is_empty() {
        fail("config has no param lines");
    }
    let tc = kv.get("tc").cloned().unwrap_or_else(|| "8+0.08".into());
    let ok_tc = tc
        .split_once('+')
        .is_some_and(|(a, b)| a.parse::<f64>().is_ok() && b.parse::<f64>().is_ok());
    if !ok_tc {
        fail(format!("tc must look like 8+0.08, not {tc}"));
    }
    Config {
        engine: PathBuf::from(get("engine")),
        net: kv.get("net").cloned().filter(|s| !s.is_empty()),
        fastchess: PathBuf::from(get("fastchess")),
        book: PathBuf::from(get("book")),
        tc,
        concurrency: num("concurrency", 18) as u32,
        pairs: num("pairs", 18) as u32,
        games: num("games", 40000),
        hash: num("hash", 16) as u32,
        work: PathBuf::from(get("work")),
        params,
    }
}

/// min, max and default of each `Tune_` option, from the engine's `uci`.
fn engine_options(engine: &Path) -> BTreeMap<String, (f64, f64, f64)> {
    let mut child = Command::new(engine)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap_or_else(|e| fail(format!("cannot start {}: {e}", engine.display())));
    let mut stdin = child.stdin.take().expect("stdin");
    stdin.write_all(b"uci\n").ok();
    stdin.flush().ok();
    let mut out = BTreeMap::new();
    let reader = BufReader::new(child.stdout.take().expect("stdout"));
    for line in reader.lines() {
        let Ok(line) = line else { break };
        if line.trim() == "uciok" {
            break;
        }
        let t: Vec<&str> = line.split_whitespace().collect();
        // option name Tune_X type spin default D min A max B
        if t.len() >= 11 && t[0] == "option" && t[2].starts_with("Tune_") && t[4] == "spin" {
            let f = |k: &str| {
                t.iter()
                    .position(|w| *w == k)
                    .and_then(|i| t.get(i + 1))
                    .and_then(|v| v.parse::<f64>().ok())
            };
            if let (Some(d), Some(a), Some(b)) = (f("default"), f("min"), f("max")) {
                out.insert(t[2].trim_start_matches("Tune_").to_string(), (a, b, d));
            }
        }
    }
    stdin.write_all(b"quit\n").ok();
    drop(stdin);
    let _ = child.wait();
    out
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

struct State {
    round: u64,
    rng: u64,
    thetas: BTreeMap<String, f64>,
    wins: u64,
    losses: u64,
    draws: u64,
}

fn load_state(path: &Path) -> Option<State> {
    let text = fs::read_to_string(path).ok()?;
    let mut s = State {
        round: 0,
        rng: 0,
        thetas: BTreeMap::new(),
        wins: 0,
        losses: 0,
        draws: 0,
    };
    for line in text.lines() {
        let t: Vec<&str> = line.split_whitespace().collect();
        match t.as_slice() {
            ["round", v] => s.round = v.parse().ok()?,
            ["rng", v] => s.rng = v.parse().ok()?,
            ["wld", w, l, d] => {
                s.wins = w.parse().ok()?;
                s.losses = l.parse().ok()?;
                s.draws = d.parse().ok()?;
            }
            ["theta", n, v] => {
                s.thetas.insert((*n).to_string(), v.parse().ok()?);
            }
            _ => {}
        }
    }
    Some(s)
}

fn save_text(path: &Path, text: &str) {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text).unwrap_or_else(|e| fail(format!("cannot write {}: {e}", tmp.display())));
    fs::rename(&tmp, path)
        .unwrap_or_else(|e| fail(format!("cannot write {}: {e}", path.display())));
}

/// True while another match or a training run is using the PC.
fn pc_busy() -> Option<String> {
    if !cfg!(windows) {
        return None;
    }
    let out = Command::new("tasklist")
        .args(["/FO", "CSV", "/NH"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
    for name in ["fastchess.exe", "coach4-trainer.exe"] {
        if text.contains(&format!("\"{name}\"")) {
            return Some(name.to_string());
        }
    }
    None
}

fn engine_args(cfg: &Config, name: &str, values: &[(String, i64)]) -> Vec<String> {
    let mut a = vec![
        "-engine".to_string(),
        format!("cmd={}", cfg.engine.display()),
        format!("name={name}"),
    ];
    if let Some(net) = &cfg.net {
        a.push(format!("option.EvalFile={net}"));
    }
    for (n, v) in values {
        a.push(format!("option.Tune_{n}={v}"));
    }
    a
}

fn play(
    cfg: &Config,
    plus: &[(String, i64)],
    minus: &[(String, i64)],
    seed: u64,
) -> Option<(u64, u64, u64)> {
    let dir = cfg.work.join("round");
    fs::create_dir_all(&dir).ok();
    let _ = fs::remove_file(dir.join("config.json"));
    let mut args = engine_args(cfg, "plus", plus);
    args.extend(engine_args(cfg, "minus", minus));
    args.extend([
        "-each".to_string(),
        "proto=uci".into(),
        format!("tc={}", cfg.tc),
        format!("option.Hash={}", cfg.hash),
        "option.OpeningVariety=false".into(),
        "-openings".into(),
        format!("file={}", cfg.book.display()),
        "format=pgn".into(),
        "order=random".into(),
        "-srand".into(),
        seed.to_string(),
        "-games".into(),
        "2".into(),
        "-repeat".into(),
        "-rounds".into(),
        cfg.pairs.to_string(),
        "-concurrency".into(),
        cfg.concurrency.to_string(),
    ]);
    let out = Command::new(&cfg.fastchess)
        .args(&args)
        .current_dir(&dir)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .unwrap_or_else(|e| fail(format!("cannot start {}: {e}", cfg.fastchess.display())));
    let text = String::from_utf8_lossy(&out.stdout);
    let mut last = None;
    for line in text.lines() {
        if let Some(rest) = line.trim().strip_prefix("Games: ") {
            let num = |key: &str| {
                rest.split(", ")
                    .find_map(|part| part.strip_prefix(key))
                    .and_then(|v| v.split_whitespace().next())
                    .and_then(|v| v.parse::<u64>().ok())
            };
            let games = rest
                .split(',')
                .next()
                .and_then(|v| v.trim().parse::<u64>().ok());
            if let (Some(g), Some(w), Some(l), Some(d)) =
                (games, num("Wins: "), num("Losses: "), num("Draws: "))
            {
                if w + l + d == g {
                    last = Some((w, l, d));
                }
            }
        }
    }
    if last.is_none() {
        fs::write(cfg.work.join("last-fastchess-output.txt"), text.as_bytes()).ok();
    }
    last
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        fail("usage: coach4-spsa <config file>");
    }
    let cfg = read_config(Path::new(&args[1]));
    fs::create_dir_all(&cfg.work)
        .unwrap_or_else(|e| fail(format!("cannot make {}: {e}", cfg.work.display())));
    let options = engine_options(&cfg.engine);
    if options.is_empty() {
        fail(format!(
            "{} has no Tune_ options: build it with the coach4-tune feature",
            cfg.engine.display()
        ));
    }
    let state_path = cfg.work.join("state.txt");
    let state = load_state(&state_path);
    let mut params: Vec<Param> = cfg
        .params
        .iter()
        .map(|(name, c_end)| {
            let &(min, max, start) = options
                .get(name)
                .unwrap_or_else(|| fail(format!("the engine has no Tune_{name} option")));
            let theta = state
                .as_ref()
                .and_then(|s| s.thetas.get(name).copied())
                .unwrap_or(start);
            Param {
                name: name.clone(),
                min,
                max,
                start,
                c_end: *c_end,
                theta,
            }
        })
        .collect();
    let rounds = (cfg.games / (2 * u64::from(cfg.pairs))).max(1);
    let big_a = 0.1 * rounds as f64;
    let (mut round, mut rng, mut wins, mut losses, mut draws) = match &state {
        Some(s) => (s.round, Rng(s.rng.max(1)), s.wins, s.losses, s.draws),
        None => (0, Rng(0x9E37_79B9_7F4A_7C15), 0, 0, 0),
    };
    if round > 0 {
        println!("Resuming after round {round} of {rounds}.");
    }
    let history = cfg.work.join("history.csv");
    if !history.exists() {
        let head: Vec<String> = params.iter().map(|p| p.name.clone()).collect();
        fs::write(
            &history,
            format!("round,wins,losses,draws,{}\n", head.join(",")),
        )
        .ok();
    }
    let started = Instant::now();
    let rounds_at_start = round;
    while round < rounds {
        let mut waited = false;
        while let Some(what) = pc_busy() {
            if !waited {
                println!("{what} is running; waiting for it to finish before the next round ...");
                waited = true;
            }
            sleep(Duration::from_secs(300));
        }
        let k = (round + 1) as f64;
        let mut plus = Vec::new();
        let mut minus = Vec::new();
        let mut deltas = Vec::new();
        let mut cks = Vec::new();
        for p in &params {
            let c = p.c_end * (rounds as f64).powf(GAMMA);
            let ck = c / k.powf(GAMMA);
            let delta = if rng.next() & 1 == 1 { 1.0 } else { -1.0 };
            let up = (p.theta + ck * delta).clamp(p.min, p.max).round() as i64;
            let down = (p.theta - ck * delta).clamp(p.min, p.max).round() as i64;
            plus.push((p.name.clone(), up));
            minus.push((p.name.clone(), down));
            deltas.push(delta);
            cks.push(ck);
        }
        let seed = rng.next() % 1_000_000_000;
        let Some((w, l, d)) = play(&cfg, &plus, &minus, seed) else {
            fail(format!(
                "fastchess gave no result in round {} (its output is in {}). Check fastchess, the book and the engine, then start again.",
                round + 1,
                cfg.work.join("last-fastchess-output.txt").display()
            ));
        };
        let result = w as f64 - l as f64;
        for (i, p) in params.iter_mut().enumerate() {
            let a_end = R_END * p.c_end * p.c_end;
            let a = a_end * (big_a + rounds as f64).powf(ALPHA);
            let ak = a / (big_a + k).powf(ALPHA);
            let ck = cks[i];
            p.theta = (p.theta + ak / ck * result * deltas[i]).clamp(p.min, p.max);
        }
        round += 1;
        wins += w;
        losses += l;
        draws += d;
        let mut st = format!(
            "round {round}\nrng {}\nwld {wins} {losses} {draws}\n",
            rng.0
        );
        for p in &params {
            st.push_str(&format!("theta {} {}\n", p.name, p.theta));
        }
        save_text(&state_path, &st);
        let row: Vec<String> = params.iter().map(|p| format!("{:.2}", p.theta)).collect();
        if let Ok(mut f) = fs::OpenOptions::new().append(true).open(&history) {
            let _ = writeln!(f, "{round},{w},{l},{d},{}", row.join(","));
        }
        write_results(&cfg, &params, round, rounds, wins + losses + draws);
        let per_round = started.elapsed().as_secs_f64() / (round - rounds_at_start) as f64;
        let left = per_round * (rounds - round) as f64;
        println!(
            "Round {round} of {rounds}: plus {w}-{l}-{d}. About {:.1} hours left.",
            left / 3600.0
        );
    }
    println!(
        "Finished: {rounds} rounds. Results in {}",
        cfg.work.join("TUNE-RESULTS.txt").display()
    );
}

fn write_results(cfg: &Config, params: &[Param], round: u64, rounds: u64, games: u64) {
    let mut lines = vec![
        format!(
            "Coach 4.0 search re-tune: round {round} of {rounds}, {games} games at {}.",
            cfg.tc
        ),
        "Setting                           start    now".to_string(),
    ];
    for p in params {
        lines.push(format!(
            "{:<32} {:>6} {:>6}",
            p.name,
            p.start,
            p.theta.round()
        ));
    }
    let opts: Vec<String> = params
        .iter()
        .map(|p| format!("Tune_{}={}", p.name, p.theta.round() as i64))
        .collect();
    lines.push(String::new());
    lines.push("Options for the check pack (one line):".to_string());
    lines.push(opts.join(";"));
    save_text(
        &cfg.work.join("TUNE-RESULTS.txt"),
        &(lines.join("\n") + "\n"),
    );
}
