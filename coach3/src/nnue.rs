//! Coach 4.0 NNUE evaluation (opt-in `coach4-nnue` feature).
//!
//! Network: `(768 -> H)x2 -> 1` with SCReLU, as trained by bullet's
//! `simple` example (see `coach4/trainer`). The width H is read from the
//! file size, so any width that is a multiple of 16 loads without a rebuild.
//!
//! Output buckets (Coach 5.0 net format, opt-in): `(768 -> H)x2 -> N`, where
//! the output row used is picked by how many pieces are on the board, as
//! bullet's `MaterialCount<N>`: `(pieces - 2) / ceil(32 / N)`, kings and
//! pawns included. Such a file ends its weights with the tag `CoachOB=`, QB
//! as a u16 and N as a u16; its `l1w` is bucket-major (`[N][2H]`, saved
//! with bullet's `.transpose()`) and `l1b` holds N values. A file without
//! that tag is a single-output net and plays exactly as before.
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
/// Marks an output-bucket net: the tag, QB as a u16, then N as a u16.
pub const BUCKET_TAG: &[u8; 8] = b"CoachOB=";
/// Bucket counts accepted (divisors that keep every bucket non-empty).
pub const MAX_BUCKETS: usize = 16;
pub const SCALE: i64 = 400;

/// Largest width accepted (keeps a bad file from allocating gigabytes).
pub const MAX_HIDDEN: usize = 4096;

/// Largest output weight accepted (see `screlu_dot`).
pub const MAX_OUTPUT_WEIGHT: i32 = 4096;

#[derive(Debug)]
pub struct NetError(pub String);

/// A loaded network. Weights stay as bullet wrote them.
pub struct Network {
    hidden: usize,
    /// `[INPUTS][hidden]`, feature-major.
    feature_weights: Vec<i16>,
    feature_bias: Vec<i16>,
    /// `[buckets][2 * hidden]`: per bucket, side to move's half first.
    output_weights: Vec<i16>,
    /// One per bucket.
    output_bias: Vec<i16>,
    /// Output buckets (1 for a single-output net).
    buckets: usize,
    /// Pieces per bucket: `ceil(32 / buckets)`.
    bucket_divisor: u32,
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
        write!(
            f,
            "Network(768x{}x{} {})",
            self.hidden, self.buckets, self.label
        )
    }
}

/// Bytes a net of width `hidden` takes before padding.
pub const fn unpadded_len(hidden: usize) -> usize {
    2 * (INPUTS * hidden + hidden + 2 * hidden + 1)
}

/// Bytes of an output-bucket net's weights (before its tag and padding).
pub const fn bucketed_len(hidden: usize, buckets: usize) -> usize {
    2 * (INPUTS * hidden + hidden + buckets * 2 * hidden + buckets)
}

impl Network {
    pub fn hidden(&self) -> usize {
        self.hidden
    }

    /// The output-layer scale QB this net was saved with.
    pub fn qb(&self) -> i32 {
        self.qb
    }

    /// Output buckets (1 for a single-output net).
    pub fn buckets(&self) -> usize {
        self.buckets
    }

    /// The output bucket for a board with `pieces` pieces (kings included),
    /// as bullet's `MaterialCount<N>`.
    #[inline]
    pub fn bucket(&self, pieces: u32) -> usize {
        if self.buckets == 1 {
            return 0;
        }
        ((pieces.saturating_sub(2) / self.bucket_divisor) as usize).min(self.buckets - 1)
    }

