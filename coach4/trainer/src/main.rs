//! Coach 4.0 networks: `(768 -> H)x2 -> 1`, SCReLU, no buckets.
//!
//! Built on bullet's `simple` example at the pinned commit. The quantised file
//! (`quantised.bin` in each checkpoint) is exactly what Coach's `nnue.rs`
//! reads: l0w [768][H] i16 at QA, l0b [H] i16 at QA, l1w [2H] i16 at QB
//! (side to move first), l1b i16 at QA*QB, the tag `CoachQB=` + QB as u16,
//! padded to 64 bytes.
//!
//! The first net used H 256, QB 64 and bullet's default clip of 1.98. Finer
//! output rounding: QB 128 with the output layer clipped to 0.99, which keeps
//! every rounded output weight at 127 or less (Coach's fast path).
//!
//! Usage (from this folder, after `cargo build --release --features cuda`):
//!   coach4-trainer train  <binpack[+binpack...]> [--id NAME] [--superbatches N] [--wdl X]
//!                         [--lr X] [--threads N] [--out DIR] [--resume DIR --start N]
//!                         [--hidden 256] [--qb 64] [--l1-clip 1.98]
//!   coach4-trainer eval   <checkpoint dir> <fens.txt>   (width read from raw.bin)
//!   coach4-trainer count  <binpack> [--limit N]
mod checkpoint;
mod mix_reader;
mod mixed;
mod progress;
mod shape_metadata;
mod text_data;
mod training;

use bullet::{
    game::inputs::Chess768,
    nn::optimiser::{AdamW, AdamWParams},
    trainer::{
        save::SavedFormat,
        schedule::{TrainingSchedule, TrainingSteps, lr, wdl},
        settings::LocalSettings,
    },
    value::{ValueTrainerBuilder, loader},
};

const SCALE: f32 = 400.0;
const QA: i16 = 255;

/// The net's width and output rounding, chosen per run (`settings.cmd`).
/// A resumed run must use the same values as the run it continues.
#[derive(Clone, Copy, Debug)]
struct Shape {
    /// Hidden layer width. Coach reads it from the file size.
    hidden: usize,
    /// Output-layer scale. Written into the file's tag for Coach.
    qb: i16,
    /// Clip for the output weights and bias (bullet's default is 1.98).
    l1_clip: f32,
}

impl Shape {
    fn from_args(args: &Args) -> Self {
        let shape = Shape {
            hidden: args.num("--hidden", 256),
            qb: args.num("--qb", 64),
            l1_clip: args.num("--l1-clip", 1.98),
        };
        assert!(
            shape.hidden.is_multiple_of(16) && (16..=4096).contains(&shape.hidden),
            "--hidden must be a multiple of 16 from 16 to 4096"
        );
        assert!((16..=1024).contains(&shape.qb), "--qb must be 16 to 1024");
        assert!(
            shape.l1_clip > 0.0 && shape.l1_clip <= 1.98,
            "--l1-clip must be above 0 and at most 1.98"
        );
        // The output bias is stored as i16 at QA * QB.
        assert!(
            f32::from(QA) * f32::from(shape.qb) * shape.l1_clip <= 32767.0,
            "--qb {} with --l1-clip {} overflows the output bias; lower the clip to {:.3}",
            shape.qb,
            shape.l1_clip,
            32767.0 / (f32::from(QA) * f32::from(shape.qb))
        );
        if (f32::from(shape.qb) * shape.l1_clip).round() > 127.0 {
            eprintln!(
                "note: output weights can round above 127, so Coach uses its slower exact output code"
            );
        }
        shape
    }

    /// `CoachQB=` then QB as a little-endian u16 (see Coach's nnue.rs).
    fn tag(self) -> Vec<u8> {
        let mut tag = b"CoachQB=".to_vec();
        tag.extend_from_slice(&(self.qb as u16).to_le_bytes());
        tag
    }
}

/// One superbatch = 6104 x 16384 = about 100 million positions.
const BATCH_SIZE: usize = 16_384;
const BATCHES_PER_SUPERBATCH: usize = 6104;

struct Args {
    rest: Vec<String>,
}

