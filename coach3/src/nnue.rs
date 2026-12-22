//! Coach 4.0 NNUE evaluation (opt-in `coach4-nnue` feature).
//!
//! Network: `(768 -> H)x2 -> 1` with SCReLU, as trained by bullet's
//! `simple` example (see `coach4/trainer`). The width H is read from the
//! file size, so any width that is a multiple of 16 loads without a rebuild.
//!
//! File layout (bullet `quantised.bin`, little-endian i16, column-major):
//! 1. `l0w`: 768 columns of H values (feature-major), quantised at QA.
//! 2. `l0b`: H values at QA.
//! 3. `l1w`: 2H values at QB; the first H read the side to move's half.
//! 4. `l1b`: one value at QA * QB.
//! 5. Optional tag: the 8 bytes `CoachQB=` and QB as a little-endian u16.
//!    Coach's trainer writes it; a file without it has QB = 64.
//! 6. Padding to a multiple of 64 bytes (bullet writes the bytes "bullet").
//!
//! Inputs (bullet `Chess768`): for perspective P, a piece of colour C and
//! type T (pawn 0 .. king 5) on square S (a1 = 0) is feature
//! `(C == P ? 0 : 384) + 64 * T + (P == White ? S : S ^ 56)`.
//!
//! Output, exactly as bullet's example inference: sum SCReLU(acc) * weight
//! over both halves, divide by QA, add the bias, multiply by SCALE, divide by
//! QA * QB. Integer division truncates toward zero, as in bullet. The sum is
//! kept in i64 so no net can overflow it; for nets where bullet's own i32
//! example does not overflow, the result is identical.
use cozy_chess::{Board, Color, Piece};
use std::sync::Arc;

pub const INPUTS: usize = 768;
pub const QA: i32 = 255;
/// Output-layer scale of a net file without a `CoachQB=` tag.
pub const DEFAULT_QB: i32 = 64;
/// Marks the optional QB tag after the weights.
pub const QB_TAG: &[u8; 8] = b"CoachQB=";
pub const SCALE: i64 = 400;

/// Largest width accepted (keeps a bad file from allocating gigabytes).
pub const MAX_HIDDEN: usize = 4096;

/// Largest output weight accepted (see `screlu_dot`).
pub const MAX_OUTPUT_WEIGHT: i32 = 4096;

#[cfg(feature = "coach4-nnue-profile")]
std::thread_local! {
    static PROFILE_EVALS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Actual NNUE forward evaluations on this thread, excluding cache hits.
#[cfg(feature = "coach4-nnue-profile")]
pub fn profile_evals(reset: bool) -> u64 {
    PROFILE_EVALS.with(|n| if reset { n.replace(0) } else { n.get() })
}

#[derive(Debug)]
pub struct NetError(pub String);

/// A loaded network. Weights stay as bullet wrote them.
pub struct Network {
    kernels: coach_nnue_kernels::Backend,
    hidden: usize,
    /// `[INPUTS][hidden]`, feature-major.
    feature_weights: Vec<i16>,
    feature_bias: Vec<i16>,
    /// `[2 * hidden]`: side to move's half first.
    output_weights: Vec<i16>,
    output_bias: i16,
    /// Output-layer scale (64 unless the file's tag says otherwise).
    qb: i32,
    /// Every output weight fits `|w| <= 127` (always true for bullet's
    /// default clipping), so the faster dot product is exact.
    small_output_weights: bool,
    /// Short label for `info string` lines.
    pub label: String,
}

impl std::fmt::Debug for Network {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Network(768x{} {})", self.hidden, self.label)
    }
}

/// Bytes a net of width `hidden` takes before padding.
pub const fn unpadded_len(hidden: usize) -> usize {
    2 * (INPUTS * hidden + hidden + 2 * hidden + 1)
}

impl Network {
    pub fn hidden(&self) -> usize {
        self.hidden
    }

    /// The output-layer scale QB this net was saved with.
    pub fn qb(&self) -> i32 {
        self.qb
    }

