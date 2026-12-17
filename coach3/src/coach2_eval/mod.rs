//! Isolated released-Coach2 evaluation foundation, not the playing evaluator.
mod full;
mod tables;
mod terms;
pub use full::{
    evaluate, evaluate_with_piece_squares, passed_pawn_squares, CastlingUrgency, FullEvaluation,
    Opening, Pawns, Position, Tactics,
};
pub use terms::{
    bishop_pair, bishop_pair_counted, endgame_scale, endgame_scale_counted, king_terms, mobility,
    taper_js, KingTerms, Mobility, PieceCounts, BISHOP_MOBILITY_WEIGHT, KNIGHT_MOBILITY_WEIGHT,
    QUEEN_MOBILITY_WEIGHT, ROOK_MOBILITY_WEIGHT,
};

use cozy_chess::{Board, Color, Piece};

pub use tables::{ENDGAME, MIDGAME};
pub const SOURCE: &str = "efc9907e55ab2f4550b71d1cc767c6eb3c0932dd";
pub const MATERIAL: [i32; 6] = [100, 300, 310, 500, 900, 0];
pub const PIECE_VALUES: [i32; 6] = [100, 300, 310, 500, 900, 30_000];
pub const PHASE_WEIGHT: [i32; 6] = [0, 1, 1, 2, 4, 0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Foundation {
    pub white_material: i32,
    pub black_material: i32,
    pub raw_material: i32,
    pub minor_imbalance: i32,
    pub material: i32,
    pub midgame: i32,
    pub endgame: i32,
    pub phase_units: i32,
    pub phase: i32,
    pub piece_squares: i32,
}

/// Coach2's sum-then-taper rounding, half away from zero.
pub fn taper_symmetric(midgame: i32, endgame: i32, phase: i32) -> i32 {
    assert!((0..=24).contains(&phase));
    let numerator =
        i64::from(midgame) * i64::from(phase) + i64::from(endgame) * i64::from(24 - phase);
    let magnitude = (numerator.abs() + 12) / 24;
    (if numerator < 0 { -magnitude } else { magnitude }) as i32
}

/// Static material/phase/PST only. The full Coach2 evaluation is not ported yet.
const fn build_piece_square_a8() -> [[[i32; 2]; 64]; 12] {
    let mut table = [[[0i32; 2]; 64]; 12];
    let mut code = 0;
    while code < 12 {
        let p = code % 6;
        let white = code < 6;
        let sign = if white { 1 } else { -1 };
        let mut square = 0;
        while square < 64 {
            // The same table index the full sum below picks for this piece on
            // released (a8 = 0) square `square`.
            let index = if white == (p != 0) {
                square ^ 56
            } else {
                square
            };
            table[code][square] = [
                sign * MIDGAME[p][index] as i32,
                sign * ENDGAME[p][index] as i32,
            ];
            square += 1;
        }
        code += 1;
    }
    table
}

/// Signed `[midgame, endgame]` piece-square contribution of one piece on a
/// released a8-numbered square; `code` is 0..=5 for White pawn..king and
/// 6..=11 for Black. Summing it over every piece gives `piece_square_sums`,
/// which lets a board keep the sums up to date move by move.
pub static PIECE_SQUARE_A8: [[[i32; 2]; 64]; 12] = build_piece_square_a8();

/// The released midgame and endgame piece-square sums, White-relative.
pub fn piece_square_sums(board: &Board) -> (i32, i32) {
    let (mut midgame, mut endgame) = (0, 0);
    for color in [Color::White, Color::Black] {
        let white = color == Color::White;
        let sign = if white { 1 } else { -1 };
        for piece in Piece::ALL {
            let p = piece as usize;
            for square in board.colored_pieces(color, piece) {
                let source_square = square as usize ^ 56;
                let index = if white == (piece != Piece::Pawn) {
                    source_square ^ 56
                } else {
                    source_square
                };
                midgame += sign * i32::from(MIDGAME[p][index]);
                endgame += sign * i32::from(ENDGAME[p][index]);
            }
        }
    }
    (midgame, endgame)
}

pub fn foundation(board: &Board) -> Foundation {
    foundation_with_piece_squares(board, piece_square_sums(board))
}

/// `foundation` given the board's midgame and endgame piece-square sums
/// (equal to `piece_square_sums(board)`; debug builds check it).
pub fn foundation_with_piece_squares(board: &Board, sums: (i32, i32)) -> Foundation {
    foundation_with_counts(board, sums, &PieceCounts::of(board))
}

/// `foundation_with_piece_squares` given the board's piece counts (equal to
/// `PieceCounts::of(board)`; debug builds check it).
pub fn foundation_with_counts(
    board: &Board,
    sums: (i32, i32),
    counts_in: &PieceCounts,
) -> Foundation {
    debug_assert_eq!(sums, piece_square_sums(board), "piece-square sum drift");
    debug_assert_eq!(*counts_in, PieceCounts::of(board), "piece count drift");
    let mut result = Foundation {
        white_material: 0,
        black_material: 0,
        raw_material: 0,
        minor_imbalance: 0,
        material: 0,
        midgame: 0,
        endgame: 0,
        phase_units: 0,
        phase: 0,
        piece_squares: 0,
    };
    let mut counts = [[0i32; 6]; 2];
    for color in [Color::White, Color::Black] {
        let white = color == Color::White;
        let sign = if white { 1 } else { -1 };
        for piece in Piece::ALL {
            let p = piece as usize;
            let count = counts_in.get(color, piece);
            counts[color as usize][p] = count;
            result.raw_material += sign * MATERIAL[p] * count;
            if white {
                result.white_material += MATERIAL[p] * count;
            } else {
                result.black_material += MATERIAL[p] * count;
            }
            result.phase_units += PHASE_WEIGHT[p] * count;
        }
    }
    (result.midgame, result.endgame) = sums;
    result.phase = result.phase_units.clamp(0, 24);
    result.piece_squares = taper_symmetric(result.midgame, result.endgame, result.phase);
    let w = counts[Color::White as usize];
    let b = counts[Color::Black as usize];
    let dm = w[Piece::Knight as usize] + w[Piece::Bishop as usize]
        - b[Piece::Knight as usize]
        - b[Piece::Bishop as usize];
    let dr = w[Piece::Rook as usize] - b[Piece::Rook as usize];
    let units = if dm <= -2 && dr >= 1 {
        -((-dm) / 2).min(dr)
    } else if dm >= 2 && dr <= -1 {
        (dm / 2).min(-dr)
    } else {
        0
    };
    let dp = w[Piece::Pawn as usize] - b[Piece::Pawn as usize];
    let pawn_units = if dm.abs() == 1
        && dr == 0
        && w[Piece::Queen as usize] == b[Piece::Queen as usize]
        && w[Piece::Queen as usize] > 0
    {
        if dm == -1 && (1..=2).contains(&dp) {
            -1
        } else if dm == 1 && (-2..=-1).contains(&dp) {
            1
        } else {
            0
        }
    } else {
        0
    };
    // The source rounds positive magnitudes before multiplying signed units.
    result.minor_imbalance = units * taper_symmetric(200, 20, result.phase)
        + pawn_units * taper_symmetric(100, 20, result.phase);
    result.material = result.raw_material + result.minor_imbalance;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn released_piece_codes_values_and_native_square_coordinates_are_explicit() {
        assert_eq!(
            Piece::ALL,
            [
                Piece::Pawn,
                Piece::Knight,
                Piece::Bishop,
                Piece::Rook,
                Piece::Queen,
                Piece::King
            ]
        );
        assert_eq!(cozy_chess::Square::A1 as usize, 0);
        assert_eq!(cozy_chess::Square::A8 as usize, 56);
        assert_eq!(MATERIAL, [100, 300, 310, 500, 900, 0]);
        assert_eq!(PIECE_VALUES, [100, 300, 310, 500, 900, 30000]);
        let start = foundation(&Board::default());
        assert_eq!((start.white_material, start.black_material), (3920, 3920));
        assert_eq!(
            (
                start.raw_material,
                start.material,
                start.phase,
                start.phase_units,
                start.piece_squares
            ),
            (0, 0, 24, 24, 0)
        );
    }

    #[test]
    fn sum_then_taper_is_odd_bounded_and_half_away_from_zero() {
        assert_eq!(taper_symmetric(12, 0, 1), 1);
        assert_eq!(taper_symmetric(-12, 0, 1), -1);
        assert_eq!(taper_symmetric(36, 0, 1), 2);
        assert_eq!(taper_symmetric(-36, 0, 1), -2);
        for mid in -100..=100 {
            for end in -100..=100 {
                for phase in 0..=24 {
                    let score = taper_symmetric(mid, end, phase);
                    assert_eq!(score, -taper_symmetric(-mid, -end, phase));
                    assert!((mid.min(end)..=mid.max(end)).contains(&score));
                }
            }
        }
        for phase in 0..=24 {
            assert_eq!(taper_symmetric(i32::MAX, i32::MAX, phase), i32::MAX);
            assert_eq!(taper_symmetric(i32::MIN, i32::MIN, phase), i32::MIN);
        }
    }

    #[test]
    fn promotion_phase_clamps_but_raw_units_are_preserved() {
        let b: Board = "4k3/qqqq4/8/8/8/8/QQQQ4/4K3 w - - 0 1".parse().unwrap();
        let p = foundation(&b);
        assert_eq!((p.phase_units, p.phase, p.raw_material), (32, 24, 0));
    }

    #[test]
    fn minor_exchange_and_minor_for_pawns_have_explicit_signed_corrections() {
        let b: Board = "r1bq4/ppp2kpp/2np1n2/2b1p3/4P3/2PP4/PP3PPP/RNBQR1K1 w - - 0 10"
            .parse()
            .unwrap();
        assert!(foundation(&b).minor_imbalance < 0);
        let b: Board = "8/5kpp/2n5/2b5/8/8/5PPP/4R1K1 w - - 0 40".parse().unwrap();
        assert!(foundation(&b).minor_imbalance < 0);
        let b: Board = "4k2q/8/8/8/8/8/PP6/2N1K2Q w - - 0 1".parse().unwrap();
        assert_eq!(foundation(&b).minor_imbalance, 0);
        let b: Board = "2n1k2q/8/8/8/8/8/PP6/4K2Q w - - 0 1".parse().unwrap();
        assert!(foundation(&b).minor_imbalance < 0);
    }
}
