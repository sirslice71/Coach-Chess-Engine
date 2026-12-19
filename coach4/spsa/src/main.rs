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
//! that scored better. A round that ends short (a crash or stall stops
//! fastchess) is played again. State is saved after every round in `work`,
//! so the run can be stopped (Ctrl+C) and started again; the state records
//! the engine's and net's SHA-256, the run's settings and the setting table,
//! and a run refuses to carry on if any of them changed. Results:
//! TUNE-RESULTS.txt (with a ready `PARAMS` table for tune.rs) and
//! history.csv in `work`.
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
    /// Time losses, crashes or stalls, illegal moves (whole run).
    faults: [u64; 3],
    /// What the run was started with (empty for a run started before these
    /// were recorded).
    keys: BTreeMap<String, String>,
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
        faults: [0; 3],
        keys: BTreeMap::new(),
    };
    for line in text.lines() {
        if let Some((k, v)) = line.strip_prefix("key ").and_then(|r| r.split_once(" = ")) {
            s.keys.insert(k.to_string(), v.to_string());
            continue;
        }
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
            ["faults", t, c, i] => s.faults = [t.parse().ok()?, c.parse().ok()?, i.parse().ok()?],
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

/// One round's games: wins, losses and draws of "plus", the number of
/// games, and the games lost on time, by a crash or stall, or by an illegal
/// move (from the Termination tags fastchess writes in the round's PGN).
#[derive(Clone, Copy)]
struct Round {
    wld: (u64, u64, u64),
    games: u64,
    faults: [u64; 3],
}

fn pgn_faults(path: &Path) -> [u64; 3] {
    let mut out = [0; 3];
    let Ok(text) = fs::read_to_string(path) else {
        return out;
    };
    for line in text.lines() {
        if let Some(v) = line
            .strip_prefix("[Termination \"")
            .and_then(|r| r.strip_suffix("\"]"))
        {
            match v {
                "time forfeit" => out[0] += 1,
                "abandoned" => out[1] += 1,
                "illegal move" => out[2] += 1,
                _ => {}
            }
        }
    }
    out
}

fn play(cfg: &Config, plus: &[(String, i64)], minus: &[(String, i64)], seed: u64) -> Option<Round> {
    let dir = cfg.work.join("round");
    fs::create_dir_all(&dir).ok();
    let _ = fs::remove_file(dir.join("config.json"));
    let pgn = dir.join("round.pgn");
    let _ = fs::remove_file(&pgn);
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
        "-pgnout".into(),
        format!("file={}", pgn.display()),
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
                    last = Some(((w, l, d), g));
                }
            }
        }
    }
    let full = last.is_some_and(|(_, g)| g == 2 * u64::from(cfg.pairs));
    if !full {
        fs::write(cfg.work.join("last-fastchess-output.txt"), text.as_bytes()).ok();
    }
    last.map(|(wld, games)| Round {
        wld,
        games,
        faults: pgn_faults(&pgn),
    })
}

/// What a run depends on: if any of it changes, carrying on would mix two
/// different tunes.
fn run_keys(cfg: &Config, params: &[Param]) -> BTreeMap<String, String> {
    let mut k = BTreeMap::new();
    k.insert("engine sha256".to_string(), sha256_file(&cfg.engine));
    if let Some(net) = &cfg.net {
        k.insert("net sha256".to_string(), sha256_file(Path::new(net)));
    }
    k.insert("book sha256".to_string(), sha256_file(&cfg.book));
    k.insert("tc".to_string(), cfg.tc.clone());
    k.insert("pairs".to_string(), cfg.pairs.to_string());
    k.insert("games".to_string(), cfg.games.to_string());
    k.insert("hash".to_string(), cfg.hash.to_string());
    for p in params {
        k.insert(
            format!("param {}", p.name),
            format!(
                "min {} max {} default {} c_end {}",
                p.min, p.max, p.start, p.c_end
            ),
        );
    }
    k
}

fn save_state(
    path: &Path,
    round: u64,
    rng: u64,
    wld: (u64, u64, u64),
    faults: [u64; 3],
    params: &[Param],
    keys: &BTreeMap<String, String>,
) {
    let mut st = format!(
        "round {round}\nrng {rng}\nwld {} {} {}\nfaults {} {} {}\n",
        wld.0, wld.1, wld.2, faults[0], faults[1], faults[2]
    );
    for p in params {
        st.push_str(&format!("theta {} {}\n", p.name, p.theta));
    }
    for (k, v) in keys {
        st.push_str(&format!("key {k} = {v}\n"));
    }
    save_text(path, &st);
}