impl Args {
    fn value(&self, flag: &str) -> Option<String> {
        self.rest
            .iter()
            .position(|a| a == flag)
            .and_then(|i| self.rest.get(i + 1).cloned())
    }
    fn values(&self, flag: &str) -> Vec<String> {
        self.rest
            .iter()
            .enumerate()
            .filter(|(_, a)| a.as_str() == flag)
            .flat_map(|(i, _)| {
                let value = self.rest.get(i + 1).expect("missing repeated option value");
                assert!(!value.starts_with("--"), "missing value for {flag}");
                let values: Vec<_> = value
                    .split('+')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect::<Vec<_>>();
                assert!(!values.is_empty(), "empty path list for {flag}");
                values
            })
            .collect()
    }
    fn num<T: std::str::FromStr>(&self, flag: &str, default: T) -> T {
        self.value(flag)
            .map(|v| v.parse().unwrap_or_else(|_| panic!("bad value for {flag}")))
            .unwrap_or(default)
    }
}

/// The positions kept for training: past the opening book plies, not in
/// check, not a mate-range score, and the played move is quiet (so the
/// position's score is not in the middle of an exchange).
fn filter(entry: &loader::sfbinpack::TrainingDataEntry) -> bool {
    use loader::sfbinpack::{MoveType, PieceType};
    entry.ply >= 16
        && !entry.pos.is_checked(entry.pos.side_to_move())
        && entry.score.unsigned_abs() <= 10000
        && entry.mv.mtype() == MoveType::Normal
        && entry.pos.piece_at(entry.mv.to()).piece_type() == PieceType::None
}

/// The network and its save format (a macro so the trainer's long generic
/// type never has to be written out).
macro_rules! build_trainer {
    ($shape:expr) => {{
        let shape: Shape = $shape;
        let hidden = shape.hidden;
        let mut trainer = ValueTrainerBuilder::default()
            .dual_perspective()
            .optimiser(AdamW)
            .inputs(Chess768)
            .save_format(&saved_format(shape))
            .loss_fn(|output, target| output.sigmoid().squared_error(target))
            .build(move |builder, stm_inputs, ntm_inputs| {
                let l0 = builder.new_affine("l0", 768, hidden);
                let l1 = builder.new_affine("l1", 2 * hidden, 1);
                let stm_hidden = l0.forward(stm_inputs).screlu();
                let ntm_hidden = l0.forward(ntm_inputs).screlu();
                l1.forward(stm_hidden.concat(ntm_hidden))
            });
        let l1_params = AdamWParams {
            min_weight: -shape.l1_clip,
            max_weight: shape.l1_clip,
            ..AdamWParams::default()
        };
        trainer.optimiser.set_params_for_weight("l1w", l1_params);
        trainer.optimiser.set_params_for_weight("l1b", l1_params);
        trainer
    }};
}

fn saved_format(shape: Shape) -> Vec<SavedFormat> {
    vec![
        SavedFormat::id("l0w").round().quantise::<i16>(QA),
        SavedFormat::id("l0b").round().quantise::<i16>(QA),
        SavedFormat::id("l1w").round().quantise::<i16>(shape.qb),
        SavedFormat::id("l1b")
            .round()
            .quantise::<i16>(QA * shape.qb),
        SavedFormat::custom(shape.tag()),
    ]
}

