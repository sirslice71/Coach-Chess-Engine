# NNUE Drafts For Coach 4.0 (unreviewed, not compiled)

Recorded 2026-12-17. The user pasted two drafts written by another AI assistant: a standalone Rust evaluator (`nnue.rs`) and a Bullet trainer template. They are kept here as a starting point for Coach 4.0. Nothing below is part of the crate, has been compiled, or has been run. See [NNUE-ROADMAP.md](NNUE-ROADMAP.md) for the plan.

## Review notes (Claude, before any use)

1. **Pin Bullet first.** Every trainer call (`ValueTrainerBuilder`, `SavedFormat`, `loader`, schedulers, graph builder methods) must be checked against one pinned `jw1912/bullet` commit; the draft says so itself.
2. **Output scaling in the trainer is wrong as written.** The graph multiplies the output by 400 before the sigmoid loss, and the schedule also sets `eval_scale = 400`. Bullet's examples keep the raw output and let `eval_scale` map targets; doing both mis-scales training. Remove the `* 400` from the graph.
3. **Weight names do not match.** `new_weights("l0", ...)` and `("l1", ...)` versus `SavedFormat::id("l0w")` and `("l1w")`. Use one set of names.
4. **WDL value meaning.** `ConstantWDL { value: 0.6 }` is the *game-result* share (60 percent result, 40 percent eval). The roadmap's first plan said 50 to 75 percent *eval*, which is a result share of 0.25 to 0.5. Decide on purpose.
5. **Bias convention.** The first draft stored the output bias as i32 at QA x QA x QB. The second draft switches to Bullet's usual convention, bias at QA x QB, with `sum / QA + bias`, then `* SCALE / (QA x QB)`. The module below uses the second (corrected) form. Confirm against Bullet's actual export.
6. **Overflow.** The i32 sum is only safe for moderate output weights (the draft says so). Either clip output weights in training and prove the bound with a test, or sum in i64 and measure the speed cost.
7. **Tensor layout.** Whether `l0w` is exported feature-major (`[768][256]`) or neuron-major, and the STM/NTM order of `l1w`, must be checked with the start-position comparison below before trusting any net.
8. **Dataset names** (`linrock/bullet-training-data`, `linrock/test80-2024`, `linrock/test80-2023`) are unverified, and so are licences and record format. Check each dataset page.
9. **Unverified figures**: training time (15 to 45 minutes), batch size sweet spot, Elo gain.
10. **Integration.** The draft takes squares as `a1 = 0`, which matches cozy-chess. Castling must be resolved from cozy-chess's king-takes-rook encoding to real king and rook targets before the update. It lives behind a `coach3-nnue` feature; the Coach 2.0.0 parity builds never include it.

## Draft 1: weight file layout assumed by the module

Packed little-endian, no header, in this order:
1. Feature weights `[768][256]` i16, feature-major (`index = feature * 256 + neuron`), quantised at QA = 255. 393,216 bytes.
2. Feature biases `[256]` i16 at QA. 512 bytes.
3. Output weights `[512]` i16 at QB = 64: first 256 for the side to move, next 256 for the other side. 1,024 bytes.
4. Output bias: one value at QA x QB (draft 2; draft 1 had an i32 at QA x QA x QB).

Feature index: `(colour * 6 + piece) * 64 + square`, pieces ordered pawn, knight, bishop, rook, queen, king; for Black's view the colour is swapped and the square is `sq ^ 56`.

## Draft 1 module, with the draft 2 evaluate (as pasted, lightly trimmed)

