//! Cross-check for Coach's NNUE inference, runnable without a GPU.
//!
//! bullet at the pinned commit has no CPU trainer, but its weight store,
//! checkpoint loader and quantised export all run on the host. This tool:
//! 1. builds the exact Coach 4.0 trainer graph (same as `coach4/trainer`),
//! 2. loads chosen float weights into it through bullet's own checkpoint
//!    loader, then writes `quantised.bin` with bullet's own exporter,
//! 3. for each FEN, prints bullet's integer reference score (bullet's own
//!    `Chess768` feature mapping + the inference code from bullet's
//!    `examples/simple.rs`, unchanged) and the float score the trained net
//!    would give before quantisation.
//!
//! Usage: coach4-bullet-check <out dir> <fens.txt> [--seed N] [--spread X]
//!        [--qb 64] [--l1-clip 1.98]   (as Coach's trainer: QB tag, output clip)
use bullet::{
    game::{
        formats::bulletformat::ChessBoard,
        inputs::{Chess768, SparseInputType},
    },
    nn::optimiser::AdamW,
    trainer::save::SavedFormat,
    value::ValueTrainerBuilder,
};

const HIDDEN_SIZE: usize = 256;
const SCALE: i32 = 400;
const QA: i16 = 255;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().expect("output folder").clone();
    let fens = args.get(1).expect("FEN file").clone();
    let flag = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let seed: u64 = flag("--seed").map_or(1, |s| s.parse().unwrap());
    // Multiplies every weight; larger values push more neurons into the
    // SCReLU clip at both ends.
    let spread: f32 = flag("--spread").map_or(1.0, |s| s.parse().unwrap());
    let qb: i16 = flag("--qb").map_or(64, |s| s.parse().unwrap());
    let l1_clip: f32 = flag("--l1-clip").map_or(1.98, |s| s.parse().unwrap());
    let mut tag = b"CoachQB=".to_vec();
    tag.extend_from_slice(&(qb as u16).to_le_bytes());

    let mut trainer = ValueTrainerBuilder::default()
        .dual_perspective()
        .optimiser(AdamW)
        .inputs(Chess768)
        .save_format(&[
            SavedFormat::id("l0w").round().quantise::<i16>(QA),
            SavedFormat::id("l0b").round().quantise::<i16>(QA),
            SavedFormat::id("l1w").round().quantise::<i16>(qb),
            SavedFormat::id("l1b").round().quantise::<i16>(QA * qb),
            SavedFormat::custom(tag),
        ])
        .loss_fn(|output, target| output.sigmoid().squared_error(target))
        .build(|builder, stm_inputs, ntm_inputs| {
            let l0 = builder.new_affine("l0", 768, HIDDEN_SIZE);
            let l1 = builder.new_affine("l1", 2 * HIDDEN_SIZE, 1);
            let stm_hidden = l0.forward(stm_inputs).screlu();
            let ntm_hidden = l0.forward(ntm_inputs).screlu();
            l1.forward(stm_hidden.concat(ntm_hidden))
        });

    // 1. A checkpoint written by bullet, then its weights replaced.
    let ckpt = format!("{out}/checkpoint");
    std::fs::create_dir_all(&ckpt).unwrap();
    trainer.save_to_checkpoint(&ckpt);
    let weights_path = format!("{ckpt}/optimiser_state/weights.bin");
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut floats = std::collections::BTreeMap::new();
    let bytes = std::fs::read(&weights_path).unwrap();
    let mut rewritten = Vec::new();
    let mut offset = 0;
    while offset < bytes.len() {
        let nl = bytes[offset..].iter().position(|&b| b == b'\n').unwrap();
        let id = String::from_utf8(bytes[offset..offset + nl].to_vec()).unwrap();
        let len_at = offset + nl + 1;
        let len = usize::from_le_bytes(bytes[len_at..len_at + 8].try_into().unwrap());
        // Weight ranges chosen to look like a trained net (and stay inside
        // bullet's +-1.98 clip): features ~0.08, biases ~0.15, outputs ~0.8.
        let (scale, bias) = match id.as_str() {
            "l0w" => (0.08, 0.0),
            "l0b" => (0.15, 0.1),
            "l1w" => (0.8, 0.0),
            "l1b" => (0.3, 0.0),
            other => panic!("unexpected weight {other}"),
        };
        let values: Vec<f32> = (0..len)
            .map(|_| {
                let clip = if id.starts_with("l1") { l1_clip } else { 1.98 };
                (bias + scale * spread * rng.normal()).clamp(-clip, clip)
            })
            .collect();
        rewritten.extend_from_slice(&bytes[offset..len_at + 8]);
        for v in &values {
            rewritten.extend_from_slice(&v.to_le_bytes());
        }
        floats.insert(id, values);
        offset = len_at + 8 + 4 * len;
    }
    std::fs::write(&weights_path, rewritten).unwrap();

    // 2. bullet loads them and writes its quantised export.
    trainer.load_from_checkpoint(&ckpt);
    let qpath = format!("{out}/quantised.bin");
    trainer
        .save_quantised(&qpath)
        .expect("bullet quantised export");
    trainer
        .save_unquantised(&format!("{out}/raw.bin"))
        .expect("bullet float export");
    let qbytes = std::fs::read(&qpath).unwrap();
    eprintln!("bullet wrote {qpath} ({} bytes)", qbytes.len());
    let mut net = Network::from_bytes(&qbytes);
    net.qb = qb;

    // 3. References.
    for line in std::fs::read_to_string(&fens).unwrap().lines() {
        let fen = line.trim();
        if fen.is_empty() || fen.starts_with('#') {
            continue;
        }
        let board: ChessBoard = format!("{fen} | 0 | 0.5").parse().expect("FEN");
        let mut us = Accumulator::new(&net);
        let mut them = Accumulator::new(&net);
        let mut stm_feats = Vec::new();
        let mut ntm_feats = Vec::new();
        Chess768.map_features(&board, |stm, ntm| {
            us.add_feature(stm, &net);
            them.add_feature(ntm, &net);
            stm_feats.push(stm);
            ntm_feats.push(ntm);
        });
        let int_ref = net.evaluate(&us, &them);
        let float_ref = float_eval(&floats, &stm_feats, &ntm_feats);
        println!("{int_ref}\t{float_ref:.3}\t{fen}");
    }
}

