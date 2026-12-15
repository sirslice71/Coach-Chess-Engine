//! Seeded legal walks for equivalence coverage, never opening/strength evidence.

use crate::{
    bench::CORPUS,
    fixtures::{self, Fixture},
    position::{insufficient_material, move_text, MoveList, Position},
};
use std::collections::HashSet;

pub(super) struct WalkFixture {
    id: String,
    root: &'static str,
    moves: String,
}

impl WalkFixture {
    pub(super) fn fixture(&self) -> Fixture<'_> {
        Fixture {
            id: &self.id,
            fen: Some(self.root),
            moves: &self.moves,
        }
    }
}

fn board_key(position: &Position) -> String {
    position
        .board()
        .to_string()
        .split_whitespace()
        .take(4)
        .collect::<Vec<_>>()
        .join(" ")
}

fn finished(position: &Position) -> bool {
    position.is_threefold()
        || position.board().halfmove_clock() >= 100
        || insufficient_material(position.board())
        || MoveList::new(position.board()).is_empty()
}

fn next(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

pub(super) fn corpus(seed: u64) -> Result<Vec<WalkFixture>, String> {
    let mut seen = HashSet::new();
    for fixture in fixtures::suite() {
        seen.insert(board_key(&fixture.position()?));
    }
    // Existing perft roots, not candidate-selected game positions.
    let roots = [CORPUS[0], CORPUS[5], CORPUS[2], CORPUS[4]];
    let mut state = (seed ^ 0x9e3779b97f4a7c15).max(1);
    let mut result = Vec::new();
    for walk in 0..128 {
        let (root_id, root, _, _) = roots[walk % roots.len()];
        let mut position = Position::from_fen(root)?;
        let mut history = Vec::new();
        for ply in 1..=16 {
            if finished(&position) {
                break;
            }
            let mut legal = MoveList::new(position.board()).as_slice().to_vec();
            // Freeze selection independently of move-generator enumeration order.
            legal.sort_by_cached_key(|&mv| move_text(position.board(), mv));
            let index = (next(&mut state) % legal.len() as u64) as usize;
            let text = move_text(position.board(), legal[index]);
            position.play_uci(&text)?;
            history.push(text);
            if [3, 6, 11, 16].contains(&ply)
                && !finished(&position)
                && seen.insert(board_key(&position))
            {
                result.push(WalkFixture {
                    id: format!("walk-{walk:03}-{root_id}-p{ply:02}"),
                    root,
                    moves: history.join(" "),
                });
                if result.len() == 32 {
                    return Ok(result);
                }
            }
        }
    }
    Err("could not produce 32 distinct nonterminal walk positions".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cozy_chess::Color;

    fn commands(seed: u64) -> Vec<String> {
        corpus(seed)
            .unwrap()
            .iter()
            .map(|case| case.fixture().command())
            .collect()
    }

    #[test]
    fn walk_corpus_is_reproducible_and_seed_sensitive() {
        assert_eq!(commands(20261215), commands(20261215));
        assert_ne!(commands(20261215), commands(20261216));
        assert_eq!(commands(0).len(), 32);
        assert_eq!(commands(u64::MAX).len(), 32);
    }

    #[test]
    fn walk_corpus_is_distinct_replayable_and_preserves_history() {
        let mut seen = HashSet::new();
        let standard: HashSet<_> = fixtures::suite()
            .map(|fixture| board_key(&fixture.position().unwrap()))
            .collect();
        for case in corpus(20261215).unwrap() {
            let fixture = case.fixture();
            let position = fixture.position().unwrap();
            let key = board_key(&position);
            assert!(seen.insert(key.clone()), "duplicate {}", fixture.id);
            assert!(!standard.contains(&key), "standard overlap {}", fixture.id);
            assert!(!finished(&position), "terminal {}", fixture.id);
            assert_eq!(
                position.history_keys().len(),
                fixture.moves.split_whitespace().count() + 1
            );
            let mut replay = Position::from_fen(fixture.fen.unwrap()).unwrap();
            for text in fixture.moves.split_whitespace() {
                replay.play_uci(text).unwrap();
            }
            assert_eq!(position.board(), replay.board());
            assert_eq!(position.history_keys(), replay.history_keys());
        }
        assert_eq!(seen.len(), 32);
    }

    #[test]
    fn walk_corpus_covers_both_sides_and_material_scales() {
        let cases = corpus(20261215).unwrap();
        let positions: Vec<_> = cases
            .iter()
            .map(|case| case.fixture().position().unwrap())
            .collect();
        for side in [Color::White, Color::Black] {
            assert!(positions.iter().any(|p| p.board().side_to_move() == side));
        }
        assert!(positions.iter().any(|p| p.board().occupied().len() <= 10));
        assert!(positions.iter().any(|p| p.board().occupied().len() >= 25));
    }
}
