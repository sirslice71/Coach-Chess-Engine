//! Optional move-ordering histories. Owned per Search; no shared mutable state.
use super::pos::JsMove;

pub const LIMIT: i32 = 3000;
const PIECES: usize = 12;
const SQUARES: usize = 64;
const MOVE_KEYS: usize = PIECES * SQUARES;

fn piece_index(piece: i8) -> usize {
    debug_assert!((1..=6).contains(&piece.abs()));
    (piece.unsigned_abs() as usize - 1) + if piece < 0 { 6 } else { 0 }
}
pub fn gravity(value: &mut i32, bonus: i32) {
    let bonus = bonus.clamp(-LIMIT, LIMIT);
    *value += bonus - *value * bonus.abs() / LIMIT;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Context {
    piece: i8,
    to: u8,
}
impl From<&JsMove> for Context {
    fn from(mv: &JsMove) -> Self {
        Self {
            piece: mv.piece,
            to: mv.to,
        }
    }
}
impl Context {
    fn after(mv: &JsMove) -> Self {
        Self {
            piece: if mv.promoted != 0 {
                mv.promoted
            } else {
                mv.piece
            },
            to: mv.to,
        }
    }
    fn index(self) -> usize {
        piece_index(self.piece) * SQUARES + usize::from(self.to)
    }
}
#[derive(Default)]
pub struct MoveHistories {
    captures: Option<Box<[i32]>>,
    continuation: Option<[Box<[i32]>; 2]>,
    game: [Option<Context>; 2], // oldest, newest real game move
    path: Vec<Option<Context>>,
}
impl MoveHistories {
    pub fn captures_on(&self) -> bool {
        self.captures.is_some()
    }
    pub fn continuation_on(&self) -> bool {
        self.continuation.is_some()
    }
    pub fn enabled(&self) -> bool {
        self.captures_on() || self.continuation_on()
    }
    pub fn set_captures(&mut self, on: bool) -> bool {
        if on == self.captures_on() {
            return false;
        }
        self.captures = on.then(|| vec![0; MOVE_KEYS * 6].into_boxed_slice());
        true
    }
    pub fn set_continuation(&mut self, on: bool) -> bool {
        if on == self.continuation_on() {
            return false;
        }
        self.continuation =
            on.then(|| std::array::from_fn(|_| vec![0; MOVE_KEYS * MOVE_KEYS].into_boxed_slice()));
        true
    }
    pub fn clear(&mut self) {
        if let Some(t) = &mut self.captures {
            t.fill(0);
        }
        if let Some(ts) = &mut self.continuation {
            for t in ts {
                t.fill(0);
            }
        }
        self.path.clear();
    }
    pub fn reset_game(&mut self) {
        self.clear();
        self.game = [None, None];
    }
    pub fn note_game_move(&mut self, mv: &JsMove) {
        self.game = [self.game[1], Some(Context::after(mv))];
    }
    pub fn begin_search(&mut self) {
        self.clear();
        if self.continuation_on() {
            self.path.extend_from_slice(&self.game);
        }
    }
    /// Overwrite by absolute ply; sibling and singular searches cannot leave
    /// a context in their parent's slots. None is a null-move barrier.
    pub fn played(&mut self, ply: usize, mv: Option<&JsMove>) {
        if !self.continuation_on() {
            return;
        }
        let index = ply + 2;
        if self.path.len() <= index {
            self.path.resize(index + 1, None);
        }
        self.path[index] = mv.map(Context::after);
    }
    fn previous(&self, ply: usize) -> [Option<Context>; 2] {
        let one = self.path.get(ply + 1).copied().flatten();
        let two = if one.is_some() {
            self.path.get(ply).copied().flatten()
        } else {
            None
        };
        [one, two]
    }
    fn capture_index(mv: &JsMove) -> usize {
        debug_assert!(mv.is_capture());
        Context::from(mv).index() * 6 + mv.captured.unsigned_abs() as usize - 1
    }
    pub fn capture_score(&self, mv: &JsMove) -> i32 {
        self.captures
            .as_ref()
            .map_or(0, |t| t[Self::capture_index(mv)])
    }
    pub fn update_capture(&mut self, mv: &JsMove, bonus: i32) {
        if let Some(t) = &mut self.captures {
            gravity(&mut t[Self::capture_index(mv)], bonus);
        }
    }
    pub fn quiet_score(&self, mv: &JsMove, ply: usize) -> i32 {
        let Some(tables) = &self.continuation else {
            return 0;
        };
        let current = Context::from(mv).index();
        self.previous(ply)
            .into_iter()
            .zip(tables)
            .filter_map(|(prev, t)| prev.map(|p| t[p.index() * MOVE_KEYS + current]))
            .sum()
    }
    pub fn update_quiet(&mut self, mv: &JsMove, ply: usize, bonus: i32) {
        let previous = self.previous(ply);
        let current = Context::from(mv).index();
        if let Some(tables) = &mut self.continuation {
            for (prev, t) in previous.into_iter().zip(tables) {
                if let Some(p) = prev {
                    gravity(&mut t[p.index() * MOVE_KEYS + current], bonus);
                }
            }
        }
    }
}
/// Derived from the existing gravity scale, not a tuned search constant.
/// Positive evidence reduces LMR, negative evidence increases it; at most 1.
pub fn lmr_adjustment(score: i32) -> i32 {
    (score / (LIMIT / 2)).clamp(-1, 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coach2_search::Pos;
    fn legal(fen: &str, text: &str) -> JsMove {
        Pos::from_fen(fen).unwrap().find_uci(text).unwrap()
    }
    #[test]
    fn gravity_matches_quiet_formula_and_stays_bounded() {
        for start in [-3000, -257, 0, 15, 3000] {
            for bonus in [-400, -9, 0, 1, 400] {
                let mut x = start;
                gravity(&mut x, bonus);
                assert_eq!(x, start + bonus - start * bonus.abs() / 3000);
            }
        }
        let mut x = 0;
        for _ in 0..10000 {
            gravity(&mut x, 400);
            assert!(x <= LIMIT);
        }
        for _ in 0..10000 {
            gravity(&mut x, -400);
            assert!(x >= -LIMIT);
        }
    }
    #[test]
    fn captured_type_colour_ep_and_promotion_keys_are_independent() {
        let mut h = MoveHistories::default();
        assert!(!h.enabled());
        h.set_captures(true);
        let a = legal("4k3/8/3p4/4P3/8/8/8/4K3 w - - 0 1", "e5d6");
        h.update_capture(&a, 100);
        assert_eq!(h.capture_score(&a), 100);
        let mut b = a;
        b.piece = -a.piece;
        assert_eq!(h.capture_score(&b), 0);
        b = a;
        b.captured = 2;
        assert_eq!(h.capture_score(&b), 0);
        let ep = legal("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1", "e5d6");
        assert_eq!(h.capture_score(&ep), 100);
        let promo = legal("1r2k3/P7/8/8/8/8/8/4K3 w - - 0 1", "a7b8q");
        h.update_capture(&promo, -400);
        assert_eq!(h.capture_score(&promo), -400);
        h.clear();
        assert_eq!(h.capture_score(&a), 0);
    }
    #[test]
    fn continuation_one_two_null_sibling_and_game_context() {
        let mut p =
            Pos::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1").unwrap();
        let a = p.find_uci("e2e4").unwrap();
        p.make(&a);
        let b = p.find_uci("e7e5").unwrap();
        p.make(&b);
        let c = p.find_uci("g1f3").unwrap();
        let mut h = MoveHistories::default();
        h.set_continuation(true);
        h.note_game_move(&a);
        h.note_game_move(&b);
        h.begin_search();
        h.update_quiet(&c, 0, 400);
        assert_eq!(h.quiet_score(&c, 0), 800);
        assert!(h.continuation.as_ref().unwrap().iter().all(|t| t
            .iter()
            .filter(|&&v| v != 0)
            .count()
            == 1));
        h.played(0, None);
        assert_eq!(h.previous(1), [None, None]);
        h.played(0, Some(&c));
        assert_eq!(h.previous(1), [Some((&c).into()), Some((&b).into())]);
        h.played(0, Some(&a));
        assert_eq!(h.previous(1)[0], Some((&a).into()));
        h.reset_game();
        h.begin_search();
        assert_eq!(h.quiet_score(&c, 0), 0);
    }
    #[test]
    fn lmr_is_bounded_and_correct_direction() {
        for (v, a) in [
            (-6000, -1),
            (-1500, -1),
            (-1499, 0),
            (0, 0),
            (1500, 1),
            (6000, 1),
        ] {
            assert_eq!(lmr_adjustment(v), a);
        }
    }
    #[test]
    fn previous_promotion_is_the_piece_now_on_the_destination() {
        let promo = legal("4k3/P7/8/8/8/8/8/4K3 w - - 0 1", "a7a8q");
        let mut h = MoveHistories::default();
        h.set_continuation(true);
        h.begin_search();
        h.played(0, Some(&promo));
        assert_eq!(h.previous(1)[0].unwrap().piece, 5);
        assert_eq!(Context::from(&promo).piece, 1); // current capture key remains pawn
    }
}