```rust
pub const INPUT_FEATURES: usize = 768;
pub const HIDDEN_SIZE: usize = 256;
pub const ACC_LEN: usize = HIDDEN_SIZE * 2;
pub const QA: i32 = 255;
pub const QB: i32 = 64;
pub const SCALE: i32 = 400;
pub const QA_QB: i32 = QA * QB; // 16_320

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color { White = 0, Black = 1 }

impl Color {
    pub const fn opposite(self) -> Self {
        match self { Color::White => Color::Black, Color::Black => Color::White }
    }
    pub const fn index(self) -> usize {
        match self { Color::White => 0, Color::Black => 1 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piece { Pawn = 0, Knight = 1, Bishop = 2, Rook = 3, Queen = 4, King = 5 }

impl Piece {
    pub const fn index(self) -> usize { self as usize }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlacedPiece {
    pub color: Color,
    pub piece: Piece,
    /// 0..64 with a1 = 0, h8 = 63.
    pub sq: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveUpdate {
    Quiet { color: Color, piece: Piece, from: usize, to: usize },
    Capture { mover_color: Color, mover_piece: Piece, from: usize, to: usize,
              captured_piece: Piece, captured_sq: usize },
    Castling { color: Color, king_from: usize, king_to: usize, rook_from: usize, rook_to: usize },
    EnPassant { mover_color: Color, from: usize, to: usize, captured_pawn_sq: usize },
    Promotion { color: Color, from: usize, to: usize, promo_piece: Piece,
                captured_piece: Option<Piece>, captured_sq: Option<usize> },
}

pub const fn feature_index(view: Color, piece_color: Color, piece: Piece, sq: usize) -> usize {
    let rel_color = match view {
        Color::White => piece_color.index(),
        Color::Black => piece_color.opposite().index(),
    };
    let rel_sq = match view {
        Color::White => sq & 63,
        Color::Black => (sq ^ 56) & 63,
    };
    (rel_color * 6 + piece.index()) * 64 + rel_sq
}

#[derive(Clone)]
pub struct Network {
    ft_weights: Vec<i16>,               // [768][256], feature-major
    ft_biases: [i16; HIDDEN_SIZE],
    out_weights: [i16; ACC_LEN],        // [0..256] side to move, [256..512] other side
    out_bias: i16,                      // at QA * QB (draft 2)
}

impl Network {
    fn ft_row(&self, feat: usize) -> &[i16; HIDDEN_SIZE] {
        let start = feat * HIDDEN_SIZE;
        self.ft_weights[start..start + HIDDEN_SIZE].try_into().expect("row length")
    }

    // from_bytes: check the exact length, then read the four sections above
    // as little-endian values in order (draft 1 had a length check and
    // read_i16_le / read_i32_le helpers).

    pub fn evaluate(&self, acc: &Accumulator, stm: Color) -> i32 {
        let (us, them) = match stm {
            Color::White => (&acc.white, &acc.black),
            Color::Black => (&acc.black, &acc.white),
        };
        let mut sum: i32 = 0; // see review note 6 on overflow
        for i in 0..HIDDEN_SIZE {
            let a = i32::from(us[i]).clamp(0, QA);
            let b = i32::from(them[i]).clamp(0, QA);
            sum += a * a * i32::from(self.out_weights[i]);
            sum += b * b * i32::from(self.out_weights[HIDDEN_SIZE + i]);
        }
        let reduced = sum / QA + i32::from(self.out_bias);
        ((i64::from(reduced) * i64::from(SCALE)) / i64::from(QA_QB)) as i32
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Accumulator {
    pub white: [i16; HIDDEN_SIZE],
    pub black: [i16; HIDDEN_SIZE],
}

impl Accumulator {
    pub fn new(net: &Network) -> Self {
        Self { white: net.ft_biases, black: net.ft_biases }
    }

    pub fn refresh(&mut self, net: &Network, pieces: &[PlacedPiece]) {
        self.white = net.ft_biases;
        self.black = net.ft_biases;
        for p in pieces {
            self.add_feature(net, p.color, p.piece, p.sq);
        }
    }

    pub fn add_feature(&mut self, net: &Network, c: Color, p: Piece, sq: usize) {
        add(&mut self.white, net.ft_row(feature_index(Color::White, c, p, sq)));
        add(&mut self.black, net.ft_row(feature_index(Color::Black, c, p, sq)));
    }

    pub fn sub_feature(&mut self, net: &Network, c: Color, p: Piece, sq: usize) {
        sub(&mut self.white, net.ft_row(feature_index(Color::White, c, p, sq)));
        sub(&mut self.black, net.ft_row(feature_index(Color::Black, c, p, sq)));
    }

    pub fn apply_move(&mut self, net: &Network, mv: MoveUpdate) {
        match mv {
            MoveUpdate::Quiet { color, piece, from, to } => {
                self.sub_feature(net, color, piece, from);
                self.add_feature(net, color, piece, to);
            }
            MoveUpdate::Capture { mover_color, mover_piece, from, to, captured_piece, captured_sq } => {
                self.sub_feature(net, mover_color, mover_piece, from);
                self.sub_feature(net, mover_color.opposite(), captured_piece, captured_sq);
                self.add_feature(net, mover_color, mover_piece, to);
            }
            MoveUpdate::Castling { color, king_from, king_to, rook_from, rook_to } => {
                self.sub_feature(net, color, Piece::King, king_from);
                self.add_feature(net, color, Piece::King, king_to);
                self.sub_feature(net, color, Piece::Rook, rook_from);
                self.add_feature(net, color, Piece::Rook, rook_to);
            }
            MoveUpdate::EnPassant { mover_color, from, to, captured_pawn_sq } => {
                self.sub_feature(net, mover_color, Piece::Pawn, from);
                self.sub_feature(net, mover_color.opposite(), Piece::Pawn, captured_pawn_sq);
                self.add_feature(net, mover_color, Piece::Pawn, to);
            }
            MoveUpdate::Promotion { color, from, to, promo_piece, captured_piece, captured_sq } => {
                self.sub_feature(net, color, Piece::Pawn, from);
                if let (Some(cp), Some(cs)) = (captured_piece, captured_sq) {
                    self.sub_feature(net, color.opposite(), cp, cs);
                }
                self.add_feature(net, color, promo_piece, to);
            }
        }
    }
}

fn add(dst: &mut [i16; HIDDEN_SIZE], src: &[i16; HIDDEN_SIZE]) {
    for i in 0..HIDDEN_SIZE { dst[i] = dst[i].wrapping_add(src[i]); }
}

fn sub(dst: &mut [i16; HIDDEN_SIZE], src: &[i16; HIDDEN_SIZE]) {
    for i in 0..HIDDEN_SIZE { dst[i] = dst[i].wrapping_sub(src[i]); }
}
```