    /// Parses a bullet `quantised.bin` (padded or not).
    pub fn from_bytes(bytes: &[u8], label: &str) -> Result<Self, NetError> {
        // 2 * (771 H + 1) <= len < 2 * (771 H + 1) + 64, and 1542 > 64, so H is unique.
        if bytes.len() < unpadded_len(16) {
            return Err(NetError(format!("file too small ({} bytes)", bytes.len())));
        }
        let hidden = (bytes.len() - 2) / (2 * (INPUTS + 3));
        let used = unpadded_len(hidden);
        if hidden == 0 || hidden > MAX_HIDDEN || hidden % 16 != 0 || bytes.len() - used >= 64 {
            return Err(NetError(format!(
                "{} bytes is not a (768 -> H)x2 -> 1 bullet net (H a multiple of 16)",
                bytes.len()
            )));
        }
        if bytes.len() % 64 != 0 && bytes.len() != used {
            return Err(NetError(format!(
                "{} bytes: padding does not end on a 64-byte boundary",
                bytes.len()
            )));
        }
        let mut words = bytes[..used]
            .chunks_exact(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]));
        let mut take = |n: usize| -> Vec<i16> { words.by_ref().take(n).collect() };
        let feature_weights = take(INPUTS * hidden);
        let feature_bias = take(hidden);
        let output_weights = take(2 * hidden);
        let output_bias = take(1)[0];
        if output_weights
            .iter()
            .any(|&w| i32::from(w).abs() > MAX_OUTPUT_WEIGHT)
        {
            return Err(NetError(format!(
                "output weights above {MAX_OUTPUT_WEIGHT} are not supported"
            )));
        }
        let small_output_weights = output_weights.iter().all(|&w| (-127..=127).contains(&w));
        coach_nnue_kernels::Backend::assert_weight_bounds(&output_weights, small_output_weights);
        let tail = &bytes[used..];
        let qb = if tail.len() >= 10 && &tail[..8] == QB_TAG {
            let qb = i32::from(u16::from_le_bytes([tail[8], tail[9]]));
            if !(16..=1024).contains(&qb) {
                return Err(NetError(format!("QB {qb} in the file is not supported")));
            }
            qb
        } else {
            DEFAULT_QB
        };
        Ok(Self {
            kernels: if cfg!(feature = "coach4-nnue-scalar") {
                coach_nnue_kernels::Backend::scalar()
            } else {
                coach_nnue_kernels::Backend::detect()
            },
            hidden,
            feature_weights,
            feature_bias,
            output_weights,
            output_bias,
            qb,
            small_output_weights,
            label: label.to_string(),
        })
    }

    pub fn load(path: &str) -> Result<Self, NetError> {
        let bytes =
            std::fs::read(path).map_err(|e| NetError(format!("cannot read {path}: {e}")))?;
        let name = std::path::Path::new(path)
            .file_name()
            .map_or(path.to_string(), |n| n.to_string_lossy().into_owned());
        Self::from_bytes(&bytes, &name)
    }

    /// Backend selected once at load; scalar is available on every architecture.
    pub fn backend(&self) -> &'static str {
        self.kernels.name()
    }

    #[inline]
    fn column(&self, feature: usize) -> &[i16] {
        &self.feature_weights[feature * self.hidden..(feature + 1) * self.hidden]
    }

    /// Fills `acc` (length 2H: White's view, then Black's view) from scratch.
    pub fn refresh(&self, board: &Board, acc: &mut [i16]) {
        let h = self.hidden;
        acc[..h].copy_from_slice(&self.feature_bias);
        acc[h..].copy_from_slice(&self.feature_bias);
        for square in board.occupied() {
            let piece = board.piece_on(square).expect("occupied");
            let color = board.color_on(square).expect("occupied");
            self.add(acc, color, piece, square as usize);
        }
    }

    /// Adds one piece to both views.
    #[inline]
    pub fn add(&self, acc: &mut [i16], color: Color, piece: Piece, square: usize) {
        let [w, b] = features(color, piece, square);
        let (white, black) = acc.split_at_mut(self.hidden);
        self.add_column(white, self.column(w));
        self.add_column(black, self.column(b));
    }

    /// Removes one piece from both views.
    #[inline]
    pub fn sub(&self, acc: &mut [i16], color: Color, piece: Piece, square: usize) {
        let [w, b] = features(color, piece, square);
        let (white, black) = acc.split_at_mut(self.hidden);
        self.sub_column(white, self.column(w));
        self.sub_column(black, self.column(b));
    }

    /// Moves one piece (remove from `from`, add on `to`) in a single pass.
    #[inline]
    pub fn sub_add(&self, acc: &mut [i16], color: Color, piece: Piece, from: usize, to: usize) {
        let [wf, bf] = features(color, piece, from);
        let [wt, bt] = features(color, piece, to);
        let (white, black) = acc.split_at_mut(self.hidden);
        if self.kernels.is_avx2() {
            self.kernels
                .inplace(white, [self.column(wf)], [self.column(wt)]);
            self.kernels
                .inplace(black, [self.column(bf)], [self.column(bt)]);
        } else {
            sub_add_into(white, self.column(wf), self.column(wt));
            sub_add_into(black, self.column(bf), self.column(bt));
        }
    }

    /// Side-to-move score in centipawns from a `refresh`/incrementally kept
    /// accumulator pair.
    pub fn evaluate(&self, acc: &[i16], stm: Color) -> i32 {
        #[cfg(feature = "coach4-nnue-profile")]
        PROFILE_EVALS.with(|n| n.set(n.get() + 1));
        let h = self.hidden;
        let (white, black) = acc.split_at(h);
        let (us, them) = if stm == Color::White {
            (white, black)
        } else {
            (black, white)
        };
        let sum = if self.kernels.is_avx2() {
            if cfg!(feature = "coach4-dot-reference") {
                self.kernels
                    .dot(us, &self.output_weights[..h], self.small_output_weights)
                    + self
                        .kernels
                        .dot(them, &self.output_weights[h..], self.small_output_weights)
            } else {
                self.kernels
                    .dot_pair(us, them, &self.output_weights, self.small_output_weights)
            }
        } else {
            let dot = if self.small_output_weights {
                screlu_dot_small
            } else {
                screlu_dot
            };
            dot(us, &self.output_weights[..h]) + dot(them, &self.output_weights[h..])
        };
        let mut output = sum / i64::from(QA);
        output += i64::from(self.output_bias);
        output *= SCALE;
        output /= i64::from(QA) * i64::from(self.qb);
        output as i32
    }

    /// Full evaluation without any kept state (for tests and `eval`).
    pub fn evaluate_board(&self, board: &Board) -> i32 {
        let mut acc = vec![0i16; 2 * self.hidden];
        self.refresh(board, &mut acc);
        self.evaluate(&acc, board.side_to_move())
    }

    #[inline]
    fn add_column(&self, acc: &mut [i16], column: &[i16]) {
        if self.kernels.is_avx2() {
            self.kernels.inplace(acc, [], [column]);
        } else {
            add_into(acc, column);
        }
    }

    #[inline]
    fn sub_column(&self, acc: &mut [i16], column: &[i16]) {
        if self.kernels.is_avx2() {
            self.kernels.inplace(acc, [column], []);
        } else {
            sub_into(acc, column);
        }
    }

    fn update(&self, prev: &[i16], out: &mut [i16], subs: &[Feature], adds: &[Feature]) {
        let h = self.hidden;
        for view in 0..2 {
            let cols = |list: &[Feature]| -> [Option<&[i16]>; 2] {
                let col = |f: &Feature| self.column(features(f.0, f.1, f.2)[view]);
                [list.first().map(col), list.get(1).map(col)]
            };
            let p = &prev[view * h..(view + 1) * h];
            let o = &mut out[view * h..(view + 1) * h];
            match (cols(subs), cols(adds)) {
                ([Some(s0), None], [Some(a0), None]) => {
                    if self.kernels.is_avx2() {
                        self.kernels.update(o, p, [s0], [a0]);
                    } else {
                        update_1_1(o, p, s0, a0);
                    }
                }
                ([Some(s0), Some(s1)], [Some(a0), None]) => {
                    if self.kernels.is_avx2() {
                        self.kernels.update(o, p, [s0, s1], [a0]);
                    } else {
                        update_2_1(o, p, s0, s1, a0);
                    }
                }
                ([Some(s0), Some(s1)], [Some(a0), Some(a1)]) => {
                    if self.kernels.is_avx2() {
                        self.kernels.update(o, p, [s0, s1], [a0, a1]);
                    } else {
                        update_2_2(o, p, [s0, s1], [a0, a1]);
                    }
                }
                (sub, add) => {
                    o.copy_from_slice(p);
                    for c in sub.into_iter().flatten() {
                        self.sub_column(o, c);
                    }
                    for c in add.into_iter().flatten() {
                        self.add_column(o, c);
                    }
                }
            }
        }
    }
}

