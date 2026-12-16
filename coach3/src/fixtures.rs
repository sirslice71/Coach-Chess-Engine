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

// Fixed report-only mined regressions; not benchmark or tuning positions.
pub const MINED_SMOKE: [Fixture<'static>; 10] = [
    Fixture {
        id: "smoke-g05-p058",
        fen: Some("rnbq1rk1/pp2bppp/2p1pn2/3p4/2PP4/5NP1/PP2PPBP/RNBQ1RK1 w - - 0 1"),
        moves: "c4d5 e6d5 b1c3 c8f5 a2a4 b8d7 c1f4 a7a5 h2h4 h7h5 f3g5 d8b6 d1d2 e7b4 g1h1 g7g6 f2f3 a8e8 f1e1 c6c5 e2e4 d5e4 f3e4 f5g4 e4e5 c5d4 e5f6 e8e1 d2e1 d4c3 b2c3 b4c5 g5e4 d7f6 a1b1 b6c6 e4c5 c6c5 b1b5 c5c4 b5a5 b7b6 a5b5 c4a4 b5b6 f8e8 e1d2 f6e4 d2d5 g4f5 b6b7 e8e6 c3c4 a4a1 h1h2 a1c3 d5d8",
    },
    Fixture {
        id: "smoke-g09-p024",
        fen: Some("rn1qkb1r/pp2nppp/4p3/2ppPb2/3P4/5N2/PPP1BPPP/RNBQ1RK1 w kq - 0 1"),
        moves: "d4c5 d8a5 f3d4 a5c5 d4f5 e6f5 c1e3 c5b4 d1d2 b8c6 d2b4 c6b4 b1a3 b4c6 a3b5 e8d7 f2f4 a7a5 g2g4 a8b8 a1d1 f5g4 e2g4",
    },
    Fixture {
        id: "smoke-g29-p064",
        fen: Some("r1bqk2r/p1pp1ppp/2p2n2/8/1b2P3/2N5/PPP2PPP/R1BQKB1R w KQkq - 0 1"),
        moves: "f2f3 d7d5 e4e5 f6d7 f3f4 f7f6 e5e6 d7f8 f4f5 d5d4 a2a3 b4a5 b2b4 a5b6 c3e4 g7g6 g2g4 a7a5 c1f4 h7h5 d1f3 e8e7 f5g6 f8e6 f4e5 h8f8 f3f6 e7e8 f6d8 e8d8 g6g7 f8g8 e5f6 d8d7 f6h4 g8g7 e4f6 d7d6 f6e8 d6d7 e8g7 e6g7 g4h5 a5b4 h5h6 g7e6 h6h7 c8b7 h4f6 c6c5 f1b5 c7c6 b5e2 b4a3 a1a3 a8a3 h7h8q a3a1 e2d1 b6a5 e1f2 b7a6 h8h7",
    },
    Fixture {
        id: "smoke-g27-p062",
        fen: Some("r1bqk2r/pp2ppbp/2np1np1/2p5/4P3/2NP2P1/PPP1NPBP/R1BQK2R w KQkq - 0 1"),
        moves: "c1e3 c8e6 e2f4 e6d7 h2h4 f6g4 g2h3 f7f5 e4f5 g6f5 e1g1 g4e3 d1h5 e8f8 f2e3 d8c8 g3g4 h8g8 h5h7 g7c3 b2c3 c6e5 h7h6 f8f7 g4g5 a7a5 e3e4 g8h8 g5g6 f7g8 h6g5 e7e6 e4f5 e6f5 f4d5 c8d8 g5f6 d8f6 d5f6 g8g7 f6d7 e5d7 h3f5 d7e5 a1b1 a8a7 b1b6 h8h4 b6d6 a7a6 d6d5 e5g6 d5c5 g6f4 a2a4 a6c6 c5a5 c6c3 f1b1 c3c2 b1b7",
    },
    Fixture {
        id: "smoke-g22-p051",
        fen: Some("rnbqkb1r/1p3ppp/p2p1n2/4p3/3NP3/2N5/PPP1BPPP/R1BQK2R w KQkq - 0 1"),
        moves: "d4f5 d6d5 c1g5 d5d4 c3b1 g7g6 f5g3 h7h6 g5c1 b8c6 b1d2 f8c5 e1g1 c8e6 a2a4 h6h5 h2h4 f6h7 d2f3 c5e7 c2c3 e7h4 c3d4 e5d4 f3h4 d8h4 b2b4 h7f6 e2f3 f6g4 f1e1 e6c4 f3e2 c4e2 e1e2 h4h2 g1f1 h5h4 e2b2 g4f2 b2f2 h4g3 f2b2 h2h1 f1e2 h1g2 e2d3 g2h3 c1f4 g3g2",
    },
    Fixture {
        id: "smoke-g15-p038",
        fen: Some("r1bqkb1r/ppp2ppp/2n5/3p4/3Pn3/3B1N2/PPP2PPP/RNBQK2R w KQkq - 0 1"),
        moves: "b1d2 c8f5 e1g1 h7h5 f1e1 d8e7 a2a3 c6d8 c2c4 c7c6 f3e5 f7f6 c4d5 f6e5 d3e4 f5e4 e1e4 d8f7 d5c6 e8c8 c6b7 c8b7 d2f3 g7g5 c1g5 f7g5 e4e5 e7d7 e5g5 h5h4 g2g4 h4h3 d1c2 f8e7 g5g7 b7b6 a1e1",
    },
    Fixture {
        id: "smoke-g02-p087",
        fen: Some("r1bq1rk1/ppp2ppp/2np1n2/1Bb1p3/4P3/2NP1N2/PPP2PPP/R1BQ1RK1 w - - 0 1"),
        moves: "c3a4 c6d4 a4c5 d4b5 a2a4 b5d4 c5b3 c7c5 b3d4 c5d4 c2c3 c8g4 c3d4 e5d4 c1f4 a7a5 h2h4 h7h5 d1b3 g4f3 g2f3 a8a7 b3c4 d8b6 a1b1 f6d7 b2b4 d7e5 f4e5 d6e5 b4a5 b6g6 g1h2 a7a5 b1b7 g6f6 h2g3 f6f4 g3g2 f4h4 b7b5 a5a6 f1e1 a6g6 g2f1 h4h3 f1e2 g6f6 e2d1 f8c8 c4a2 h3f3 a2e2 f3f4 e2d2 f4g4 d2e2 f6f3 b5b3 f3f2 e2g4 h5g4 a4a5 f2a2 b3b5 f7f6 e1e2 a2a1 d1d2 c8a8 b5b2 a8a5 b2c2 a5a2 c2a2 a1a2 d2d1 a2e2 d1e2 g7g6 e2f2 f6f5 e4f5 g6f5 f2f1 g4g3",
    },
    Fixture {
        id: "smoke-g32-p085",
        fen: Some("r1bq1rk1/ppp2ppp/2np1n2/2b1p3/2B1P3/2PP1N2/PP3PPP/RNBQ1RK1 w - - 0 1"),
        moves: "b2b4 c5b6 b1d2 d6d5 e4d5 f6d5 b4b5 d5c3 d1e1 c6d4 e1e5 f8e8 e5h5 g7g6 h5g5 d4c2 g5d8 e8d8 c1b2 c3e2 g1h1 c2a1 b2a1 c8f5 f3e5 f5e6 a2a4 e6c4 d2c4 e2f4 f1d1 f7f6 e5g4 f6f5 g4f6 g8f7 f6h7 f4d3 d1d3 d8d3 c4e5 f7g7 e5d3 g7h7 a1e5 a7a6 h2h4 a6b5 a4b5 a8a3 d3b4 a3b3 b4d5 b6f2 d5f6 h7h6 e5f4 h6g7 f6e8 g7f7 e8c7 f2h4 g2g3 h4d8 b5b6 g6g5 f4e5 b3b6 h1g1 f7g6 g1f2 b6c6 c7d5 c6c5 d5f4 g5f4 g3f4 d8f6 e5d6 c5d5 d6a3 b7b5 f2e2 f6c3",
    },
    Fixture {
        id: "smoke-g17-p026",
        fen: Some("r1bq1rk1/pp1pppbp/2n2np1/2p5/2P5/2N2NP1/PP1PPPBP/R1BQ1RK1 w - - 0 1"),
        moves: "d2d3 d7d5 c1f4 c8f5 c4d5 f6d5 c3d5 e7e5 f4g5 d8d5 e2e4 f5e4 d3e4 d5e4 g5e3 e4b4 d1d5 b4b2 a1b1 b2c3 b1b7 c6d4 b7f7 d4e2 g1h1",
    },
    Fixture {
        id: "smoke-g11-p050",
        fen: Some("rn2kbnr/pp3ppp/2p1p3/q4b2/2BP4/2N2N2/PPP2PPP/R1BQK2R w KQkq - 0 1"),
        moves: "c1d2 g8f6 c3d5 a5d8 d5e3 f5e4 c2c3 b7b5 c4e2 b8d7 f3g5 f8d6 a2a4 d8b8 a4b5 c6b5 g5e4 f6e4 a1a5 a7a6 d1a1 e4d2 e1d2 e6e5 a5a6 a8a6 a1a6 e5d4 c3d4 b5b4 h2h4 h7h5 h1c1 d6c7 g2g3 b8b6 a6b6 c7b6 e3d5 b4b3 c1c8 b6d8 e2c4 f7f5 c4b3 h8h6 b3c4 d7b6 c4b5",
    },
];

