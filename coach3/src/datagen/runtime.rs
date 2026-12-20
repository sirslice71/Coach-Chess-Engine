//! Graceful job scheduling: limits/signals stop dispatch, never abandon in-flight games.
use super::store::{Counts, Dataset, Finished, Labelled, atomic_json, sha};
use super::uci::Teacher;
use super::{Config, Result, error, game, load_book};
use crate::{
    coach2_search::{Pos, Search},
    nnue::Network,
};
use serde::Serialize;
use std::fmt::Write as _;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use sysinfo::{Pid, ProcessesToUpdate, System};

enum Work {
    Game(u64),
    Stop,
}
enum Event {
    Ready,
    Done(usize, Box<Finished>),
    Failed(String),
}
struct Pool {
    jobs: Vec<mpsc::SyncSender<Work>>,
    threads: Vec<thread::JoinHandle<()>>,
    fatal: Arc<AtomicBool>,
}
impl Drop for Pool {
    fn drop(&mut self) {
        self.fatal.store(true, Ordering::Relaxed);
        for channel in &self.jobs {
            let _ = channel.try_send(Work::Stop);
        }
        for handle in self.threads.drain(..) {
            let _ = handle.join();
        }
    }
}
pub(super) fn limit_reason(
    c: &Config,
    interrupted: bool,
    elapsed: f64,
    positions: u64,
) -> Option<&'static str> {
    if interrupted {
        Some("ctrl-c")
    } else if c.out.join("STOP").is_file() {
        Some("stop-file")
    } else if c.minutes.is_some_and(|m| elapsed >= m * 60.0) {
        Some("minutes")
    } else if c.max_positions.is_some_and(|p| positions >= p) {
        Some("max-positions")
    } else {
        None
    }
}
fn executable(path: &Path) -> Result<PathBuf> {
    if path.is_file() {
        return Ok(path.canonicalize()?);
    }
    if path.components().count() == 1 {
        for root in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
            let file = root.join(path);
            if file.is_file() {
                return Ok(file.canonicalize()?);
            }
        }
    }
    Err(error(format!(
        "Stockfish executable not found: {}",
        path.display()
    )))
}
struct Cpu {
    system: System,
    pid: Pid,
    last: Instant,
    sum: f64,
    seconds: f64,
    samples: u64,
    cores: f64,
}
impl Cpu {
    fn new() -> Self {
        let mut system = System::new();
        system.refresh_processes(ProcessesToUpdate::All, true);
        Self {
            system,
            pid: Pid::from_u32(std::process::id()),
            last: Instant::now(),
            sum: 0.0,
            seconds: 0.0,
            samples: 0,
            cores: thread::available_parallelism().map_or(1, usize::from) as f64,
        }
    }
    fn sample(&mut self) {
        if self.last.elapsed() < Duration::from_millis(500) {
            return;
        }
        self.system.refresh_processes(ProcessesToUpdate::All, true);
        let elapsed = self.last.elapsed().as_secs_f64();
        self.last = Instant::now();
        let cpu: f64 = self
            .system
            .processes()
            .iter()
            .filter(|(pid, p)| **pid == self.pid || p.parent() == Some(self.pid))
            .map(|(_, p)| f64::from(p.cpu_usage()))
            .sum();
        self.sum += (cpu / self.cores).clamp(0.0, 100.0) * elapsed;
        self.seconds += elapsed;
        self.samples += 1;
    }
    fn value(&self) -> Option<f64> {
        if self.seconds > 0.0 {
            Some(self.sum / self.seconds)
        } else {
            None
        }
    }
}
fn label_game(
    c: &Config,
    book: &[Vec<String>],
    net: Arc<Network>,
    id: u64,
    fatal: &AtomicBool,
    teacher: &mut Teacher,
    seen: &std::sync::RwLock<std::collections::HashSet<u64>>,
) -> Result<Finished> {
    let mut opening_counts = Counts::default();
    let mut annotation_labels = std::collections::HashMap::new();
    let mut accepted_start = 0;
    let mut start_label = None;
    let mut played = game(c, book, net.clone(), id, fatal, |pos| {
        let timer = Instant::now();
        let label = teacher.label(&pos.board().to_string(), c.sf_nodes)?;
        opening_counts.stockfish_ms += timer.elapsed().as_secs_f64() * 1000.0;
        opening_counts.teacher_positions += 1;
        opening_counts.sf_nodes += label.nodes;
        let accepted = label.cp_stm.is_some_and(|cp| cp.abs() <= 150);
        if !accepted {
            opening_counts.start_positions_skipped += 1;
        } else {
            accepted_start = label.cp_stm.unwrap_or(0) * pos.side_sign();
            annotation_labels.insert(pos.hash(), label.clone());
            start_label = Some(label);
        }
        Ok(accepted)
    })?;
    played.start_sf_white = accepted_start;
    let mut counts = Counts {
        games: 1,
        coach_nodes: played.visited_nodes,
        coach_ms: played.coach_ms,
        coach_searches: played.searches,
        ..opening_counts
    };
    let mut rows = Vec::new();
    let mut labels = std::collections::HashMap::new();
    let start_ply = 16 + played.random_plies;
    if let Some(label) = start_label {
        labels.insert(start_ply, label);
    }
    if played.result.is_some() {
        // Inspect every played position, not only quiet candidates: a tactical
        // move can cross the cutoff before the next eligible sample.
        let mut replay = Pos::startpos();
        for (ply, text) in played.moves.iter().enumerate() {
            if fatal.load(Ordering::Relaxed) {
                return Err(error("Another worker failed"));
            }
            if ply >= start_ply {
                let label = if let Some(label) = labels.get(&ply) {
                    label.clone()
                } else {
                    let timer = Instant::now();
                    let label = teacher.label(&replay.board().to_string(), c.sf_nodes)?;
                    counts.stockfish_ms += timer.elapsed().as_secs_f64() * 1000.0;
                    counts.teacher_positions += 1;
                    counts.sf_nodes += label.nodes;
                    labels.insert(ply, label.clone());
                    label
                };
                annotation_labels
                    .entry(replay.hash())
                    .or_insert_with(|| label.clone());
                if label.cp_stm.is_none_or(|cp| cp.abs() >= 1000) {
                    counts.sampling_cutoffs += 1;
                    played.sampling_stop_ply = Some(ply);
                    if label.cp_stm.is_none() {
                        counts.teacher_mates_skipped += 1;
                    } else {
                        counts.score_filtered += 1;
                    }
                    break;
                }
            }
            replay.apply_uci(text).map_err(|e| error(e.0))?;
        }
        counts.resolved_games = 1;
        let mut game_seen = std::collections::HashSet::new();
        for sample in std::mem::take(&mut played.samples) {
            if played
                .sampling_stop_ply
                .is_some_and(|ply| sample.ply >= ply)
            {
                counts.after_cutoff_skipped += 1;
                continue;
            }
            if !first_sample(sample.key, &mut game_seen, seen)? {
                counts.dedupe_skipped += 1;
                continue;
            }
            let label = labels
                .get(&sample.ply)
                .ok_or_else(|| error("Missing chronological SF label"))?;
            let cp = label
                .cp_stm
                .ok_or_else(|| error("Mate passed sampling cutoff"))?;
            let mut wdl_white = label.wdl_stm.ok_or_else(|| error("Missing WDL label"))?;
            let raw_sf = if sample.fen.split_whitespace().nth(1) == Some("w") {
                cp
            } else {
                wdl_white.swap(0, 2);
                -cp
            };
            let sf = super::score_units::from_wdl_scaled(wdl_white, c.label_scale);
            rows.push(Labelled {
                sample,
                sf,
                raw_sf,
                wdl_white,
                sf_nodes: label.nodes,
            });
        }
    } else {
        counts.unresolved_games = 1;
    }
    let mut annotations = Vec::new();
    if c.pgn.is_some() {
        // Diagnostics cannot affect the moves played: replay on a separate search.
        let mut replay = Search::new(Pos::startpos(), c.hash);
        replay.set_network(Some(net));
        for (index, text) in played.moves.iter().enumerate() {
            if fatal.load(Ordering::Relaxed) {
                return Err(error("Another worker failed"));
            }
            replay.pos.apply_uci(text).map_err(|e| error(e.0))?;
            let coach = if let Some(value) = played.coach_after[index] {
                value
            } else {
                let timer = Instant::now();
                let value = replay.best_move_nodes(c.nodes);
                counts.coach_ms += timer.elapsed().as_secs_f64() * 1000.0;
                counts.coach_searches += 1;
                counts.coach_nodes += value.stats.nodes + value.stats.leaf_nodes;
                value.score
            };
            let sf = if !replay.pos.has_legal_move() {
                if replay.pos.in_check() {
                    if replay.pos.white_to_move() {
                        "#-0".into()
                    } else {
                        "#0".into()
                    }
                } else {
                    "+0.00".into()
                }
            } else if replay.pos.is_rule_draw() {
                "+0.00".into()
            } else {
                let label = cached_annotation(replay.pos.hash(), &mut annotation_labels, || {
                    if let Some(label) = labels.get(&(index + 1)) {
                        return Ok(label.clone());
                    }
                    let timer = Instant::now();
                    let label = teacher.label(&replay.pos.board().to_string(), c.sf_nodes)?;
                    counts.stockfish_ms += timer.elapsed().as_secs_f64() * 1000.0;
                    counts.teacher_positions += 1;
                    counts.sf_nodes += label.nodes;
                    Ok(label)
                })?;
                super::pgn::sf_score(&label, replay.pos.white_to_move())
            };
            annotations.push(super::pgn::Annotation {
                sf,
                coach: super::pgn::cp(coach),
            });
        }
    }
    Ok(Finished {
        id,
        game: played,
        rows,
        annotations,
        counts,
    })
}
#[derive(Serialize)]
struct Session {
    active_seconds: f64,
    drain_seconds: f64,
    generation_seconds: f64,
    #[serde(flatten)]
    counts: Counts,
    active_completed_positions: u64,
    active_completed_games: u64,
    unique_positions_per_hour: f64,
    games_per_hour: f64,
    avg_coach_ms_per_searched_position: f64,
    avg_stockfish_ms_per_labelled_position: f64,
    cpu_percent_machine: Option<f64>,
    cpu_samples: u64,
    logical_cpus: u64,
}
pub(super) fn run(mut c: Config) -> Result<()> {
    if c.resume
        && (!c.out.join("metadata.json").is_file() || !c.out.join("checkpoint.json").is_file())
    {
        return Err(error(
            "Legacy/uncheckpointed dataset: keep it unchanged and start a new Stockfish 19 dataset.",
        ));
    }
    if c.resume {
        let meta: serde_json::Value =
            serde_json::from_slice(&fs::read(c.out.join("metadata.json"))?)?;
        if meta["relabelled_training_only"] == true {
            return Err(error(
                "Offline relabelled dataset is training-only; start a fresh generation",
            ));
        }
        if meta["schema"] != super::score_units::SCHEMA
            || meta["score_units"] != super::score_units::UNITS
        {
            return Err(error(
                "Pre-score-unit dataset refused: require schema 3 WDL/logit-400 labels; start a new dataset",
            ));
        }
    }
    let interrupt = Arc::new(AtomicBool::new(false));
    let signal = interrupt.clone();
    ctrlc::set_handler(move || {
        if !signal.swap(true, Ordering::Relaxed) {
            eprintln!("Stop signal: stopping new games; finishing in-flight games and flushing.");
        }
    })?;
    c.stockfish = executable(&c.stockfish)?;
    let teacher_sha = sha(&fs::read(&c.stockfish)?);
    // Refuse the wrong teacher before any game, even when invoked without the launcher.
    let probe = Teacher::new(&c.stockfish, c.hash)?;
    let teacher_name = probe.name.clone();
    drop(probe);
    let book = Arc::new(load_book(&c.book)?);
    let net_bytes =
        fs::read(&c.net).map_err(|e| error(format!("Cannot read net {}: {e}", c.net.display())))?;
    let net = Arc::new(
        Network::from_bytes(&net_bytes, "datagen-best-net")
            .map_err(|e| error(format!("Invalid net {}: {}", c.net.display(), e.0)))?,
    );
    // Acquire both global locks before a dataset can be created or resumed.
    let mut active_run = ActiveRun::new(&c.out);
    active_run.acquire()?;
    // Refuse a busy/bad shared archive before touching the requested dataset.
    let mut pgn = match &c.pgn {
        Some(path) => Some(super::pgn::Writer::open(path)?),
        None => None,
    };
    let mut dataset = Dataset::open(&mut c, &book, &net_bytes, &teacher_name, &teacher_sha)?;
    let mut summary = SummaryGuard {
        out: c.out.clone(),
        teacher: c.stockfish.clone(),
        pgn: c.pgn.clone(),
        saved: false,
    };
    println!("Net SHA-256: {}", dataset.manifest.net_sha256);
    println!("Stockfish id name: {teacher_name}");
    println!("Stockfish executable SHA-256: {teacher_sha}");
    std::io::Write::flush(&mut std::io::stdout())?;
    let base_seconds = dataset.generation_seconds;
    let c = Arc::new(c);
    let fatal = Arc::new(AtomicBool::new(false));
    let (send, receive) = mpsc::channel();
    let mut pool = Pool {
        jobs: Vec::new(),
        threads: Vec::new(),
        fatal: fatal.clone(),
    };
    let workers = c
        .threads
        .min(usize::try_from(c.games).unwrap_or(usize::MAX));
    for worker_id in 0..workers {
        let (jobs, commands) = mpsc::sync_channel(1);
        pool.jobs.push(jobs);
        let (c, book, net, fatal, send, seen) = (
            c.clone(),
            book.clone(),
            net.clone(),
            fatal.clone(),
            send.clone(),
            dataset.seen.clone(),
        );
        pool.threads.push(thread::spawn(move || {
            let work = || -> Result<()> {
                let mut teacher = Teacher::new(&c.stockfish, c.hash)?;
                teacher.label(
                    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
                    128,
                )?;
                let mut warm = Search::new(Pos::startpos(), c.hash);
                warm.set_network(Some(net.clone()));
                warm.best_move_nodes(128);
                fs::write(
                    c.out.join(format!("teacher-{worker_id:02}.txt")),
                    &teacher.name,
                )?;
                send.send(Event::Ready)
                    .map_err(|_| error("Coordinator stopped"))?;
                while let Ok(Work::Game(id)) = commands.recv() {
                    let done = label_game(&c, &book, net.clone(), id, &fatal, &mut teacher, &seen)?;
                    send.send(Event::Done(worker_id, Box::new(done)))
                        .map_err(|_| error("Coordinator stopped"))?;
                }
                Ok(())
            };
            if let Err(e) = work() {
                fatal.store(true, Ordering::Relaxed);
                let _ = send.send(Event::Failed(e.to_string()));
            }
        }));
    }
    drop(send);
    for _ in 0..workers {
        match receive
            .recv()
            .map_err(|_| error("Workers stopped during warmup"))?
        {
            Event::Ready => {}
            Event::Failed(message) => return Err(error(message)),
            _ => return Err(error("Unexpected startup message")),
        }
    }
    let mut cpu = Cpu::new();
    let start = Instant::now();
    let mut reason = limit_reason(
        &c,
        interrupt.load(Ordering::Relaxed),
        0.0,
        dataset.counts.positions,
    );
    let mut stopped_at = reason.map(|_| 0.0);
    let mut dispatched = 0u64;
    let mut next_id = dataset.next_game_id;
    let mut pending = 0usize;
    active_run.publish()?;
    for channel in &pool.jobs {
        if reason.is_none() {
            reason = limit_reason(
                &c,
                interrupt.load(Ordering::Relaxed),
                start.elapsed().as_secs_f64(),
                dataset.counts.positions,
            );
        }
        if reason.is_some() && stopped_at.is_none() {
            stopped_at = Some(start.elapsed().as_secs_f64());
        }
        if reason.is_none() && dispatched < c.games {
            channel
                .send(Work::Game(next_id))
                .map_err(|_| error("Worker stopped"))?;
            next_id += 1;
            dispatched += 1;
            pending += 1;
        }
    }
    println!(
        "DATAGEN_READY: startup excluded; {} workers; Stockfish 19 verified; press Ctrl+C to drain.",
        workers
    );
    std::io::Write::flush(&mut std::io::stdout())?;
    let mut session = Counts::default();
    let mut active = Counts::default();
    let mut last_print = Instant::now();
    while pending > 0 {
        let elapsed = start.elapsed().as_secs_f64();
        if reason.is_none() {
            reason = limit_reason(
                &c,
                interrupt.load(Ordering::Relaxed),
                elapsed,
                dataset.counts.positions,
            );
            if reason.is_some() {
                stopped_at = Some(c.minutes.map_or(elapsed, |m| elapsed.min(m * 60.0)));
            } else {
                cpu.sample();
            }
        }
        if last_print.elapsed() >= Duration::from_secs(60) {
            println!(
                "{}",
                progress_line(
                    &c,
                    elapsed,
                    dataset.counts.positions,
                    session.positions,
                    dataset.counts.games,
                    pending,
                    reason.is_some()
                )
            );
            std::io::Write::flush(&mut std::io::stdout())?;
            last_print = Instant::now();
        }
        match receive.recv_timeout(Duration::from_millis(100)) {
            Ok(Event::Done(worker, done)) => {
                pending -= 1;
                if let Some(writer) = pgn.as_mut() {
                    writer.append(&c, &dataset.manifest, &done)?;
                }
                let counts = dataset.commit(*done, base_seconds + start.elapsed().as_secs_f64())?;
                let elapsed = start.elapsed().as_secs_f64();
                let within_window =
                    reason.is_none() && c.minutes.is_none_or(|m| elapsed <= m * 60.0);
                session.add(&counts);
                if within_window {
                    active.add(&counts);
                }
                if reason.is_none() {
                    reason = limit_reason(
                        &c,
                        interrupt.load(Ordering::Relaxed),
                        elapsed,
                        dataset.counts.positions,
                    );
                    if reason.is_some() {
                        stopped_at = Some(c.minutes.map_or(elapsed, |m| elapsed.min(m * 60.0)));
                    }
                }
                if reason.is_none() && dispatched < c.games {
                    pool.jobs[worker]
                        .send(Work::Game(next_id))
                        .map_err(|_| error("Worker stopped"))?;
                    next_id += 1;
                    dispatched += 1;
                    pending += 1;
                }
            }
            Ok(Event::Failed(message)) => return Err(error(message)),
            Ok(Event::Ready) => return Err(error("Duplicate worker startup")),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(error("Workers disconnected")),
        }
    }
    let elapsed = start.elapsed().as_secs_f64();
    if reason.is_none() {
        cpu.sample();
    }
    let measured = stopped_at.unwrap_or(elapsed);
    let report_session = Session {
        active_seconds: measured,
        drain_seconds: (elapsed - measured).max(0.0),
        generation_seconds: elapsed,
        unique_positions_per_hour: 3600.0 * active.positions as f64 / measured.max(0.001),
        games_per_hour: 3600.0 * active.games as f64 / measured.max(0.001),
        avg_coach_ms_per_searched_position: session.coach_ms / session.coach_searches.max(1) as f64,
        avg_stockfish_ms_per_labelled_position: session.stockfish_ms
            / session.teacher_positions.max(1) as f64,
        active_completed_positions: active.positions,
        active_completed_games: active.games,
        cpu_percent_machine: cpu.value(),
        cpu_samples: cpu.samples,
        logical_cpus: cpu.cores as u64,
        counts: session,
    };
    let mut report = serde_json::to_value(&dataset.counts)?;
    let object = report
        .as_object_mut()
        .ok_or_else(|| error("Invalid summary"))?;
    let seconds = base_seconds + elapsed;
    let (cap_rows, label_rows) = label_cap_counts(&c.out, super::score_units::CAP)?;
    if label_rows != dataset.counts.positions {
        return Err(error("Label-cap report row count differs from checkpoint"));
    }
    object.insert("labels_at_cap".into(), cap_rows.into());
    object.insert("label_cap".into(), super::score_units::CAP.into());
    object.insert(
        "label_cap_share".into(),
        (cap_rows as f64 / label_rows.max(1) as f64).into(),
    );
    object.insert("complete".into(), true.into());
    object.insert("label_scale".into(), c.label_scale.into());
    object.insert("schema".into(), super::score_units::SCHEMA.into());
    object.insert("score_units".into(), super::score_units::UNITS.into());
    object.insert("seconds".into(), seconds.into());
    object.insert("hours".into(), (seconds / 3600.0).into());
    object.insert(
        "positions_per_hour".into(),
        (3600.0 * dataset.counts.positions as f64 / seconds.max(0.001)).into(),
    );
    object.insert("stop_reason".into(), reason.unwrap_or("games").into());
    object.insert(
        "output_path".into(),
        c.out.to_string_lossy().into_owned().into(),
    );
    object.insert(
        "net_sha256".into(),
        dataset.manifest.net_sha256.clone().into(),
    );
    object.insert(
        "stockfish_path".into(),
        c.stockfish.to_string_lossy().into_owned().into(),
    );
    object.insert("stockfish_name".into(), teacher_name.into());
    object.insert("stockfish_sha256".into(), teacher_sha.into());
    object.insert(
        "session_parameters".into(),
        serde_json::json!({
            "minutes":c.minutes,"max_positions":c.max_positions,"workers":c.threads,
            "game_cap":if c.games==u64::MAX {None}else{Some(c.games)}
        }),
    );
    object.insert("bench".into(), c.bench.into());
    object.insert("session".into(), serde_json::to_value(&report_session)?);
    if let Some(writer) = pgn.as_ref() {
        let object = report
            .as_object_mut()
            .ok_or_else(|| error("Invalid PGN summary"))?;
        object.insert(
            "pgn_path".into(),
            writer.path().to_string_lossy().into_owned().into(),
        );
        object.insert("pgn_last_round".into(), writer.round.into());
        object.insert("pgn_games_appended_session".into(), writer.appended.into());
    }
    dataset.finish(seconds, &report)?;
    if c.out.join("STOP").is_file() {
        fs::remove_file(c.out.join("STOP"))?;
    }
    atomic_json(
        &c.out.join(format!(
            "session-{}-{}.json",
            dataset.counts.games,
            std::process::id()
        )),
        &report,
    )?;
    println!("DATAGEN_STATS {}", serde_json::to_string(&report)?);
    save_summary(&c.out, &report)?;
    summary.saved = true;
    drop(pool);
    Ok(())
}
pub(super) fn label_cap_counts(out: &Path, cap: i32) -> Result<(u64, u64)> {
    use std::io::{BufRead, BufReader, Read};
    let checkpoint: serde_json::Value =
        serde_json::from_slice(&fs::read(out.join("checkpoint.json"))?)?;
    let length = checkpoint["lengths"][1]
        .as_u64()
        .ok_or_else(|| error("Missing committed score length"))?;
    let source = fs::File::open(out.join("scores-00.tsv"))?.take(length);
    let mut lines = BufReader::new(source).lines();
    let Some(header) = lines.next().transpose()? else {
        return Ok((0, 0));
    };
    let column = header
        .split('\t')
        .position(|v| v == "stockfish_cp_white")
        .ok_or_else(|| error("Missing label column"))?;
    let mut rows = 0;
    let mut capped = 0;
    for line in lines {
        let line = line?;
        let value: i32 = line
            .split('\t')
            .nth(column)
            .ok_or_else(|| error("Short score row"))?
            .parse()?;
        rows += 1;
        capped += u64::from(value.abs() == cap);
    }
    Ok((capped, rows))
}
pub(super) fn summary_text(report: &serde_json::Value) -> String {
    let mut text = String::new();
    let session = &report["session"];
    writeln!(&mut text, "=== COACH4 DATAGEN FINAL SUMMARY ===").expect("format summary");
    writeln!(
        &mut text,
        "Status: {}",
        if report["complete"] == true {
            "COMPLETE"
        } else {
            "INCOMPLETE"
        }
    )
    .expect("format status");
    let cap_share = report["label_cap_share"]
        .as_f64()
        .map(|v| format!("{:.6}%", v * 100.0))
        .unwrap_or_else(|| "N/A".into());
    writeln!(&mut text, "Share of rows at label cap: {cap_share}").expect("format cap share");
    for (label, key) in [
        ("Stop reason", "stop_reason"),
        ("Output", "output_path"),
        ("Net SHA-256", "net_sha256"),
        ("Stockfish", "stockfish_name"),
        ("Stockfish SHA-256", "stockfish_sha256"),
        ("Label scale", "label_scale"),
        ("Label cap", "label_cap"),
        ("Rows at label cap", "labels_at_cap"),
        ("Unique positions", "positions"),
        ("Games", "games"),
        ("Generation hours", "hours"),
        ("Dataset positions/hour", "positions_per_hour"),
        ("Dedupe skipped", "dedupe_skipped"),
        ("Unbalanced starts skipped", "start_positions_skipped"),
        ("Sampling cutoffs", "sampling_cutoffs"),
        ("Samples skipped after cutoff", "after_cutoff_skipped"),
        (
            "Win-chance difference histogram [0-5,5-10,10-20,20-40,40-100] points",
            "histogram_points_0_5_5_10_10_20_20_40_40_100",
        ),
    ] {
        writeln!(
            &mut text,
            "{label}: {}",
            report[key]
                .as_str()
                .map_or_else(|| report[key].to_string(), str::to_string)
        )
        .expect("format summary");
    }
    for (label, key) in [
        ("Active seconds (startup/drain excluded)", "active_seconds"),
        ("Drain seconds", "drain_seconds"),
        (
            "Active completed positions/hour",
            "unique_positions_per_hour",
        ),
        ("Active completed games/hour", "games_per_hour"),
        (
            "Avg Coach ms/searched position",
            "avg_coach_ms_per_searched_position",
        ),
        (
            "Avg Stockfish ms/labelled position",
            "avg_stockfish_ms_per_labelled_position",
        ),
        ("Datagen + Stockfish CPU (% machine)", "cpu_percent_machine"),
    ] {
        writeln!(&mut text, "{label}: {}", session[key]).expect("format summary");
    }
    if let Some(path) = report.get("pgn_path").and_then(serde_json::Value::as_str) {
        writeln!(
            &mut text,
            "PGN: {path}; last Round: {}",
            report["pgn_last_round"]
        )
        .expect("format summary");
    }
    if report.get("pgn_path").is_none() {
        writeln!(&mut text, "PGN: disabled").expect("format PGN");
    }
    writeln!(&mut text, "=== END COACH4 DATAGEN SUMMARY ===").expect("format summary");
    text
}