/// One piece on one square (a1 = 0), as `push_update` takes it.
pub type Feature = (Color, Piece, usize);

/// `[White's view, Black's view]` feature indices of one piece.
#[inline]
pub fn features(color: Color, piece: Piece, square: usize) -> [usize; 2] {
    let pt = 64 * piece as usize;
    let (own_white, own_black) = if color == Color::White {
        (0, 384)
    } else {
        (384, 0)
    };
    [own_white + pt + square, own_black + pt + (square ^ 56)]
}

// The fused updates take each slice as its own argument, so the compiler
// knows they do not overlap and vectorises the loop (16 lanes with AVX2).
#[inline]
fn update_1_1(out: &mut [i16], prev: &[i16], s0: &[i16], a0: &[i16]) {
    let n = out.len();
    let (prev, s0, a0) = (&prev[..n], &s0[..n], &a0[..n]);
    for i in 0..n {
        out[i] = prev[i].wrapping_sub(s0[i]).wrapping_add(a0[i]);
    }
}

#[inline]
fn update_2_1(out: &mut [i16], prev: &[i16], s0: &[i16], s1: &[i16], a0: &[i16]) {
    let n = out.len();
    let (prev, s0, s1, a0) = (&prev[..n], &s0[..n], &s1[..n], &a0[..n]);
    for i in 0..n {
        out[i] = prev[i]
            .wrapping_sub(s0[i])
            .wrapping_sub(s1[i])
            .wrapping_add(a0[i]);
    }
}

