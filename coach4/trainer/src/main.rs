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
//!                         [--hidden 256] [--qb 64] [--l1-clip 1.98] [--output-buckets 8]
//!   coach4-trainer eval   <checkpoint dir> <fens.txt> [--output-buckets 8]
//!                         (width read from raw.bin)
//!
//! Output buckets (the 5.0 net format): `--output-buckets 8` gives the
//! output layer 8 rows, picked by bullet's `MaterialCount<8>`: pieces on the
//! board (kings included) minus 2, divided by 4. `l1w` is saved bucket-major
//! (`.transpose()`, so `[8][2H]`), `l1b` as 8 values, and the tag is
//! `CoachOB=` + QB (u16) + the bucket count (u16), which Coach's nnue.rs
//! reads. Without the flag the net and its file are exactly as before.
//!   coach4-trainer count  <binpack> [--limit N]
use bullet::{
    game::{inputs::Chess768, outputs::MaterialCount},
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
    /// Output buckets: 1 (single output) or `OUTPUT_BUCKETS`.
    buckets: usize,
}

/// The one bucket count the trainer builds (bullet's bucket type is fixed at
/// compile time). 8 by piece count is the usual choice: each bucket covers 4
/// piece counts, and even the emptiest bucket gets enough positions.
const OUTPUT_BUCKETS: usize = 8;

