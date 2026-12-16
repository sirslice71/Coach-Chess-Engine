//! Separate low-concurrency UCI comparison and match tooling.

mod walks;

use crate::{
    fixtures,
    position::{parse_move, MoveList},
};
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fingerprint {
    pub depth: u8,
    pub nodes: u64,
    pub score: String,
    pub best_move: String,
    pub pv: String,
}

pub fn parse_info(line: &str) -> Option<(u8, u64, String, String)> {
    let tokens: Vec<_> = line.split_whitespace().collect();
    if tokens.first() != Some(&"info") {
        return None;
    }
    let get = |key: &str| {
        tokens
            .iter()
            .position(|&s| s == key)
            .and_then(|i| tokens.get(i + 1))
            .copied()
    };
    let depth = get("depth")?.parse().ok()?;
    let nodes = get("nodes")?.parse().ok()?;
    let score_at = tokens.iter().position(|&s| s == "score")?;
    let kind = *tokens.get(score_at + 1)?;
    if !matches!(kind, "cp" | "mate") {
        return None;
    }
    let score: i32 = tokens.get(score_at + 2)?.parse().ok()?;
    if tokens.contains(&"upperbound") || tokens.contains(&"lowerbound") {
        return None;
    }
    let pv = tokens
        .iter()
        .position(|&s| s == "pv")
        .map_or_else(String::new, |i| tokens[i + 1..].join(" "));
    Some((depth, nodes, format!("{kind} {score}"), pv))
}

pub struct Client {
    child: Child,
    input: Option<ChildStdin>,
    lines: Receiver<String>,
    reader: Option<JoinHandle<()>>,
    timeout: Duration,
}
impl Client {
    pub fn open(executable: &Path, hash_mb: usize) -> Result<Self, String> {
        let mut command = Command::new(executable);
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000 | 0x00004000); // hidden, below-normal priority
        }
        let mut child = command
            .spawn()
            .map_err(|e| format!("cannot start {}: {e}", executable.display()))?;
        let input = child.stdin.take();
        let stdout = child.stdout.take().ok_or("missing engine stdout")?;
        let (tx, lines) = mpsc::channel();
        let reader = thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                match line {
                    Ok(line) => {
                        if tx.send(line).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });
        let mut client = Self {
            child,
            input,
            lines,
            reader: Some(reader),
            timeout: Duration::from_secs(60),
        };
        client.send("uci")?;
        let handshake = client.until("uciok")?;
        for (name, value) in [
            ("Hash", hash_mb.clamp(1, 256).to_string()),
            ("Threads", "1".to_owned()),
        ] {
            let prefix = format!("option name {name} type ");
            if !handshake.iter().any(|line| line.starts_with(&prefix)) {
                return Err(format!(
                    "engine must advertise {name} for this controlled comparison"
                ));
            }
            client.send(&format!("setoption name {name} value {value}"))?;
        }
        client.send("isready")?;
        client.until("readyok")?;
        Ok(client)
    }
    fn send(&mut self, line: &str) -> Result<(), String> {
        let input = self.input.as_mut().ok_or("engine input closed")?;
        writeln!(input, "{line}")
            .and_then(|_| input.flush())
            .map_err(|e| e.to_string())
    }
    fn until(&self, prefix: &str) -> Result<Vec<String>, String> {
        let deadline = Instant::now() + self.timeout;
        let mut result = Vec::new();
        loop {
            let line = self
                .lines
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .map_err(|e| format!("waiting for {prefix}: {e}"))?;
            if line.starts_with("info string position rejected")
                || line.starts_with("info string go rejected")
                || line.starts_with("info string search worker failed")
            {
                return Err(line);
            }
            let done = if matches!(prefix, "uciok" | "readyok") {
                line == prefix
            } else {
                line.starts_with(prefix)
            };
            result.push(line);
            if done {
                return Ok(result);
            }
            if result.len() > 10_000 {
                return Err("engine output limit exceeded".into());
            }
        }
    }
    pub fn search(
        &mut self,
        fixture: &fixtures::Fixture<'_>,
        depth: u8,
    ) -> Result<(Fingerprint, Duration), String> {
        self.search_with_root(fixture, depth, None)
    }

    pub fn search_restricted(
        &mut self,
        fixture: &fixtures::Fixture<'_>,
        depth: u8,
        root_move: &str,
    ) -> Result<(Fingerprint, Duration), String> {
        self.search_with_root(fixture, depth, Some(root_move))
    }

    fn search_with_root(
        &mut self,
        fixture: &fixtures::Fixture<'_>,
        depth: u8,
        root_move: Option<&str>,
    ) -> Result<(Fingerprint, Duration), String> {
        if !(1..=6).contains(&depth) {
            return Err("comparison depth must be 1..6".into());
        }
        let position = fixture.position()?;
        if let Some(root) = root_move {
            parse_move(position.board(), root)?;
        }
        self.send("ucinewgame")?;
        self.send(&fixture.command())?;
        self.send("isready")?;
        self.until("readyok")?;
        let started = Instant::now();
        let restriction = root_move.map_or_else(String::new, |root| format!(" searchmoves {root}"));
        self.send(&format!("go depth {depth}{restriction}"))?;
        let lines = self.until("bestmove ")?;
        let elapsed = started.elapsed();
        let best = lines
            .last()
            .and_then(|s| s.split_whitespace().nth(1))
            .ok_or("missing bestmove")?
            .to_owned();
        if root_move.is_some_and(|root| best != root) {
            return Err("engine ignored the single allowed root move".into());
        }
        let (completed, nodes, score, pv) = lines
            .iter()
            .filter_map(|s| parse_info(s))
            .next_back()
            .unwrap_or((0, 0, "none".into(), String::new()));
        if MoveList::new(position.board()).is_empty() {
            if best != "0000" {
                return Err("terminal position returned a move".into());
            }
        } else {
            if completed != depth {
                return Err(format!(
                    "{} completed depth {completed}, expected {depth}",
                    fixture.id
                ));
            }
            parse_move(position.board(), &best)?;
        }
        let mut pv_position = position;
        if !pv.is_empty() && pv.split_whitespace().next() != Some(best.as_str()) {
            return Err("PV does not begin with bestmove".into());
        }
        for text in pv.split_whitespace() {
            pv_position.play_uci(text)?;
        }
        Ok((
            Fingerprint {
                depth: completed,
                nodes,
                score,
                best_move: best,
                pv,
            },
            elapsed,
        ))
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.send("quit");
        self.input.take();
        let deadline = Instant::now() + Duration::from_millis(500);
        loop {
            match self.child.try_wait() {
                Ok(Some(_)) => break,
                _ if Instant::now() < deadline => thread::sleep(Duration::from_millis(5)),
                _ => {
                    let _ = self.child.kill();
                    break;
                }
            }
        }
        let _ = self.child.wait();
        if let Some(reader) = self.reader.take() {
            // A misbehaving external launcher may let descendants inherit stdout.
            // Do not wait forever for that pipe after our owned process has exited.
            if reader.is_finished() {
                let _ = reader.join();
            }
        }
    }
}