/// SHA-256 of a file, as lower-case hex (std only, so the tuner needs no
/// downloads to build).
fn sha256_file(path: &Path) -> String {
    let data =
        fs::read(path).unwrap_or_else(|e| fail(format!("cannot read {}: {e}", path.display())));
    sha256_hex(&data)
}

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    // msg is a whole number of 64-byte blocks.
    for block in msg.chunks(64) {
        let mut w = [0u32; 64];
        for (i, wi) in w.iter_mut().take(16).enumerate() {
            let j = 4 * i;
            *wi = u32::from_be_bytes([block[j], block[j + 1], block[j + 2], block[j + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [
                t1.wrapping_add(t2),
                v[0],
                v[1],
                v[2],
                v[3].wrapping_add(t1),
                v[4],
                v[5],
                v[6],
            ];
        }
        for (a, b) in h.iter_mut().zip(v) {
            *a = a.wrapping_add(b);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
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
    let keys = run_keys(&cfg, &params);
    if let Some(st) = &state {
        if st.keys.is_empty() {
            println!("This run was started before its settings were recorded; recording them now.");
        } else if st.keys != keys {
            let mut why = Vec::new();
            for (k, v) in &keys {
                match st.keys.get(k) {
                    Some(old) if old == v => {}
                    Some(old) => why.push(format!("  {k}: was {old}, now {v}")),
                    None => why.push(format!("  {k}: new, {v}")),
                }
            }
            for (k, old) in &st.keys {
                if !keys.contains_key(k) {
                    why.push(format!("  {k}: was {old}, now gone"));
                }
            }
            fail(format!(
                "{} was started with other settings, so carrying on would mix two tunes:\n{}\nPut them back (for example check out the code the run started with, and use the same net, -Games, -Pairs and -TC), or move that folder away to start a new run.",
                cfg.work.display(),
                why.join("\n")
            ));
        }
    }
    let (mut round, mut rng, mut wins, mut losses, mut draws, mut faults) = match &state {
        Some(s) => (
            s.round,
            Rng(s.rng.max(1)),
            s.wins,
            s.losses,
            s.draws,
            s.faults,
        ),
        None => (0, Rng(0x9E37_79B9_7F4A_7C15), 0, 0, 0, [0; 3]),
    };
    if round > 0 {
        println!("Resuming after round {round} of {rounds}.");
    }
    let record = match &state {
        Some(s) => s.keys.is_empty(),
        None => true,
    };
    if record {
        save_state(
            &state_path,
            round,
            rng.0,
            (wins, losses, draws),
            faults,
            &params,
            &keys,
        );
    }
    let history = cfg.work.join("history.csv");
    if !history.exists() {
        let head: Vec<String> = params.iter().map(|p| p.name.clone()).collect();
        fs::write(
            &history,
            format!(
                "round,wins,losses,draws,{},time_losses,crashes,illegal\n",
                head.join(",")
            ),
        )
        .ok();
    }
    let history_has_faults = fs::read_to_string(&history)
        .ok()
        .and_then(|t| t.lines().next().map(|h| h.ends_with(",illegal")))
        .unwrap_or(false);
    let mut short_rounds = 0;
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
        let want = 2 * u64::from(cfg.pairs);
        let played = play(&cfg, &plus, &minus, seed);
        let Some(res) = played.filter(|r| r.games == want) else {
            short_rounds += 1;
            let got = played.map_or(0, |r| r.games);
            if short_rounds >= 3 {
                fail(format!(
                    "fastchess finished {got} of {want} games in round {}, three rounds in a row (its output is in {}). Check fastchess, the book and the engine, then start again.",
                    round + 1,
                    cfg.work.join("last-fastchess-output.txt").display()
                ));
            }
            println!(
                "Round {} ended after {got} of {want} games (a crash or stall stops fastchess); playing it again.",
                round + 1
            );
            continue;
        };
        short_rounds = 0;
        let (w, l, d) = res.wld;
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
        for (a, b) in faults.iter_mut().zip(res.faults) {
            *a += b;
        }
        save_state(
            &state_path,
            round,
            rng.0,
            (wins, losses, draws),
            faults,
            &params,
            &keys,
        );
        let mut row: Vec<String> = params.iter().map(|p| format!("{:.2}", p.theta)).collect();
        if history_has_faults {
            row.extend(res.faults.iter().map(u64::to_string));
        }
        if let Ok(mut f) = fs::OpenOptions::new().append(true).open(&history) {
            let _ = writeln!(f, "{round},{w},{l},{d},{}", row.join(","));
        }
        write_results(&cfg, &params, round, rounds, wins + losses + draws, faults);
        if res.faults.iter().any(|&n| n > 0) {
            println!(
                "Round {round}: {} lost on time, {} crashed or stalled, {} illegal moves.",
                res.faults[0], res.faults[1], res.faults[2]
            );
        }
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

fn write_results(
    cfg: &Config,
    params: &[Param],
    round: u64,
    rounds: u64,
    games: u64,
    faults: [u64; 3],
) {
    let mut lines = vec![
        format!(
            "Coach 4.0 search re-tune: round {round} of {rounds}, {games} games at {}.",
            cfg.tc
        ),
        format!(
            "Games lost on time: {}, by a crash or stall: {}, by an illegal move: {}.",
            faults[0], faults[1], faults[2]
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
    lines.push(
        "To make these the defaults after a passed check, replace the PARAMS table in".to_string(),
    );
    lines.push("coach3/src/coach2_search/tune.rs with this one:".to_string());
    lines.push(String::new());
    lines.push("pub const PARAMS: &[(&str, i32, i32, i32, f64)] = &[".to_string());
    for p in params {
        lines.push(format!(
            "    (\"{}\", {}, {}, {}, {:?}),",
            p.name,
            p.theta.round() as i64,
            p.min as i64,
            p.max as i64,
            p.c_end
        ));
    }
    lines.push("];".to_string());
    lines.push(String::new());
    lines.push("Options for the check pack (one line):".to_string());
    lines.push(opts.join(";"));
    save_text(
        &cfg.work.join("TUNE-RESULTS.txt"),
        &(lines.join("\n") + "\n"),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_known_values() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        assert_eq!(
            sha256_hex(&[b'a'; 1000]),
            "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3"
        );
    }

    #[test]
    fn pgn_faults_counts_terminations() {
        let dir = std::env::temp_dir().join(format!("spsa-pgn-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let pgn = dir.join("round.pgn");
        fs::write(
            &pgn,
            "[Event \"x\"]\n[Termination \"time forfeit\"]\n\n1. e4 0-1\n\n[Event \"x\"]\n[Termination \"abandoned\"]\n\n[Event \"x\"]\n[Termination \"illegal move\"]\n[Event \"x\"]\n[Termination \"adjudication\"]\n",
        )
        .unwrap();
        assert_eq!(pgn_faults(&pgn), [1, 1, 1]);
        fs::remove_dir_all(&dir).ok();
    }
}
