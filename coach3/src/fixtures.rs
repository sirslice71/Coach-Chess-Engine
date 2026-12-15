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