fn train(args: &Args) {
    let data = args
        .rest
        .first()
        .expect("give the path of the .binpack file");
    let net_id = args
        .value("--id")
        .unwrap_or_else(|| "coach4-768x256".to_string());
    let superbatches: usize = args.num("--superbatches", 40);
    let start: usize = args.num("--start", 1);
    // Share of the game result in the target (the rest is the engine score).
    let wdl_share: f32 = args.num("--wdl", 0.3);
    let initial_lr: f32 = args.num("--lr", 0.001);
    let threads: usize = args.num("--threads", 6);
    let out = args
        .value("--out")
        .unwrap_or_else(|| "checkpoints".to_string());

    let selfplay = args.values("--selfplay");
    let init_from = args.value("--init-from");
    let trial = std::env::var_os("COACH_LC0_TRIAL_DIR").is_some();
    let order = if trial {
        "seeded Leela, ordered conversion, exact mixed stream replay"
    } else {
        "upstream Leela entropy/multithreaded; not reproducibly seeded"
    };
    let seed: u64 = args.num("--seed", 0x1234_5678_9abc_def0);
    assert!(seed != 0, "--seed must be nonzero");
    if init_from.is_some() {
        assert!(
            args.value("--id").is_some(),
            "--init-from requires a new explicit --id"
        );
        assert!(
            !net_id.is_empty()
                && net_id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'),
            "Invalid fresh net id"
        );
        assert!(
            args.rest.iter().any(|x| x == "--sir-approved"),
            "HOLD TRAINING: --sir-approved is required for fine tuning"
        );
        assert!(
            args.value("--resume").is_none(),
            "--init-from and --resume are mutually exclusive"
        );
        assert!(
            start == 1,
            "--init-from starts a fresh schedule at superbatch 1"
        );
        assert!(
            superbatches > 0 && initial_lr.is_finite() && initial_lr > 0.0,
            "Invalid fresh schedule"
        );
        assert!(
            !std::path::Path::new(&out)
                .join(format!("{net_id}-training.json"))
                .exists(),
            "New fine-tune id required"
        );
        for n in 1..=superbatches {
            assert!(
                !std::path::Path::new(&out)
                    .join(format!("{net_id}-{n}"))
                    .exists(),
                "Fine-tune checkpoint id exists"
            );
        }
    }
    let score_only = args.rest.iter().any(|x| x == "--selfplay-score-only");
    assert!(
        !score_only || !selfplay.is_empty(),
        "score-only needs selfplay"
    );
    let selfplay_share: f64 = args.num("--selfplay-share", 0.1);
    if !selfplay.is_empty() {
        assert!(
            args.rest.iter().any(|x| x == "--sir-approved"),
            "HOLD TRAINING: --sir-approved is required for a mixed test"
        );
        assert!(
            selfplay_share.is_finite() && selfplay_share > 0.0 && selfplay_share < 1.0,
            "Invalid selfplay share"
        );

        assert!(
            !args.rest.iter().any(|x| x == "--text"),
            "Base data must be Leela binpack when --selfplay is supplied"
        );
    } else {
        assert!(
            args.value("--selfplay-share").is_none(),
            "--selfplay-share needs --selfplay"
        );
    }
    let shape = Shape::from_args(args);
    println!(
        "net: (768 -> {})x2 -> 1, QB {}, output clip {}",
        shape.hidden, shape.qb, shape.l1_clip
    );
    let init_meta = init_from.as_ref().map(|dir| {
        checkpoint::validate(std::path::Path::new(dir), shape)
            .unwrap_or_else(|e| panic!("--init-from {dir}: {e}"))
    });
    let mut trainer = build_trainer!(shape);
    if let Some(dir) = &init_from {
        trainer
            .optimiser
            .load_weights_from_file(&format!("{dir}/optimiser_state/weights.bin"))
            .expect("load initial weights only");
        println!(
            "Fine tune: weights only, fresh Adam state, fresh schedule SB1/{superbatches}; seed {seed}"
        );
        println!("Data order: {order}");
    }
    if let Some(dir) = args.value("--resume") {
        trainer.load_from_checkpoint(&dir);
    }

    let schedule = TrainingSchedule {
        net_id: net_id.clone(),
        eval_scale: SCALE,
        steps: TrainingSteps {
            batch_size: BATCH_SIZE,
            batches_per_superbatch: BATCHES_PER_SUPERBATCH,
            start_superbatch: start,
            end_superbatch: superbatches,
        },
        wdl_scheduler: wdl::ConstantWDL { value: wdl_share },
        // Cosine decay to 0.3^5 of the start rate, as in bullet's progression example.
        lr_scheduler: lr::CosineDecayLR {
            initial_lr,
            final_lr: initial_lr * 0.3f32.powi(5),
            final_superbatch: superbatches,
        },
        save_rate: args.num("--save-rate", 10),
    };

    let settings = LocalSettings {
        threads,
        test_set: None,
        output_directory: &out,
        batch_queue_size: 64,
    };

    // 4096 MB shuffle buffer: about 128 million positions mixed at a time.
    // Leela files are interleaved by relative byte progress each pass.
    let files: Vec<&str> = data
        .split('+')
        .map(str::trim)
        .filter(|f| !f.is_empty())
        .collect();
    for file in &files {
        assert!(
            std::path::Path::new(file).is_file(),
            "data file not found: {file}"
        );
    }
    let metadata = shape_metadata::TrainingMetadata::from_paths(
        &files,
        &selfplay,
        if args.rest.iter().any(|a| a == "--text") {
            "base_text"
        } else {
            "leela_binpack"
        },
    )
    .expect("hash training data provenance");
    if init_from.is_some() {
        std::fs::create_dir_all(&out).expect("create fine-tune output");
        std::fs::write(format!("{out}/{net_id}-training.json"),serde_json::to_vec_pretty(&serde_json::json!({
            "init_from":init_from,"initial_checkpoint":init_meta,"weights_only":true,"fresh_optimizer":true,
            "start_superbatch":1,"superbatches":superbatches,"initial_lr":initial_lr,"final_lr":initial_lr*0.3f32.powi(5),
            "id":net_id,"hidden":shape.hidden,"qb":shape.qb,"l1_clip":shape.l1_clip,
            "seed":seed,"wdl":wdl_share,"threads":threads,"base_binpacks":files,
            "selfplay_share":if selfplay.is_empty(){0.0}else{selfplay_share},
            "leela_shuffle_buffer_mb":256,"data_order":order,
            "training":"explicitly approved at invocation"
        })).unwrap()).expect("write fresh schedule manifest");
    }
    if !selfplay.is_empty() {
        let source_paths: Vec<&str> = selfplay.iter().map(String::as_str).collect();
        let mut unique = std::collections::BTreeSet::new();
        for file in &source_paths {
            assert!(
                unique.insert(std::fs::canonicalize(file).expect("selfplay path")),
                "Duplicate selfplay source"
            );
        }
        let prepared = text_data::PreparedText::with_seed(&source_paths, seed);
        let paths: Vec<&str> = prepared.files.iter().map(String::as_str).collect();
        let leela = mixed::MixedBinpackLoader::new(&files, 256, threads, filter);
        let leela = if trial { leela.seeded(seed) } else { leela };
        let own = loader::DirectSequentialDataLoader::new(&paths);
        let mixed = mix_reader::MixedReader::new(
            training::Rows(leela, false),
            training::Rows(own, score_only),
            selfplay_share,
        )
        .with_seed(if args.value("--seed").is_some() {
            seed
        } else {
            0x436f616368
        });
        let mixed = if trial {
            mixed.replay_from((start - 1) * BATCHES_PER_SUPERBATCH * BATCH_SIZE)
        } else {
            mixed
        };
        let rows: u64 = prepared
            .sources
            .iter()
            .map(|s| s["rows"].as_u64().unwrap())
            .sum();
        let passes = expected_passes(selfplay_share, superbatches, rows);
        println!(
            "Expected passes per selfplay row: {passes:.6} = {selfplay_share} x {superbatches} x 100007936 / {rows}"
        );
        println!(
            "Mixed test: selfplay share {selfplay_share:.6}, {rows} selfplay records; dataset repeats cyclically"
        );
        std::fs::create_dir_all(&out).expect("create mixed output directory");
        let manifest = serde_json::json!({
            "selfplay_score_only":score_only, "lr":initial_lr,
            "base_binpacks":files,"selfplay":selfplay,"selfplay_sources":prepared.sources,"selfplay_share":selfplay_share,"seed":seed,
            "selfplay_records":rows,"hidden":shape.hidden,"qb":shape.qb,"l1_clip":shape.l1_clip,
            "superbatches":superbatches,"wdl":wdl_share,"eval_scale":SCALE,
            "source_commit":option_env!("COACH_DATAGEN_COMMIT").unwrap_or("unrecorded"),
            "selfplay_presentations_approx":selfplay_share*(superbatches*BATCHES_PER_SUPERBATCH*BATCH_SIZE) as f64,
            "selfplay_epochs_approx":selfplay_share*(superbatches*BATCHES_PER_SUPERBATCH*BATCH_SIZE) as f64/rows as f64,
            "training":"explicitly approved at invocation"
        });
        let path = format!("{out}/{net_id}-mix.json");
        if args.value("--resume").is_some() {
            let saved = std::fs::read(&path).expect("missing saved mix");
            assert!(
                saved == serde_json::to_vec_pretty(&manifest).unwrap(),
                "resume would change the saved mix"
            );
        } else {
            std::fs::write(path, serde_json::to_vec_pretty(&manifest).unwrap())
                .expect("write mix manifest");
        }
        training::run(
            &mut trainer,
            shape,
            &schedule,
            &settings,
            args.value("--resume").is_some(),
            &metadata,
            &mixed,
        );
    } else if args.rest.iter().any(|a| a == "--text") {
        let prepared = text_data::PreparedText::new(&files);
        let paths: Vec<&str> = prepared.files.iter().map(String::as_str).collect();
        let loader = loader::DirectSequentialDataLoader::new(&paths);
        training::run(
            &mut trainer,
            shape,
            &schedule,
            &settings,
            args.value("--resume").is_some(),
            &metadata,
            &training::Rows(loader, false),
        );
    } else {
        let loader = mixed::MixedBinpackLoader::new(
            &files,
            if init_from.is_some()
                || std::path::Path::new(&out)
                    .join(format!("{net_id}-training.json"))
                    .is_file()
            {
                256
            } else {
                4096
            },
            threads,
            filter,
        );
        training::run(
            &mut trainer,
            shape,
            &schedule,
            &settings,
            args.value("--resume").is_some(),
            &metadata,
            &training::Rows(loader, false),
        );
    }
}
fn expected_passes(share: f64, superbatches: usize, rows: u64) -> f64 {
    assert!(rows > 0, "Empty selfplay pool");
    share * superbatches as f64 * (BATCHES_PER_SUPERBATCH * BATCH_SIZE) as f64 / rows as f64
}