#[cfg(test)]
mod mined_tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn mined_cases_preserve_complete_legal_history_and_reported_fens() {
        let expected = [
            "3Q2k1/1R3p2/4r1p1/5b1p/2P1nB1P/2q3P1/6BK/8 b - - 4 29",
            "1r3b1r/1p1knppp/2n5/pN1pP3/5PB1/4B3/PPP4P/3R1RK1 b - - 0 12",
            "8/3k3Q/b1p1nB2/b1p5/3p4/8/2P2K1P/r2B3R b - - 6 32",
            "8/1R4k1/8/R4B2/P4n1r/3P4/2r5/6K1 b - - 0 31",
            "r3k2r/1p3p2/p1n3p1/8/PP1pPB2/3K3q/1R4p1/R2Q4 w kq - 0 26",
            "3r3r/p2qb1R1/1k6/8/3P2P1/P4N1p/1PQ2P1P/4R1K1 b - - 5 19",
            "6k1/8/8/4pp2/3p4/3P2p1/8/5K2 w - - 0 44",
            "8/8/6k1/1p1r1p2/5P2/B1b5/4K3/8 w - - 2 43",
            "r4rk1/p4Rbp/6p1/2pQp3/8/2q1BNP1/P3nPBP/5R1K b - - 2 13",
            "2Rbk3/6p1/1n5r/1B1N1p1p/3P3P/6P1/1P1K1P2/8 b - - 4 25",
        ];
        let mut seen = HashSet::new();
        for (fixture, fen) in MINED_SMOKE.iter().zip(expected) {
            let position = fixture.position().unwrap();
            assert_eq!(position.board().to_string(), fen, "{}", fixture.id);
            assert_eq!(
                position.history_keys().len(),
                fixture.moves.split_whitespace().count() + 1
            );
            assert!(position.history_keys().len() >= 16);
            assert!(seen.insert(fen.split_whitespace().take(4).collect::<Vec<_>>()));
            assert!(!crate::position::MoveList::new(position.board()).is_empty());
        }
        assert_eq!(seen.len(), 10);
    }
}

