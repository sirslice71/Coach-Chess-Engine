//! Pawn-structure correction history (feature `coach3-corrhist`, off by
//! default). This is a deliberate change from released Coach 2.0.0, so it
//! never builds into the default or parity binaries.
//!
//! After a node's search, the gap between the search score and the raw static
//! evaluation is folded into a small table keyed by side to move and a hash of
//! both sides' pawns. Later static evaluations of positions with the same pawn
//! structure add the table's running average back on, so pruning decisions
//! that read the static evaluation (reverse futility, razoring, null move,
//! late-move pruning, the quiescence stand-pat) use an evaluation that has
//! learned from this game's searches.

use cozy_chess::{Board, Color, Piece};

const ENTRIES: usize = 16_384;
/// Fixed-point scale of one table unit (1 cp = `GRAIN`).
const GRAIN: i32 = 256;
/// Denominator of the moving-average weight.
const WEIGHT_SCALE: i32 = 256;
/// Largest stored correction, in table units (64 cp).
const LIMIT: i32 = GRAIN * 64;
const MAX_WEIGHT: i32 = 16;

pub struct CorrectionHistory {
    table: Box<[[i32; ENTRIES]; 2]>,
}

impl Default for CorrectionHistory {
    fn default() -> Self {
        Self::new()
    }
}

fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

fn pawn_index(board: &Board) -> usize {
    let pawns = board.pieces(Piece::Pawn);
    let white = (pawns & board.colors(Color::White)).0;
    let black = (pawns & board.colors(Color::Black)).0;
    (mix(white ^ mix(black ^ 0x9e37_79b9_7f4a_7c15)) as usize) & (ENTRIES - 1)
}

fn side(board: &Board) -> usize {
    usize::from(board.side_to_move() == Color::Black)
}

impl CorrectionHistory {
    pub fn new() -> Self {
        Self {
            table: Box::new([[0; ENTRIES]; 2]),
        }
    }

    pub fn clear(&mut self) {
        for row in self.table.iter_mut() {
            row.fill(0);
        }
    }

    /// The correction, in centipawns for the side to move.
    pub fn correction(&self, board: &Board) -> i32 {
        self.table[side(board)][pawn_index(board)] / GRAIN
    }

    /// Fold `score - raw_eval` (side to move, centipawns) into the entry,
    /// weighted by depth.
    pub fn update(&mut self, board: &Board, depth: i32, score: i32, raw_eval: i32) {
        let entry = &mut self.table[side(board)][pawn_index(board)];
        let weight = (depth + 1).clamp(1, MAX_WEIGHT);
        let target = (score - raw_eval) * GRAIN;
        let blended = (i64::from(*entry) * i64::from(WEIGHT_SCALE - weight)
            + i64::from(target) * i64::from(weight))
            / i64::from(WEIGHT_SCALE);
        *entry = (blended as i32).clamp(-LIMIT, LIMIT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn learns_toward_the_search_score_and_stays_bounded() {
        let board = Board::default();
        let mut corr = CorrectionHistory::new();
        assert_eq!(corr.correction(&board), 0);
        for _ in 0..200 {
            corr.update(&board, 10, 40, 0);
        }
        let learned = corr.correction(&board);
        assert!((38..=40).contains(&learned), "learned {learned}");
        for _ in 0..400 {
            corr.update(&board, 15, 10_000, 0);
        }
        assert_eq!(corr.correction(&board), 64);
        corr.clear();
        assert_eq!(corr.correction(&board), 0);
    }

    #[test]
    fn keyed_by_side_to_move_and_pawns() {
        let white = Board::default();
        let black: Board = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1"
            .parse()
            .expect("fen");
        let other_pawns: Board = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 1"
            .parse()
            .expect("fen");
        let same_pawns: Board = "r1bqkbnr/pppppppp/2n5/8/8/5N2/PPPPPPPP/RNBQKB1R w KQkq - 2 2"
            .parse()
            .expect("fen");
        let mut corr = CorrectionHistory::new();
        for _ in 0..100 {
            corr.update(&white, 12, 30, 0);
        }
        assert!(corr.correction(&white) > 20);
        assert_eq!(corr.correction(&black), 0);
        assert_eq!(corr.correction(&other_pawns), 0);
        assert_eq!(corr.correction(&same_pawns), corr.correction(&white));
    }
}

#[cfg(all(
    feature = "corrhist-mateguard-medium",
    not(feature = "corrhist-mateguard-pvdelay")
))]
pub const GUARD_LIMITS: (i32, i32) = (1500, 1500);

#[cfg(feature = "corrhist-mateguard-pvdelay")]
pub const GUARD_LIMITS: (i32, i32) = (89_936, 1500);

#[cfg(feature = "corrhist-mateguard-medium")]
fn non_pawn_material_cp(board: &Board) -> i32 {
    // Both colours; values match SEE. Kings and pawns do not enter this gate.
    [
        (Piece::Knight, 300),
        (Piece::Bishop, 310),
        (Piece::Rook, 500),
        (Piece::Queen, 900),
    ]
    .into_iter()
    .map(|(piece, value)| board.pieces(piece).len() as i32 * value)
    .sum()
}

#[cfg(feature = "corrhist-mateguard-medium")]
pub fn correction_allowed(board: &Board, raw: i32) -> bool {
    raw.unsigned_abs() < GUARD_LIMITS.0 as u32 && non_pawn_material_cp(board) > GUARD_LIMITS.1
}

#[cfg(all(test, feature = "corrhist-mateguard-medium"))]
mod guard_tests {
    use super::*;

    #[test]
    fn raw_gate_has_inclusive_boundaries_for_both_signs() {
        let board = Board::default();
        let limit = GUARD_LIMITS.0;
        assert!(correction_allowed(&board, limit - 1));
        assert!(correction_allowed(&board, -limit + 1));
        for raw in [limit, -limit, 100_000, -100_000, i32::MIN, i32::MAX] {
            assert!(!correction_allowed(&board, raw));
        }
    }

    #[test]
    fn material_gate_counts_both_colours_and_excludes_kings_and_pawns() {
        let bare: Board = "4k3/8/8/8/8/8/8/3QK3 w - - 0 1".parse().expect("fen");
        let pawns: Board = "4k3/pppppppp/8/8/8/8/PPPPPPPP/3QK3 w - - 0 1"
            .parse()
            .expect("fen");
        assert_eq!(non_pawn_material_cp(&bare), 900);
        assert_eq!(non_pawn_material_cp(&pawns), 900);
        assert!(!correction_allowed(&bare, 0));
        let qr: Board = "r3k3/8/8/8/8/8/8/3QK3 w - - 0 1".parse().expect("fen");
        assert_eq!(non_pawn_material_cp(&qr), 1400);
        assert_eq!(correction_allowed(&qr, 0), GUARD_LIMITS.1 < 1400);
        assert_eq!(non_pawn_material_cp(&Board::default()), 6240);
    }

    #[test]
    fn material_boundary_is_inclusive_for_medium() {
        let limit = GUARD_LIMITS.1;
        let fen = match limit {
            1000 => "r3k3/8/8/8/8/8/8/R3K3 w - - 0 1",
            1500 => "r3k3/8/8/8/8/8/8/R3K2R w - - 0 1",
            2000 => "r3k2r/8/8/8/8/8/8/R3K2R w - - 0 1",
            _ => panic!("unknown preset"),
        };
        let board: Board = fen.parse().expect("fen");
        assert_eq!(non_pawn_material_cp(&board), limit);
        assert!(!correction_allowed(&board, 0));
    }
}
