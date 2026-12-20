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
mod mix_reader;
mod text_data;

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
#[derive(Clone, Copy)]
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
            .save_format(&[
                SavedFormat::id("l0w").round().quantise::<i16>(QA),
                SavedFormat::id("l0b").round().quantise::<i16>(QA),
                SavedFormat::id("l1w").round().quantise::<i16>(shape.qb),
                SavedFormat::id("l1b")
                    .round()
                    .quantise::<i16>(QA * shape.qb),
                SavedFormat::custom(shape.tag()),
            ])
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

    let selfplay = args.value("--selfplay");
    let selfplay_share: f64 = args.num("--selfplay-share", 0.1);
    if selfplay.is_some() {
        assert!(
            args.rest.iter().any(|x| x == "--sir-approved"),
            "HOLD TRAINING: --sir-approved is required for a mixed test"
        );
        assert!(
            selfplay_share.is_finite() && selfplay_share > 0.0 && selfplay_share < 1.0,
            "Invalid selfplay share"
        );
        assert!(
            args.value("--resume").is_none(),
            "Mixed test resume is not supported; do not silently change a saved mix"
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
    let mut trainer = build_trainer!(shape);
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
        save_rate: 10,
    };

    let settings = LocalSettings {
        threads,
        test_set: None,
        output_directory: &out,
        batch_queue_size: 64,
    };

    // 4096 MB shuffle buffer: about 128 million positions mixed at a time.
    // Several files joined with '+' are read one after the other each pass.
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
    if let Some(selfplay) = selfplay {
        let prepared = text_data::PreparedText::new(&[selfplay.as_str()]);
        let paths: Vec<&str> = prepared.files.iter().map(String::as_str).collect();
        let leela = loader::SfBinpackLoader::new_concat_multiple(&files, 256, threads, filter);
        let own = loader::DirectSequentialDataLoader::new(&paths);
        let mixed = mix_reader::MixedReader::new(leela, own, selfplay_share);
        let rows = std::fs::metadata(&prepared.files[0]).unwrap().len() / 32;
        println!(
            "Mixed test: selfplay share {selfplay_share:.6}, {rows} selfplay records; dataset repeats cyclically"
        );
        std::fs::create_dir_all(&out).expect("create mixed output directory");
        std::fs::write(format!("{out}/{net_id}-mix.json"),serde_json::to_vec_pretty(&serde_json::json!({
            "base_binpacks":files,"selfplay":selfplay,"selfplay_share":selfplay_share,
            "selfplay_records":rows,"hidden":shape.hidden,"qb":shape.qb,"l1_clip":shape.l1_clip,
            "superbatches":superbatches,"wdl":wdl_share,"eval_scale":SCALE,
            "source_commit":option_env!("COACH_DATAGEN_COMMIT").unwrap_or("unrecorded"),
            "selfplay_presentations_approx":selfplay_share*(superbatches*BATCHES_PER_SUPERBATCH*BATCH_SIZE) as f64,
            "selfplay_epochs_approx":selfplay_share*(superbatches*BATCHES_PER_SUPERBATCH*BATCH_SIZE) as f64/rows as f64,
            "training":"explicitly approved at invocation"
        })).unwrap()).expect("write mix manifest");
        trainer.run(&schedule, &settings, &mixed);
    } else if args.rest.iter().any(|a| a == "--text") {
        let prepared = text_data::PreparedText::new(&files);
        let paths: Vec<&str> = prepared.files.iter().map(String::as_str).collect();
        let loader = loader::DirectSequentialDataLoader::new(&paths);
        trainer.run(&schedule, &settings, &loader);
    } else {
        let loader = loader::SfBinpackLoader::new_concat_multiple(&files, 4096, threads, filter);
        trainer.run(&schedule, &settings, &loader);
    }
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
        eprintln!("usage: coach4-trainer train|eval|count ...");
        std::process::exit(2);
    }
    let cmd = all.remove(0);
    let args = Args { rest: all };
    match cmd.as_str() {
        "train" => train(&args),
        "eval" => eval(&args),
        "count" => count(&args),
        other => {
            eprintln!("unknown command {other}");
            std::process::exit(2);
        }
    }
}