// Frozen king-order audit roots plus symmetric rule sentinels, not the legacy suite.
pub const KING_ORDER: [Fixture<'static>; 10] = [
    Fixture {
        id: "king-audit-g21-p016",
        fen: Some("rnbqkb1r/1p3ppp/p2p1n2/4p3/3NP3/2N5/PPP1BPPP/R1BQK2R w KQkq - 0 1"),
        moves: "d4f5 d6d5 c1g5 d5d4 g5f6 g7f6 c3b1 b8c6 b1d2 f8c5 a2a4 c6e7 g2g4 c8d7 f5e7",
    },
    Fixture {
        id: "king-audit-g19-p025",
        fen: Some("rnbq1rk1/ppp2pbp/3p1np1/4p3/2PPP3/2N2N2/PP2BPPP/R1BQK2R w KQ - 0 1"),
        moves: "d4e5 d6e5 d1d8 f8d8 f3e5 f6e4 c3e4 g7e5 f2f4 e5d4 h2h4 b8c6 a2a3 h7h5 e4c3 c6a5 c3b5 a5b3 b5c7 b3a1 c7a8 a1b3 c1d2 b3d2",
    },
    Fixture {
        id: "king-audit-g06-p029",
        fen: Some("rnbq1rk1/pp2bppp/2p1pn2/3p4/2PP4/5NP1/PP2PPBP/RNBQ1RK1 w - - 0 1"),
        moves: "b1d2 b8d7 f3e5 d7e5 d4e5 f6g4 c4d5 e6d5 d2f3 f7f6 e5f6 g4f6 a2a4 a7a5 c1e3 f6g4 e3d2 e7d6 d2c3 c8f5 h2h3 g4f6 d1b3 d8e7 g3g4 f5e4 f3d4 e4g2",
    },
    Fixture {
        id: "king-audit-g07-p029",
        fen: Some("rnbqk2r/ppp1ppbp/6p1/8/3PP3/2P5/P4PPP/R1BQKBNR w KQkq - 0 1"),
        moves: "c1e3 f7f5 f1d3 e7e5 e4f5 c8f5 d3f5 e5d4 f5g6 h7g6 c3d4 c7c5 d1e2 d8e7 g1f3 b8c6 a1d1 c5d4 e3d4 g7d4 f3d4 a8d8 d4c6 b7c6 f2f4 e7e2 e1e2 d8d1",
    },
    Fixture {
        id: "king-audit-g27-p032",
        fen: Some("r1bqk2r/pp2ppbp/2np1np1/2p5/4P3/2NP2P1/PPP1NPBP/R1BQK2R w KQkq - 0 1"),
        moves: "c1e3 f6g4 e3d2 c8e6 e2f4 h7h5 f4e6 f7e6 h2h3 g7c3 b2c3 g4f6 f2f4 a7a5 a2a4 e6e5 e1g1 e5f4 g3f4 e7e5 f4f5 e8f7 d2g5 h8f8 g2f3 b7b6 h3h4 d8d7 a1a3 f7g7 f5g6",
    },
    Fixture {
        id: "king-audit-g14-p033",
        fen: Some("rnbq1rk1/ppp2ppp/3b1n2/3p4/3P4/3B1N2/PPP2PPP/RNBQ1RK1 w - - 0 1"),
        moves: "b1c3 b8c6 c3b5 f6e4 b5d6 c7d6 h2h4 f7f5 a2a4 h7h6 c2c4 d5c4 d3c4 d6d5 c4d3 c6b4 f3e5 b4d3 d1d3 g7g5 f2f3 e4d6 h4h5 a7a5 c1d2 c8d7 g2g4 f8f6 d3c2 f5g4 f3g4 f6f1",
    },
    Fixture {
        id: "king-rule-white-queen",
        fen: Some("7k/8/8/8/8/8/3q4/4K3 w - - 0 1"),
        moves: "",
    },
    Fixture {
        id: "king-rule-white-rook",
        fen: Some("7k/8/8/8/8/8/3r4/4K3 w - - 0 1"),
        moves: "",
    },
    Fixture {
        id: "king-rule-black-queen",
        fen: Some("4k3/3Q4/8/8/8/8/8/7K b - - 0 1"),
        moves: "",
    },
    Fixture {
        id: "king-rule-black-rook",
        fen: Some("4k3/3R4/8/8/8/8/8/7K b - - 0 1"),
        moves: "",
    },
];

