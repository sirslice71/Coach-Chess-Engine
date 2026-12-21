//! Literal port of released Coach2 `moveordering.js`.
use super::pos::{JsMove, Pos, KING, PAWN};
use super::see::{evaluate_capture, gives_check, gives_check_in, CheckContext};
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
    checks: Option<&CheckContext>,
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
    let check = match checks {
        Some(ctx) => gives_check_in(ctx, pos, mv),
        None => gives_check(pos, mv),
    };
    if check {
        score += SCORE_CHECK;
    }
    mv.score = score;
    score
}

/// Lists at least this long share one `CheckContext`; shorter ones test
/// each move on its own (same answers either way).
const CHECK_CONTEXT_MIN_MOVES: usize = 4;

/// `MoveOrdering.order` (full sort; also `scoreAndSort`).
pub fn order(
    pos: &Pos,
    moves: &mut [JsMove],
    killers: [i32; 2],
    tt_key: Option<i32>,
    history: Option<&History>,
    evasion: bool,
) {
    // Gathering the check geometry pays off only over several moves.
    let context = (moves.len() >= CHECK_CONTEXT_MIN_MOVES).then(|| CheckContext::new(pos));
    for mv in moves.iter_mut() {
        score_move(pos, context.as_ref(), mv, killers, tt_key, history, evasion);
    }
    moves.sort_by(by_score);
}

/// Preserve the original capture score (including SEE/MVV-LVA) as the primary
/// key. Capture history breaks only primary-score ties; TT always stays first.
#[allow(clippy::too_many_arguments)]
pub fn order_with_histories(
    pos: &Pos,
    moves: &mut [JsMove],
    killers: [i32; 2],
    tt_key: Option<i32>,
    history: Option<&History>,
    evasion: bool,
    extra: &super::histories::MoveHistories,
    ply: usize,
) {
    let context = (moves.len() >= CHECK_CONTEXT_MIN_MOVES).then(|| CheckContext::new(pos));
    for mv in moves.iter_mut() {
        score_move(pos, context.as_ref(), mv, killers, tt_key, history, evasion);
        if tt_key != Some(mv.key())
            && !mv.is_capture()
            && !mv.is_promotion()
            && extra.continuation_on()
        {
            mv.score += extra.quiet_score(mv, ply);
        }
    }
    resort_with_histories(moves, extra);
}