/// Prints bullet's own float evaluation (side to move, centipawns) for each
/// FEN, so Coach's integer output can be compared with it.
fn eval(args: &Args) {
    let checkpoint = args.rest.first().expect("give a checkpoint folder");
    let fens = args.rest.get(1).expect("give a file with one FEN per line");
    // The float score needs only the width, read from raw.bin:
    // (768 H + H + 2 H + 1) floats.
    let raw = std::fs::metadata(format!("{checkpoint}/raw.bin"))
        .expect("the checkpoint folder has no raw.bin")
        .len() as usize;
    assert!(
        raw.is_multiple_of(4) && (raw / 4 - 1).is_multiple_of(771),
        "raw.bin has an unexpected size"
    );
    let shape = Shape {
        hidden: (raw / 4 - 1) / 771,
        qb: 64,
        l1_clip: 1.98,
    };
    let mut trainer = build_trainer!(shape);
    trainer.load_from_checkpoint(checkpoint);
    for fen in std::fs::read_to_string(fens)
        .expect("read FEN file")
        .lines()
    {
        let fen = fen.trim();
        if fen.is_empty() || fen.starts_with('#') {
            continue;
        }
        let cp = SCALE * trainer.eval(fen);
        println!("{cp:.2}\t{fen}");
    }
}