#[inline]
fn update_2_2(out: &mut [i16], prev: &[i16], subs: [&[i16]; 2], adds: [&[i16]; 2]) {
    let n = out.len();
    let (prev, s0, s1) = (&prev[..n], &subs[0][..n], &subs[1][..n]);
    let (a0, a1) = (&adds[0][..n], &adds[1][..n]);
    for i in 0..n {
        out[i] = prev[i]
            .wrapping_sub(s0[i])
            .wrapping_sub(s1[i])
            .wrapping_add(a0[i])
            .wrapping_add(a1[i]);
    }
}

#[inline]
fn add_into(acc: &mut [i16], column: &[i16]) {
    for (a, &d) in acc.iter_mut().zip(column) {
        *a = a.wrapping_add(d);
    }
}

#[inline]
fn sub_into(acc: &mut [i16], column: &[i16]) {
    for (a, &d) in acc.iter_mut().zip(column) {
        *a = a.wrapping_sub(d);
    }
}

#[inline]
fn sub_add_into(acc: &mut [i16], sub: &[i16], add: &[i16]) {
    for ((a, &s), &d) in acc.iter_mut().zip(sub).zip(add) {
        *a = a.wrapping_sub(s).wrapping_add(d);
    }
}

/// Sum of `clamp(x, 0, QA)^2 * w`, in blocks of 8 terms. `from_bytes`
/// refuses output weights above `MAX_OUTPUT_WEIGHT`, so a block is at most
/// 8 * 255^2 * 4096 < 2^31 and fits an i32; blocks are widened to i64 before
/// they are added, so no width can overflow. (bullet clips weights to
/// +-1.98, which is |w| <= 127 at QB = 64; Coach's trainer clips at 0.99
/// for QB = 128, which is also |w| <= 127.)
#[inline]
fn screlu_dot(acc: &[i16], weights: &[i16]) -> i64 {
    let mut total: i64 = 0;
    let (mut a_chunks, mut w_chunks) = (acc.chunks_exact(8), weights.chunks_exact(8));
    for (a, w) in a_chunks.by_ref().zip(w_chunks.by_ref()) {
        let mut block: i32 = 0;
        for (&x, &wt) in a.iter().zip(w) {
            let y = i32::from(x).clamp(0, QA);
            block += (y * i32::from(wt)) * y;
        }
        total += i64::from(block);
    }
    for (&x, &wt) in a_chunks.remainder().iter().zip(w_chunks.remainder()) {
        let y = i64::from(x).clamp(0, i64::from(QA));
        total += y * y * i64::from(wt);
    }
    total
}

