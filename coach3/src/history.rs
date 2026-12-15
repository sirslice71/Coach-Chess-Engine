use cozy_chess::{Color, Move};

pub(crate) const HISTORY_LIMIT: i32 = 4096;

#[cfg_attr(test, derive(Debug, PartialEq, Eq))]
pub(crate) struct QuietHistory {
    entries: [[[i16; 64]; 64]; 2],
}

impl Default for QuietHistory {
    fn default() -> Self {
        Self {
            entries: [[[0; 64]; 64]; 2],
        }
    }
}

impl QuietHistory {
    pub(crate) fn clear(&mut self) {
        self.entries = [[[0; 64]; 64]; 2];
    }

    pub(crate) fn score(&self, color: Color, mv: Move) -> i32 {
        i32::from(self.entries[color as usize][mv.from as usize][mv.to as usize])
    }

    pub(crate) fn update(&mut self, color: Color, mv: Move, bonus: i32) {
        let entry = &mut self.entries[color as usize][mv.from as usize][mv.to as usize];
        let bonus = bonus.clamp(-HISTORY_LIMIT, HISTORY_LIMIT);
        let old = i32::from(*entry);
        // Gravity bounds repeated updates while remaining responsive to new evidence.
        *entry = (old + bonus - old * bonus.abs() / HISTORY_LIMIT)
            .clamp(-HISTORY_LIMIT, HISTORY_LIMIT) as i16;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_are_bounded_and_reverse_when_evidence_changes() {
        let mv: Move = "g1f3".parse().unwrap();
        let mut history = QuietHistory::default();
        for _ in 0..10000 {
            history.update(Color::White, mv, 256);
            assert!((0..=HISTORY_LIMIT).contains(&history.score(Color::White, mv)));
        }
        let positive = history.score(Color::White, mv);
        history.update(Color::White, mv, -256);
        assert!(history.score(Color::White, mv) < positive);
        for _ in 0..10000 {
            history.update(Color::White, mv, -256);
            assert!((-HISTORY_LIMIT..=HISTORY_LIMIT).contains(&history.score(Color::White, mv)));
        }
        assert!(history.score(Color::White, mv) < 0);
        history.update(Color::White, mv, i32::MAX);
        assert_eq!(history.score(Color::White, mv), HISTORY_LIMIT);
        history.update(Color::White, mv, i32::MIN);
        assert_eq!(history.score(Color::White, mv), -HISTORY_LIMIT);
    }

    #[test]
    fn color_from_and_to_are_independent_and_clear_resets_every_entry() {
        let mv: Move = "g1f3".parse().unwrap();
        let other_from: Move = "h2f3".parse().unwrap();
        let other_to: Move = "g1h3".parse().unwrap();
        let mut history = QuietHistory::default();
        history.update(Color::White, mv, 16);
        assert_eq!(history.score(Color::White, mv), 16);
        assert_eq!(history.score(Color::Black, mv), 0);
        assert_eq!(history.score(Color::White, other_from), 0);
        assert_eq!(history.score(Color::White, other_to), 0);
        history.clear();
        assert!(history
            .entries
            .iter()
            .flatten()
            .flatten()
            .all(|&score| score == 0));
    }
}
