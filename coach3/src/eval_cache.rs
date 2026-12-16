use cozy_chess::{Board, Color, Piece};

const ENTRIES: usize = 8192;
const MAX_BYTES: usize = 1024 * 1024;

// Extend this identity if evaluate starts consuming additional position state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Identity {
    pieces: [u64; 6],
    white: u64,
    turn: Color,
}

impl Identity {
    fn new(board: &Board) -> Self {
        Self {
            pieces: Piece::ALL.map(|piece| board.pieces(piece).0),
            white: board.colors(Color::White).0,
            turn: board.side_to_move(),
        }
    }
}

#[derive(Clone, Default)]
struct Entry {
    key: u64,
    identity: Option<Identity>,
    score: i32,
}

pub(crate) struct EvalCache {
    entries: Vec<Entry>,
}

impl EvalCache {
    pub(crate) fn new() -> Self {
        let result = Self {
            entries: vec![Entry::default(); ENTRIES],
        };
        assert!(result.entries.len().is_power_of_two());
        assert!(result.allocated_bytes() <= MAX_BYTES);
        result
    }

    pub(crate) fn allocated_bytes(&self) -> usize {
        self.entries.capacity() * std::mem::size_of::<Entry>()
    }

    pub(crate) fn clear(&mut self) {
        self.entries.fill(Entry::default());
    }

    pub(crate) fn get(&self, board: &Board) -> Option<i32> {
        self.lookup(board, board.hash())
    }

    fn lookup(&self, board: &Board, key: u64) -> Option<i32> {
        let entry = &self.entries[key as usize & (ENTRIES - 1)];
        // Exact HCE inputs disambiguate even a full hash collision.
        if entry.key == key && entry.identity == Some(Identity::new(board)) {
            Some(entry.score)
        } else {
            None
        }
    }

    pub(crate) fn insert(&mut self, board: &Board, score: i32) {
        self.store(board, board.hash(), score);
    }

    fn store(&mut self, board: &Board, key: u64, score: i32) {
        self.entries[key as usize & (ENTRIES - 1)] = Entry {
            key,
            identity: Some(Identity::new(board)),
            score,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::position::{evaluate, parse_move, MoveList};

    #[test]
    fn empty_zero_tags_index_and_full_key_collisions_are_safe_and_clear_is_complete() {
        let mut cache = EvalCache::new();
        let a = Board::default();
        let mut b = a.clone();
        b.play_unchecked(parse_move(&b, "e2e4").unwrap());
        assert!(cache.get(&a).is_none());
        assert!(cache.lookup(&a, 0).is_none());
        cache.store(&a, 0, evaluate(&a));
        assert_eq!(cache.lookup(&a, 0), Some(evaluate(&a)));
        assert!(cache.lookup(&b, 0).is_none());
        cache.store(&b, 0, evaluate(&b));
        assert!(cache.lookup(&a, 0).is_none());
        assert_eq!(cache.lookup(&b, 0), Some(evaluate(&b)));
        cache.store(&a, ENTRIES as u64, evaluate(&a));
        assert!(cache.lookup(&b, 0).is_none());
        assert_eq!(cache.lookup(&a, ENTRIES as u64), Some(evaluate(&a)));
        cache.clear();
        assert!(cache.lookup(&a, ENTRIES as u64).is_none());
        assert!(cache.entries.iter().all(|entry| entry.identity.is_none()));
        assert_eq!(cache.entries.len(), ENTRIES);
        assert!(cache.allocated_bytes() <= MAX_BYTES);
    }

    #[test]
    fn cached_values_equal_direct_hce_on_thousands_of_legal_boards() {
        let mut cache = EvalCache::new();
        let mut tested = 0;
        for mut state in [1u64, 7, 42, 123, 456, 789, 20261215, 20261216] {
            let mut board = Board::default();
            for _ in 0..320 {
                let expected = evaluate(&board);
                if let Some(actual) = cache.get(&board) {
                    assert_eq!(actual, expected, "{board}");
                }
                cache.insert(&board, expected);
                assert_eq!(cache.get(&board), Some(expected), "{board}");
                tested += 1;
                let moves = MoveList::new(&board);
                if moves.is_empty() || board.halfmove_clock() >= 100 {
                    board = Board::default();
                    continue;
                }
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                board.play_unchecked(moves.as_slice()[(state % moves.len() as u64) as usize]);
            }
        }
        assert_eq!(tested, 2560);
    }

    #[test]
    fn identity_covers_turn_and_piece_colors_but_not_unused_clock_rights_or_ep() {
        let mut cache = EvalCache::new();
        let mut fixtures: Vec<_> = crate::fixtures::suite()
            .map(|fixture| fixture.position().unwrap().board().clone())
            .collect();
        for fen in [
            "4k3/8/8/8/8/8/2N5/4K3 w - - 0 1",
            "4k3/8/8/8/8/8/2N5/4K3 b - - 0 1",
            "4k3/8/8/8/8/8/2n5/4K3 w - - 0 1",
            "1r5k/P7/8/8/8/8/8/4K3 w - - 0 1",
            "4k3/8/8/8/8/8/p7/1R5K b - - 0 1",
        ] {
            fixtures.push(fen.parse().unwrap());
        }
        // A forced same hash must only reuse exactly equal evaluator inputs.
        for a in &fixtures {
            cache.store(a, 7, evaluate(a));
            for b in &fixtures {
                let actual = cache.lookup(b, 7);
                if Identity::new(a) == Identity::new(b) {
                    assert_eq!(evaluate(a), evaluate(b));
                    assert_eq!(actual, Some(evaluate(b)));
                } else {
                    assert!(actual.is_none());
                }
            }
        }
        for (a, b) in [
            (
                "r3k3/8/8/8/8/8/8/R3K3 w Qq - 0 1",
                "r3k3/8/8/8/8/8/8/R3K3 w - - 99 80",
            ),
            (
                "4k3/8/8/8/3pP3/8/8/4K3 b - e3 0 1",
                "4k3/8/8/8/3pP3/8/8/4K3 b - - 99 80",
            ),
        ] {
            let a: Board = a.parse().unwrap();
            let b: Board = b.parse().unwrap();
            assert_eq!(Identity::new(&a), Identity::new(&b));
            assert_eq!(evaluate(&a), evaluate(&b));
            cache.store(&a, 0, evaluate(&a));
            assert_eq!(cache.lookup(&b, 0), Some(evaluate(&b)));
        }
    }
}
