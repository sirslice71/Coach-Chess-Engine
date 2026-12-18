//! Coach 4.0 NNUE: where does the float-to-integer gap come from?
//!
//! Reads a bullet checkpoint's `raw.bin` (float weights) and `quantised.bin`
//! (what Coach plays), and for each FEN prints the side-to-move score in
//! centipawns four ways:
//!
//! - `float`: the float net, as bullet's trainer scores it;
//! - `l0q`: only the first layer rounded to Coach's grid (QA = 255);
//! - `l1q`: only the output layer rounded (at the file's QB);
//! - `coach`: Coach's integer score from `quantised.bin`.
//!
//! It also prints how many weights sit at bullet's clip of 1.98 and a summary
//! of the gaps, so a rounding loss can be told apart from a mismatch.
//!
//! Usage: coach4-nnue-quant <checkpoint dir> <fens.txt>
use cozy_chess::{Board, Color};

use coach_engine::nnue::{features, Network};

const QA: f32 = 255.0;
const SCALE: f32 = 400.0;

struct FloatNet {
    hidden: usize,
    l0w: Vec<f32>,
    l0b: Vec<f32>,
    l1w: Vec<f32>,
    l1b: f32,
}

impl FloatNet {
    fn rounded(&self, l0: bool, l1: bool, qb: f32) -> FloatNet {
        let grid = |v: &[f32], q: f32| v.iter().map(|x| (x * q).round() / q).collect();
        FloatNet {
            hidden: self.hidden,
            l0w: if l0 {
                grid(&self.l0w, QA)
            } else {
                self.l0w.clone()
            },
            l0b: if l0 {
                grid(&self.l0b, QA)
            } else {
                self.l0b.clone()
            },
            l1w: if l1 {
                grid(&self.l1w, qb)
            } else {
                self.l1w.clone()
            },
            l1b: if l1 {
                (self.l1b * QA * qb).round() / (QA * qb)
            } else {
                self.l1b
            },
        }
    }

    fn eval(&self, board: &Board) -> f32 {
        let h = self.hidden;
        let mut white = self.l0b.clone();
        let mut black = self.l0b.clone();
        for square in board.occupied() {
            let piece = board.piece_on(square).expect("occupied");
            let color = board.color_on(square).expect("occupied");
            let [w, b] = features(color, piece, square as usize);
            for i in 0..h {
                white[i] += self.l0w[w * h + i];
                black[i] += self.l0w[b * h + i];
            }
        }
        let (us, them) = if board.side_to_move() == Color::White {
            (white, black)
        } else {
            (black, white)
        };
        let screlu = |x: f32| {
            let c = x.clamp(0.0, 1.0);
            c * c
        };
        let mut out = self.l1b;
        for i in 0..h {
            out += screlu(us[i]) * self.l1w[i] + screlu(them[i]) * self.l1w[h + i];
        }
        SCALE * out
    }
}

fn read_raw(path: &str) -> FloatNet {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let floats: Vec<f32> = bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    // 768*H + H + 2*H + 1 floats.
    let n = floats.len();
    assert!(
        n >= 1 && (n - 1) % 771 == 0,
        "{path}: {n} floats is not a (768 -> H)x2 -> 1 net"
    );
    let h = (n - 1) / 771;
    let (l0w, rest) = floats.split_at(768 * h);
    let (l0b, rest) = rest.split_at(h);
    let (l1w, rest) = rest.split_at(2 * h);
    FloatNet {
        hidden: h,
        l0w: l0w.to_vec(),
        l0b: l0b.to_vec(),
        l1w: l1w.to_vec(),
        l1b: rest[0],
    }
}

fn stats(name: &str, v: &[f32]) {
    let at_clip = v.iter().filter(|x| x.abs() >= 1.97).count();
    let over_099 = v.iter().filter(|x| x.abs() > 0.99).count();
    let max = v.iter().fold(0f32, |m, x| m.max(x.abs()));
    let mean = v.iter().map(|x| x.abs()).sum::<f32>() / v.len() as f32;
    println!(
        "# {name}: {} weights, mean |w| {mean:.4}, max |w| {max:.3}, at the 1.98 clip {at_clip}, above 0.99 {over_099}",
        v.len()
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("usage: coach4-nnue-quant <checkpoint dir> <fens.txt>");
        std::process::exit(2);
    }
    let dir = args[0].trim_end_matches(['/', '\\']);
    let float = read_raw(&format!("{dir}/raw.bin"));
    let coach =
        Network::load(&format!("{dir}/quantised.bin")).unwrap_or_else(|e| panic!("{}", e.0));
    assert_eq!(
        coach.hidden(),
        float.hidden,
        "raw.bin and quantised.bin differ in width"
    );
    println!("# hidden {}, QB {}", float.hidden, coach.qb());
    let qb = coach.qb() as f32;
    stats("l0w", &float.l0w);
    stats("l0b", &float.l0b);
    stats("l1w", &float.l1w);
    println!("# l1b {:.4}", float.l1b);

    let l0q = float.rounded(true, false, qb);
    let l1q = float.rounded(false, true, qb);
    let both = float.rounded(true, true, qb);
    let fens = std::fs::read_to_string(&args[1]).expect("FEN file");
    println!("float\tl0q\tl1q\tcoach\tFEN");
    let (mut n, mut sum_l0, mut sum_l1, mut sum_all, mut sum_both) = (0f32, 0f32, 0f32, 0f32, 0f32);
    let mut worst_mismatch = 0f32;
    for fen in fens.lines().map(str::trim) {
        if fen.is_empty() || fen.starts_with('#') {
            continue;
        }
        let board: Board = fen.parse().unwrap_or_else(|_| panic!("bad FEN {fen}"));
        let f = float.eval(&board);
        let a = l0q.eval(&board);
        let b = l1q.eval(&board);
        let c = coach.evaluate_board(&board) as f32;
        // The float net with both layers rounded should equal Coach's
        // integer score to within Coach's integer division (about 1 cp).
        worst_mismatch = worst_mismatch.max((both.eval(&board) - c).abs());
        println!("{f:.2}\t{a:.2}\t{b:.2}\t{c}\t{fen}");
        n += 1.0;
        sum_l0 += (a - f).abs();
        sum_l1 += (b - f).abs();
        sum_both += (both.eval(&board) - f).abs();
        sum_all += (c - f).abs();
    }
    println!(
        "# mean gap to float over {n} positions: first layer rounded {:.1} cp, output layer rounded {:.1} cp, both {:.1} cp, Coach {:.1} cp",
        sum_l0 / n,
        sum_l1 / n,
        sum_both / n,
        sum_all / n
    );
    println!(
        "# largest gap between rounded float and Coach (should be under 2 cp): {worst_mismatch:.2}"
    );
}
