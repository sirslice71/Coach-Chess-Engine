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
//!
//! `corrhist-nonpawn` adds identical learners for each colour's non-pawn
//! pieces (including kings). The three truncated corrections are summed;
//! each table stays within +/-64 cp, the combined correction within +/-192 cp.
//! The non-pawn tables are used only while switched on (UCI option
//! NonPawnCorrHist, off by default); switched off, the engine reads and
//! learns exactly as the pawn-only build does.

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
    #[cfg(feature = "corrhist-nonpawn")]
    nonpawn: [Box<[[i32; ENTRIES]; 2]>; 2],
    #[cfg(feature = "corrhist-nonpawn")]
    nonpawn_on: bool,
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

#[cfg(feature = "corrhist-nonpawn")]
fn nonpawn_index(board: &Board, color: Color) -> usize {
    // Piece-type salts distinguish equal occupancy with different pieces.
    // Kings count as non-pawns; neither colour's pawns enter this key.
    let mut hash = 0x6a09_e667_f3bc_c909_u64;
    for (index, piece) in [
        Piece::Knight,
        Piece::Bishop,
        Piece::Rook,
        Piece::Queen,
        Piece::King,
    ]
    .into_iter()
    .enumerate()
    {
        let salt = 0x9e37_79b9_7f4a_7c15_u64.wrapping_mul(index as u64 + 1);
        hash = mix(hash ^ mix(board.colored_pieces(color, piece).0 ^ salt));
    }
    hash as usize & (ENTRIES - 1)
}

#[cfg(feature = "corrhist-nonpawn")]
fn update_nonpawn_entry(entry: &mut i32, depth: i32, score: i32, raw_eval: i32) {
    let weight = (depth + 1).clamp(1, MAX_WEIGHT);
    let target = (score - raw_eval) * GRAIN;
    let blended = (i64::from(*entry) * i64::from(WEIGHT_SCALE - weight)
        + i64::from(target) * i64::from(weight))
        / i64::from(WEIGHT_SCALE);
    *entry = (blended as i32).clamp(-LIMIT, LIMIT);
}

fn side(board: &Board) -> usize {
    usize::from(board.side_to_move() == Color::Black)
}

impl CorrectionHistory {
    pub fn new() -> Self {
        Self {
            table: Box::new([[0; ENTRIES]; 2]),
            #[cfg(feature = "corrhist-nonpawn")]
            nonpawn: [Box::new([[0; ENTRIES]; 2]), Box::new([[0; ENTRIES]; 2])],
            #[cfg(feature = "corrhist-nonpawn")]
            nonpawn_on: false,
        }
    }

    /// Switch the non-pawn tables on or off; a change clears every table.
    #[cfg(feature = "corrhist-nonpawn")]
    pub fn set_nonpawn(&mut self, on: bool) {
        if self.nonpawn_on != on {
            self.nonpawn_on = on;
            self.clear();
        }
    }

    #[cfg(feature = "corrhist-nonpawn")]
    pub fn nonpawn(&self) -> bool {
        self.nonpawn_on
    }

    pub fn clear(&mut self) {
        for row in self.table.iter_mut() {
            row.fill(0);
        }
        #[cfg(feature = "corrhist-nonpawn")]
        for table in &mut self.nonpawn {
            for row in table.iter_mut() {
                row.fill(0);
            }
        }
    }

    /// The correction, in centipawns for the side to move.
    pub fn correction(&self, board: &Board) -> i32 {
        let pawn = self.table[side(board)][pawn_index(board)] / GRAIN;
        #[cfg(feature = "corrhist-nonpawn")]
        if !self.nonpawn_on {
            pawn
        } else {
            pawn + self.nonpawn[0][side(board)][nonpawn_index(board, Color::White)] / GRAIN
                + self.nonpawn[1][side(board)][nonpawn_index(board, Color::Black)] / GRAIN
        }
        #[cfg(not(feature = "corrhist-nonpawn"))]
        {
            pawn
        }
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
        #[cfg(feature = "corrhist-nonpawn")]
        if !self.nonpawn_on {
            return;
        }
        #[cfg(feature = "corrhist-nonpawn")]
        for (index, color) in [Color::White, Color::Black].into_iter().enumerate() {
            update_nonpawn_entry(
                &mut self.nonpawn[index][side(board)][nonpawn_index(board, color)],
                depth,
                score,
                raw_eval,
            );
        }
    }
}

/// The table under test, with the non-pawn learners switched on when built.
#[cfg(test)]
fn test_history() -> CorrectionHistory {
    #[allow(unused_mut)]
    let mut corr = CorrectionHistory::new();
    #[cfg(feature = "corrhist-nonpawn")]
    corr.set_nonpawn(true);
    corr
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn learns_toward_the_search_score_and_stays_bounded() {
        let board = Board::default();
        let mut corr = test_history();
        assert_eq!(corr.correction(&board), 0);
        for _ in 0..200 {
            corr.update(&board, 10, 40, 0);
        }
        let learned = corr.correction(&board);
        let components = if cfg!(feature = "corrhist-nonpawn") {
            3
        } else {
            1
        };
        assert!(
            (38 * components..=40 * components).contains(&learned),
            "learned {learned}"
        );
        for _ in 0..400 {
            corr.update(&board, 15, 10_000, 0);
        }
        assert_eq!(corr.correction(&board), 64 * components);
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
        let mut corr = test_history();
        for _ in 0..100 {
            corr.update(&white, 12, 30, 0);
        }
        assert!(corr.correction(&white) > 20);
        assert_eq!(corr.correction(&black), 0);
        #[cfg(not(feature = "corrhist-nonpawn"))]
        {
            assert_eq!(corr.correction(&other_pawns), 0);
            assert_eq!(corr.correction(&same_pawns), corr.correction(&white));
        }
        #[cfg(feature = "corrhist-nonpawn")]
        {
            let pawn = corr.table[side(&white)][pawn_index(&white)] / GRAIN;
            assert_eq!(corr.correction(&other_pawns), 2 * pawn);
            assert_eq!(corr.correction(&same_pawns), pawn);
        }
    }
}