#[cfg(test)]
mod king_fixture_tests {
    use super::*;
    use cozy_chess::Piece;
    use std::collections::HashSet;

    #[test]
    fn frozen_audit_roots_preserve_history_and_all_have_legal_king_captures() {
        let expected = [
            "r2qk2r/1p1bNp1p/p4p2/2b1p3/P2pP1P1/8/1PPNBP1P/R2QK2R b KQkq - 0 8",
            "N1br2k1/pp3p2/6p1/7p/2Pb1P1P/P7/1P1nB1P1/4K2R w K - 0 13",
            "r4rk1/1p2q1pp/2pb1n2/p2p4/P2N2P1/1QB4P/1P2PPb1/R4RK1 w - - 0 15",
            "4k2r/p7/2p3p1/8/5P2/8/P3K1PP/3r3R w k - 0 15",
            "r4r2/3q2k1/1pnp1nP1/p1p1p1Bp/P3P2P/R1PP1B2/2P5/3Q1RK1 b - - 0 16",
            "r2q2k1/1p1b4/3n3p/p2pN1pP/P2P2P1/8/1PQB4/R4rK1 w - - 0 17",
            "7k/8/8/8/8/8/3q4/4K3 w - - 0 1",
            "7k/8/8/8/8/8/3r4/4K3 w - - 0 1",
            "4k3/3Q4/8/8/8/8/8/7K b - - 0 1",
            "4k3/3R4/8/8/8/8/8/7K b - - 0 1",
        ];
        let mut seen = HashSet::new();
        for (fixture, fen) in KING_ORDER.iter().zip(expected) {
            let position = fixture.position().unwrap();
            assert_eq!(position.board().to_string(), fen, "{}", fixture.id);
            assert_eq!(
                position.history_keys().len(),
                fixture.moves.split_whitespace().count() + 1
            );
            assert!(seen.insert(fen.split_whitespace().take(4).collect::<Vec<_>>()));
            assert!(
                crate::position::MoveList::new(position.board())
                    .as_slice()
                    .iter()
                    .any(|&mv| {
                        position.board().piece_on(mv.from) == Some(Piece::King)
                            && crate::position::is_tactical(position.board(), mv)
                    }),
                "{}",
                fixture.id
            );
        }
        assert_eq!(seen.len(), 10);
    }
}