/// Same value as `screlu_dot` when every `|w| <= 127`, written so the
/// compiler can use 16-bit multiplies with 32-bit pair sums (`pmaddwd` on
/// x86, 16 lanes with AVX2) instead of widening every term.
/// `clamp(x) * w` fits an i16 (255 * 127 = 32385); each product with
/// `clamp(x)` is at most 255^2 * 127, so a block of 128 terms stays under
/// 2^31 and blocks are added as i64.
#[inline]
fn screlu_dot_small(acc: &[i16], weights: &[i16]) -> i64 {
    let mut total: i64 = 0;
    for (a, w) in acc.chunks(128).zip(weights.chunks(128)) {
        let mut block: i32 = 0;
        for (&x, &wt) in a.iter().zip(w) {
            let y = x.clamp(0, QA as i16);
            block += i32::from(y.wrapping_mul(wt)) * i32::from(y);
        }
        total += i64::from(block);
    }
    total
}

#[derive(Clone, Copy, Debug)]
struct PendingFrame {
    ready: bool,
    subs: [Feature; 2],
    adds: [Feature; 2],
    n_sub: usize,
    n_add: usize,
}
impl PendingFrame {
    fn new(subs: &[Feature], adds: &[Feature]) -> Self {
        assert!(subs.len() <= 2, "NNUE frame supports at most 2 subs");
        assert!(adds.len() <= 2, "NNUE frame supports at most 2 adds");
        let empty = (Color::White, Piece::Pawn, 0);
        let mut frame = Self {
            ready: false,
            subs: [empty; 2],
            adds: [empty; 2],
            n_sub: subs.len(),
            n_add: adds.len(),
        };
        frame.subs[..frame.n_sub].copy_from_slice(&subs[..frame.n_sub]);
        frame.adds[..frame.n_add].copy_from_slice(&adds[..frame.n_add]);
        frame
    }
    fn computed() -> Self {
        Self {
            ready: true,
            ..Self::new(&[], &[])
        }
    }
}

/// Eager by default. Runtime lazy mode records deltas and materializes from
/// the nearest computed ancestor; both modes use Network's fused update.
#[derive(Clone, Debug)]
pub struct NnueStack {
    pub net: Arc<Network>,
    acc: Vec<i16>,
    used: usize,
    lazy: bool,
    frames: Vec<PendingFrame>,
}
impl NnueStack {
    pub fn new(net: Arc<Network>) -> Self {
        Self {
            net,
            acc: Vec::new(),
            used: 0,
            lazy: false,
            frames: Vec::new(),
        }
    }
    fn width(&self) -> usize {
        2 * self.net.hidden
    }
    pub fn len(&self) -> usize {
        self.used
    }
    pub fn is_empty(&self) -> bool {
        self.used == 0
    }
    pub fn lazy(&self) -> bool {
        self.lazy
    }
    pub fn clear(&mut self) {
        self.used = 0;
        self.frames.clear();
    }