Draft 1 also had three unit tests, to be rewritten against real cozy-chess positions:
- incremental updates over 250 random synthetic moves (quiet, capture, en passant, promotion, castling) equal a full refresh;
- a colour-flipped position evaluated from the other side gives the same score (with weights built to be symmetric);
- a hand-made net gives exactly 400 cp for one active feature, and a known bias gives an exact value.

**Claude note:** the real tests should use cozy-chess legal moves from perft walks and real games, not synthetic piece lists, and add the Bullet-versus-Rust start-position check below.

## Draft 2: Bullet trainer template (as pasted, untested)

Trainer crate in WSL2, `edition = "2024"`, dependency `bullet_lib` from the `jw1912/bullet` git repository with feature `cuda` (pin a commit).

```rust
use bullet_lib::{
    game::inputs::Chess768,
    nn::optimiser::AdamW,
    trainer::{
        save::SavedFormat,
        schedule::{TrainingSchedule, TrainingSteps, lr, wdl},
        settings::LocalSettings,
    },
    value::{ValueTrainerBuilder, loader},
};

const HIDDEN_SIZE: usize = 256;
const QA: i32 = 255;
const QB: i32 = 64;
const SCALE: i32 = 400;

fn main() {
    let data_loader = loader::DirectSequentialDataLoader::new(&["/data/coach4_train.data"]);

    let mut trainer = ValueTrainerBuilder::default()
        .dual_perspective()
        .optimiser(AdamW)
        .inputs(Chess768)
        .save_format(&[
            SavedFormat::id("l0w").round().quantise::<{ QA as i64 }>(),
            SavedFormat::id("l0b").round().quantise::<{ QA as i64 }>(),
            SavedFormat::id("l1w").round().quantise::<{ QB as i64 }>(),
            SavedFormat::id("l1b").round().quantise::<{ (QA * QB) as i64 }>(),
        ])
        .loss_fn(|output, target| output.sigmoid().squared_error(target))
        .build(|builder, stm_inputs, ntm_inputs| {
            // Review note 3: these names must match the SavedFormat ids.
            let l0 = builder.new_weights("l0", Chess768.num_inputs(), HIDDEN_SIZE);
            let b0 = builder.new_weights("l0b", HIDDEN_SIZE, 1);
            let l1 = builder.new_weights("l1", HIDDEN_SIZE * 2, 1);
            let b1 = builder.new_weights("l1b", 1, 1);
            let stm_hidden = (l0.matmul(stm_inputs) + b0).screlu();
            let ntm_hidden = (l0.matmul(ntm_inputs) + b0).screlu();
            let out = l1.matmul(stm_hidden.concat(ntm_hidden)) + b1;
            // Review note 2: drop this scaling; eval_scale already handles it.
            out * (SCALE as f32)
        });

    let schedule = TrainingSchedule {
        net_id: "coach4-768-256x2".to_string(),
        eval_scale: SCALE as f32,
        steps: TrainingSteps {
            batch_size: 16_384,
            batches_per_superbatch: 6_104, // about 100 million positions
            start_superbatch: 1,
            end_superbatch: 20,
        },
        wdl_scheduler: wdl::ConstantWDL { value: 0.6 },
        lr_scheduler: lr::CosineDecay { start_lr: 0.001, end_lr: 0.00005 },
    };

    let settings = LocalSettings {
        threads: 4,
        test_set: None,
        output_directory: "checkpoints".to_string(),
        save_rate: 5,
    };

    trainer.run(&schedule, &settings, &data_loader);
}
```

Suggested first run: one data shard staged inside the WSL2 file system, batch 16,384, 15 to 25 superbatches of about 100 million positions, cosine learning rate 0.001 down to 0.00005. Exports land under `checkpoints/`.

## Start-position check before any match

Load the exported net in a Rust test, fill the accumulator with the 32 pieces of the start position, evaluate for White, and compare with Bullet's own evaluation of the same position and weights. Signs must match and values agree within a few centipawns. If not, check in this order: weight layout (feature-major or not, STM/NTM order), square numbering and `^ 56`, and the output-bias scale (QA x QB versus QA x QA x QB).