pub struct Comparison {
    pub reference: PathBuf,
    pub candidate: PathBuf,
    pub output: PathBuf,
    pub depth: u8,
    pub repeats: usize,
    pub idle_confirmed: bool,
}

fn same_policy_score(reference: &Fingerprint, candidate: &Fingerprint) -> bool {
    reference.depth == candidate.depth && reference.score == candidate.score
}

/// Separate from exact-fingerprint comparison: different trees may tie on moves.
pub fn compare_policy(config: &Comparison) -> Result<usize, String> {
    let cases: Vec<_> = fixtures::suite().collect();
    compare_policy_fixtures(config, &cases, "standard-20")
}

pub fn compare_policy_walks(config: &Comparison, seed: u64) -> Result<usize, String> {
    let owned = walks::corpus(seed)?;
    let cases: Vec<_> = owned.iter().map(walks::WalkFixture::fixture).collect();
    let borrowed: Vec<_> = cases.iter().collect();
    compare_policy_fixtures(config, &borrowed, &format!("legal-walks-32-seed-{seed}"))
}

pub fn compare_policy_mined(config: &Comparison) -> Result<usize, String> {
    let cases: Vec<_> = fixtures::MINED_SMOKE.iter().collect();
    compare_policy_fixtures(config, &cases, "mined-smoke-10-seed-20261215")
}

pub fn compare_policy_king(config: &Comparison) -> Result<usize, String> {
    let cases: Vec<_> = fixtures::KING_ORDER.iter().collect();
    compare_policy_fixtures(config, &cases, "king-order-10-fixed-audit")
}