fn float_eval(
    f: &std::collections::BTreeMap<String, Vec<f32>>,
    stm: &[usize],
    ntm: &[usize],
) -> f64 {
    let (l0w, l0b, l1w, l1b) = (&f["l0w"], &f["l0b"], &f["l1w"], &f["l1b"]);
    let hidden = |feats: &[usize]| -> Vec<f64> {
        (0..HIDDEN_SIZE)
            .map(|n| {
                let a = f64::from(l0b[n])
                    + feats
                        .iter()
                        .map(|&i| f64::from(l0w[i * HIDDEN_SIZE + n]))
                        .sum::<f64>();
                let c = a.clamp(0.0, 1.0);
                c * c
            })
            .collect()
    };
    let (hs, hn) = (hidden(stm), hidden(ntm));
    let mut y = f64::from(l1b[0]);
    for n in 0..HIDDEN_SIZE {
        y += f64::from(l1w[n]) * hs[n] + f64::from(l1w[HIDDEN_SIZE + n]) * hn[n];
    }
    f64::from(SCALE) * y
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn normal(&mut self) -> f32 {
        let (u, v) = (self.next().max(1e-12), self.next());
        ((-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()) as f32
    }
}

// ===== From bullet examples/simple.rs (pinned commit), logic unchanged.
// Only loading differs: the struct is filled from the file's bytes instead
// of `transmute`, because the field order and sizes are the file's.

#[inline]
fn screlu(x: i16) -> i32 {
    let y = i32::from(x).clamp(0, i32::from(QA));
    y * y
}

pub struct Network {
    feature_weights: Vec<Accumulator>,
    feature_bias: Accumulator,
    output_weights: [i16; 2 * HIDDEN_SIZE],
    output_bias: i16,
    /// Output scale (bullet's example has the constant QB = 64).
    qb: i16,
}

impl Network {
    fn from_bytes(b: &[u8]) -> Self {
        let words: Vec<i16> = b
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]))
            .collect();
        let acc = |at: usize| {
            let mut vals = [0; HIDDEN_SIZE];
            vals.copy_from_slice(&words[at..at + HIDDEN_SIZE]);
            Accumulator { vals }
        };
        let feature_weights = (0..768).map(|i| acc(i * HIDDEN_SIZE)).collect();
        let feature_bias = acc(768 * HIDDEN_SIZE);
        let mut output_weights = [0; 2 * HIDDEN_SIZE];
        output_weights.copy_from_slice(&words[769 * HIDDEN_SIZE..771 * HIDDEN_SIZE]);
        let output_bias = words[771 * HIDDEN_SIZE];
        Self {
            feature_weights,
            feature_bias,
            output_weights,
            output_bias,
            qb: 64,
        }
    }

    pub fn evaluate(&self, us: &Accumulator, them: &Accumulator) -> i32 {
        let mut output = 0;
        for (&input, &weight) in us.vals.iter().zip(&self.output_weights[..HIDDEN_SIZE]) {
            output += screlu(input) * i32::from(weight);
        }
        for (&input, &weight) in them.vals.iter().zip(&self.output_weights[HIDDEN_SIZE..]) {
            output += screlu(input) * i32::from(weight);
        }
        output /= i32::from(QA);
        output += i32::from(self.output_bias);
        output *= SCALE;
        output /= i32::from(QA) * i32::from(self.qb);
        output
    }
}

#[derive(Clone, Copy)]
pub struct Accumulator {
    vals: [i16; HIDDEN_SIZE],
}

impl Accumulator {
    pub fn new(net: &Network) -> Self {
        net.feature_bias
    }
    pub fn add_feature(&mut self, feature_idx: usize, net: &Network) {
        for (i, d) in self
            .vals
            .iter_mut()
            .zip(&net.feature_weights[feature_idx].vals)
        {
            *i += *d
        }
    }
}