fn save_summary(out: &Path, report: &serde_json::Value) -> Result<()> {
    let text = summary_text(report);
    let pending = out.join("RUN-SUMMARY.txt.pending");
    let mut file = fs::File::create(&pending)?;
    std::io::Write::write_all(&mut file, text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    fs::rename(pending, out.join("RUN-SUMMARY.txt"))?;
    print!("{text}");
    std::io::Write::flush(&mut std::io::stdout())?;
    Ok(())
}
// Armed only after Dataset::open succeeds: refused reruns cannot alter good data.
struct SummaryGuard {
    out: PathBuf,
    teacher: PathBuf,
    pgn: Option<PathBuf>,
    saved: bool,
}
impl Drop for SummaryGuard {
    fn drop(&mut self) {
        if self.saved {
            return;
        }
        let result = || -> Result<()> {
            let state: serde_json::Value =
                serde_json::from_slice(&fs::read(self.out.join("checkpoint.json"))?)?;
            let meta: serde_json::Value =
                serde_json::from_slice(&fs::read(self.out.join("metadata.json"))?)?;
            let complete =
                self.out.join("COMPLETE").is_file() && !self.out.join("INCOMPLETE").exists();
            let mut report = if complete {
                serde_json::from_slice(&fs::read(self.out.join("stats.json"))?)?
            } else {
                state["counts"].clone()
            };
            let seconds = state["generation_seconds"].as_f64().unwrap_or(0.0);
            report["complete"] = complete.into();
            report["stop_reason"] = if complete {
                report["stop_reason"].clone()
            } else {
                "error; committed counts only".into()
            };
            report["output_path"] = self.out.to_string_lossy().into_owned().into();
            report["hours"] = (seconds / 3600.0).into();
            report["positions_per_hour"] =
                (3600.0 * report["positions"].as_u64().unwrap_or(0) as f64 / seconds.max(0.001))
                    .into();
            for key in ["net_sha256", "stockfish_name", "stockfish_sha256"] {
                report[key] = meta[key].clone();
            }
            report["label_scale"] = meta["policy"]
                .get("label_scale")
                .cloned()
                .unwrap_or_else(|| 1.0.into());
            report["stockfish_path"] = self.teacher.to_string_lossy().into_owned().into();
            if let Some(path) = &self.pgn {
                report["pgn_path"] = path.to_string_lossy().into_owned().into();
            }
            if let Ok((at_cap, rows)) = label_cap_counts(&self.out, super::score_units::CAP) {
                report["labels_at_cap"] = at_cap.into();
                report["label_cap"] = super::score_units::CAP.into();
                report["label_cap_share"] = (at_cap as f64 / rows.max(1) as f64).into();
            }
            save_summary(&self.out, &report)
        };
        if let Err(error) = result() {
            eprintln!("Could not save RUN-SUMMARY.txt: {error}");
        }
    }
}
pub(super) fn progress_line(
    c: &Config,
    elapsed: f64,
    total: u64,
    session: u64,
    games: u64,
    pending: usize,
    draining: bool,
) -> String {
    let rate = 3600.0 * session as f64 / elapsed.max(0.001);
    let time_eta = c.minutes.map(|m| (m * 60.0 - elapsed).max(0.0));
    let position_eta = c.max_positions.and_then(|cap| {
        if total >= cap {
            Some(0.0)
        } else if rate > 0.0 {
            Some((cap - total) as f64 * 3600.0 / rate)
        } else {
            None
        }
    });
    let eta = match (time_eta, position_eta) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    let eta = eta.map_or_else(
        || "unknown (no completed positions or no limit)".into(),
        |s| format!("{s:.0}s to dispatch limit (drain extra)"),
    );
    format!(
        "DATAGEN_PROGRESS positions={total} games={games} positions/hour={rate:.1} pending={pending} ETA={} {eta}",
        if draining { "draining;" } else { "" }
    )
}

struct ActiveRun {
    run: PathBuf,
    path: PathBuf,
    lock: Option<fs::File>,
    published: bool,
}
impl ActiveRun {
    fn new(run: &Path) -> Self {
        let path = run
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .join("ACTIVE_RUN.txt");
        Self {
            run: run.to_path_buf(),
            path,
            lock: None,
            published: false,
        }
    }
    fn acquire(&mut self) -> Result<()> {
        fs::create_dir_all(self.path.parent().unwrap_or(Path::new(".")))?;
        let lock = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.path.with_extension("lock"))?;
        fs2::FileExt::try_lock_exclusive(&lock)
            .map_err(|_| error("Another active datagen run owns ACTIVE_RUN.txt"))?;
        self.lock = Some(lock);
        Ok(())
    }
    fn publish(&mut self) -> Result<()> {
        if self.lock.is_none() {
            return Err(error("ACTIVE_RUN lock must be acquired before publication"));
        }
        let pending = self.path.with_extension("txt.pending");
        let mut file = fs::File::create(&pending)?;
        std::io::Write::write_all(
            &mut file,
            format!("{}\n", std::path::absolute(&self.run)?.display()).as_bytes(),
        )?;
        file.sync_all()?;
        drop(file);
        fs::rename(pending, &self.path)?;
        self.published = true;
        Ok(())
    }
}
impl Drop for ActiveRun {
    fn drop(&mut self) {
        if self.published {
            if let Err(error) = fs::remove_file(&self.path) {
                if error.kind() != std::io::ErrorKind::NotFound {
                    eprintln!("Could not remove ACTIVE_RUN.txt: {error}");
                }
            }
        }
    }
}
pub(super) fn first_sample(
    key: u64,
    local: &mut std::collections::HashSet<u64>,
    shared: &std::sync::RwLock<std::collections::HashSet<u64>>,
) -> Result<bool> {
    Ok(!shared
        .read()
        .map_err(|_| error("Dedupe lock poisoned"))?
        .contains(&key)
        && local.insert(key))
}