    pub fn set_lazy(&mut self, enabled: bool) {
        if enabled == self.lazy {
            return;
        }
        if enabled {
            // Every eager frame already contains its exact accumulator.
            self.frames.resize(self.used, PendingFrame::computed());
        } else {
            // Realize pending ancestors before discarding the delta metadata.
            for ply in 1..self.used {
                if !self.frames[ply].ready {
                    self.apply_frame(ply);
                }
            }
            self.frames.clear();
        }
        self.lazy = enabled;
    }
    fn grow(&mut self) -> usize {
        let w = self.width();
        let start = self.used * w;
        if self.acc.len() < start + w {
            self.acc.resize(start + 64 * w, 0);
        }
        if self.lazy {
            let frame = PendingFrame::new(&[], &[]);
            if self.frames.len() == self.used {
                self.frames.push(frame);
            } else {
                self.frames[self.used] = frame;
            }
        }
        self.used += 1;
        start
    }
    pub fn push_refresh(&mut self, board: &Board) {
        let w = self.width();
        let start = self.grow();
        let net = Arc::clone(&self.net);
        net.refresh(board, &mut self.acc[start..start + w]);
        if self.lazy {
            self.frames[self.used - 1].ready = true;
        }
    }
    pub fn push_update(&mut self, subs: &[Feature], adds: &[Feature]) {
        let top = self.grow();
        if self.lazy {
            self.frames[self.used - 1] = PendingFrame::new(subs, adds);
        } else {
            let w = self.width();
            let (prev, out) = self.acc[top - w..top + w].split_at_mut(w);
            self.net.update(prev, out, subs, adds);
        }
    }
    pub fn push_null(&mut self) {
        if self.lazy {
            self.grow();
        } else {
            self.push_copy();
        }
    }
    /// Explicit writable copies are eager, including in lazy mode.
    pub fn push_copy(&mut self) -> (&Network, &mut [i16]) {
        self.materialize();
        let w = self.width();
        let top = self.grow();
        self.acc.copy_within(top - w..top, top);
        if self.lazy {
            self.frames[self.used - 1].ready = true;
        }
        (&self.net, &mut self.acc[top..top + w])
    }
    pub fn pop(&mut self) {
        self.used -= 1;
    }

    #[inline]
    pub fn materialize(&mut self) {
        if !self.lazy || self.used == 0 {
            return;
        }
        let mut first = self.used - 1;
        while !self.frames[first].ready {
            first = first
                .checked_sub(1)
                .expect("root accumulator must be computed");
        }
        for ply in first + 1..self.used {
            self.apply_frame(ply);
        }
    }
    #[inline]
    fn apply_frame(&mut self, ply: usize) {
        let w = self.width();
        let frame = self.frames[ply];
        let top = ply * w;
        let (prev, out) = self.acc[top - w..top + w].split_at_mut(w);
        self.net.update(
            prev,
            out,
            &frame.subs[..frame.n_sub],
            &frame.adds[..frame.n_add],
        );
        self.frames[ply].ready = true;
    }
    pub fn pending_frames(&self) -> usize {
        if self.lazy {
            self.frames[..self.used].iter().filter(|f| !f.ready).count()
        } else {
            0
        }
    }
    /// Computed top frame; materialize() or evaluate() first in lazy mode.
    pub fn top(&self) -> &[i16] {
        assert!(
            !self.lazy || self.frames[self.used - 1].ready,
            "materialize the lazy accumulator before top()"
        );
        let w = self.width();
        &self.acc[(self.used - 1) * w..self.used * w]
    }
    pub fn evaluate(&mut self, stm: Color) -> i32 {
        self.materialize();
        self.net.evaluate(self.top(), stm)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::coach2_search::Pos;

    /// A random network in bullet's quantised layout, padded like bullet's
    /// exporter does, built from a small xorshift generator.
    pub(crate) fn random_net_bytes(hidden: usize, seed: u64) -> Vec<u8> {
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut next = move |range: i32| -> i16 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            ((state % (2 * range as u64 + 1)) as i32 - range) as i16
        };
        let mut values = Vec::new();
        values.extend((0..INPUTS * hidden).map(|_| next(40)));
        values.extend((0..hidden).map(|_| next(60) + 20));
        values.extend((0..2 * hidden).map(|_| next(127)));
        values.push(next(3000));
        let mut bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        let padded = bytes.len().div_ceil(64) * 64;
        let fill = b"bullet";
        let mut i = 0;
        while bytes.len() < padded {
            bytes.push(fill[i % fill.len()]);
            i += 1;
        }
        bytes
    }