/// Counts positions in a binpack and how many the filter keeps.
fn count(args: &Args) {
    use std::{fs::File, io::BufReader};
    let path = args
        .rest
        .first()
        .expect("give the path of the .binpack file");
    let limit: u64 = args.num("--limit", u64::MAX);
    let mut reader = BufReader::new(File::open(path).expect("open binpack"));
    let mut chunk = Vec::new();
    let (mut total, mut kept) = (0u64, 0u64);
    while total < limit
        && bullet::game::formats::sfbinpack::read_chunk_into(&mut reader, &mut chunk)
            .expect("read chunk")
    {
        let mut chunk_reader = bullet::game::formats::sfbinpack::ChunkReader::default();
        while chunk_reader.has_next(&chunk) {
            let entry = chunk_reader.next(&chunk);
            total += 1;
            kept += u64::from(filter(&entry));
        }
        if total % 50_000_000 < 200_000 {
            eprintln!("... {total} positions read");
        }
    }
    println!(
        "positions: {total}, kept by filter: {kept} ({:.1}%)",
        100.0 * kept as f64 / total.max(1) as f64
    );
}

fn main() {
    let mut all: Vec<String> = std::env::args().skip(1).collect();
    if all.is_empty() {
        eprintln!("usage: coach4-trainer train|eval|count|make-shape ...");
        std::process::exit(2);
    }
    let cmd = all.remove(0);
    let args = Args { rest: all };
    match cmd.as_str() {
        "train" => train(&args),
        "eval" => eval(&args),
        "count" => count(&args),
        "make-shape" => {
            if let Err(error) = shape_metadata::legacy_command(&args) {
                eprintln!("make-shape refused: {error}");
                std::process::exit(1);
            }
        }
        other => {
            eprintln!("unknown command {other}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod finetune_tests {
    use super::*;
    #[test]
    fn repeated_plus_pool_and_expected_passes() {
        let args = Args {
            rest: vec![
                "--selfplay".into(),
                "a+b".into(),
                "--selfplay".into(),
                "c".into(),
            ],
        };
        assert_eq!(args.values("--selfplay"), vec!["a", "b", "c"]);
        assert_eq!(BATCHES_PER_SUPERBATCH * BATCH_SIZE, 100_007_936);
        assert!((expected_passes(0.03, 8, 1_000_000) - 24.00190464).abs() < 1e-10);
    }
    #[test]
    fn weights_only_cpu_evaluation_and_shape_refusals() {
        let shape = Shape {
            hidden: 16,
            qb: 128,
            l1_clip: 0.99,
        };
        let source = build_trainer!(shape);
        let dir = std::env::temp_dir().join(format!(
            "coach-finetune-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let weights = source.optimiser.cpu_weights().unwrap();
        checkpoint::save_cpu_fixture(&weights, &dir, shape);
        assert!(checkpoint::validate(&dir, shape).is_ok());
        for bad in [
            Shape {
                hidden: 32,
                ..shape
            },
            Shape { qb: 64, ..shape },
            Shape {
                l1_clip: 1.0,
                ..shape
            },
        ] {
            assert!(checkpoint::validate(&dir, bad).is_err());
        }
        let mut loaded = build_trainer!(shape);
        loaded
            .optimiser
            .load_weights_from_file(dir.join("optimiser_state/weights.bin").to_str().unwrap())
            .unwrap();
        let copy = loaded.optimiser.cpu_weights().unwrap();
        for (id, a) in weights.iter() {
            assert_eq!(
                a.values
                    .f32()
                    .iter()
                    .map(|v| v.to_bits())
                    .collect::<Vec<_>>(),
                copy.get(id)
                    .values
                    .f32()
                    .iter()
                    .map(|v| v.to_bits())
                    .collect::<Vec<_>>()
            );
        }
        for fen in [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "4k3/8/3p4/4P3/8/8/4K3/8 b - - 0 20",
            "7k/8/8/8/8/8/P7/K7 w - - 0 1",
        ] {
            assert_eq!(
                checkpoint::cpu_eval(&weights, 16, fen).to_bits(),
                checkpoint::cpu_eval(&copy, 16, fen).to_bits()
            );
        }
        assert!(!dir.join("optimiser_state/momentum.bin").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod pool_tests {
    use super::*;
    #[test]
    fn two_completed_inputs_have_individual_hashes_and_row_counts() {
        let root = std::env::temp_dir().join(format!(
            "coach-pool-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut files = Vec::new();
        for (index, rows) in [2, 3].into_iter().enumerate() {
            let dir = root.join(index.to_string());
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("metadata.json"),r#"{"schema":3,"score_units":"wdl-logit-400-cap-1000-v1","policy":{"label_scale":1}}"#).unwrap();
            std::fs::write(dir.join("COMPLETE"), "").unwrap();
            let file = dir.join("positions-00.txt");
            std::fs::write(
                &file,
                "4k3/8/8/8/8/8/8/4K3 w - - 0 1 | 20 | 0.5\n".repeat(rows),
            )
            .unwrap();
            files.push(file.to_str().unwrap().to_owned());
        }
        let paths: Vec<&str> = files.iter().map(String::as_str).collect();
        {
            let prepared = text_data::PreparedText::with_seed(&paths, 42);
            assert_eq!(prepared.sources.len(), 2);
            for (i, n) in [2u64, 3].into_iter().enumerate() {
                assert_eq!(prepared.sources[i]["rows"].as_u64(), Some(n));
                assert_eq!(
                    prepared.sources[i]["sha256"],
                    checkpoint::sha256(std::path::Path::new(&files[i]))
                );
                assert_eq!(std::fs::metadata(&prepared.files[i]).unwrap().len(), n * 32);
            }
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod empty_pool_test {
    use super::*;
    #[test]
    #[should_panic(expected = "empty path list")]
    fn empty_selfplay_is_not_silently_unmixed() {
        Args {
            rest: vec!["--selfplay".into(), "".into()],
        }
        .values("--selfplay");
    }
}

#[cfg(test)]
fn progress_test_pool(
    shape: Shape,
) -> std::sync::Arc<bullet_trainer::run::HostPool<bullet::nn::ExecutionContext>> {
    let trainer = build_trainer!(shape);
    bullet_trainer::run::HostPool::new(trainer.optimiser.device())
}

#[cfg(test)]
fn save_shape_test_checkpoint(
    dir: &std::path::Path,
    shape: Shape,
    metadata: &shape_metadata::TrainingMetadata,
) {
    let trainer = build_trainer!(shape);
    training::save_checkpoint(
        &trainer.optimiser,
        &saved_format(shape),
        dir.to_str().unwrap(),
        shape,
        metadata,
    );
}