pub(super) fn cached_annotation(
    key: u64,
    labels: &mut std::collections::HashMap<u64, super::uci::Label>,
    query: impl FnOnce() -> Result<super::uci::Label>,
) -> Result<super::uci::Label> {
    if let Some(label) = labels.get(&key) {
        return Ok(label.clone());
    }
    let label = query()?;
    labels.insert(key, label.clone());
    Ok(label)
}

#[cfg(test)]
mod active_tests {
    use super::*;
    #[test]
    fn active_run_is_published_exclusively_and_cleaned_at_exit() {
        let root = std::env::temp_dir().join(format!(
            "coach-active-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let run = root.join("run");
        fs::create_dir_all(&run).unwrap();
        let path = root.join("ACTIVE_RUN.txt");
        fs::write(&path, "stale prior crash").unwrap();
        {
            let mut active = ActiveRun::new(&run);
            active.acquire().unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), "stale prior crash");
            active.publish().unwrap();
            assert_eq!(
                fs::read_to_string(&path).unwrap().trim(),
                std::path::absolute(&run).unwrap().to_string_lossy()
            );
            let mut other = ActiveRun::new(&run);
            assert!(other.acquire().is_err());
            drop(other);
            assert!(path.is_file());
        }
        assert!(!path.exists());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn acquiring_and_releasing_unpublished_lock_preserves_existing_pointer() {
        let root = std::env::temp_dir().join(format!(
            "coach-active-preflight-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let run = root.join("new-run");
        fs::create_dir_all(&root).unwrap();
        let pointer = root.join("ACTIVE_RUN.txt");
        fs::write(&pointer, "stale pointer stays unchanged until publication").unwrap();
        {
            let mut active = ActiveRun::new(&run);
            active.acquire().unwrap();
            assert!(!run.exists());
            assert_eq!(
                fs::read_to_string(&pointer).unwrap(),
                "stale pointer stays unchanged until publication"
            );
        }
        assert_eq!(
            fs::read_to_string(&pointer).unwrap(),
            "stale pointer stays unchanged until publication"
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn owned_run_failure_still_writes_incomplete_summary() {
        let root = std::env::temp_dir().join(format!(
            "coach-owned-summary-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let net = root.join("net.bin");
        fs::write(&net, b"net").unwrap();
        let run = root.join("run");
        let mut c = Config::from_args(vec![
            "--net".into(),
            net.to_string_lossy().into_owned(),
            "--out".into(),
            run.to_string_lossy().into_owned(),
        ])
        .unwrap();
        {
            let mut active = ActiveRun::new(&run);
            active.acquire().unwrap();
            let _data = Dataset::open(&mut c, &[], b"net", "Stockfish 19", "hash").unwrap();
            let _summary = SummaryGuard {
                out: run.clone(),
                teacher: PathBuf::from("teacher"),
                pgn: None,
                saved: false,
            };
        }
        assert!(run.join("INCOMPLETE").is_file());
        assert!(!run.join("COMPLETE").exists());
        assert!(
            fs::read_to_string(run.join("RUN-SUMMARY.txt"))
                .unwrap()
                .contains("Status: INCOMPLETE")
        );
        assert!(!root.join("ACTIVE_RUN.txt").exists());
        fs::remove_dir_all(root).unwrap();
    }
}
