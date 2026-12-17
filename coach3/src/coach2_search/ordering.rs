//! Literal port of released Coach2 `moveordering.js`.
use super::pos::{JsMove, Pos, KING, PAWN};
use super::see::{evaluate_capture, gives_check};
use std::cell::RefCell;
use std::cmp::Ordering;

pub type History = [[i32; 64]; 64];

const SCORE_CAPTURE: i32 = 5000;
const SCORE_CAPTURE_WINNING: i32 = 30_000;
const SCORE_CAPTURE_EQUAL: i32 = 20_000;
const SCORE_CAPTURE_LOSING: i32 = 10_000;
const SCORE_KING_EVASION: i32 = 8500;
const SCORE_CENTER: i32 = 1000;
const SCORE_EXTENDED_CENTER: i32 = 500;
const SCORE_CHECK: i32 = 3000;
pub const SCORE_TT: i32 = 1_000_000;

fn mvv(piece: i8) -> i32 {
    match piece.abs() {
        1 => 100,
        2 => 300,
        3 => 310,
        4 => 500,
        5 => 900,
        6 => 20_000,
        _ => 0,
    }
}

fn promotion_order(piece: i8) -> i32 {
    match piece.abs() {
        5 => 0,
        4 => 1,
        3 => 2,
        2 => 3,
        _ => 0,
    }
}

pub fn compare_identity(a: &JsMove, b: &JsMove) -> Ordering {
    a.square_key()
        .cmp(&b.square_key())
        .then(promotion_order(a.promoted).cmp(&promotion_order(b.promoted)))
}

fn by_score(a: &JsMove, b: &JsMove) -> Ordering {
    b.score.cmp(&a.score).then_with(|| compare_identity(a, b))
}

fn quiet_pawn_center_bonus(to: u8) -> i32 {
    let rank = to >> 3;
    let file = to & 7;
    if !(2..=5).contains(&file) || !(2..=5).contains(&rank) {
        return 0;
    }
    if (3..=4).contains(&file) && (3..=4).contains(&rank) {
        SCORE_CENTER
    } else {
        SCORE_EXTENDED_CENTER
    }
}

pub fn score_move(
    pos: &Pos,
    mv: &mut JsMove,
    killers: [i32; 2],
    tt_key: Option<i32>,
    history: Option<&History>,
    evasion: bool,
) -> i32 {
    if tt_key == Some(mv.key()) {
        mv.score = SCORE_TT;
        return mv.score;
    }
    let mut score = 0;
    if mv.is_capture() {
        let see = evaluate_capture(pos, mv);
        mv.see = Some(see);
        score += SCORE_CAPTURE;
        score += match see.cmp(&0) {
            Ordering::Greater => SCORE_CAPTURE_WINNING,
            Ordering::Equal => SCORE_CAPTURE_EQUAL,
            Ordering::Less => SCORE_CAPTURE_LOSING,
        };
        score += see.clamp(-999, 999);
        score += mvv(mv.captured);
        score -= mvv(mv.piece) / 10;
    }
    if mv.is_promotion() {
        score += 50_000;
    }
    if !mv.is_capture() {
        if evasion && mv.piece.abs() == KING {
            score += SCORE_KING_EVASION;
        }
        if mv.key() == killers[0] {
            score += 9000;
        } else if mv.key() == killers[1] {
            score += 8000;
        }
        if let Some(h) = history {
            score += h[mv.from as usize][mv.to as usize];
        }
        if !mv.is_promotion() && mv.piece.abs() == PAWN {
            score += quiet_pawn_center_bonus(mv.to);
        }
    }
    if gives_check(pos, mv) {
        score += SCORE_CHECK;
    }
    mv.score = score;
    score
}

/// `MoveOrdering.order` (full sort; also `scoreAndSort`).
pub fn order(
    pos: &Pos,
    moves: &mut [JsMove],
    killers: [i32; 2],
    tt_key: Option<i32>,
    history: Option<&History>,
    evasion: bool,
) {
    for mv in moves.iter_mut() {
        score_move(pos, mv, killers, tt_key, history, evasion);
    }
    moves.sort_by(by_score);
}

