use crate::position::Position;

pub struct Fixture<'a> {
    pub id: &'a str,
    pub fen: Option<&'a str>,
    pub moves: &'a str,
}
impl Fixture<'_> {
    pub fn position(&self) -> Result<Position, String> {
        let mut position = self
            .fen
            .map_or_else(|| Ok(Position::default()), Position::from_fen)?;
        for text in self.moves.split_whitespace() {
            position.play_uci(text)?;
        }
        Ok(position)
    }
    pub fn command(&self) -> String {
        let base = self.fen.map_or_else(
            || "position startpos".to_owned(),
            |fen| format!("position fen {fen}"),
        );
        if self.moves.is_empty() {
            base
        } else {
            format!("{base} moves {}", self.moves)
        }
    }
}

// Public opening lines and purpose-built rules fixtures; no held-out tuning set.
pub const OPENINGS: [Fixture<'static>; 8] = [
    Fixture {
        id: "italian",
        fen: None,
        moves: "e2e4 e7e5 g1f3 b8c6 f1c4 f8c5",
    },
    Fixture {
        id: "queens-gambit",
        fen: None,
        moves: "d2d4 d7d5 c2c4 e7e6 b1c3 g8f6",
    },
    Fixture {
        id: "sicilian",
        fen: None,
        moves: "e2e4 c7c5 g1f3 d7d6 d2d4 c5d4 f3d4",
    },
    Fixture {
        id: "caro-kann",
        fen: None,
        moves: "e2e4 c7c6 d2d4 d7d5 b1c3 d5e4 c3e4",
    },
    Fixture {
        id: "english",
        fen: None,
        moves: "c2c4 e7e5 b1c3 g8f6 g1f3 b8c6",
    },
    Fixture {
        id: "french",
        fen: None,
        moves: "e2e4 e7e6 d2d4 d7d5 b1c3 g8f6",
    },
    Fixture {
        id: "ruy-lopez",
        fen: None,
        moves: "e2e4 e7e5 g1f3 b8c6 f1b5 a7a6 b5a4 g8f6",
    },
    Fixture {
        id: "slav",
        fen: None,
        moves: "d2d4 d7d5 c2c4 c7c6 g1f3 g8f6",
    },
];

pub const DIAGNOSTICS: [Fixture<'static>; 12] = [
    Fixture {
        id: "startpos",
        fen: None,
        moves: "",
    },
    Fixture {
        id: "kiwipete",
        fen: Some("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1"),
        moves: "",
    },
    Fixture {
        id: "rook-ending",
        fen: Some("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1"),
        moves: "",
    },
    Fixture {
        id: "pawn-race",
        fen: Some("8/1p4k1/8/8/8/8/1P4K1/8 w - - 0 1"),
        moves: "",
    },
    Fixture {
        id: "promotion",
        fen: Some("7k/P7/8/8/8/8/8/4K3 w - - 0 1"),
        moves: "",
    },
    Fixture {
        id: "legal-ep",
        fen: Some("4k3/8/8/8/3pP3/8/8/4K3 b - e3 0 1"),
        moves: "",
    },
    Fixture {
        id: "pinned-ep",
        fen: Some("k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 1"),
        moves: "",
    },
    Fixture {
        id: "castling",
        fen: Some("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1"),
        moves: "",
    },
    Fixture {
        id: "mate-one",
        fen: Some("7k/8/5KQ1/8/8/8/8/8 w - - 0 1"),
        moves: "",
    },
    Fixture {
        id: "rule50",
        fen: Some("7k/8/8/8/8/8/8/R3K3 w - - 99 1"),
        moves: "",
    },
    Fixture {
        id: "history-twofold",
        fen: None,
        moves: "g1f3 g8f6 f3g1 f6g8",
    },
    Fixture {
        id: "history-threefold",
        fen: None,
        moves: "g1f3 g8f6 f3g1 f6g8 g1f3 g8f6 f3g1 f6g8",
    },
];

pub fn suite() -> impl Iterator<Item = &'static Fixture<'static>> {
    OPENINGS.iter().chain(DIAGNOSTICS.iter())
}

pub fn paired_openings(seed: u64, pairs: usize) -> Vec<&'static Fixture<'static>> {
    let mut indices: Vec<usize> = (0..OPENINGS.len()).collect();
    let mut state = seed ^ 0x9e3779b97f4a7c15;
    for i in (1..indices.len()).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        indices.swap(i, state as usize % (i + 1));
    }
    (0..pairs)
        .map(|i| &OPENINGS[indices[i % indices.len()]])
        .collect()
}

