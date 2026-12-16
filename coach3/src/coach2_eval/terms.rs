//! Default Coach2 component semantics,including documented compatibility quirks.
use cozy_chess::{Board, Color, Piece, Square};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KingTerms {
    pub castled: i32,
    pub pawn_shield: i32,
    pub safety: i32,
    pub mop_up: i32,
    pub total: i32,
}

/// JavaScript Math.round blends signed halves toward positive infinity.
pub fn taper_js(midgame: i32, endgame: i32, phase: i32) -> i32 {
    assert!((0..=24).contains(&phase));
    let n = i64::from(midgame) * i64::from(phase) + i64::from(endgame) * i64::from(24 - phase);
    ((n + 12).div_euclid(24)) as i32
}
fn king(board: &Board, color: Color) -> usize {
    board
        .colored_pieces(color, Piece::King)
        .into_iter()
        .next()
        .expect("legal king") as usize
}
fn count(board: &Board, color: Color, piece: Piece) -> i32 {
    board.colored_pieces(color, piece).len() as i32
}
fn castled(board: &Board, color: Color) -> bool {
    let square = king(board, color);
    let rank = if color == Color::White { 0 } else { 7 };
    square == rank * 8 + 2 || square == rank * 8 + 6
}
fn shield(board: &Board, color: Color) -> i32 {
    if !castled(board, color) {
        return 0;
    }
    let square = king(board, color);
    let file = if square % 8 == 6 { 5 } else { 1 };
    let (home, advanced) = if color == Color::White {
        (1, 2)
    } else {
        (6, 5)
    };
    let pawns = board.colored_pieces(color, Piece::Pawn);
    let mut score = 0;
    for offset in 0..3 {
        if pawns.has(Square::ALL[home * 8 + file + offset]) {
            continue;
        }
        score += if pawns.has(Square::ALL[advanced * 8 + file + offset]) {
            -3
        } else {
            -6
        };
    }
    score
}
pub fn bishop_pair(board: &Board, phase: i32) -> i32 {
    let units = i32::from(count(board, Color::White, Piece::Bishop) >= 2)
        - i32::from(count(board, Color::Black, Piece::Bishop) >= 2);
    units * taper_js(45, 54, phase)
}
fn mop_up(board: &Board) -> i32 {
    let white_bare = board.colors(Color::White).len() == 1;
    let black_bare = board.colors(Color::Black).len() == 1;
    if white_bare == black_bare {
        return 0;
    }
    let strong = if white_bare {
        Color::Black
    } else {
        Color::White
    };
    if count(board, strong, Piece::Rook) + count(board, strong, Piece::Queen) == 0 {
        return 0;
    }
    let weak = king(board, !strong);
    let winner = king(board, strong);
    let (wf, wr) = ((weak % 8) as i32, (weak / 8) as i32);
    let (sf, sr) = ((winner % 8) as i32, (winner / 8) as i32);
    let edge = (2 * wf - 7).abs() + (2 * wr - 7).abs();
    let distance = (wf - sf).abs() + (wr - sr).abs();
    let magnitude = 4 * edge + 8 * (14 - distance);
    if white_bare {
        -magnitude
    } else {
        magnitude
    }
}
pub fn king_terms(board: &Board, phase: i32) -> KingTerms {
    let pawn_shield = taper_js(
        shield(board, Color::White) - shield(board, Color::Black),
        0,
        phase,
    );
    let mop_up = mop_up(board);
    // The released default has four zero king-safety scalars;castled is a legacy zero field.
    KingTerms {
        castled: 0,
        pawn_shield,
        safety: 0,
        mop_up,
        total: pawn_shield + mop_up,
    }
}
fn npm(board: &Board, color: Color) -> i32 {
    count(board, color, Piece::Knight) * 300
        + count(board, color, Piece::Bishop) * 310
        + count(board, color, Piece::Rook) * 500
        + count(board, color, Piece::Queen) * 900
}
fn square_color(square: usize) -> usize {
    (square % 8 + square / 8) % 2
}
/// Scale the full White-relative raw total,not a partial component sum.
pub fn endgame_scale(board: &Board, raw_total: i32) -> i32 {
    if raw_total == 0 {
        return 64;
    }
    let strong = if raw_total > 0 {
        Color::White
    } else {
        Color::Black
    };
    let weak = !strong;
    let strong_npm = npm(board, strong);
    let weak_npm = npm(board, weak);
    let pawns = board.colored_pieces(strong, Piece::Pawn);
    if pawns.is_empty() {
        if weak_npm == 0
            && count(board, weak, Piece::Pawn) == 0
            && count(board, strong, Piece::Knight) == 2
            && strong_npm == 600
        {
            return 0;
        }
        if strong_npm - weak_npm < 400 {
            return 8;
        }
    }
    if !pawns.is_empty()
        && count(board, strong, Piece::Bishop) == 1
        && count(board, strong, Piece::Knight) == 0
        && count(board, strong, Piece::Rook) == 0
        && count(board, strong, Piece::Queen) == 0
        && weak_npm == 0
        && count(board, weak, Piece::Pawn) == 0
    {
        let first = pawns.into_iter().next().unwrap() as usize;
        let file = first % 8;
        if (file == 0 || file == 7) && pawns.into_iter().all(|square| square as usize % 8 == file) {
            let promotion = if strong == Color::White {
                56 + file
            } else {
                file
            };
            let bishop = board
                .colored_pieces(strong, Piece::Bishop)
                .into_iter()
                .next()
                .unwrap() as usize;
            let weak_king = king(board, weak);
            let distance = (weak_king % 8)
                .abs_diff(promotion % 8)
                .max((weak_king / 8).abs_diff(promotion / 8));
            if square_color(bishop) != square_color(promotion) && distance <= 1 {
                return 0;
            }
        }
    }
    if count(board, strong, Piece::Bishop) == 1 && count(board, weak, Piece::Bishop) == 1 {
        let a = board
            .colored_pieces(strong, Piece::Bishop)
            .into_iter()
            .next()
            .unwrap() as usize;
        let b = board
            .colored_pieces(weak, Piece::Bishop)
            .into_iter()
            .next()
            .unwrap() as usize;
        if square_color(a) != square_color(b) {
            return if strong_npm == 310 && weak_npm == 310 {
                32
            } else {
                48
            };
        }
    }
    64
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn js_signed_half_rounding_is_distinct_from_symmetric_rounding() {
        for (n, value) in [
            (-36, -1),
            (-13, -1),
            (-12, 0),
            (-11, 0),
            (11, 0),
            (12, 1),
            (36, 2),
        ] {
            assert_eq!(taper_js(n, 0, 1), value);
        }
        for phase in 0..=24 {
            assert_eq!(taper_js(i32::MIN, i32::MIN, phase), i32::MIN);
            assert_eq!(taper_js(i32::MAX, i32::MAX, phase), i32::MAX);
        }
    }
    #[test]
    fn shield_rounding_preserves_the_reported_compatibility_asymmetry() {
        let a: Board = "4k3/8/8/8/8/8/r7/2K5 b - - 3 2".parse().unwrap();
        let b: Board = "2k5/R7/8/8/8/8/8/4K3 w - - 3 2".parse().unwrap();
        assert_eq!(king_terms(&a, 2).pawn_shield, -1);
        assert_eq!(king_terms(&b, 2).pawn_shield, 2);
    }
    #[test]
    fn same_colour_promoted_bishops_get_the_released_static_pair_bonus() {
        let board: Board = "1B2k3/8/8/8/8/8/8/2B1K3 b - - 0 1".parse().unwrap();
        assert_eq!(bishop_pair(&board, 2), 53);
        assert_eq!(endgame_scale(&board, 656), 64);
    }
    #[test]
    fn scaling_retains_wrong_bishop_defender_pawn_and_opposite_bishop_queen_cases() {
        let wrong: Board = "7k/7P/5KB1/8/8/8/8/8 w - - 0 1".parse().unwrap();
        assert_eq!(endgame_scale(&wrong, 100), 0);
        let defender: Board = "7k/6p1/6KP/5B2/8/8/8/8 w - - 0 1".parse().unwrap();
        assert_eq!(endgame_scale(&defender, 100), 64);
        let queen: Board = "4k3/8/8/8/8/3b4/8/2BQK3 w - - 0 1".parse().unwrap();
        assert_eq!(endgame_scale(&queen, 860), 48);
        assert_eq!(endgame_scale(&queen, 0), 64);
    }
}