pub fn resort_with_histories(moves: &mut [JsMove], extra: &super::histories::MoveHistories) {
    let capture_key = |mv: &JsMove| {
        if mv.is_capture() && mv.score != SCORE_TT {
            extra.capture_score(mv)
        } else {
            0
        }
    };
    // A per-move secondary key is a total order even if a capture and a quiet
    // happen to have the same primary score. Pair-dependent ties are not.
    moves.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| capture_key(b).cmp(&capture_key(a)))
            .then_with(|| compare_identity(a, b))
    });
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
        // Classify each move once; a position has at most 218 legal moves.
        let mut buckets = [0u8; 256];
        let mut counts = [0usize; 4];
        for (slot, mv) in buckets.iter_mut().zip(&moves) {
            let b = bucket_of(mv);
            *slot = b as u8;
            counts[b] += 1;
        }
        debug_assert!(moves.len() <= buckets.len());
        let mut next = [0, counts[0], counts[0] + counts[1], 0];
        next[3] = next[2] + counts[2];
        let ends = [next[1], next[2], next[3], moves.len()];
        let placed = if buckets[..moves.len()].windows(2).all(|w| w[0] <= w[1]) {
            // Already grouped in bucket order (common when there are no
            // captures, promotions or killers): keep the list as it is.
            let mut moves = moves;
            if counts[0] > 0 {
                moves[0].score = SCORE_TT;
            }
            moves
        } else {
            let mut placed = pooled_moves();
            placed.extend_from_slice(&moves);
            for (&b, mv) in buckets.iter().zip(&moves) {
                let b = usize::from(b);
                let mut mv = *mv;
                if b == 0 {
                    mv.score = SCORE_TT;
                }
                placed[next[b]] = mv;
                next[b] += 1;
            }
            recycle_moves(moves);
            placed
        };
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
        self.next_impl(pos, killers, history, None)
    }

    pub fn next_with_histories(
        &mut self,
        pos: &Pos,
        killers: [i32; 2],
        history: &History,
        extra: &super::histories::MoveHistories,
        ply: usize,
    ) -> Option<JsMove> {
        self.next_impl(pos, killers, history, Some((extra, ply)))
    }

    fn next_impl(
        &mut self,
        pos: &Pos,
        killers: [i32; 2],
        history: &History,
        extra: Option<(&super::histories::MoveHistories, usize)>,
    ) -> Option<JsMove> {
        while self.bucket < 4 {
            let b = self.bucket;
            let end = self.ends[b];
            if !self.scored[b] {
                let start = if b == 0 { 0 } else { self.ends[b - 1] };
                let hist = self.use_history.then_some(history);
                if let Some((extra, ply)) = extra {
                    order_with_histories(
                        pos,
                        &mut self.moves[start..end],
                        killers,
                        None,
                        hist,
                        self.evasion,
                        extra,
                        ply,
                    );
                } else {
                    order(
                        pos,
                        &mut self.moves[start..end],
                        killers,
                        None,
                        hist,
                        self.evasion,
                    );
                }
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

#[cfg(test)]
mod optional_history_order_tests {
    use super::*;
    use crate::coach2_search::histories::MoveHistories;
    #[test]
    fn capture_ties_use_history_after_primary_score_and_tt_wins() {
        let pos = Pos::from_fen("4k3/8/8/2p1p3/3P4/8/8/4K3 w - - 0 1").unwrap();
        let mut moves = pos.legal_captures();
        let preferred = *moves.iter().max_by_key(|m| m.key()).unwrap();
        let mut extra = MoveHistories::default();
        extra.set_captures(true);
        extra.update_capture(&preferred, 400);
        order_with_histories(&pos, &mut moves, [-1, -1], None, None, false, &extra, 0);
        assert_eq!(moves[0].key(), preferred.key());
        // Stronger primary SEE/MVV score must dominate all capture history.
        moves[1].score = moves[0].score + 1;
        let higher = moves[1].key();
        resort_with_histories(&mut moves, &extra);
        assert_eq!(moves[0].key(), higher);
        order_with_histories(
            &pos,
            &mut moves,
            [-1, -1],
            Some(preferred.key()),
            None,
            false,
            &extra,
            0,
        );
        assert_eq!(moves[0].score, SCORE_TT);
        assert_eq!(moves[0].key(), preferred.key());
    }
    #[test]
    fn continuation_is_added_to_quiet_scores() {
        let mut pos = Pos::startpos();
        let a = pos.find_uci("e2e4").unwrap();
        pos.make(&a);
        let b = pos.find_uci("e7e5").unwrap();
        pos.make(&b);
        let preferred = pos.find_uci("g1f3").unwrap();
        let mut moves: Vec<_> = pos
            .legal_moves()
            .into_iter()
            .filter(|m| m.piece.abs() == 2)
            .collect();
        let mut extra = MoveHistories::default();
        extra.set_continuation(true);
        extra.note_game_move(&a);
        extra.note_game_move(&b);
        extra.begin_search();
        for _ in 0..3 {
            extra.update_quiet(&preferred, 0, 400);
        }
        order_with_histories(&pos, &mut moves, [-1, -1], None, None, false, &extra, 0);
        assert_eq!(moves[0].key(), preferred.key());
        assert_eq!(moves[0].score, extra.quiet_score(&preferred, 0));
    }
    #[test]
    fn mixed_primary_ties_remain_a_total_order() {
        let pos = Pos::from_fen("4k3/8/8/2p1p3/3P4/8/8/4K3 w - - 0 1").unwrap();
        let captures = pos.legal_captures();
        let mut a = captures[0];
        let mut b = captures[1];
        let mut quiet = pos.find_uci("e1f1").unwrap();
        let mut extra = MoveHistories::default();
        extra.set_captures(true);
        extra.update_capture(&a, 400);
        extra.update_capture(&b, -400);
        a.score = 100;
        b.score = 100;
        quiet.score = 100;
        for mut moves in [vec![a, b, quiet], vec![quiet, b, a], vec![b, a, quiet]] {
            resort_with_histories(&mut moves, &extra);
            assert_eq!(
                moves.iter().map(JsMove::key).collect::<Vec<_>>(),
                vec![a.key(), quiet.key(), b.key()]
            );
        }
    }
}