    fn random_net(hidden: usize, seed: u64) -> Arc<Network> {
        Arc::new(Network::from_bytes(&random_net_bytes(hidden, seed), "test").unwrap())
    }

    /// The same position with colours swapped and the board turned over.
    fn mirror_fen(fen: &str) -> String {
        let parts: Vec<&str> = fen.split_whitespace().collect();
        let swap = |s: &str| -> String {
            s.chars()
                .map(|c| {
                    if c.is_ascii_uppercase() {
                        c.to_ascii_lowercase()
                    } else {
                        c.to_ascii_uppercase()
                    }
                })
                .collect()
        };
        let ranks: Vec<String> = parts[0].split('/').rev().map(swap).collect();
        let stm = if parts[1] == "w" { "b" } else { "w" };
        let castling = if parts[2] == "-" {
            "-".to_string()
        } else {
            let swapped = swap(parts[2]);
            let mut order: Vec<char> = swapped.chars().collect();
            order.sort_by_key(|c| "KQkq".find(*c).unwrap());
            order.into_iter().collect()
        };
        let ep = if parts[3] == "-" {
            "-".to_string()
        } else {
            let file = &parts[3][..1];
            let rank = if &parts[3][1..] == "3" { "6" } else { "3" };
            format!("{file}{rank}")
        };
        format!(
            "{} {stm} {castling} {ep} {} {}",
            ranks.join("/"),
            parts[4],
            parts[5]
        )
    }

    pub(super) const FENS: &[&str] = &[
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "r2q1rk1/pP1p2pp/Q4n2/bbp1p3/Np6/1B3NBn/pPPP1PPP/R3K2R b KQ - 0 1",
        "n1n5/PPPk4/8/8/8/8/4Kppp/5N1N b - - 0 1",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        "k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
        "4k3/8/8/8/3pP3/8/8/4K3 b - e3 0 1",
        "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1",
    ];

    #[test]
    fn reads_bullet_layout_and_rejects_bad_files() {
        let bytes = random_net_bytes(32, 1);
        assert_eq!(bytes.len() % 64, 0);
        assert_eq!(Network::from_bytes(&bytes, "t").unwrap().hidden(), 32);
        // Unpadded (raw) length is accepted too.
        let unpadded = &bytes[..unpadded_len(32)];
        assert_eq!(Network::from_bytes(unpadded, "t").unwrap().hidden(), 32);
        assert!(Network::from_bytes(&bytes[..bytes.len() - 2], "t").is_err());
        assert!(Network::from_bytes(&[0u8; 100], "t").is_err());
        assert!(Network::from_bytes(&[], "t").is_err());
    }

    #[test]
    fn reads_the_qb_tag() {
        let plain = random_net_bytes(32, 7);
        let used = unpadded_len(32);
        let tagged = |qb: u16| {
            let mut bytes = plain[..used].to_vec();
            bytes.extend_from_slice(QB_TAG);
            bytes.extend_from_slice(&qb.to_le_bytes());
            while bytes.len() % 64 != 0 {
                bytes.push(b'x');
            }
            bytes
        };
        let base = Network::from_bytes(&plain, "t").unwrap();
        assert_eq!(base.qb(), DEFAULT_QB);
        let fine = Network::from_bytes(&tagged(128), "t").unwrap();
        assert_eq!(fine.qb(), 128);
        for fen in FENS {
            let board = Board::from_fen(fen, false).unwrap();
            let (a, b) = (base.evaluate_board(&board), fine.evaluate_board(&board));
            // Same weights read at twice the scale: half the score, give or
            // take the truncating division.
            assert!((a - 2 * b).abs() <= 1, "{fen}: {a} vs {b}");
        }
        assert!(Network::from_bytes(&tagged(0), "t").is_err());
        assert!(Network::from_bytes(&tagged(4096), "t").is_err());
    }