pub fn resort(moves: &mut [JsMove]) {
    moves.sort_by(by_score);
}

thread_local! {
    /// Move lists returned by finished pickers and move generators, so
    /// each node reuses an earlier allocation instead of asking malloc.
    static MOVE_POOL: RefCell<Vec<Vec<JsMove>>> = const { RefCell::new(Vec::new()) };
}

const MOVE_POOL_LIMIT: usize = 256;
const MOVE_LIST_CAPACITY: usize = 64;

/// An empty move list, reusing a pooled allocation when there is one.
pub fn pooled_moves() -> Vec<JsMove> {
    MOVE_POOL
        .with_borrow_mut(Vec::pop)
        .unwrap_or_else(|| Vec::with_capacity(MOVE_LIST_CAPACITY))
}

/// Hand a move list's allocation back for [`pooled_moves`].
pub fn recycle_moves(mut moves: Vec<JsMove>) {
    if moves.capacity() == 0 {
        return;
    }
    moves.clear();
    MOVE_POOL.with_borrow_mut(|pool| {
        if pool.len() < MOVE_POOL_LIMIT {
            pool.push(moves);
        }
    });
}

/// `MoveOrdering.stagedPicker`: buckets are scored lazily when reached,
/// with the killers and history current at that moment.
pub struct StagedPicker {
    /// The four buckets (TT, forcing, priority, quiet) stored back to back,
    /// each in generation order; bucket `b` ends at `ends[b]`.
    moves: Vec<JsMove>,
    ends: [usize; 4],
    scored: [bool; 4],
    bucket: usize,
    index: usize,
    evasion: bool,
    use_history: bool,
}

impl StagedPicker {
    pub fn new(
        moves: Vec<JsMove>,
        killers: [i32; 2],
        tt_key: Option<i32>,
        use_history: bool,
        evasion: bool,
    ) -> Self {
        let bucket_of = |mv: &JsMove| {
            if tt_key == Some(mv.key()) {
                0
            } else if mv.is_capture() || mv.is_promotion() {
                1
            } else if mv.key() == killers[0]
                || mv.key() == killers[1]
                || (evasion && mv.piece.abs() == KING)
            {
                2
            } else {
                3
            }
        };
        let mut counts = [0usize; 4];
        for mv in &moves {
            counts[bucket_of(mv)] += 1;
        }
        let mut next = [0, counts[0], counts[0] + counts[1], 0];
        next[3] = next[2] + counts[2];
        let ends = [next[1], next[2], next[3], moves.len()];
        let mut placed = pooled_moves();
        placed.extend_from_slice(&moves);
        for mv in &moves {
            let b = bucket_of(mv);
            let mut mv = *mv;
            if b == 0 {
                mv.score = SCORE_TT;
            }
            placed[next[b]] = mv;
            next[b] += 1;
        }
        recycle_moves(moves);
        Self {
            moves: placed,
            ends,
            scored: [true, false, false, false],
            bucket: 0,
            index: 0,
            evasion,
            use_history,
        }
    }

    pub fn next(&mut self, pos: &Pos, killers: [i32; 2], history: &History) -> Option<JsMove> {
        while self.bucket < 4 {
            let b = self.bucket;
            let end = self.ends[b];
            if !self.scored[b] {
                let start = if b == 0 { 0 } else { self.ends[b - 1] };
                let hist = self.use_history.then_some(history);
                order(
                    pos,
                    &mut self.moves[start..end],
                    killers,
                    None,
                    hist,
                    self.evasion,
                );
                self.scored[b] = true;
            }
            if self.index < end {
                let mv = self.moves[self.index];
                self.index += 1;
                return Some(mv);
            }
            self.bucket += 1;
        }
        None
    }
}

impl Drop for StagedPicker {
    fn drop(&mut self) {
        recycle_moves(std::mem::take(&mut self.moves));
    }
}