// Preregistered smoke starts; never part of the legacy benchmark/tuning suite.
pub const SMOKE_OPENINGS: [Fixture<'static>; 16] = [
    Fixture {
        id: "italian-two-knights",
        fen: None,
        moves: "e2e4 e7e5 g1f3 b8c6 f1c4 g8f6 d2d3 f8c5 e1g1 d7d6 c2c3 e8g8",
    },
    Fixture {
        id: "ruy-quiet",
        fen: None,
        moves: "e2e4 e7e5 g1f3 b8c6 f1b5 g8f6 e1g1 f8c5 d2d3 d7d6 b1c3 e8g8",
    },
    Fixture {
        id: "scotch-exchange",
        fen: None,
        moves: "e2e4 e7e5 g1f3 b8c6 d2d4 e5d4 f3d4 g8f6 b1c3 f8b4 d4c6 b7c6",
    },
    Fixture {
        id: "petrov-center",
        fen: None,
        moves: "e2e4 e7e5 g1f3 g8f6 f3e5 d7d6 e5f3 f6e4 d2d4 d6d5 f1d3 b8c6",
    },
    Fixture {
        id: "sicilian-closed",
        fen: None,
        moves: "e2e4 c7c5 b1c3 b8c6 g2g3 g7g6 f1g2 f8g7 d2d3 d7d6 g1e2 g8f6",
    },
    Fixture {
        id: "sicilian-open",
        fen: None,
        moves: "e2e4 c7c5 g1f3 d7d6 d2d4 c5d4 f3d4 g8f6 b1c3 a7a6 f1e2 e7e5",
    },
    Fixture {
        id: "french-advance",
        fen: None,
        moves: "e2e4 e7e6 d2d4 d7d5 e4e5 c7c5 c2c3 b8c6 g1f3 d8b6 f1d3 c8d7",
    },
    Fixture {
        id: "french-exchange",
        fen: None,
        moves: "e2e4 e7e6 d2d4 d7d5 e4d5 e6d5 g1f3 g8f6 f1d3 f8d6 e1g1 e8g8",
    },
    Fixture {
        id: "caro-advance",
        fen: None,
        moves: "e2e4 c7c6 d2d4 d7d5 e4e5 c8f5 g1f3 e7e6 f1e2 g8e7 e1g1 c6c5",
    },
    Fixture {
        id: "scandinavian",
        fen: None,
        moves: "e2e4 d7d5 e4d5 d8d5 b1c3 d5a5 d2d4 c7c6 g1f3 c8f5 f1c4 e7e6",
    },
    Fixture {
        id: "queens-gambit-exchange",
        fen: None,
        moves: "d2d4 d7d5 c2c4 e7e6 b1c3 g8f6 c4d5 e6d5 c1g5 f8e7 e2e3 e8g8",
    },
    Fixture {
        id: "slav-exchange",
        fen: None,
        moves: "d2d4 d7d5 c2c4 c7c6 c4d5 c6d5 b1c3 g8f6 g1f3 b8c6 c1f4 c8f5",
    },
    Fixture {
        id: "kings-indian",
        fen: None,
        moves: "d2d4 g8f6 c2c4 g7g6 b1c3 f8g7 e2e4 d7d6 g1f3 e8g8 f1e2 e7e5",
    },
    Fixture {
        id: "grunfeld-exchange",
        fen: None,
        moves: "d2d4 g8f6 c2c4 g7g6 b1c3 d7d5 c4d5 f6d5 e2e4 d5c3 b2c3 f8g7",
    },
    Fixture {
        id: "english-symmetrical",
        fen: None,
        moves: "c2c4 c7c5 g1f3 g8f6 b1c3 b8c6 g2g3 g7g6 f1g2 f8g7 e1g1 e8g8",
    },
    Fixture {
        id: "reti-center",
        fen: None,
        moves: "g1f3 d7d5 g2g3 g8f6 f1g2 e7e6 e1g1 f8e7 d2d4 e8g8 c2c4 c7c6",
    },
];

pub fn paired_smoke_openings(
    seed: u64,
    pairs: usize,
) -> Result<Vec<&'static Fixture<'static>>, String> {
    if pairs == 0 || pairs > SMOKE_OPENINGS.len() {
        return Err("smoke16 requires 1..16 distinct pairs; recycling is forbidden".into());
    }
    let mut indices: Vec<usize> = (0..SMOKE_OPENINGS.len()).collect();
    let mut state = seed ^ 0x9e3779b97f4a7c15;
    for i in (1..indices.len()).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        indices.swap(i, state as usize % (i + 1));
    }
    Ok(indices[..pairs]
        .iter()
        .map(|&i| &SMOKE_OPENINGS[i])
        .collect())
}

#[cfg(test)]
mod smoke_tests {
    use super::*;
    use std::collections::HashSet;

    fn key(fixture: &Fixture<'_>) -> String {
        fixture
            .position()
            .unwrap()
            .board()
            .to_string()
            .split_whitespace()
            .take(4)
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn smoke_starts_are_legal_unique_and_not_the_legacy_eight() {
        let old: HashSet<_> = OPENINGS.iter().map(key).collect();
        let mut ids = HashSet::new();
        let mut starts = HashSet::new();
        for fixture in &SMOKE_OPENINGS {
            let position = fixture.position().unwrap();
            assert_eq!(fixture.moves.split_whitespace().count(), 12);
            assert!(ids.insert(fixture.id));
            let fen = key(fixture);
            assert!(!old.contains(&fen));
            assert!(starts.insert(fen));
            assert!(!crate::position::MoveList::new(position.board()).is_empty());
        }
        assert_eq!(starts.len(), 16);
    }

    #[test]
    fn smoke_plan_is_seeded_complete_and_never_recycles() {
        let ids = |seed| {
            paired_smoke_openings(seed, 16)
                .unwrap()
                .iter()
                .map(|f| f.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(20261215), ids(20261215));
        assert_ne!(ids(20261215), ids(20261216));
        assert_eq!(ids(20261215).into_iter().collect::<HashSet<_>>().len(), 16);
        assert!(paired_smoke_openings(1, 0).is_err());
        assert!(paired_smoke_openings(1, 17).is_err());
        assert_eq!(paired_smoke_openings(1, 1).unwrap().len(), 1);
    }
}