    /// Parses a bullet `quantised.bin` (padded or not).
    pub fn from_bytes(bytes: &[u8], label: &str) -> Result<Self, NetError> {
        if let Some(net) = Self::from_bucketed_bytes(bytes, label)? {
            return Ok(net);
        }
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
        let output_bias = take(1);
        if output_weights
            .iter()
            .any(|&w| i32::from(w).abs() > MAX_OUTPUT_WEIGHT)
        {
            return Err(NetError(format!(
                "output weights above {MAX_OUTPUT_WEIGHT} are not supported"
            )));
        }
        let small_output_weights = output_weights.iter().all(|&w| (-127..=127).contains(&w));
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
            hidden,
            feature_weights,
            feature_bias,
            output_weights,
            output_bias,
            buckets: 1,
            bucket_divisor: 32,
            qb,
            small_output_weights,
            label: label.to_string(),
        })
    }

    /// An output-bucket net, if the file carries the `CoachOB=` tag in its
    /// last 64 + 12 bytes at the place the weights end. `Ok(None)` when it
    /// does not (a single-output net).
    fn from_bucketed_bytes(bytes: &[u8], label: &str) -> Result<Option<Self>, NetError> {
        let start = bytes.len().saturating_sub(64 + 12);
        let Some(offset) = bytes[start..]
            .windows(BUCKET_TAG.len())
            .position(|w| w == BUCKET_TAG)
        else {
            return Ok(None);
        };
        let used = start + offset;
        let tail = &bytes[used..];
        if tail.len() < 12 {
            return Err(NetError("output-bucket tag is cut short".to_string()));
        }
        let qb = i32::from(u16::from_le_bytes([tail[8], tail[9]]));
        let buckets = usize::from(u16::from_le_bytes([tail[10], tail[11]]));
        if !(16..=1024).contains(&qb) {
            return Err(NetError(format!("QB {qb} in the file is not supported")));
        }
        if !(2..=MAX_BUCKETS).contains(&buckets) {
            return Err(NetError(format!(
                "{buckets} output buckets are not supported"
            )));
        }
        // used = 2 * ((769 + 2N) H + N)
        let per_hidden = 2 * (INPUTS + 1 + 2 * buckets);
        let hidden = used.saturating_sub(2 * buckets) / per_hidden;
        if hidden == 0
            || hidden > MAX_HIDDEN
            || hidden % 16 != 0
            || bucketed_len(hidden, buckets) != used
        {
            return Err(NetError(format!(
                "{used} bytes of weights is not a (768 -> H)x2 -> {buckets} net (H a multiple of 16)"
            )));
        }
        if bytes.len() % 64 != 0 && bytes.len() != used + 12 {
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
        let output_weights = take(buckets * 2 * hidden);
        let output_bias = take(buckets);
        if output_weights
            .iter()
            .any(|&w| i32::from(w).abs() > MAX_OUTPUT_WEIGHT)
        {
            return Err(NetError(format!(
                "output weights above {MAX_OUTPUT_WEIGHT} are not supported"
            )));
        }
        let small_output_weights = output_weights.iter().all(|&w| (-127..=127).contains(&w));
        Ok(Some(Self {
            hidden,
            feature_weights,
            feature_bias,
            output_weights,
            output_bias,
            buckets,
            bucket_divisor: 32u32.div_ceil(buckets as u32),
            qb,
            small_output_weights,
            label: label.to_string(),
        }))
    }

    pub fn load(path: &str) -> Result<Self, NetError> {
        let bytes =
            std::fs::read(path).map_err(|e| NetError(format!("cannot read {path}: {e}")))?;
        let name = std::path::Path::new(path)
            .file_name()
            .map_or(path.to_string(), |n| n.to_string_lossy().into_owned());
        Self::from_bytes(&bytes, &name)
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
        add_into(white, self.column(w));
        add_into(black, self.column(b));
    }

    /// Removes one piece from both views.
    #[inline]
    pub fn sub(&self, acc: &mut [i16], color: Color, piece: Piece, square: usize) {
        let [w, b] = features(color, piece, square);
        let (white, black) = acc.split_at_mut(self.hidden);
        sub_into(white, self.column(w));
        sub_into(black, self.column(b));
    }

    /// Moves one piece (remove from `from`, add on `to`) in a single pass.
    #[inline]
    pub fn sub_add(&self, acc: &mut [i16], color: Color, piece: Piece, from: usize, to: usize) {
        let [wf, bf] = features(color, piece, from);
        let [wt, bt] = features(color, piece, to);
        let (white, black) = acc.split_at_mut(self.hidden);
        sub_add_into(white, self.column(wf), self.column(wt));
        sub_add_into(black, self.column(bf), self.column(bt));
    }

    /// Side-to-move score in centipawns from a `refresh`/incrementally kept
    /// accumulator pair, for a board with `pieces` pieces on it (kings
    /// included; only output-bucket nets use it).
    pub fn evaluate(&self, acc: &[i16], stm: Color, pieces: u32) -> i32 {
        let h = self.hidden;
        let bucket = self.bucket(pieces);
        let weights = &self.output_weights[bucket * 2 * h..(bucket + 1) * 2 * h];
        let (white, black) = acc.split_at(h);
        let (us, them) = if stm == Color::White {
            (white, black)
        } else {
            (black, white)
        };
        let dot = if self.small_output_weights {
            screlu_dot_small
        } else {
            screlu_dot
        };
        let sum = dot(us, &weights[..h]) + dot(them, &weights[h..]);
        let mut output = sum / i64::from(QA);
        output += i64::from(self.output_bias[bucket]);
        output *= SCALE;
        output /= i64::from(QA) * i64::from(self.qb);
        output as i32
    }

    /// Full evaluation without any kept state (for tests and `eval`).
    pub fn evaluate_board(&self, board: &Board) -> i32 {
        let mut acc = vec![0i16; 2 * self.hidden];
        self.refresh(board, &mut acc);
        self.evaluate(&acc, board.side_to_move(), board.occupied().len())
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
    for (a, w) in acc.chunks_exact(8).zip(weights.chunks_exact(8)) {
        let mut block: i32 = 0;
        for (&x, &wt) in a.iter().zip(w) {
            let y = i32::from(x).clamp(0, QA);
            block += (y * i32::from(wt)) * y;
        }
        total += i64::from(block);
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

/// The accumulator pairs kept along a game/search line, one per position on
/// the board's state stack.
#[derive(Clone, Debug)]
pub struct NnueStack {
    pub net: Arc<Network>,
    /// Pairs `0..used` are live. The buffer only grows, so a push writes
    /// into memory that is already there instead of clearing it first.
    acc: Vec<i16>,
    used: usize,
}

impl NnueStack {
    pub fn new(net: Arc<Network>) -> Self {
        Self {
            net,
            acc: Vec::new(),
            used: 0,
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

    pub fn clear(&mut self) {
        self.used = 0;
    }

    /// Makes room for one more pair and returns its start.
    fn grow(&mut self) -> usize {
        let w = self.width();
        let start = self.used * w;
        if self.acc.len() < start + w {
            // Room for 64 more plies at a time.
            self.acc.resize(start + 64 * w, 0);
        }
        self.used += 1;
        start
    }

    pub fn push_refresh(&mut self, board: &Board) {
        let w = self.width();
        let start = self.grow();
        let net = Arc::clone(&self.net);
        net.refresh(board, &mut self.acc[start..start + w]);
    }

    pub fn push_update(&mut self, subs: &[Feature], adds: &[Feature]) {
        let w = self.width();
        let h = w / 2;
        let top = self.grow();
        let (prev, out) = self.acc[top - w..top + w].split_at_mut(w);
        let net = &*self.net;
        for view in 0..2 {
            let cols = |list: &[Feature]| -> [Option<&[i16]>; 2] {
                let col = |f: &Feature| net.column(features(f.0, f.1, f.2)[view]);
                [list.first().map(col), list.get(1).map(col)]
            };
            let p = &prev[view * h..(view + 1) * h];
            let o = &mut out[view * h..(view + 1) * h];
            match (cols(subs), cols(adds)) {
                ([Some(s0), None], [Some(a0), None]) => update_1_1(o, p, s0, a0),
                ([Some(s0), Some(s1)], [Some(a0), None]) => update_2_1(o, p, s0, s1, a0),
                ([Some(s0), Some(s1)], [Some(a0), Some(a1)]) => {
                    update_2_2(o, p, [s0, s1], [a0, a1]);
                }
                (sub, add) => {
                    o.copy_from_slice(p);
                    for c in sub.into_iter().flatten() {
                        sub_into(o, c);
                    }
                    for c in add.into_iter().flatten() {
                        add_into(o, c);
                    }
                }
            }
        }
    }

    pub fn push_copy(&mut self) -> (&Network, &mut [i16]) {
        let w = self.width();
        let top = self.grow();
        self.acc.copy_within(top - w..top, top);
        (&self.net, &mut self.acc[top..top + w])
    }

    pub fn pop(&mut self) {
        self.used -= 1;
    }

    pub fn top(&self) -> &[i16] {
        let w = self.width();
        &self.acc[(self.used - 1) * w..self.used * w]
    }

    pub fn evaluate(&self, stm: Color, pieces: u32) -> i32 {
        self.net.evaluate(self.top(), stm, pieces)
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

    /// An output-bucket net built from the single net `random_net_bytes`
    /// gives: the shared layers copied, bucket `b` = the single output row
    /// with every weight shifted by `b` (and bias by `100 b`), tagged and
    /// padded as Coach's trainer writes it.
    pub(crate) fn bucketed_net_bytes(hidden: usize, seed: u64, buckets: usize, qb: u16) -> Vec<u8> {
        let single = random_net_bytes(hidden, seed);
        let words: Vec<i16> = single[..unpadded_len(hidden)]
            .chunks_exact(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]))
            .collect();
        let shared = INPUTS * hidden + hidden;
        let row = &words[shared..shared + 2 * hidden];
        let bias = words[shared + 2 * hidden];
        let mut values = words[..shared].to_vec();
        for b in 0..buckets {
            values.extend(row.iter().map(|&w| (w + b as i16).clamp(-127, 127)));
        }
        for b in 0..buckets {
            values.push(bias + 100 * b as i16);
        }
        let mut bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        assert_eq!(bytes.len(), bucketed_len(hidden, buckets));
        bytes.extend_from_slice(BUCKET_TAG);
        bytes.extend_from_slice(&qb.to_le_bytes());
        bytes.extend_from_slice(&(buckets as u16).to_le_bytes());
        while bytes.len() % 64 != 0 {
            bytes.push(b'x');
        }
        bytes
    }

    /// The single-output net equal to bucket `b` of `bucketed_net_bytes`.
    fn bucket_as_single(hidden: usize, seed: u64, b: usize, qb: u16) -> Network {
        let single = random_net_bytes(hidden, seed);
        let mut words: Vec<i16> = single[..unpadded_len(hidden)]
            .chunks_exact(2)
            .map(|x| i16::from_le_bytes([x[0], x[1]]))
            .collect();
        let shared = INPUTS * hidden + hidden;
        for w in &mut words[shared..shared + 2 * hidden] {
            *w = (*w + b as i16).clamp(-127, 127);
        }
        words[shared + 2 * hidden] += 100 * b as i16;
        let mut bytes: Vec<u8> = words.iter().flat_map(|v| v.to_le_bytes()).collect();
        bytes.extend_from_slice(QB_TAG);
        bytes.extend_from_slice(&qb.to_le_bytes());
        while bytes.len() % 64 != 0 {
            bytes.push(b'x');
        }
        Network::from_bytes(&bytes, "single").unwrap()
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

    const FENS: &[&str] = &[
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
    fn output_bucket_nets_load_and_pick_the_material_bucket() {
        const FENS_BY_COUNT: &[&str] = &[
            "4k3/8/8/8/8/8/8/4K3 w - - 0 1",
            "4k3/8/8/8/8/8/8/4KQ2 b - - 0 1",
            "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1",
            "n1n5/PPPk4/8/8/8/8/4Kppp/5N1N b - - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        ];
        for (buckets, divisor) in [(8usize, 4u32), (4, 8)] {
            let bytes = bucketed_net_bytes(64, 11, buckets, 128);
            assert_eq!(bytes.len() % 64, 0);
            let net = Network::from_bytes(&bytes, "t").unwrap();
            assert_eq!((net.hidden(), net.buckets(), net.qb()), (64, buckets, 128));
            for pieces in 2..=32u32 {
                assert_eq!(net.bucket(pieces), ((pieces - 2) / divisor) as usize);
            }
            for fen in FENS_BY_COUNT {
                let board = Board::from_fen(fen, false).unwrap();
                let b = net.bucket(board.occupied().len());
                let single = bucket_as_single(64, 11, b, 128);
                assert_eq!(
                    net.evaluate_board(&board),
                    single.evaluate_board(&board),
                    "{fen}: bucket {b} of {buckets}"
                );
            }
        }
        // Unpadded (tag right after the weights) loads too; a cut tag does not.
        let bytes = bucketed_net_bytes(32, 5, 8, 128);
        let used = bucketed_len(32, 8);
        assert_eq!(
            Network::from_bytes(&bytes[..used + 12], "t")
                .unwrap()
                .buckets(),
            8
        );
        assert!(Network::from_bytes(&bytes[..used + 10], "t").is_err());
        let mut bad = bytes.clone();
        bad[used + 10] = 1; // 1 bucket
        assert!(Network::from_bytes(&bad, "t").is_err());
    }

    #[test]
    fn output_bucket_nets_update_incrementally_like_a_refresh() {
        let net = Arc::new(Network::from_bytes(&bucketed_net_bytes(64, 13, 8, 128), "t").unwrap());
        let mut pos = Pos::from_fen(FENS[1]).unwrap();
        pos.set_network(Some(Arc::clone(&net)));
        let mut seen = std::collections::BTreeSet::new();
        let mut state = 0x5DEE_CE66_D1CE_4E5Bu64;
        for _ in 0..400 {
            let moves = pos.legal_moves();
            if moves.is_empty() || pos.moves_made() > 120 {
                while pos.moves_made() > 0 {
                    pos.undo();
                }
                continue;
            }
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let captures: Vec<_> = moves.iter().filter(|m| m.is_capture()).collect();
            let mv = if !captures.is_empty() && state % 3 != 0 {
                *captures[(state % captures.len() as u64) as usize]
            } else {
                moves[(state % moves.len() as u64) as usize]
            };
            pos.make(&mv);
            seen.insert(net.bucket(pos.board().occupied().len()));
            assert_eq!(pos.nnue_eval().unwrap(), net.evaluate_board(pos.board()));
        }
        assert!(seen.len() >= 3, "buckets reached: {seen:?}");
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
                    let mut fresh = vec![0i16; 2 * net.hidden()];
                    net.refresh(pos.board(), &mut fresh);
                    assert_eq!(pos.nnue().unwrap().top(), &fresh[..], "{}", pos.board());
                    assert_eq!(pos.nnue_eval().unwrap(), net.evaluate_board(pos.board()));
                }
                while pos.moves_made() > 0 {
                    pos.undo();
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
        assert_eq!(pos.nnue().unwrap().top(), &before[..]);
        pos.undo_null();
        assert_eq!(pos.nnue().unwrap().top(), &before[..]);
    }
}