#[cfg(all(test, feature = "corrhist-nonpawn"))]
mod nonpawn_tests {
    use super::*;

    #[test]
    fn switched_off_it_reads_and_learns_like_the_pawn_table() {
        let board: Board = START.parse().expect("fen");
        let mut off = CorrectionHistory::new();
        assert!(!off.nonpawn());
        for _ in 0..50 {
            off.update(&board, 10, 40, 0);
        }
        let pawn = off.table[side(&board)][pawn_index(&board)] / GRAIN;
        assert_eq!(off.correction(&board), pawn);
        assert!(off
            .nonpawn
            .iter()
            .all(|t| t.iter().all(|row| row.iter().all(|&v| v == 0))));
        off.set_nonpawn(true);
        assert_eq!(off.correction(&board), 0, "switching clears the tables");
    }

    const START: &str = "4k3/8/8/8/8/8/8/1N2K3 w - - 0 1";

    fn board(fen: &str) -> Board {
        fen.parse().expect("legal FEN")
    }

    #[test]
    fn key_separates_colours_types_king_squares_and_ignores_pawns() {
        let start = board(START);
        let pawn = board("4k3/8/8/8/8/8/4P3/1N2K3 w - - 0 1");
        let knight = board("4k3/8/8/8/8/2N5/8/4K3 w - - 0 1");
        let bishop = board("4k3/8/8/8/8/8/8/1B2K3 w - - 0 1");
        let white_king = board("4k3/8/8/8/8/8/8/1N1K4 w - - 0 1");
        let black_king = board("3k4/8/8/8/8/8/8/1N2K3 w - - 0 1");
        for color in [Color::White, Color::Black] {
            assert_eq!(nonpawn_index(&start, color), nonpawn_index(&pawn, color));
        }
        for other in [&knight, &bishop, &white_king] {
            assert_ne!(
                nonpawn_index(&start, Color::White),
                nonpawn_index(other, Color::White)
            );
            assert_eq!(
                nonpawn_index(&start, Color::Black),
                nonpawn_index(other, Color::Black)
            );
        }
        assert_eq!(
            nonpawn_index(&start, Color::White),
            nonpawn_index(&black_king, Color::White)
        );
        assert_ne!(
            nonpawn_index(&start, Color::Black),
            nonpawn_index(&black_king, Color::Black)
        );
    }

    #[test]
    fn lookups_are_independent_by_piece_colour_and_side_to_move() {
        let start = board(START);
        let black_turn = board("4k3/8/8/8/8/8/8/1N2K3 b - - 0 1");
        let moved_white = board("4k3/8/8/8/8/2N5/8/4K3 w - - 0 1");
        let moved_black = board("3k4/8/8/8/8/8/8/1N2K3 w - - 0 1");
        let mut corr = test_history();
        corr.nonpawn[0][side(&start)][nonpawn_index(&start, Color::White)] = 3 * GRAIN;
        corr.nonpawn[1][side(&start)][nonpawn_index(&start, Color::Black)] = 5 * GRAIN;
        assert_eq!(corr.correction(&start), 8);
        assert_eq!(corr.correction(&black_turn), 0);
        assert_eq!(corr.correction(&moved_white), 5);
        assert_eq!(corr.correction(&moved_black), 3);
    }

    #[test]
    fn update_uses_the_pawn_formula_in_each_component_and_truncates_per_component() {
        let b = board(START);
        let mut corr = test_history();
        corr.update(&b, 15, 16, 0);
        assert_eq!(corr.table[side(&b)][pawn_index(&b)], GRAIN);
        for (i, color) in [Color::White, Color::Black].into_iter().enumerate() {
            assert_eq!(corr.nonpawn[i][side(&b)][nonpawn_index(&b, color)], GRAIN);
        }
        assert_eq!(corr.correction(&b), 3);
        corr.clear();
        corr.update(&b, 15, -16, 0);
        assert_eq!(corr.correction(&b), -3);
    }

    #[test]
    fn every_nonpawn_update_matches_the_unchanged_pawn_math() {
        let b = board(START);
        for depth in [-10, 0, 1, 7, 15, 64] {
            let mut corr = test_history();
            for score in [-10_000, -100, -1, 0, 1, 16, 100, 10_000] {
                corr.update(&b, depth, score, 0);
                let expected = corr.table[side(&b)][pawn_index(&b)];
                for (i, color) in [Color::White, Color::Black].into_iter().enumerate() {
                    assert_eq!(
                        corr.nonpawn[i][side(&b)][nonpawn_index(&b, color)],
                        expected
                    );
                }
            }
        }
    }

    #[test]
    fn clear_resets_both_side_to_move_banks_and_all_three_tables() {
        let white = board(START);
        let black = board("4k3/8/8/8/8/8/8/1N2K3 b - - 0 1");
        let mut corr = test_history();
        corr.update(&white, 15, 16, 0);
        corr.update(&black, 15, -16, 0);
        assert_eq!(corr.correction(&white), 3);
        assert_eq!(corr.correction(&black), -3);
        corr.clear();
        assert_eq!(corr.correction(&white), 0);
        assert_eq!(corr.correction(&black), 0);
    }
}
