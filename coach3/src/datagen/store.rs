//! Single-writer append transactions. Checkpointed lengths recover an interrupted tail.
use super::{error, result_string, Config, Game, Result, Sample};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
};

pub(super) fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub(super) fn atomic_json(path: &Path, value: &impl Serialize) -> Result<()> {
    let temp = path.with_extension("json.pending");
    let mut file = File::create(&temp)?;
    serde_json::to_writer_pretty(&mut file, value)?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    drop(file);
    fs::rename(temp, path)?;
    Ok(())
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Counts {
    pub games: u64,
    pub resolved_games: u64,
    pub unresolved_games: u64,
    pub positions: u64,
    pub weighted_rows: u64,
    pub dedupe_skipped: u64,
    pub teacher_mates_skipped: u64,
    pub score_filtered: u64,
    pub start_positions_skipped: u64,
    pub sampling_cutoffs: u64,
    pub after_cutoff_skipped: u64,
    #[serde(rename = "histogram_points_0_5_5_10_10_20_20_40_40_100")]
    pub histogram: [u64; 5],
    pub coach_nodes: u64,
    pub sf_nodes: u64,
    pub coach_searches: u64,
    pub teacher_positions: u64,
    pub coach_ms: f64,
    pub stockfish_ms: f64,
}
impl Counts {
    pub fn add(&mut self, other: &Self) {
        self.games += other.games;
        self.resolved_games += other.resolved_games;
        self.unresolved_games += other.unresolved_games;
        self.positions += other.positions;
        self.weighted_rows += other.weighted_rows;
        self.dedupe_skipped += other.dedupe_skipped;
        self.teacher_mates_skipped += other.teacher_mates_skipped;
        self.score_filtered += other.score_filtered;
        self.start_positions_skipped += other.start_positions_skipped;
        self.sampling_cutoffs += other.sampling_cutoffs;
        self.after_cutoff_skipped += other.after_cutoff_skipped;
        self.coach_nodes += other.coach_nodes;
        self.sf_nodes += other.sf_nodes;
        self.coach_searches += other.coach_searches;
        self.teacher_positions += other.teacher_positions;
        self.coach_ms += other.coach_ms;
        self.stockfish_ms += other.stockfish_ms;
        for (a, b) in self.histogram.iter_mut().zip(other.histogram) {
            *a += b;
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub(super) struct Policy {
    nodes: u64,
    sf_nodes: u64,
    hash: usize,
    max_plies: usize,
    win_cp: i32,
    win_plies: usize,
    draw_cp: i32,
    draw_plies: usize,
    adjudicate_after: usize,
    weight_disagreement: bool,
    disagreement_wdl: i32,
    #[serde(default = "default_label_scale")]
    label_scale: f64,
}
fn default_label_scale() -> f64 {
    1.0
}
impl Policy {
    fn from(c: &Config) -> Self {
        Self {
            nodes: c.nodes,
            sf_nodes: c.sf_nodes,
            hash: c.hash,
            max_plies: c.max_plies,
            win_cp: c.win_cp,
            win_plies: c.win_plies,
            draw_cp: c.draw_cp,
            draw_plies: c.draw_plies,
            adjudicate_after: c.adjudicate_after,
            weight_disagreement: c.weight_disagreement,
            disagreement_wdl: c.disagreement_wdl,
            label_scale: c.label_scale,
        }
    }
    fn restore(&self, c: &mut Config) -> Result<()> {
        if !self.label_scale.is_finite() || !(0.01..=100.0).contains(&self.label_scale) {
            return Err(error("Invalid saved label scale"));
        }
        let supplied = serde_json::to_value(Self::from(c))?;
        let saved = serde_json::to_value(self)?;
        for (key, value) in supplied
            .as_object()
            .ok_or_else(|| error("Policy is not an object"))?
        {
            let flag = format!("--{}", key.replace('_', "-"));
            if c.explicit.contains(&flag) && saved[key] != *value {
                let given_flag =
                    if flag == "--weight-disagreement" && c.explicit.contains("--no-weight") {
                        "--no-weight"
                    } else {
                        flag.as_str()
                    };
                return Err(error(format!(
                    "Resume label-policy mismatch: {given_flag}; omit it to inherit saved settings"
                )));
            }
        }
        c.nodes = self.nodes;
        c.sf_nodes = self.sf_nodes;
        c.hash = self.hash;
        c.max_plies = self.max_plies;
        c.win_cp = self.win_cp;
        c.win_plies = self.win_plies;
        c.draw_cp = self.draw_cp;
        c.draw_plies = self.draw_plies;
        c.adjudicate_after = self.adjudicate_after;
        c.weight_disagreement = self.weight_disagreement;
        c.disagreement_wdl = self.disagreement_wdl;
        c.label_scale = self.label_scale;
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Manifest {
    pub schema: u32,
    pub score_units: String,
    #[serde(default)]
    pub dataset_id: String,
    pub net_sha256: String,
    pub stockfish_name: String,
    pub stockfish_sha256: String,
    pub book_sha256: String,
    pub seed: u64,
    pub policy: Policy,
    pub source_commit: String,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Checkpoint {
    counts: Counts,
    lengths: [u64; 4],
    next_game_id: u64,
    generation_seconds: f64,
}
pub(super) struct Labelled {
    pub sample: Sample,
    pub sf: i32,
    pub raw_sf: i32,
    pub wdl_white: [u16; 3],
    pub sf_nodes: u64,
}
pub(super) struct Finished {
    pub id: u64,
    pub game: Game,
    pub rows: Vec<Labelled>,
    pub annotations: Vec<super::pgn::Annotation>,
    pub counts: Counts,
}

pub(super) struct Dataset {
    pub manifest: Manifest,
    pub seen: Arc<RwLock<HashSet<u64>>>,
    pub counts: Counts,
    pub next_game_id: u64,
    pub generation_seconds: f64,
    pub out: PathBuf,
    files: [File; 4],
    _lock: File,
}
impl Dataset {
    pub fn open(
        c: &mut Config,
        book: &[Vec<String>],
        net: &[u8],
        name: &str,
        teacher_sha: &str,
    ) -> Result<Self> {
        if c.resume && !c.out.is_dir() {
            return Err(error("Resume dataset folder does not exist"));
        }
        fs::create_dir_all(&c.out)?;
        // Do not leave a lock file when a new run is refused as nonempty.
        if !c.resume
            && fs::read_dir(&c.out)?
                .any(|entry| entry.is_ok_and(|e| e.file_name() != ".datagen.lock"))
        {
            return Err(error(
                "New dataset output must be empty; use --resume for an existing dataset",
            ));
        }
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(c.out.join(".datagen.lock"))?;
        lock.try_lock_exclusive()
            .map_err(|_| error("Dataset is already locked by another datagen process"))?;
        let net_sha = sha(net);
        let book_text = book
            .iter()
            .map(|line| line.join(" "))
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        let manifest_path = c.out.join("metadata.json");
        let checkpoint_path = c.out.join("checkpoint.json");
        let (manifest, state) = if c.resume {
            if !manifest_path.is_file() || !checkpoint_path.is_file() {
                return Err(error("Legacy/uncheckpointed dataset cannot be resumed safely. Keep it unchanged and start a new Stockfish 19 dataset."));
            }
            let mut manifest: Manifest = serde_json::from_reader(File::open(&manifest_path)?)?;
            if manifest.schema != super::score_units::SCHEMA
                || manifest.score_units != super::score_units::UNITS
            {
                return Err(error("Unsupported dataset schema"));
            }
            let snapshot_path = c.out.join("net.snapshot.bin");
            let snapshot = fs::read(&snapshot_path).map_err(|e| {
                error(format!(
                    "Cannot read net snapshot {}: {e}",
                    snapshot_path.display()
                ))
            })?;
            if manifest.net_sha256 != net_sha || sha(&snapshot) != net_sha {
                return Err(error(format!("Resume refused: net snapshot SHA-256 differs from selected net {} (snapshot {})", c.net.display(), snapshot_path.display())));
            }
            if manifest.stockfish_name != name || manifest.stockfish_sha256 != teacher_sha {
                return Err(error("Resume refused: Stockfish name/SHA-256 differs"));
            }
            if manifest.book_sha256 != sha(book_text.as_bytes()) {
                return Err(error("Resume refused: opening book differs"));
            }
            if c.explicit.contains("--seed") && c.seed != manifest.seed {
                return Err(error("Resume seed differs; omit --seed to inherit it"));
            }
            if manifest.dataset_id.is_empty() {
                manifest.dataset_id = format!("{}-{}", manifest.net_sha256, c.out.display());
                atomic_json(&manifest_path, &manifest)?;
            }
            manifest.policy.restore(c)?;
            c.seed = manifest.seed;
            let state: Checkpoint = serde_json::from_reader(File::open(checkpoint_path)?)?;
            (manifest, state)
        } else {
            if fs::read_dir(&c.out)?
                .any(|entry| entry.is_ok_and(|e| e.file_name() != ".datagen.lock"))
            {
                return Err(error(
                    "New dataset output must be empty; use --resume for an existing dataset",
                ));
            }
            let manifest = Manifest {
                schema: super::score_units::SCHEMA,
                score_units: super::score_units::UNITS.into(),
                dataset_id: format!(
                    "{}-{}-{}",
                    std::process::id(),
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)?
                        .as_nanos(),
                    c.seed
                ),
                net_sha256: net_sha,
                stockfish_name: name.into(),
                stockfish_sha256: teacher_sha.into(),
                book_sha256: sha(book_text.as_bytes()),
                seed: c.seed,
                policy: Policy::from(c),
                source_commit: option_env!("COACH_DATAGEN_COMMIT")
                    .unwrap_or("unrecorded")
                    .into(),
            };
            fs::write(c.out.join("net.snapshot.bin"), net)?;
            fs::write(c.out.join("book.snapshot.uci"), book_text)?;
            atomic_json(&manifest_path, &manifest)?;
            (manifest, Checkpoint::default())
        };
        let names = [
            "positions-00.txt",
            "scores-00.tsv",
            "games-00.tsv",
            "zobrist.bin",
        ];
        let mut opened = Vec::new();
        for (i, name) in names.iter().enumerate() {
            let mut options = OpenOptions::new();
            options.read(true).write(true);
            if c.resume {
                options.create(false);
            } else {
                options.create_new(true);
            }
            let mut file = options.open(c.out.join(name))?;
            if c.resume && file.metadata()?.len() < state.lengths[i] {
                return Err(error(format!(
                    "Committed file is shorter than checkpoint: {name}"
                )));
            }
            file.seek(SeekFrom::End(0))?;
            opened.push(file);
        }
        let mut files: [File; 4] = opened.try_into().map_err(|_| error("Dataset file count"))?;
        // Every committed length is validated before truncating ANY crash tail.
        if c.resume {
            for (file, length) in files.iter_mut().zip(state.lengths) {
                file.set_len(length)?;
                file.seek(SeekFrom::End(0))?;
            }
        }
        if !c.resume {
            files[1].write_all(b"game_id\tply\tfen\tmove\tcoach_cp_white\tstockfish_cp_white\tresult_white\tweight\tcoach_nodes\tsf_nodes\tzobrist_key\traw_stockfish_cp_white\tsf_w\tsf_d\tsf_l\tdisagreement_points\n")?;
            files[2]
                .write_all(b"game_id\tresult_white\treason\tbook_line\trandom_plies\tmoves\tstart_stockfish_cp_white\tsampling_stop_ply\n")?;
        }
        files[3].seek(SeekFrom::Start(0))?;
        let mut keys = Vec::new();
        files[3].read_to_end(&mut keys)?;
        if keys.len() % 8 != 0 {
            return Err(error("Truncated Zobrist index"));
        }
        let seen: HashSet<u64> = keys
            .chunks_exact(8)
            .map(|v| u64::from_le_bytes(v.try_into().expect("eight bytes")))
            .collect();
        if seen.len() as u64 != state.counts.positions {
            return Err(error("Zobrist count differs from checkpoint"));
        }
        files[3].seek(SeekFrom::End(0))?;
        let mut this = Self {
            manifest,
            seen: Arc::new(RwLock::new(seen)),
            counts: state.counts,
            next_game_id: state.next_game_id,
            generation_seconds: state.generation_seconds,
            out: c.out.clone(),
            files,
            _lock: lock,
        };
        // The OS lock is the concurrency guard; these markers describe dataset completeness.
        fs::write(
            c.out.join("INCOMPLETE"),
            "Running or interrupted before a durable graceful finish.\n",
        )?;
        if c.out.join("COMPLETE").exists() {
            fs::remove_file(c.out.join("COMPLETE"))?;
        }
        this.checkpoint(this.generation_seconds)?;
        Ok(this)
    }
    fn checkpoint(&mut self, seconds: f64) -> Result<()> {
        for file in &mut self.files {
            file.flush()?;
            file.sync_data()?;
        }
        let mut lengths = [0; 4];
        for (i, file) in self.files.iter().enumerate() {
            lengths[i] = file.metadata()?.len();
        }
        atomic_json(
            &self.out.join("checkpoint.json"),
            &Checkpoint {
                counts: self.counts.clone(),
                lengths,
                next_game_id: self.next_game_id,
                generation_seconds: seconds,
            },
        )?;
        Ok(())
    }
    pub fn commit(&mut self, finished: Finished, seconds: f64) -> Result<Counts> {
        let Finished {
            id,
            game,
            rows,
            mut counts,
            ..
        } = finished;
        let mut keys = HashSet::new();
        let seen = self
            .seen
            .read()
            .map_err(|_| error("Dedupe lock poisoned"))?;
        for labelled in rows {
            let row = labelled.sample;
            if seen.contains(&row.key) || !keys.insert(row.key) {
                counts.dedupe_skipped += 1;
                continue;
            }
            let result = game
                .result
                .ok_or_else(|| error("Label on unresolved game"))?;
            let delta = super::score_units::disagreement_scaled(
                row.coach,
                labelled.sf,
                self.manifest.policy.label_scale,
            );
            let policy = &self.manifest.policy;
            let weight = if policy.weight_disagreement && delta > f64::from(policy.disagreement_wdl)
            {
                2
            } else {
                1
            };
            let line = super::bullet_line(&row.fen, labelled.sf, result)?;
            for _ in 0..weight {
                writeln!(self.files[0], "{line}")?;
            }
            writeln!(
                self.files[1],
                "{id}\t{}\t{}\t{}\t{}\t{}\t{}\t{weight}\t{}\t{}\t{:016x}\t{}\t{}\t{}\t{}\t{delta:.9}",
                row.ply,
                row.fen,
                row.mv,
                row.coach,
                labelled.sf,
                result_string(result),
                row.nodes,
                labelled.sf_nodes,
                row.key,
                labelled.raw_sf,
                labelled.wdl_white[0], labelled.wdl_white[1], labelled.wdl_white[2]
            )?;
            self.files[3].write_all(&row.key.to_le_bytes())?;
            counts.positions += 1;
            counts.weighted_rows += weight;
            counts.histogram[super::score_units::bucket(delta)] += 1;
        }
        drop(seen);
        writeln!(
            self.files[2],
            "{id}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            game.result.map(result_string).unwrap_or("*"),
            game.reason,
            game.line,
            game.random_plies,
            game.moves.join(" "),
            game.start_sf_white,
            game.sampling_stop_ply
                .map(|p| p.to_string())
                .unwrap_or_else(|| "-".into())
        )?;
        let before = self.counts.clone();
        let next = self.next_game_id;
        self.counts.add(&counts);
        self.next_game_id = self.next_game_id.max(id + 1);
        if let Err(e) = self.checkpoint(seconds) {
            self.counts = before;
            self.next_game_id = next;
            return Err(e);
        }
        self.seen
            .write()
            .map_err(|_| error("Dedupe lock poisoned"))?
            .extend(keys);
        Ok(counts)
    }
    pub fn finish(&mut self, seconds: f64, report: &serde_json::Value) -> Result<()> {
        self.checkpoint(seconds)?;
        atomic_json(&self.out.join("stats.json"), report)?;
        fs::write(
            self.out.join("COMPLETE"),
            "Gracefully completed; limits may be reached before game cap.\n",
        )?;
        fs::remove_file(self.out.join("INCOMPLETE"))?;
        Ok(())
    }
}
