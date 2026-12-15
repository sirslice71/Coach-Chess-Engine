use crate::position::MAX_MOVES;
use cozy_chess::Move;

pub(crate) type MoveKey = (i32, i32, u8, u8, u8);

pub(crate) struct LazyMovePicker {
    scored: [(MoveKey, Move); MAX_MOVES],
    remaining: usize,
    #[cfg(feature = "lazy-deferred-repair")]
    repair_pending: bool,
    #[cfg(feature = "profile")]
    comparisons: u64,
}

impl LazyMovePicker {
    pub(crate) fn new(moves: &[Move], mut key: impl FnMut(Move) -> MoveKey) -> Option<Self> {
        let first = *moves.first()?;
        assert!(moves.len() <= MAX_MOVES, "cached move buffer exhausted");
        let mut picker = Self {
            scored: [((0, 0, 0, 0, 0), first); MAX_MOVES],
            remaining: moves.len(),
            #[cfg(feature = "lazy-deferred-repair")]
            repair_pending: false,
            #[cfg(feature = "profile")]
            comparisons: 0,
        };
        // Snapshot all priorities before any descendant can update quiet history.
        for (row, &mv) in picker.scored.iter_mut().zip(moves) {
            *row = (
                if moves.len() >= 2 {
                    key(mv)
                } else {
                    (0, 0, 0, 0, 0)
                },
                mv,
            );
        }
        for parent in (0..picker.remaining / 2).rev() {
            picker.sift_down(parent);
        }
        Some(picker)
    }

    fn before(&mut self, left: usize, right: usize) -> bool {
        #[cfg(feature = "profile")]
        {
            self.comparisons += 1;
        }
        self.scored[left].0 < self.scored[right].0
    }

    fn sift_down(&mut self, mut parent: usize) {
        loop {
            let left = parent * 2 + 1;
            if left >= self.remaining {
                break;
            }
            let right = left + 1;
            let child = if right < self.remaining && self.before(right, left) {
                right
            } else {
                left
            };
            if !self.before(child, parent) {
                break;
            }
            self.scored.swap(parent, child);
            parent = child;
        }
    }

    pub(crate) fn next(&mut self) -> Option<Move> {
        if self.remaining == 0 {
            return None;
        }
        #[cfg(feature = "lazy-deferred-repair")]
        if self.repair_pending {
            self.sift_down(0);
            self.repair_pending = false;
        }
        let mv = self.scored[0].1;
        self.remaining -= 1;
        if self.remaining > 0 {
            self.scored[0] = self.scored[self.remaining];
            #[cfg(feature = "lazy-deferred-repair")]
            {
                // Repair only if the caller actually requests another move.
                self.repair_pending = self.remaining > 1;
            }
            #[cfg(not(feature = "lazy-deferred-repair"))]
            self.sift_down(0);
        }
        Some(mv)
    }

    pub(crate) fn take_comparisons(&mut self) -> u64 {
        #[cfg(feature = "profile")]
        {
            std::mem::take(&mut self.comparisons)
        }
        #[cfg(not(feature = "profile"))]
        {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cozy_chess::Square;

    #[test]
    fn every_prefix_matches_a_total_sort_including_full_capacity() {
        for len in [0, 1, 2, 3, 7, 20, 64, 128, MAX_MOVES] {
            let moves: Vec<Move> = (0..len)
                .rev()
                .map(|index| Move {
                    from: Square::ALL[index / 64],
                    to: Square::ALL[index % 64],
                    promotion: None,
                })
                .collect();
            let key = |mv: Move| (0, 0, mv.from as u8, mv.to as u8, 0);
            let mut expected = moves.clone();
            expected.sort_unstable_by_key(|&mv| key(mv));
            let mut calls = 0;
            let picker = LazyMovePicker::new(&moves, |mv| {
                calls += 1;
                key(mv)
            });
            assert_eq!(calls, if len >= 2 { len } else { 0 });
            let Some(mut picker) = picker else {
                assert_eq!(len, 0);
                continue;
            };
            for (index, &mv) in expected.iter().enumerate() {
                assert_eq!(picker.next(), Some(mv), "length {len}, prefix {index}");
            }
            assert_eq!(picker.next(), None);
            assert_eq!(picker.next(), None);
        }
    }

    #[test]
    fn selecting_a_prefix_leaves_the_tail_unselected() {
        let moves: Vec<Move> = ["h2h3", "g1f3", "b1c3", "a2a3"]
            .iter()
            .map(|text| text.parse().unwrap())
            .collect();
        let mut picker =
            LazyMovePicker::new(&moves, |mv| (0, 0, mv.from as u8, mv.to as u8, 0)).unwrap();
        assert_eq!(picker.next(), Some("b1c3".parse().unwrap()));
        assert_eq!(picker.remaining, moves.len() - 1);
    }

    #[test]
    fn interrupted_consumption_resumes_the_same_frozen_order() {
        let moves: Vec<Move> = (0..64)
            .rev()
            .map(|index| Move {
                from: Square::ALL[index],
                to: Square::A1,
                promotion: None,
            })
            .collect();
        let key = |mv: Move| (0, 0, mv.from as u8, mv.to as u8, 0);
        let mut expected = moves.clone();
        expected.sort_unstable_by_key(|&mv| key(mv));
        for prefix in 1..moves.len() {
            let mut picker = LazyMovePicker::new(&moves, key).unwrap();
            for &mv in &expected[..prefix] {
                assert_eq!(picker.next(), Some(mv));
            }
            let _ = picker.take_comparisons();
            assert_eq!(picker.remaining, moves.len() - prefix);
            for &mv in &expected[prefix..] {
                assert_eq!(picker.next(), Some(mv));
            }
            assert_eq!(picker.next(), None);
        }
    }

    #[cfg(feature = "lazy-deferred-repair")]
    #[test]
    fn first_pick_defers_repair_until_the_second_request() {
        let moves: Vec<Move> = ["h2h3", "g1f3", "b1c3", "a2a3"]
            .iter()
            .map(|text| text.parse().unwrap())
            .collect();
        let mut picker =
            LazyMovePicker::new(&moves, |mv| (0, 0, mv.from as u8, mv.to as u8, 0)).unwrap();
        let _ = picker.take_comparisons();
        assert_eq!(picker.next(), Some("b1c3".parse().unwrap()));
        assert!(picker.repair_pending);
        assert_eq!(picker.take_comparisons(), 0);
        assert_eq!(picker.next(), Some("g1f3".parse().unwrap()));
        if cfg!(feature = "profile") {
            assert!(picker.take_comparisons() > 0);
        }
        assert_eq!(picker.next(), Some("a2a3".parse().unwrap()));
        assert!(!picker.repair_pending, "a singleton needs no repair");
        assert_eq!(picker.next(), Some("h2h3".parse().unwrap()));
        assert_eq!(picker.next(), None);
        assert!(!picker.repair_pending);
    }
}
