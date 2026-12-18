//! Coach 4.0 first network: `(768 -> 256)x2 -> 1`, SCReLU, no buckets.
//!
//! Built on bullet's `simple` example at the pinned commit. The quantised file
//! (`quantised.bin` in each checkpoint) is exactly what Coach's `nnue.rs`
//! reads: l0w [768][H] i16 at QA, l0b [H] i16 at QA, l1w [2H] i16 at QB
//! (side to move first), l1b i16 at QA*QB, padded to 64 bytes.
//!
//! Usage (from this folder, after `cargo build --release --features cuda`):
//!   coach4-trainer train  <binpack> [--id NAME] [--superbatches N] [--wdl X]
//!                         [--lr X] [--threads N] [--out DIR] [--resume DIR --start N]
//!   coach4-trainer eval   <checkpoint dir> <fens.txt>
//!   coach4-trainer count  <binpack> [--limit N]
use bullet::{
    game::inputs::Chess768,
    nn::optimiser::AdamW,
    trainer::{
        save::SavedFormat,
        schedule::{TrainingSchedule, TrainingSteps, lr, wdl},
        settings::LocalSettings,
    },
    value::{ValueTrainerBuilder, loader},
};

/// Hidden layer width. Coach reads the width from the file size, so a
/// different width needs no Coach change (keep it a multiple of 32).
const HIDDEN_SIZE: usize = 256;
const SCALE: f32 = 400.0;
const QA: i16 = 255;
const QB: i16 = 64;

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
    () => {
        ValueTrainerBuilder::default()
            .dual_perspective()
            .optimiser(AdamW)
            .inputs(Chess768)
            .save_format(&[
                SavedFormat::id("l0w").round().quantise::<i16>(QA),
                SavedFormat::id("l0b").round().quantise::<i16>(QA),
                SavedFormat::id("l1w").round().quantise::<i16>(QB),
                SavedFormat::id("l1b").round().quantise::<i16>(QA * QB),
            ])
            .loss_fn(|output, target| output.sigmoid().squared_error(target))
            .build(|builder, stm_inputs, ntm_inputs| {
                let l0 = builder.new_affine("l0", 768, HIDDEN_SIZE);
                let l1 = builder.new_affine("l1", 2 * HIDDEN_SIZE, 1);
                let stm_hidden = l0.forward(stm_inputs).screlu();
                let ntm_hidden = l0.forward(ntm_inputs).screlu();
                l1.forward(stm_hidden.concat(ntm_hidden))
            })
    };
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

    let mut trainer = build_trainer!();
    if let Some(dir) = args.value("--resume") {
        trainer.load_from_checkpoint(&dir);
    }

    let schedule = TrainingSchedule {
        net_id,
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
    let loader = loader::SfBinpackLoader::new(data, 4096, threads, filter);
    trainer.run(&schedule, &settings, &loader);
}

/// Prints bullet's own float evaluation (side to move, centipawns) for each
/// FEN, so Coach's integer output can be compared with it.
fn eval(args: &Args) {
    let checkpoint = args.rest.first().expect("give a checkpoint folder");
    let fens = args.rest.get(1).expect("give a file with one FEN per line");
    let mut trainer = build_trainer!();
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