    #[test]
    fn mirrored_positions_score_the_same() {
        let net = random_net(64, 2);
        for fen in FENS {
            let a = Board::from_fen(fen, false).unwrap();
            let mirrored = mirror_fen(fen);
            let b = Board::from_fen(&mirrored, false).unwrap();
            assert_eq!(
                net.evaluate_board(&a),
                net.evaluate_board(&b),
                "{fen} / {mirrored}"
            );
        }
    }

    #[test]
    fn incremental_updates_match_a_full_refresh() {
        let net = random_net(64, 3);
        let mut state = 0x1234_5678_9ABC_DEF1u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let mut special_moves = 0;
        for fen in FENS {
            for _ in 0..8 {
                let mut pos = Pos::from_fen(fen).unwrap();
                pos.set_network(Some(Arc::clone(&net)));
                for _ in 0..60 {
                    let moves = pos.legal_moves();
                    if moves.is_empty() {
                        break;
                    }
                    let special: Vec<_> = moves
                        .iter()
                        .filter(|m| m.is_capture() || m.is_promotion() || m.is_castle())
                        .collect();
                    let mv = if !special.is_empty() && next() % 2 == 0 {
                        special_moves += 1;
                        *special[(next() % special.len() as u64) as usize]
                    } else {
                        moves[(next() % moves.len() as u64) as usize]
                    };
                    pos.make(&mv);
                    pos.nnue_eval().expect("net attached");
                    let mut fresh = vec![0i16; 2 * net.hidden()];
                    net.refresh(pos.board(), &mut fresh);
                    assert_eq!(pos.nnue().unwrap().top(), &fresh[..], "{}", pos.board());
                    assert_eq!(pos.nnue_eval().unwrap(), net.evaluate_board(pos.board()));
                }
                while pos.moves_made() > 0 {
                    pos.undo();
                    pos.nnue_eval().expect("net attached");
                    let mut fresh = vec![0i16; 2 * net.hidden()];
                    net.refresh(pos.board(), &mut fresh);
                    assert_eq!(
                        pos.nnue().unwrap().top(),
                        &fresh[..],
                        "undo {}",
                        pos.board()
                    );
                }
            }
        }
        assert!(special_moves > 100);
    }

    #[test]
    fn fast_output_matches_the_plain_sum() {
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for hidden in [16, 32, 128, 256, 512, 1024] {
            for round in 0..200 {
                let acc: Vec<i16> = (0..hidden)
                    .map(|i| match round % 4 {
                        // All at the clamp limits, the worst case for overflow.
                        0 => {
                            if i % 2 == 0 {
                                255
                            } else {
                                i16::MAX
                            }
                        }
                        1 => next() as i16,
                        _ => (next() % 400) as i16 - 100,
                    })
                    .collect();
                let weights: Vec<i16> = (0..hidden)
                    .map(|_| match round % 3 {
                        0 => 127,
                        1 => -127,
                        _ => (next() % 255) as i16 - 127,
                    })
                    .collect();
                assert_eq!(
                    screlu_dot_small(&acc, &weights),
                    screlu_dot(&acc, &weights),
                    "hidden {hidden} round {round}"
                );
            }
        }
    }

    #[test]
    fn null_moves_keep_the_accumulator() {
        let net = random_net(32, 4);
        let mut pos = Pos::from_fen(FENS[1]).unwrap();
        pos.set_network(Some(Arc::clone(&net)));
        let before = pos.nnue().unwrap().top().to_vec();
        pos.make_null();
        pos.nnue_eval().expect("net attached");
        assert_eq!(pos.nnue().unwrap().top(), &before[..]);
        pos.undo_null();
        assert_eq!(pos.nnue().unwrap().top(), &before[..]);
    }
}

#[cfg(test)]
mod implementation_tests;