impl Shape {
    fn from_args(args: &Args) -> Self {
        let shape = Shape {
            hidden: args.num("--hidden", 256),
            qb: args.num("--qb", 64),
            l1_clip: args.num("--l1-clip", 1.98),
            buckets: args.num("--output-buckets", 1),
        };
        assert!(
            shape.buckets == 1 || shape.buckets == OUTPUT_BUCKETS,
            "--output-buckets must be 1 or {OUTPUT_BUCKETS}"
        );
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

    /// `CoachQB=` then QB as a little-endian u16; for an output-bucket net
    /// `CoachOB=`, QB and the bucket count (see Coach's nnue.rs).
    fn tag(self) -> Vec<u8> {
        let mut tag = if self.buckets > 1 {
            b"CoachOB=".to_vec()
        } else {
            b"CoachQB=".to_vec()
        };
        tag.extend_from_slice(&(self.qb as u16).to_le_bytes());
        if self.buckets > 1 {
            tag.extend_from_slice(&(self.buckets as u16).to_le_bytes());
        }
        tag
    }

    /// Floats in raw.bin: 768 H + H + B * 2 H + B.
    fn raw_floats(hidden: usize, buckets: usize) -> usize {
        768 * hidden + hidden + buckets * 2 * hidden + buckets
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

/// The same network with `OUTPUT_BUCKETS` output rows chosen by material.
macro_rules! build_bucketed_trainer {
    ($shape:expr) => {{
        let shape: Shape = $shape;
        let hidden = shape.hidden;
        let mut trainer = ValueTrainerBuilder::default()
            .dual_perspective()
            .optimiser(AdamW)
            .inputs(Chess768)
            .output_buckets(MaterialCount::<OUTPUT_BUCKETS>)
            .save_format(&[
                SavedFormat::id("l0w").round().quantise::<i16>(QA),
                SavedFormat::id("l0b").round().quantise::<i16>(QA),
                // Bucket-major ([B][2H]) so each bucket's row is contiguous.
                SavedFormat::id("l1w")
                    .round()
                    .quantise::<i16>(shape.qb)
                    .transpose(),
                SavedFormat::id("l1b")
                    .round()
                    .quantise::<i16>(QA * shape.qb),
                SavedFormat::custom(shape.tag()),
            ])
            .loss_fn(|output, target| output.sigmoid().squared_error(target))
            .build(move |builder, stm_inputs, ntm_inputs, output_buckets| {
                let l0 = builder.new_affine("l0", 768, hidden);
                let l1 = builder.new_affine("l1", 2 * hidden, OUTPUT_BUCKETS);
                let stm_hidden = l0.forward(stm_inputs).screlu();
                let ntm_hidden = l0.forward(ntm_inputs).screlu();
                l1.forward(stm_hidden.concat(ntm_hidden))
                    .select(output_buckets)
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

    let shape = Shape::from_args(args);
    println!(
        "net: (768 -> {})x2 -> {}, QB {}, output clip {}{}",
        shape.hidden,
        shape.buckets,
        shape.qb,
        shape.l1_clip,
        if shape.buckets > 1 {
            " (output buckets by material)"
        } else {
            ""
        }
    );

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
    let loader = loader::SfBinpackLoader::new_concat_multiple(&files, 4096, threads, filter);
    let resume = args.value("--resume");
    if shape.buckets > 1 {
        let mut trainer = build_bucketed_trainer!(shape);
        if let Some(dir) = &resume {
            trainer.load_from_checkpoint(dir);
        }
        trainer.run(&schedule, &settings, &loader);
    } else {
        let mut trainer = build_trainer!(shape);
        if let Some(dir) = &resume {
            trainer.load_from_checkpoint(dir);
        }
        trainer.run(&schedule, &settings, &loader);
    }
}

/// Prints bullet's own float evaluation (side to move, centipawns) for each
/// FEN, so Coach's integer output can be compared with it.
fn eval(args: &Args) {
    let checkpoint = args.rest.first().expect("give a checkpoint folder");
    let fens = args.rest.get(1).expect("give a file with one FEN per line");
    // The float score needs only the width, read from raw.bin:
    // (768 H + H + B * 2 H + B) floats.
    let buckets: usize = args.num("--output-buckets", 1);
    let raw = std::fs::metadata(format!("{checkpoint}/raw.bin"))
        .expect("the checkpoint folder has no raw.bin")
        .len() as usize;
    let per_hidden = 769 + 2 * buckets;
    assert!(
        raw.is_multiple_of(4) && (raw / 4).saturating_sub(buckets).is_multiple_of(per_hidden),
        "raw.bin has an unexpected size for {buckets} output bucket(s)"
    );
    let shape = Shape {
        hidden: (raw / 4 - buckets) / per_hidden,
        qb: 64,
        l1_clip: 1.98,
        buckets,
    };
    assert_eq!(Shape::raw_floats(shape.hidden, buckets) * 4, raw);
    let fens: Vec<String> = std::fs::read_to_string(fens)
        .expect("read FEN file")
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    let mut scores = Vec::new();
    if buckets > 1 {
        assert_eq!(
            buckets, OUTPUT_BUCKETS,
            "--output-buckets must be 1 or {OUTPUT_BUCKETS}"
        );
        let mut trainer = build_bucketed_trainer!(shape);
        trainer.load_from_checkpoint(checkpoint);
        for fen in &fens {
            scores.push(SCALE * trainer.eval(fen));
        }
    } else {
        let mut trainer = build_trainer!(shape);
        trainer.load_from_checkpoint(checkpoint);
        for fen in &fens {
            scores.push(SCALE * trainer.eval(fen));
        }
    }
    for (cp, fen) in scores.iter().zip(&fens) {
        println!("{cp:.2}\t{fen}");
    }
}

/// Writes a checkpoint of an untrained net (random starting weights), for
/// checking the save format against Coach without a training run:
///   coach4-trainer init <dir> [--hidden H] [--qb Q] [--l1-clip C] [--output-buckets 8]
fn init(args: &Args) {
    let dir = args.rest.first().expect("give a folder for the checkpoint");
    let shape = Shape::from_args(args);
    if shape.buckets > 1 {
        build_bucketed_trainer!(shape).save_to_checkpoint(dir);
    } else {
        build_trainer!(shape).save_to_checkpoint(dir);
    }
    println!("wrote {dir}");
}

/// Counts positions in a binpack, how many the filter keeps, and estimates
/// how many of the kept ones are different positions (HyperLogLog, see `Hll`).
/// `--hll-out FILE` saves the estimator's registers, so several files can be
/// combined later without reading them again (coach4/pack/training_totals.py).
fn count(args: &Args) {
    let path = args
        .rest
        .first()
        .expect("give the path of the .binpack file");
    let limit: u64 = args.num("--limit", u64::MAX);
    let (total, kept, hll) = count_file(path, limit);
    println!(
        "positions: {total}, kept by filter: {kept} ({:.1}%)",
        100.0 * kept as f64 / total.max(1) as f64
    );
    println!(
        "different kept positions (estimate, +/- {:.2}%): {}",
        100.0 * Hll::RELATIVE_ERROR,
        hll.estimate().round() as u64
    );
    if let Some(out) = args.value("--hll-out") {
        std::fs::write(&out, &hll.registers).expect("write the HyperLogLog registers");
        println!("registers: {out}");
    }
}

/// Reads a binpack: all positions, the ones the filter keeps, and an
/// estimator of how many different kept positions there are.
fn count_file(path: &str, limit: u64) -> (u64, u64, Hll) {
    use std::{fs::File, io::BufReader};
    let mut reader = BufReader::new(File::open(path).expect("open binpack"));
    let mut chunk = Vec::new();
    let (mut total, mut kept) = (0u64, 0u64);
    let mut hll = Hll::new();
    while total < limit
        && bullet::game::formats::sfbinpack::read_chunk_into(&mut reader, &mut chunk)
            .expect("read chunk")
    {
        let mut chunk_reader = bullet::game::formats::sfbinpack::ChunkReader::default();
        while chunk_reader.has_next(&chunk) {
            let entry = chunk_reader.next(&chunk);
            total += 1;
            if filter(&entry) {
                kept += 1;
                hll.add(position_key(&entry.pos));
            }
        }
        if total % 50_000_000 < 200_000 {
            eprintln!("... {total} positions read");
        }
    }
    (total, kept, hll)
}

/// A position's identity: pieces, side to move, castling rights and en passant
/// square (the FEN without its move counters), mixed into 64 bits.
fn position_key(pos: &sfbinpack::chess::position::Position) -> u64 {
    use sfbinpack::chess::{castling_rights::CastlingRights, color::Color, piecetype::PieceType};
    let castling = [
        CastlingRights::WHITE_KING_SIDE,
        CastlingRights::WHITE_QUEEN_SIDE,
        CastlingRights::BLACK_KING_SIDE,
        CastlingRights::BLACK_QUEEN_SIDE,
    ]
    .iter()
    .enumerate()
    .fold(0u64, |acc, (i, r)| {
        acc | (u64::from(pos.castling_rights().contains(*r)) << i)
    });
    let extra = castling
        | u64::from(pos.side_to_move() == Color::Black) << 4
        | u64::from(pos.ep_square().index()) << 8;
    let mut h = 0x436f_6163_6834_2e30u64;
    for pt in [
        PieceType::Pawn,
        PieceType::Knight,
        PieceType::Bishop,
        PieceType::Rook,
        PieceType::Queen,
        PieceType::King,
    ] {
        h = mix(h ^ pos.pieces_bb_type(pt).bits());
    }
    h = mix(h ^ pos.pieces_bb(Color::White).bits());
    mix(h ^ extra)
}

/// splitmix64's finaliser.
fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// HyperLogLog with 2^16 one-byte registers: register = top 16 bits of the
/// key, value = 1 + leading zeros of the other 48 bits (at most 49).
/// Standard error 1.04 / sqrt(65536) = about 0.41%. Two files' registers
/// combine by taking the larger value of each register.
struct Hll {
    registers: Vec<u8>,
}

impl Hll {
    const BITS: u32 = 16;
    const RELATIVE_ERROR: f64 = 1.04 / 256.0;

    fn new() -> Self {
        Self {
            registers: vec![0; 1 << Self::BITS],
        }
    }

    fn add(&mut self, key: u64) {
        let index = (key >> (64 - Self::BITS)) as usize;
        let rest = key << Self::BITS;
        let rank = (rest.leading_zeros().min(64 - Self::BITS) + 1) as u8;
        if rank > self.registers[index] {
            self.registers[index] = rank;
        }
    }

    fn estimate(&self) -> f64 {
        estimate(&self.registers)
    }
}

/// The HyperLogLog estimate with the usual small-range correction (linear
/// counting while many registers are still empty).
fn estimate(registers: &[u8]) -> f64 {
    let m = registers.len() as f64;
    let alpha = 0.7213 / (1.0 + 1.079 / m);
    let sum: f64 = registers.iter().map(|&r| 2f64.powi(-i32::from(r))).sum();
    let raw = alpha * m * m / sum;
    let zeros = registers.iter().filter(|&&r| r == 0).count();
    if raw <= 2.5 * m && zeros > 0 {
        m * (m / zeros as f64).ln()
    } else {
        raw
    }
}

fn main() {
    let mut all: Vec<String> = std::env::args().skip(1).collect();
    if all.is_empty() {
        eprintln!("usage: coach4-trainer train|eval|init|count ...");
        std::process::exit(2);
    }
    let cmd = all.remove(0);
    let args = Args { rest: all };
    match cmd.as_str() {
        "train" => train(&args),
        "eval" => eval(&args),
        "init" => init(&args),
        "count" => count(&args),
        other => {
            eprintln!("unknown command {other}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hll_estimates_distinct_keys_within_a_few_tenths_of_a_percent() {
        for n in [1_000u64, 100_000, 2_000_000] {
            let mut h = Hll::new();
            for i in 0..n {
                let key = mix(i);
                h.add(key);
                h.add(key); // repeats must not count
            }
            let err = (h.estimate() - n as f64).abs() / n as f64;
            assert!(err < 0.015, "n={n} estimate={} err={err}", h.estimate());
        }
    }

    #[test]
    fn merged_registers_estimate_the_union() {
        let (mut a, mut b) = (Hll::new(), Hll::new());
        for i in 0..600_000u64 {
            a.add(mix(i));
        }
        for i in 400_000..1_000_000u64 {
            b.add(mix(i));
        }
        let merged: Vec<u8> = a
            .registers
            .iter()
            .zip(&b.registers)
            .map(|(x, y)| *x.max(y))
            .collect();
        let err = (estimate(&merged) - 1_000_000.0).abs() / 1_000_000.0;
        assert!(err < 0.015, "{err}");
    }

    #[test]
    fn position_key_tells_side_to_move_and_castling_apart() {
        use sfbinpack::chess::position::Position;
        let fens = [
            "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1",
            "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 1",
            "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b Kkq - 0 1",
            "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
        ];
        let keys: Vec<u64> = fens
            .iter()
            .map(|f| position_key(&Position::from_fen(f).unwrap()))
            .collect();
        for i in 0..keys.len() {
            for j in i + 1..keys.len() {
                assert_ne!(keys[i], keys[j], "{} vs {}", fens[i], fens[j]);
            }
        }
        // Move counters do not matter.
        let a = Position::from_fen("8/8/8/8/8/8/8/K6k w - - 0 1").unwrap();
        let b = Position::from_fen("8/8/8/8/8/8/8/K6k w - - 37 90").unwrap();
        assert_eq!(position_key(&a), position_key(&b));
    }

    #[test]
    fn count_file_reads_a_written_binpack() {
        use sfbinpack::{
            CompressedTrainingDataEntryWriter, TrainingDataEntry,
            chess::{
                coords::Square,
                r#move::{Move, MoveType},
                piece::Piece,
                position::Position,
            },
        };
        // (FEN, from, to): quiet moves, so the filter keeps them at ply 20.
        let rows = [
            (
                "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
                6,
                21,
            ),
            (
                "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1",
                62,
                45,
            ),
            (
                "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b Kkq - 0 1",
                62,
                45,
            ),
            (
                "r1bqkbnr/pppppppp/2n5/8/8/5N2/PPPPPPPP/RNBQKB1R w KQkq - 2 2",
                1,
                18,
            ),
        ];
        let dir = std::env::temp_dir().join(format!("coach4-count-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.binpack");
        {
            let file = std::fs::File::create(&path).unwrap();
            let mut w = CompressedTrainingDataEntryWriter::new(file).unwrap();
            // Each row three times (repeats), plus one row at ply 4 (filtered out).
            for round in 0..3 {
                for (fen, from, to) in rows {
                    let entry = TrainingDataEntry {
                        pos: Position::from_fen(fen).unwrap(),
                        mv: Move::new(
                            Square::new(from),
                            Square::new(to),
                            MoveType::Normal,
                            Piece::NONE,
                        ),
                        score: 25,
                        ply: 20 + round,
                        result: 0,
                    };
                    w.write_entry(&entry).unwrap();
                }
            }
            let early = TrainingDataEntry {
                pos: Position::from_fen(rows[0].0).unwrap(),
                mv: Move::new(
                    Square::new(6),
                    Square::new(21),
                    MoveType::Normal,
                    Piece::NONE,
                ),
                score: 0,
                ply: 4,
                result: 0,
            };
            w.write_entry(&early).unwrap();
            w.flush_and_end();
        }
        let (total, kept, hll) = count_file(path.to_str().unwrap(), u64::MAX);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!((total, kept), (13, 12));
        assert_eq!(hll.estimate().round() as u64, 4);
    }
}