pub fn compare_king(config: &Comparison) -> Result<usize, String> {
    if config.repeats != 1 || config.idle_confirmed {
        return Err("king coverage requires one repeat and no timing claim".into());
    }
    let cases: Vec<_> = fixtures::KING_ORDER.iter().collect();
    compare_fixtures(config, &cases, "king-order-10-fixed-audit")
}

pub fn compare_mined(config: &Comparison) -> Result<usize, String> {
    if config.repeats != 1 || config.idle_confirmed {
        return Err("mined coverage requires one repeat and no timing claim".into());
    }
    let cases: Vec<_> = fixtures::MINED_SMOKE.iter().collect();
    compare_fixtures(config, &cases, "mined-smoke-10-seed-20261215")
}

fn compare_policy_fixtures(
    config: &Comparison,
    cases: &[&fixtures::Fixture<'_>],
    corpus: &str,
) -> Result<usize, String> {
    if !(1..=6).contains(&config.depth) || config.repeats != 1 || config.idle_confirmed {
        return Err("policy comparison requires depth 1..6, one repeat, no timing claim".into());
    }
    if let Some(parent) = config.output.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::create_dir(&config.output).map_err(|e| format!("output directory must be new: {e}"))?;
    fs::write(config.output.join("status.txt"), "INCOMPLETE\n").map_err(|e| e.to_string())?;
    fs::write(config.output.join("config.txt"), format!(
        "corpus={corpus}\npolicy=equal-depth-and-score; all candidate bestmoves independently forced through reference\nreference={}\ncandidate={}\ndepth={}\nhash_mb=32\nthreads=1\nconcurrency=1\ntiming_eligible=false\n",
        config.reference.display(), config.candidate.display(), config.depth
    )).map_err(|e| e.to_string())?;
    let mut corpus_rows =
        File::create(config.output.join("corpus.tsv")).map_err(|e| e.to_string())?;
    writeln!(corpus_rows, "id\tcommand\tfinal_fen").map_err(|e| e.to_string())?;
    for fixture in cases {
        writeln!(
            corpus_rows,
            "{}\t{}\t{}",
            fixture.id,
            fixture.command(),
            fixture.position()?.board()
        )
        .map_err(|e| e.to_string())?;
    }
    let mut rows = File::create(config.output.join("searches.tsv")).map_err(|e| e.to_string())?;
    writeln!(
        rows,
        "id\trole\tdepth\tnodes\tscore\tbestmove\tpv\telapsed_ms"
    )
    .map_err(|e| e.to_string())?;
    let mut reference = Client::open(&config.reference, 32)?;
    let mut candidate = Client::open(&config.candidate, 32)?;
    let mut reference_nodes = 0;
    let mut candidate_nodes = 0;
    let mut fewer = 0;
    let mut more = 0;
    let mut changed_moves = 0;
    let mut verified_moves = 0;
    let mut changed_pvs = 0;
    let mut count = 0;
    let mut differences = Vec::new();
    for (index, fixture) in cases.iter().enumerate() {
        let (a, b) = if index % 2 == 0 {
            (
                reference.search(fixture, config.depth)?,
                candidate.search(fixture, config.depth)?,
            )
        } else {
            let b = candidate.search(fixture, config.depth)?;
            (reference.search(fixture, config.depth)?, b)
        };
        let mut write_row = |role, result: &(Fingerprint, Duration)| -> Result<(), String> {
            let (f, elapsed) = result;
            writeln!(
                rows,
                "{}\t{role}\t{}\t{}\t{}\t{}\t{}\t{:.3}",
                fixture.id,
                f.depth,
                f.nodes,
                f.score,
                f.best_move,
                f.pv,
                elapsed.as_secs_f64() * 1000.0
            )
            .map_err(|e| e.to_string())
        };
        write_row("reference", &a)?;
        write_row("candidate", &b)?;
        if !same_policy_score(&a.0, &b.0) {
            differences.push(format!(
                "{}: reference depth/score {}/{}, candidate {}/{}",
                fixture.id, a.0.depth, a.0.score, b.0.depth, b.0.score
            ));
        }
        if a.0.best_move != b.0.best_move {
            changed_moves += 1;
        }
        if b.0.best_move != "0000" {
            let forced = reference.search_restricted(fixture, config.depth, &b.0.best_move)?;
            verified_moves += 1;
            write_row("reference-forced-candidate", &forced)?;
            if !same_policy_score(&a.0, &forced.0) {
                differences.push(format!(
                    "{}: candidate bestmove {} scores {} when forced in reference, expected {}",
                    fixture.id, b.0.best_move, forced.0.score, a.0.score
                ));
            }
        }
        reference_nodes += a.0.nodes;
        candidate_nodes += b.0.nodes;
        fewer += usize::from(b.0.nodes < a.0.nodes);
        more += usize::from(b.0.nodes > a.0.nodes);
        changed_pvs += usize::from(a.0.pv != b.0.pv);
        count += 1;
    }
    fs::write(
        config.output.join("differences.txt"),
        differences.join("\n"),
    )
    .map_err(|e| e.to_string())?;
    fs::write(config.output.join("summary.txt"), format!(
        "comparisons={count}\nreference_nodes={reference_nodes}\ncandidate_nodes={candidate_nodes}\ncandidate_fewer_node_positions={fewer}\ncandidate_more_node_positions={more}\nchanged_bestmoves_verified_by_reference={changed_moves}\nall_bestmoves_verified_by_reference={verified_moves}\nchanged_pvs={changed_pvs}\ntiming_eligible=false\ninterpretation=node counts only; not a speed or strength result\n"
    )).map_err(|e| e.to_string())?;
    if !differences.is_empty() {
        fs::write(
            config.output.join("status.txt"),
            format!("FAIL {} policy differences\n", differences.len()),
        )
        .map_err(|e| e.to_string())?;
        return Err(format!(
            "{} policy differences; see differences.txt",
            differences.len()
        ));
    }
    fs::write(
        config.output.join("status.txt"),
        format!("PASS {count} policy comparisons; timing_eligible=false\n"),
    )
    .map_err(|e| e.to_string())?;
    Ok(count)
}

pub fn compare(config: &Comparison) -> Result<usize, String> {
    let cases: Vec<_> = fixtures::suite().collect();
    compare_fixtures(config, &cases, "standard-20")
}

/// Deterministic legality coverage, not realistic openings or a strength sample.
pub fn compare_walks(config: &Comparison, seed: u64) -> Result<usize, String> {
    if config.repeats != 1 || config.idle_confirmed {
        return Err("walk coverage requires one repeat and no timing claim".into());
    }
    let owned = walks::corpus(seed)?;
    let cases: Vec<_> = owned.iter().map(walks::WalkFixture::fixture).collect();
    let borrowed: Vec<_> = cases.iter().collect();
    compare_fixtures(config, &borrowed, &format!("legal-walks-32-seed-{seed}"))
}

fn compare_fixtures(
    config: &Comparison,
    cases: &[&fixtures::Fixture<'_>],
    corpus: &str,
) -> Result<usize, String> {
    if !(1..=6).contains(&config.depth) || !(1..=20).contains(&config.repeats) {
        return Err("depth 1..6, repeats 1..20 required".into());
    }
    if let Some(parent) = config.output.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::create_dir(&config.output).map_err(|e| format!("output directory must be new: {e}"))?;
    fs::write(config.output.join("status.txt"), "INCOMPLETE\n").map_err(|e| e.to_string())?;
    let mut metadata = File::create(config.output.join("config.txt")).map_err(|e| e.to_string())?;
    writeln!(metadata, "corpus={corpus}\nreference={}\ncandidate={}\ndepth={}\nrepeats={}\nhash_mb=32\nthreads=1\nconcurrency=1\ntiming_eligible={}\ntiming=inclusive UCI request wall time, not instrumented component time",
        config.reference.display(), config.candidate.display(), config.depth, config.repeats, config.idle_confirmed).map_err(|e| e.to_string())?;
    let mut corpus_rows =
        File::create(config.output.join("corpus.tsv")).map_err(|e| e.to_string())?;
    writeln!(corpus_rows, "id\tcommand\tfinal_fen").map_err(|e| e.to_string())?;
    for fixture in cases {
        writeln!(
            corpus_rows,
            "{}\t{}\t{}",
            fixture.id,
            fixture.command(),
            fixture.position()?.board()
        )
        .map_err(|e| e.to_string())?;
    }
    let mut rows =
        File::create(config.output.join("fingerprints.tsv")).map_err(|e| e.to_string())?;
    writeln!(
        rows,
        "repeat\tid\trole\tdepth\tnodes\tscore\tbestmove\tpv\telapsed_ms"
    )
    .map_err(|e| e.to_string())?;
    let mut reference = Client::open(&config.reference, 32)?;
    let mut candidate = Client::open(&config.candidate, 32)?;
    let mut count = 0;
    let mut differences = Vec::new();
    for repeat in 0..config.repeats {
        for (index, fixture) in cases.iter().enumerate() {
            let (a, b) = if (repeat + index) % 2 == 0 {
                (
                    reference.search(fixture, config.depth)?,
                    candidate.search(fixture, config.depth)?,
                )
            } else {
                let b = candidate.search(fixture, config.depth)?;
                (reference.search(fixture, config.depth)?, b)
            };
            for (role, (fingerprint, elapsed)) in [("reference", &a), ("candidate", &b)] {
                writeln!(
                    rows,
                    "{repeat}\t{}\t{role}\t{}\t{}\t{}\t{}\t{}\t{:.3}",
                    fixture.id,
                    fingerprint.depth,
                    fingerprint.nodes,
                    fingerprint.score,
                    fingerprint.best_move,
                    fingerprint.pv,
                    elapsed.as_secs_f64() * 1000.0
                )
                .map_err(|e| e.to_string())?;
            }
            if a.0 != b.0 {
                differences.push(format!(
                    "repeat {repeat}, {}: {:?} != {:?}",
                    fixture.id, a.0, b.0
                ));
            }
            count += 1;
        }
    }
    fs::write(
        config.output.join("differences.txt"),
        differences.join("\n"),
    )
    .map_err(|e| e.to_string())?;
    if !differences.is_empty() {
        fs::write(
            config.output.join("status.txt"),
            format!("FAIL {} differences\n", differences.len()),
        )
        .map_err(|e| e.to_string())?;
        return Err(format!(
            "{} fingerprint differences; see differences.txt",
            differences.len()
        ));
    }
    fs::write(
        config.output.join("status.txt"),
        format!(
            "PASS {count} comparisons; timing_eligible={}\n",
            config.idle_confirmed
        ),
    )
    .map_err(|e| e.to_string())?;
    Ok(count)
}

#[cfg(test)]
mod policy_tests {
    use super::*;

    #[test]
    fn walk_gate_rejects_timing_and_repeated_samples() {
        let mut config = Comparison {
            reference: PathBuf::from("unused-reference"),
            candidate: PathBuf::from("unused-candidate"),
            output: PathBuf::from("unused-output"),
            depth: 3,
            repeats: 2,
            idle_confirmed: false,
        };
        assert!(compare_walks(&config, 20261215).is_err());
        config.repeats = 1;
        config.idle_confirmed = true;
        assert!(compare_walks(&config, 20261215).is_err());
    }

    #[test]
    fn all_policy_corpora_reject_timing_and_repetition_before_engine_launch() {
        let mut config = Comparison {
            reference: PathBuf::from("unused-reference"),
            candidate: PathBuf::from("unused-candidate"),
            output: PathBuf::from("unused-output"),
            depth: 5,
            repeats: 2,
            idle_confirmed: false,
        };
        for timing in [false, true] {
            config.idle_confirmed = timing;
            config.repeats = if timing { 1 } else { 2 };
            assert!(compare_policy(&config).is_err());
            assert!(compare_policy_walks(&config, 20261215).is_err());
            assert!(compare_policy_mined(&config).is_err());
            assert!(compare_mined(&config).is_err());
            assert!(compare_king(&config).is_err());
            assert!(compare_policy_king(&config).is_err());
        }
    }

    #[test]
    fn policy_gate_allows_tree_changes_but_never_score_or_depth_changes() {
        let reference = Fingerprint {
            depth: 3,
            nodes: 100,
            score: "cp 12".into(),
            best_move: "e2e4".into(),
            pv: "e2e4 e7e5".into(),
        };
        let mut candidate = reference.clone();
        candidate.nodes = 70;
        candidate.pv = "e2e4 c7c5".into();
        assert!(same_policy_score(&reference, &candidate));
        candidate.score = "cp 13".into();
        assert!(!same_policy_score(&reference, &candidate));
        candidate.score = "mate 12".into();
        assert!(!same_policy_score(&reference, &candidate));
        candidate.score = reference.score.clone();
        candidate.depth = 2;
        assert!(!same_policy_score(&reference, &candidate));
    }
}
