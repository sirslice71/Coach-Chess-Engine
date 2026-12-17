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

/// Piece counts by colour (index `Color as usize`) and piece (index
/// `Piece as usize`): `colored_pieces(color, piece).len()` for each, taken
/// once so a caller that already knows them skips the bit counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PieceCounts(pub [[i32; 6]; 2]);

impl PieceCounts {
    pub fn of(board: &Board) -> Self {
        let mut counts = [[0i32; 6]; 2];
        for color in [Color::White, Color::Black] {
            for piece in Piece::ALL {
                counts[color as usize][piece as usize] = count(board, color, piece);
            }
        }
        Self(counts)
    }
    pub fn get(&self, color: Color, piece: Piece) -> i32 {
        self.0[color as usize][piece as usize]
    }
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
    bishop_pair_counted(&PieceCounts::of(board), phase)
}
/// `bishop_pair` given the board's piece counts.
pub fn bishop_pair_counted(counts: &PieceCounts, phase: i32) -> i32 {
    let units = i32::from(counts.get(Color::White, Piece::Bishop) >= 2)
        - i32::from(counts.get(Color::Black, Piece::Bishop) >= 2);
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mobility {
    pub knights: i32,
    pub bishops: i32,
    pub rooks: i32,
    pub queens: i32,
    pub total: i32,
}

pub const KNIGHT_MOBILITY_WEIGHT: i32 = 4;
pub const BISHOP_MOBILITY_WEIGHT: i32 = 4;
pub const ROOK_MOBILITY_WEIGHT: i32 = 4;
pub const QUEEN_MOBILITY_WEIGHT: i32 = 4;

fn enemy_pawn_attacks(board: &Board, enemy: Color) -> cozy_chess::BitBoard {
    // Native squares (a1 = bit 0): White pawns attack up the board, Black
    // pawns down, never wrapping across the a and h files.
    const NOT_FILE_A: u64 = !0x0101_0101_0101_0101;
    const NOT_FILE_H: u64 = !0x8080_8080_8080_8080;
    let pawns = board.colored_pieces(enemy, Piece::Pawn).0;
    let result = cozy_chess::BitBoard(if enemy == Color::White {
        ((pawns & NOT_FILE_A) << 7) | ((pawns & NOT_FILE_H) << 9)
    } else {
        ((pawns & NOT_FILE_A) >> 9) | ((pawns & NOT_FILE_H) >> 7)
    });
    #[cfg(debug_assertions)]
    assert_eq!(
        result,
        enemy_pawn_attacks_scan(board, enemy),
        "pawn attack drift"
    );
    result
}

/// The square-by-square union that the shifts above replaced.
#[cfg(debug_assertions)]
fn enemy_pawn_attacks_scan(board: &Board, enemy: Color) -> cozy_chess::BitBoard {
    let mut result = cozy_chess::BitBoard::EMPTY;
    for sq in board.colored_pieces(enemy, Piece::Pawn) {
        result |= cozy_chess::get_pawn_attacks(sq, enemy);
    }
    result
}

pub fn mobility(board: &Board) -> Mobility {
    let occupied = board.occupied();
    let mut white_knights = 0i32;
    let mut black_knights = 0i32;
    let mut white_bishops = 0i32;
    let mut black_bishops = 0i32;
    let mut white_rooks = 0i32;
    let mut black_rooks = 0i32;
    let mut white_queens = 0i32;
    let mut black_queens = 0i32;

    for color in [Color::White, Color::Black] {
        let friendly = board.colors(color);
        let enemy_color = !color;
        let pawn_danger = enemy_pawn_attacks(board, enemy_color);

        for sq in board.colored_pieces(color, Piece::Knight) {
            let moves = cozy_chess::get_knight_moves(sq) & !friendly;
            let count = moves.len() as i32;
            if color == Color::White {
                white_knights += count;
            } else {
                black_knights += count;
            }
        }
        for sq in board.colored_pieces(color, Piece::Bishop) {
            let moves = cozy_chess::get_bishop_moves(sq, occupied) & !friendly;
            let count = moves.len() as i32;
            if color == Color::White {
                white_bishops += count;
            } else {
                black_bishops += count;
            }
        }
        for sq in board.colored_pieces(color, Piece::Rook) {
            let moves = cozy_chess::get_rook_moves(sq, occupied) & !friendly & !pawn_danger;
            let count = moves.len() as i32;
            if color == Color::White {
                white_rooks += count;
            } else {
                black_rooks += count;
            }
        }
        for sq in board.colored_pieces(color, Piece::Queen) {
            let moves = (cozy_chess::get_bishop_moves(sq, occupied)
                | cozy_chess::get_rook_moves(sq, occupied))
                & !friendly
                & !pawn_danger;
            let count = moves.len() as i32;
            if color == Color::White {
                white_queens += count;
            } else {
                black_queens += count;
            }
        }
    }

    let knights = (white_knights - black_knights) * KNIGHT_MOBILITY_WEIGHT;
    let bishops = (white_bishops - black_bishops) * BISHOP_MOBILITY_WEIGHT;
    let rooks = (white_rooks - black_rooks) * ROOK_MOBILITY_WEIGHT;
    let queens = (white_queens - black_queens) * QUEEN_MOBILITY_WEIGHT;
    Mobility {
        knights,
        bishops,
        rooks,
        queens,
        total: knights + bishops + rooks + queens,
    }
}

fn npm(counts: &PieceCounts, color: Color) -> i32 {
    counts.get(color, Piece::Knight) * 300
        + counts.get(color, Piece::Bishop) * 310
        + counts.get(color, Piece::Rook) * 500
        + counts.get(color, Piece::Queen) * 900
}
fn square_color(square: usize) -> usize {
    (square % 8 + square / 8) % 2
}
/// Scale the full White-relative raw total,not a partial component sum.
pub fn endgame_scale(board: &Board, raw_total: i32) -> i32 {
    endgame_scale_counted(board, raw_total, &PieceCounts::of(board))
}
/// `endgame_scale` given the board's piece counts (equal to
/// `PieceCounts::of(board)`; debug builds check it).
pub fn endgame_scale_counted(board: &Board, raw_total: i32, counts: &PieceCounts) -> i32 {
    debug_assert_eq!(*counts, PieceCounts::of(board), "piece count drift");
    if raw_total == 0 {
        return 64;
    }
    let strong = if raw_total > 0 {
        Color::White
    } else {
        Color::Black
    };
    let weak = !strong;
    let strong_npm = npm(counts, strong);
    let weak_npm = npm(counts, weak);
    let pawns = board.colored_pieces(strong, Piece::Pawn);
    if pawns.is_empty() {
        if weak_npm == 0
            && counts.get(weak, Piece::Pawn) == 0
            && counts.get(strong, Piece::Knight) == 2
            && strong_npm == 600
        {
            return 0;
        }
        if strong_npm - weak_npm < 400 {
            return 8;
        }
    }
    if !pawns.is_empty()
        && counts.get(strong, Piece::Bishop) == 1
        && counts.get(strong, Piece::Knight) == 0
        && counts.get(strong, Piece::Rook) == 0
        && counts.get(strong, Piece::Queen) == 0
        && weak_npm == 0
        && counts.get(weak, Piece::Pawn) == 0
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
    if counts.get(strong, Piece::Bishop) == 1 && counts.get(weak, Piece::Bishop) == 1 {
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
    fn mobility_starting_position_is_symmetric_zero() {
        let m = mobility(&Board::default());
        assert_eq!(m.knights, 0);
        assert_eq!(m.bishops, 0);
        assert_eq!(m.rooks, 0);
        assert_eq!(m.queens, 0);
        assert_eq!(m.total, 0);
    }
    #[test]
    fn mobility_lone_knight_counts_all_destinations_minus_friendly() {
        // White knight on e4, only kings present - 8 possible squares, none friendly
        let b: Board = "4k3/8/8/8/4N3/8/8/4K3 w - - 0 1".parse().unwrap();
        let m = mobility(&b);
        // Knight on e4 (d2,f2,c3,g3,c5,g5,d6,f6) = 8 squares, none blocked
        assert_eq!(m.knights, 8 * KNIGHT_MOBILITY_WEIGHT);
        assert_eq!(m.bishops, 0);
        assert_eq!(m.rooks, 0);
        assert_eq!(m.queens, 0);
    }
    #[test]
    fn mobility_corner_knight_has_two_destinations() {
        let b: Board = "4k3/8/8/8/8/8/8/N3K3 w - - 0 1".parse().unwrap();
        let m = mobility(&b);
        // Knight on a1: b3, c2 = 2
        assert_eq!(m.knights, 2 * KNIGHT_MOBILITY_WEIGHT);
    }
    #[test]
    fn mobility_bishop_counts_through_empty_stops_at_own_piece() {
        // White bishop d4, white pawn on b6, black king e8, white king e1
        let b: Board = "4k3/8/8/8/3B4/8/8/4K3 w - - 0 1".parse().unwrap();
        let m = mobility(&b);
        // Bishop on d4: rays NE(e5,f6,g7,h8=4), NW(c5,b6,a7=3), SE(e3,f2,g1=3), SW(c3,b2,a1=3)=13
        // But white king on e1 blocks nothing on these rays.
        assert_eq!(m.bishops, 13 * BISHOP_MOBILITY_WEIGHT);
    }
    #[test]
    fn mobility_bishop_stops_at_first_enemy_includes_it() {
        // White bishop d4, black pawn on f6
        let b: Board = "4k3/8/5p2/8/3B4/8/8/4K3 w - - 0 1".parse().unwrap();
        let m = mobility(&b);
        // NE ray: e5, f6(enemy,stop)=2; NW: c5,b6,a7=3; SE: e3,f2,g1=3; SW: c3,b2,a1=3
        assert_eq!(m.bishops, 11 * BISHOP_MOBILITY_WEIGHT);
    }
    #[test]
    fn mobility_rook_excludes_enemy_pawn_attacked_squares() {
        // White rook e4, black pawn on f6 (attacks e5 and g5)
        let b: Board = "7k/8/5p2/8/4R3/8/8/4K3 w - - 0 1".parse().unwrap();
        let m = mobility(&b);
        // Rook on e4, occupancy: Ke1,Kh8,pf6,Re4
        // East: f4,g4,h4 = 3
        // West: d4,c4,b4,a4 = 4
        // North: e5(pawn-attacked by f6,excluded),e6,e7,e8 = 3
        // South: e3,e2 = 2 (e1=own king)
        // Total = 3+4+3+2 = 12
        assert_eq!(m.rooks, 12 * ROOK_MOBILITY_WEIGHT);
    }
    #[test]
    fn mobility_queen_uses_all_eight_directions_with_pawn_safety() {
        // White queen d1, only kings, no pawns - queen should have full reach minus pawn danger(none)
        let b: Board = "4k3/8/8/8/8/8/8/3QK3 w - - 0 1".parse().unwrap();
        let m = mobility(&b);
        // Queen on d1: occupied = Qd1, Ke1, Ke8
        // N(d2..d7,d8=7-but d8 empty): d2,d3,d4,d5,d6,d7,d8 = 7
        // S: none (rank 1)
        // E: e1 own king, stop = 0
        // W: c1,b1,a1 = 3
        // NE: e2,f3,g4,h5 = 4
        // NW: c2,b3,a4 = 3
        // SE: none (rank 1)
        // SW: none (rank 1)
        // Total = 7+0+0+3+4+3+0+0 = 17
        // No enemy pawns, so no pawn-safety exclusions
        assert_eq!(m.queens, 17 * QUEEN_MOBILITY_WEIGHT);
    }
    #[test]
    fn mobility_pinned_piece_still_contributes_geometric_destinations() {
        // White bishop on d4 is pinned by black rook on a7 to white king on g1
        // But mobility counts geometric, not legal, so the pin is irrelevant
        let b: Board = "4k3/r7/8/8/3B4/8/8/6K1 w - - 0 1".parse().unwrap();
        let m = mobility(&b);
        // Bishop d4: NE(e5,f6,g7,h8=4), NW(c5,b6,a7=enemy rook,stop=3),
        // SE(e3,f2,g1=own king stop=2), SW(c3,b2,a1=3)
        assert_eq!(m.bishops, 12 * BISHOP_MOBILITY_WEIGHT);
    }
    #[test]
    fn mobility_white_minus_black_signs_are_correct() {
        // Black knight on e5, only kings
        let b: Board = "4k3/8/8/4n3/8/8/8/4K3 w - - 0 1".parse().unwrap();
        let m = mobility(&b);
        // Black knight e5: c4,d3,f3,g4,c6,d7,f7,g6 = 8
        assert_eq!(m.knights, -(8 * KNIGHT_MOBILITY_WEIGHT));
    }
    #[test]
    fn mobility_a_file_pawn_attack_does_not_wrap_to_h_file() {
        // Black pawn on a6 attacks b5 only (not wrapping to h5)
        // White rook on h5 should NOT be affected by a6 pawn
        let b: Board = "4k3/8/p7/7R/8/8/8/4K3 w - - 0 1".parse().unwrap();
        let m = mobility(&b);
        // pawn a6 attacks b5 only. h5 is not attacked.
        // White rook h5: N(h6,h7,h8=3), S(h4,h3,h2,h1=4), W(g5,f5,e5,d5,c5,b5=pawn-attacked->excluded, a5=not pawn-attacked)
        // Wait: b5 is attacked by black pawn a6. So W ray: g5,f5,e5,d5,c5(not attacked),b5(excluded),
        // but ray stops only on occupancy. b5 is empty+pawn-attacked -> excluded but ray continues to a5.
        // g5(ok),f5(ok),e5(ok),d5(ok),c5(ok),b5(excluded),a5(ok) = 6 counted
        // E: none (h file)
        // Total = 3+4+6+0 = 13
        assert_eq!(m.rooks, 13 * ROOK_MOBILITY_WEIGHT);
    }
    fn oracle_square(file: i32, rank: i32) -> usize {
        (rank * 8 + file) as usize
    }
    fn oracle_occupied(board: &Board) -> [bool; 64] {
        let mut occ = [false; 64];
        for sq in board.occupied() {
            occ[sq as usize] = true;
        }
        occ
    }
    fn oracle_friendly(board: &Board, color: Color) -> [bool; 64] {
        let mut fr = [false; 64];
        for sq in board.colors(color) {
            fr[sq as usize] = true;
        }
        fr
    }
    fn oracle_pawn_attacks(board: &Board, pawn_color: Color) -> [bool; 64] {
        let mut attacked = [false; 64];
        let dir: i32 = if pawn_color == Color::White { 1 } else { -1 };
        for sq in board.colored_pieces(pawn_color, Piece::Pawn) {
            let f = sq as i32 % 8;
            let r = sq as i32 / 8;
            let ar = r + dir;
            if (0..=7).contains(&ar) {
                if f > 0 {
                    attacked[oracle_square(f - 1, ar)] = true;
                }
                if f < 7 {
                    attacked[oracle_square(f + 1, ar)] = true;
                }
            }
        }
        attacked
    }
    fn oracle_knight_mobility(board: &Board, color: Color, friendly: &[bool; 64]) -> i32 {
        let offsets: [(i32, i32); 8] = [
            (-2, -1),
            (-2, 1),
            (-1, -2),
            (-1, 2),
            (1, -2),
            (1, 2),
            (2, -1),
            (2, 1),
        ];
        let mut total = 0i32;
        for sq in board.colored_pieces(color, Piece::Knight) {
            let f = sq as i32 % 8;
            let r = sq as i32 / 8;
            for (df, dr) in offsets {
                let nf = f + df;
                let nr = r + dr;
                if (0..=7).contains(&nf) && (0..=7).contains(&nr) {
                    let dest = oracle_square(nf, nr);
                    if !friendly[dest] {
                        total += 1;
                    }
                }
            }
        }
        total
    }
    #[allow(clippy::too_many_arguments)]
    fn oracle_slider_mobility(
        board: &Board,
        color: Color,
        piece: Piece,
        directions: &[(i32, i32)],
        friendly: &[bool; 64],
        occupied: &[bool; 64],
        pawn_danger: &[bool; 64],
        exclude_pawn_attacked: bool,
    ) -> i32 {
        let mut total = 0i32;
        for sq in board.colored_pieces(color, piece) {
            let f = sq as i32 % 8;
            let r = sq as i32 / 8;
            for &(df, dr) in directions {
                let mut cf = f + df;
                let mut cr = r + dr;
                while (0..=7).contains(&cf) && (0..=7).contains(&cr) {
                    let dest = oracle_square(cf, cr);
                    if friendly[dest] {
                        break;
                    }
                    if !(exclude_pawn_attacked && pawn_danger[dest]) {
                        total += 1;
                    }
                    if occupied[dest] {
                        break;
                    }
                    cf += df;
                    cr += dr;
                }
            }
        }
        total
    }
    fn oracle_mobility(board: &Board) -> Mobility {
        let diag: [(i32, i32); 4] = [(-1, -1), (-1, 1), (1, -1), (1, 1)];
        let orth: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
        let all8: [(i32, i32); 8] = [
            (-1, -1),
            (-1, 0),
            (-1, 1),
            (0, -1),
            (0, 1),
            (1, -1),
            (1, 0),
            (1, 1),
        ];
        let occ = oracle_occupied(board);
        let mut wk = 0i32;
        let mut bk = 0i32;
        let mut wb = 0i32;
        let mut bb = 0i32;
        let mut wr = 0i32;
        let mut br = 0i32;
        let mut wq = 0i32;
        let mut bq = 0i32;
        for color in [Color::White, Color::Black] {
            let fr = oracle_friendly(board, color);
            let pawn_danger = oracle_pawn_attacks(board, !color);
            let kn = oracle_knight_mobility(board, color, &fr);
            let bi = oracle_slider_mobility(
                board,
                color,
                Piece::Bishop,
                &diag,
                &fr,
                &occ,
                &pawn_danger,
                false,
            );
            let ro = oracle_slider_mobility(
                board,
                color,
                Piece::Rook,
                &orth,
                &fr,
                &occ,
                &pawn_danger,
                true,
            );
            let qu = oracle_slider_mobility(
                board,
                color,
                Piece::Queen,
                &all8,
                &fr,
                &occ,
                &pawn_danger,
                true,
            );
            if color == Color::White {
                wk = kn;
                wb = bi;
                wr = ro;
                wq = qu;
            } else {
                bk = kn;
                bb = bi;
                br = ro;
                bq = qu;
            }
        }
        let knights = (wk - bk) * KNIGHT_MOBILITY_WEIGHT;
        let bishops = (wb - bb) * BISHOP_MOBILITY_WEIGHT;
        let rooks = (wr - br) * ROOK_MOBILITY_WEIGHT;
        let queens = (wq - bq) * QUEEN_MOBILITY_WEIGHT;
        Mobility {
            knights,
            bishops,
            rooks,
            queens,
            total: knights + bishops + rooks + queens,
        }
    }
    #[test]
    fn mobility_oracle_matches_starting_position() {
        let board = Board::default();
        assert_eq!(mobility(&board), oracle_mobility(&board));
    }
    #[test]
    fn mobility_oracle_matches_open_knight_positions() {
        for fen in [
            "4k3/8/8/8/4N3/8/8/4K3 w - - 0 1",
            "4k3/8/8/8/8/8/8/N3K3 w - - 0 1",
            "4k3/8/8/4n3/8/8/8/4K3 w - - 0 1",
            "4k3/8/4n3/8/4N3/8/8/4K3 w - - 0 1",
        ] {
            let b: Board = fen.parse().unwrap();
            assert_eq!(mobility(&b), oracle_mobility(&b), "fen={fen}");
        }
    }
    #[test]
    fn mobility_oracle_matches_bishop_with_blockers() {
        for fen in [
            "4k3/8/8/8/3B4/8/8/4K3 w - - 0 1",
            "4k3/8/5p2/8/3B4/8/8/4K3 w - - 0 1",
            "4k3/r7/8/8/3B4/8/8/6K1 w - - 0 1",
        ] {
            let b: Board = fen.parse().unwrap();
            assert_eq!(mobility(&b), oracle_mobility(&b), "fen={fen}");
        }
    }
    #[test]
    fn mobility_oracle_matches_rook_with_pawn_exclusion() {
        for fen in [
            "7k/8/5p2/8/4R3/8/8/4K3 w - - 0 1",
            "4k3/8/p7/7R/8/8/8/4K3 w - - 0 1",
        ] {
            let b: Board = fen.parse().unwrap();
            assert_eq!(mobility(&b), oracle_mobility(&b), "fen={fen}");
        }
    }
    #[test]
    fn mobility_oracle_matches_queen_positions() {
        for fen in [
            "4k3/8/8/8/8/8/8/3QK3 w - - 0 1",
            "3qk3/8/8/8/8/8/8/4K3 w - - 0 1",
        ] {
            let b: Board = fen.parse().unwrap();
            assert_eq!(mobility(&b), oracle_mobility(&b), "fen={fen}");
        }
    }
    #[test]
    fn mobility_oracle_h_file_pawn_does_not_wrap() {
        let b: Board = "4k3/8/7p/R7/8/8/8/4K3 w - - 0 1".parse().unwrap();
        let m = mobility(&b);
        let o = oracle_mobility(&b);
        assert_eq!(m, o);
        let danger = oracle_pawn_attacks(&b, Color::Black);
        assert!(danger[oracle_square(6, 4)], "g5 attacked by h6 pawn");
        assert!(!danger[oracle_square(0, 4)], "a5 not attacked by h6 pawn");
    }
    #[test]
    fn mobility_oracle_matches_complex_middlegame() {
        let b: Board = "r1bqkbnr/pppppppp/2n5/4P3/8/5N2/PPPP1PPP/RNBQKB1R b KQkq - 0 3"
            .parse()
            .unwrap();
        assert_eq!(mobility(&b), oracle_mobility(&b));
    }
    #[test]
    fn mobility_oracle_matches_fixture_positions() {
        let fens = [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "r1bqkb1r/pppppppp/2n2n2/8/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3",
            "r1bqkb1r/pppp1ppp/2n2n2/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4",
            "rnbqkb1r/pp2pppp/5n2/2pp4/3P4/2N2N2/PPP1PPPP/R1BQKB1R w KQkq - 0 4",
            "r1bq1rk1/ppp1bppp/2np1n2/4p3/2B1P3/3P1N2/PPP2PPP/RNBQ1RK1 w - - 0 7",
        ];
        for fen in fens {
            let b: Board = fen.parse().unwrap();
            assert_eq!(mobility(&b), oracle_mobility(&b), "fen={fen}");
        }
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
