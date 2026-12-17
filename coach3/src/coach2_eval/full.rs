//! Remaining released Coach2 hand-crafted evaluation terms (opening, position,
//! pawn structure, tactics) and the full White-relative total.
//!
//! This is a deliberately literal port of js/engine/evaluation.js,
//! js/engine/trappedrook.js and js/engine/attack.js at efc9907 (v2.0.0).
//! It works on the released a8=0 square numbering with signed piece codes so
//! each helper can be checked line by line against the source. Released
//! compatibility quirks are kept on purpose and are documented next to the
//! code that reproduces them (passer detection compares raw square indices,
//! defender pawn-attack geometry has no file guard). Floating-point
//! expressions follow the source's operation order and use JavaScript
//! Math.round semantics so rounding ties match.
//!
//! Isolated behind the coach2-eval feature; not called by playing search.
use super::terms::{
    bishop_pair_counted, endgame_scale_counted, king_terms, mobility, taper_js, KingTerms,
    Mobility, PieceCounts,
};
use super::{foundation_with_counts, piece_square_sums, taper_symmetric, Foundation};
use cozy_chess::{BitBoard, Board, Color, Piece};

// Released evalconstants.js defaults.
const DEVELOP_MINOR: i32 = 10;
const PREMATURE_KNIGHT: i32 = 8;
const DEVELOPMENT_COMPLETE: i32 = 20;
const QUEEN_DISCIPLINE: i32 = -18;
const EARLY_ROOK: i32 = -15;
const CONNECTED_ROOKS: i32 = 15;
const CENTER_PAWN: i32 = 16;
const CASTLING_PARTIAL: i32 = -4;
const CASTLING_READY: i32 = -8;
const CASTLING_COMPLETE: i32 = 18;
const CASTLING_ABORTED: i32 = -60;
const CASTLE_FIX_WING: i32 = -15;
const CASTLE_FIX_DISPLACED: i32 = -30;
const ROOK_OPEN_FILE: i32 = 8;
const ROOK_HALF_OPEN_FILE: i32 = 4;
const KING_BLOCKS_ROOK: i32 = -12;
const ROOK_ON_SEVENTH: i32 = 16;
const THREAT_PAWN_ON_MINOR: i32 = 32;
const THREAT_PAWN_ON_ROOK: i32 = 43;
const THREAT_PAWN_ON_QUEEN: i32 = 48;
const KNIGHT_OUTPOST: i32 = 21;
const BISHOP_OUTPOST: i32 = 10;
const ROOK_BEHIND_PASSER: i32 = 7;
const ROOK_BEHIND_PASSER_EG_EXTRA: i32 = 7;
const HANGING_KNIGHT: i32 = -10;
const HANGING_BISHOP: i32 = -10;
const HANGING_ROOK: i32 = -16;
const HANGING_QUEEN: i32 = -24;
const CONNECTED_PAWN: i32 = 8;
const ISOLATED_PAWN: i32 = -12;
const DOUBLED_PAWN: i32 = -10;
const PASSED_PAWN_BY_RANK_MG: [i32; 8] = [0, 0, 4, 6, 10, 16, 26, 40];
const PASSED_PAWN_BY_RANK_EG: [i32; 8] = [0, 0, 10, 18, 30, 50, 90, 140];
const PROMOTION_DANGER_BY_RANK_MG: [i32; 8] = [0, 0, 0, 0, 0, 12, 28, 52];
const PROMOTION_DANGER_BY_RANK_EG: [i32; 8] = [0, 0, 0, 0, 0, 20, 42, 80];
const PROMOTION_PATH_CLEAR: i32 = 5;
const PROMOTION_FRONT_CONTROL: i32 = 8;
const PROMOTION_SQUARE_CONTROL: i32 = 10;
const PROMOTION_FRONT_CONTESTED: i32 = -4;
const PROMOTION_SQUARE_CONTESTED: i32 = -8;
const PROMOTION_ENEMY_KING_NEAR: i32 = -8;
const PROMOTION_ENEMY_KNIGHT_OFFSIDE: i32 = 16;
const STOPPER_BLOCKADE: i32 = 30;
const STOPPER_FRONT_CONTROL: i32 = 40;
const STOPPER_SECOND_CONTROL: i32 = 24;
const STOPPER_ATTACKS_PAWN: i32 = 18;
const STOPPER_HEAVY_SETUP: i32 = 12;
const STOPPER_FAKE_PROMOTION_CONTROL: i32 = 52;
const CONNECTED_PASSED_PAWN: i32 = 12;
const PROTECTED_PASSED_PAWN: i32 = 10;
const KING_SUPPORTS_PASSED_PAWN: i32 = 18;
const PASSED_PAWN_BLOCKED: i32 = -10;
const PASSED_PAWN_BLOCKED_BY_KING: i32 = -18;
const PASSED_PAWN_ADVANCE_MG: i32 = 0;
const PASSED_PAWN_ADVANCE_EG: i32 = 8;
const PASSED_PAWN_DISTANT_KING_MG: i32 = 0;
const PASSED_PAWN_DISTANT_KING_EG: i32 = 8;
const PASSED_PAWN_DISTANT_KING_FREE: i32 = 2;
const LONE_RUNNER_ENDGAME: i32 = -12;
const LONE_RUNNER_MIN_ADVANCEMENT: i32 = 6;
const LONE_RUNNER_PHASE_MAX: i32 = 10;
// trappedrook.js defaults.
const TRAPPED_ROOK_MG: i32 = 52;
const TRAPPED_ROOK_EG: i32 = 10;
const TRAPPED_ROOK_MAX_MOB: i32 = 3;
// Released default: stopper cap on, fraction 1.
const STOPPER_CAP_FRACTION: f64 = 1.0;

const WP: i8 = 1;
const WN: i8 = 2;
const WB: i8 = 3;
const WR: i8 = 4;
const WQ: i8 = 5;
const WK: i8 = 6;
const BP: i8 = -1;
const BN: i8 = -2;
const BB: i8 = -3;
const BR: i8 = -4;
const BQ: i8 = -5;
const BK: i8 = -6;

/// JavaScript Math.round: nearest integer, ties toward positive infinity.
fn js_round(x: f64) -> i32 {
    let floor = x.floor();
    (if x - floor >= 0.5 { floor + 1.0 } else { floor }) as i32
}

/// Released board view: index 0 = a8, 63 = h1, signed piece codes.
struct Js {
    sq: [i8; 64],
    /// Piece lists packed into one buffer (no heap allocation per evaluation):
    /// list k = side * 6 + (piece code - 1), side 0 = White, holds
    /// list_squares[list_start[k]..list_start[k + 1]] in ascending a8-index order.
    list_squares: [i32; 64],
    list_start: [u8; 13],
    king: [i32; 2],
    /// Native cozy-chess bitboards of the same position, for attack lookups.
    colors: [BitBoard; 2],
    pieces: [BitBoard; 6],
    occupied: BitBoard,
    /// Pawns of each side as bits in the released a8 numbering (bit i = square i).
    pawn_bits: [u64; 2],
    white_king_side: bool,
    white_queen_side: bool,
    black_king_side: bool,
    black_queen_side: bool,
    phase: i32,
}

/// Bits (a8 numbering) of files `file - 1 ..= file + 1`.
const fn adjacent_files_mask(file: i32) -> u64 {
    let mut mask = 0u64;
    let mut f = file - 1;
    while f <= file + 1 {
        if f >= 0 && f < 8 {
            mask |= 0x0101_0101_0101_0101u64 << f;
        }
        f += 1;
    }
    mask
}

const fn build_adjacent_files() -> [u64; 8] {
    let mut table = [0u64; 8];
    let mut file = 0;
    while file < 8 {
        table[file as usize] = adjacent_files_mask(file);
        file += 1;
    }
    table
}

const ADJACENT_FILES: [u64; 8] = build_adjacent_files();

fn side(white: bool) -> usize {
    usize::from(!white)
}

impl Js {
    fn new(board: &Board, phase: i32) -> Self {
        // Fill the mailbox and the piece lists from the bitboards. Flipping a
        // native bitboard's bytes turns bit i into released a8 square i, so
        // walking the set bits upward visits each list in ascending a8 order.
        let mut sq = [0i8; 64];
        let mut king = [0i32; 2];
        let mut list_squares = [0i32; 64];
        let mut list_start = [0u8; 13];
        let mut filled = 0u8;
        for color in [Color::White, Color::Black] {
            let white = color == Color::White;
            for piece in Piece::ALL {
                let code = piece as i8 + 1;
                let signed = if white { code } else { -code };
                let mut bits = board.colored_pieces(color, piece).0.swap_bytes();
                while bits != 0 {
                    let index = bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    sq[index] = signed;
                    list_squares[filled as usize] = index as i32;
                    filled += 1;
                    if piece == Piece::King {
                        king[side(white)] = index as i32;
                    }
                }
                list_start[side(white) * 6 + piece as usize + 1] = filled;
            }
        }
        #[cfg(debug_assertions)]
        {
            let (scan_sq, scan_squares, scan_start, scan_king) = Self::lists_scan(board);
            debug_assert_eq!(sq, scan_sq);
            debug_assert_eq!(list_squares, scan_squares);
            debug_assert_eq!(list_start, scan_start);
            debug_assert_eq!(king, scan_king);
        }
        let white = board.castle_rights(Color::White);
        let black = board.castle_rights(Color::Black);
        Self {
            sq,
            list_squares,
            list_start,
            king,
            colors: [board.colors(Color::White), board.colors(Color::Black)],
            pieces: Piece::ALL.map(|piece| board.pieces(piece)),
            occupied: board.occupied(),
            pawn_bits: [
                board
                    .colored_pieces(Color::White, Piece::Pawn)
                    .0
                    .swap_bytes(),
                board
                    .colored_pieces(Color::Black, Piece::Pawn)
                    .0
                    .swap_bytes(),
            ],
            white_king_side: white.short.is_some(),
            white_queen_side: white.long.is_some(),
            black_king_side: black.short.is_some(),
            black_queen_side: black.long.is_some(),
            phase,
        }
    }
    /// The literal square-by-square build that `new` replaced; debug builds
    /// check the bitboard build against it.
    #[cfg(debug_assertions)]
    #[allow(clippy::type_complexity)]
    fn lists_scan(board: &Board) -> ([i8; 64], [i32; 64], [u8; 13], [i32; 2]) {
        let mut sq = [0i8; 64];
        let mut king = [0i32; 2];
        let mut counts = [0u8; 12];
        for (index, entry) in sq.iter_mut().enumerate() {
            let native = cozy_chess::Square::index(index ^ 56);
            if let (Some(color), Some(piece)) = (board.color_on(native), board.piece_on(native)) {
                let code = piece as i8 + 1;
                let white = color == Color::White;
                *entry = if white { code } else { -code };
                counts[side(white) * 6 + piece as usize] += 1;
                if piece == Piece::King {
                    king[side(white)] = index as i32;
                }
            }
        }
        let mut list_start = [0u8; 13];
        for k in 0..12 {
            list_start[k + 1] = list_start[k] + counts[k];
        }
        let mut next = list_start;
        let mut list_squares = [0i32; 64];
        for (index, &code) in sq.iter().enumerate() {
            if code != 0 {
                let k = side(code > 0) * 6 + (code.unsigned_abs() - 1) as usize;
                list_squares[next[k] as usize] = index as i32;
                next[k] += 1;
            }
        }
        (sq, list_squares, list_start, king)
    }
    fn at(&self, square: i32) -> i8 {
        if (0..64).contains(&square) {
            self.sq[square as usize]
        } else {
            // JavaScript reads undefined off the array; it equals no piece
            // code and is not EMPTY. Callers here only compare for equality.
            i8::MIN
        }
    }
    fn list(&self, white: bool, code: i8) -> &[i32] {
        let k = side(white) * 6 + (code.unsigned_abs() - 1) as usize;
        &self.list_squares[self.list_start[k] as usize..self.list_start[k + 1] as usize]
    }
    /// Piece counts by colour and piece, from the list bounds.
    fn piece_counts(&self) -> PieceCounts {
        let mut counts = [[0i32; 6]; 2];
        for (k, pair) in self.list_start.windows(2).enumerate() {
            counts[k / 6][k % 6] = i32::from(pair[1] - pair[0]);
        }
        PieceCounts(counts)
    }
    fn count(&self, white: bool, code: i8) -> i32 {
        self.list(white, code).len() as i32
    }
}

// ---------------------------------------------------------------- attack.js

const SLIDER_DIRECTIONS: [(i32, i32); 8] = [
    (-1, -1),
    (-1, 1),
    (1, -1),
    (1, 1),
    (-1, 0),
    (0, -1),
    (0, 1),
    (1, 0),
];

fn on_board(rank: i32, file: i32) -> bool {
    (0..8).contains(&rank) && (0..8).contains(&file)
}

/// Attack.isSquareAttacked for on-board squares (pawn, knight, sliders, king),
/// answered with cozy-chess attack tables on the same position. The literal
/// ray scan below is the reference; debug builds check every call against it.
fn is_square_attacked(js: &Js, square: i32, by_white: bool) -> bool {
    let target = cozy_chess::Square::index((square ^ 56) as usize);
    let (color, other) = if by_white {
        (Color::White, Color::Black)
    } else {
        (Color::Black, Color::White)
    };
    let own = js.colors[color as usize];
    let piece = |p: Piece| js.pieces[p as usize] & own;
    let queens = piece(Piece::Queen);
    let attacked = !(cozy_chess::get_pawn_attacks(target, other) & piece(Piece::Pawn)).is_empty()
        || !(cozy_chess::get_knight_moves(target) & piece(Piece::Knight)).is_empty()
        || !(cozy_chess::get_king_moves(target) & piece(Piece::King)).is_empty()
        || !(cozy_chess::get_bishop_moves(target, js.occupied) & (piece(Piece::Bishop) | queens))
            .is_empty()
        || !(cozy_chess::get_rook_moves(target, js.occupied) & (piece(Piece::Rook) | queens))
            .is_empty();
    debug_assert_eq!(
        attacked,
        is_square_attacked_scan(js, square, by_white),
        "attack lookup drift"
    );
    attacked
}

/// Every square `by_white` attacks, as a native bitboard: the union of the
/// lookups `is_square_attacked` makes, taken once per piece instead of once
/// per asked square. A square is in the map exactly when
/// `is_square_attacked` says it is attacked.
fn attack_map(js: &Js, by_white: bool) -> u64 {
    const NOT_FILE_A: u64 = !0x0101_0101_0101_0101;
    const NOT_FILE_H: u64 = !0x8080_8080_8080_8080;
    let color = if by_white { Color::White } else { Color::Black };
    let own = js.colors[color as usize];
    let piece = |p: Piece| js.pieces[p as usize] & own;
    let pawns = piece(Piece::Pawn).0;
    let mut map = if by_white {
        ((pawns & NOT_FILE_A) << 7) | ((pawns & NOT_FILE_H) << 9)
    } else {
        ((pawns & NOT_FILE_A) >> 9) | ((pawns & NOT_FILE_H) >> 7)
    };
    for sq in piece(Piece::Knight) {
        map |= cozy_chess::get_knight_moves(sq).0;
    }
    let queens = piece(Piece::Queen);
    for sq in piece(Piece::Bishop) | queens {
        map |= cozy_chess::get_bishop_moves(sq, js.occupied).0;
    }
    for sq in piece(Piece::Rook) | queens {
        map |= cozy_chess::get_rook_moves(sq, js.occupied).0;
    }
    for sq in piece(Piece::King) {
        map |= cozy_chess::get_king_moves(sq).0;
    }
    map
}

/// Literal port of Attack.isSquareAttacked (reference for the lookup above).
fn is_square_attacked_scan(js: &Js, square: i32, by_white: bool) -> bool {
    let (rank, file) = (square >> 3, square & 7);
    let sign: i8 = if by_white { 1 } else { -1 };
    // Attacking pawns stand one row below (White) or above (Black).
    let pawn_rank = if by_white { rank + 1 } else { rank - 1 };
    for df in [-1, 1] {
        if on_board(pawn_rank, file + df) && js.sq[(pawn_rank * 8 + file + df) as usize] == sign {
            return true;
        }
    }
    for (dr, df) in [
        (-2, -1),
        (-2, 1),
        (-1, -2),
        (-1, 2),
        (1, -2),
        (1, 2),
        (2, -1),
        (2, 1),
    ] {
        if on_board(rank + dr, file + df)
            && js.sq[((rank + dr) * 8 + file + df) as usize] == 2 * sign
        {
            return true;
        }
    }
    let queens = js.count(by_white, WQ);
    let first = if queens + js.count(by_white, WB) > 0 {
        0
    } else {
        4
    };
    let last = if queens + js.count(by_white, WR) > 0 {
        8
    } else {
        4
    };
    for (d, &(dr, df)) in SLIDER_DIRECTIONS.iter().enumerate().take(last).skip(first) {
        let (mut r, mut f) = (rank + dr, file + df);
        while on_board(r, f) {
            let piece = js.sq[(r * 8 + f) as usize];
            if piece != 0 {
                if (piece > 0) == by_white {
                    let t = piece.abs();
                    if t == 5 || t == if d < 4 { 3 } else { 4 } {
                        return true;
                    }
                }
                break;
            }
            r += dr;
            f += df;
        }
    }
    for &(dr, df) in &SLIDER_DIRECTIONS {
        if on_board(rank + dr, file + df)
            && js.sq[((rank + dr) * 8 + file + df) as usize] == 6 * sign
        {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------- opening

fn is_castled(js: &Js, white: bool) -> bool {
    let k = js.king[side(white)];
    if white {
        k == 62 || k == 58
    } else {
        k == 6 || k == 2
    }
}

fn is_opening(js: &Js) -> bool {
    js.at(57) == WN
        || js.at(62) == WN
        || js.at(58) == WB
        || js.at(61) == WB
        || js.at(1) == BN
        || js.at(6) == BN
        || js.at(2) == BB
        || js.at(5) == BB
}

fn center_occupation(js: &Js) -> i32 {
    let mut score = 0;
    if js.at(36) == WP {
        score += CENTER_PAWN;
    }
    if js.at(35) == WP {
        score += CENTER_PAWN;
    }
    if js.at(28) == BP {
        score -= CENTER_PAWN;
    }
    if js.at(27) == BP {
        score -= CENTER_PAWN;
    }
    score
}

fn has_connected_rooks(js: &Js, white: bool) -> bool {
    let rooks = js.list(white, WR);
    if rooks.len() < 2 {
        return false;
    }
    for i in 0..rooks.len() - 1 {
        for &second in &rooks[i + 1..] {
            let first = rooks[i];
            let same_rank = (first >> 3) == (second >> 3);
            let same_file = (first & 7) == (second & 7);
            if !same_rank && !same_file {
                continue;
            }
            let step = if same_rank {
                if first < second {
                    1
                } else {
                    -1
                }
            } else if first < second {
                8
            } else {
                -8
            };
            let mut square = first + step;
            let mut clear = true;
            while square != second {
                if js.at(square) != 0 {
                    clear = false;
                    break;
                }
                square += step;
            }
            if clear {
                return true;
            }
        }
    }
    false
}

fn development(js: &Js) -> i32 {
    let mut score = 0;
    let mut white_developed = 0;
    let mut black_developed = 0;
    for (square, code) in [(57, WN), (62, WN), (58, WB), (61, WB)] {
        if js.at(square) != code {
            score += DEVELOP_MINOR;
            white_developed += 1;
        }
    }
    for (square, code) in [(1, BN), (6, BN), (2, BB), (5, BB)] {
        if js.at(square) != code {
            score -= DEVELOP_MINOR;
            black_developed += 1;
        }
    }
    if white_developed == 4 {
        score += DEVELOPMENT_COMPLETE;
    }
    if black_developed == 4 {
        score -= DEVELOPMENT_COMPLETE;
    }
    if js.at(51) == WP && js.at(52) == WP && !is_castled(js, true) {
        if js.at(57) != WN {
            score -= PREMATURE_KNIGHT;
        }
        if js.at(62) != WN {
            score -= PREMATURE_KNIGHT;
        }
    }
    if js.at(11) == BP && js.at(12) == BP && !is_castled(js, false) {
        if js.at(1) != BN {
            score += PREMATURE_KNIGHT;
        }
        if js.at(6) != BN {
            score += PREMATURE_KNIGHT;
        }
    }
    if has_connected_rooks(js, true) {
        score += CONNECTED_ROOKS;
    }
    if has_connected_rooks(js, false) {
        score -= CONNECTED_ROOKS;
    }
    score
}

fn opening_principles(js: &Js) -> i32 {
    if !is_opening(js) {
        return 0;
    }
    let mut score = 0;
    let white_developing = js.at(58) == WB || js.at(61) == WB || js.at(57) == WN || js.at(62) == WN;
    if white_developing && !is_castled(js, true) {
        if js.at(56) != WR {
            score += EARLY_ROOK;
        }
        if js.at(63) != WR {
            score += EARLY_ROOK;
        }
    }
    let black_developing = js.at(2) == BB || js.at(5) == BB || js.at(1) == BN || js.at(6) == BN;
    if black_developing && !is_castled(js, false) {
        if js.at(0) != BR {
            score -= EARLY_ROOK;
        }
        if js.at(7) != BR {
            score -= EARLY_ROOK;
        }
    }
    score
}

fn bishop_freedom(js: &Js) -> i32 {
    let mut score = 0;
    for (square, value) in [(50, 4), (51, 4), (52, 8), (53, 2)] {
        if js.at(square) != WP {
            score += value;
        }
    }
    for (square, value) in [(10, 4), (11, 4), (12, 8), (13, 2)] {
        if js.at(square) != BP {
            score -= value;
        }
    }
    score
}

fn queen_discipline(js: &Js) -> i32 {
    let mut score = 0;
    let white_incomplete = js.at(57) == WN || js.at(62) == WN || js.at(58) == WB || js.at(61) == WB;
    let white_queen_moved = js.count(true, WQ) > 0 && js.at(59) != WQ;
    if white_queen_moved && white_incomplete && !is_castled(js, true) {
        score += QUEEN_DISCIPLINE;
    }
    let black_incomplete = js.at(1) == BN || js.at(6) == BN || js.at(2) == BB || js.at(5) == BB;
    let black_queen_moved = js.count(false, BQ) > 0 && js.at(3) != BQ;
    if black_queen_moved && black_incomplete && !is_castled(js, false) {
        score -= QUEEN_DISCIPLINE;
    }
    score
}

fn castling_aborted_value(js: &Js, white: bool) -> i32 {
    let king = js.king[side(white)];
    let rank = if white { 7 - (king >> 3) } else { king >> 3 };
    if rank > 1 {
        return CASTLING_ABORTED;
    }
    let file = king & 7;
    let rook = if white { WR } else { BR };
    let back = if white { 56 } else { 0 };
    if file >= 5 {
        if js.at(back + 7) == rook {
            return CASTLING_ABORTED;
        }
        return if file == 5 {
            CASTLE_FIX_DISPLACED
        } else {
            CASTLE_FIX_WING
        };
    }
    if file <= 3 {
        if js.at(back) == rook {
            return CASTLING_ABORTED;
        }
        return if file == 3 {
            CASTLE_FIX_DISPLACED
        } else {
            CASTLE_FIX_WING
        };
    }
    CASTLING_ABORTED
}

fn should_evaluate_castling_urgency(js: &Js) -> bool {
    if is_opening(js) {
        return true;
    }
    if js.white_king_side || js.white_queen_side || js.black_king_side || js.black_queen_side {
        return true;
    }
    if js.phase < 8 {
        return false;
    }
    let white_abandoned = !is_castled(js, true) && js.king[0] != 60;
    let black_abandoned = !is_castled(js, false) && js.king[1] != 4;
    white_abandoned || black_abandoned
}

fn castling_lane_status(js: &Js, white: bool) -> i32 {
    let mut status = 0;
    let king_side = if white {
        js.white_king_side
    } else {
        js.black_king_side
    };
    if king_side {
        let squares = if white { [61, 62] } else { [5, 6] };
        let clear = squares.iter().filter(|&&s| js.at(s) == 0).count();
        if clear == 2 {
            return 2;
        }
        if clear > 0 {
            status = 1;
        }
    }
    let queen_side = if white {
        js.white_queen_side
    } else {
        js.black_queen_side
    };
    if queen_side {
        let squares = if white { [57, 58, 59] } else { [1, 2, 3] };
        let clear = squares.iter().filter(|&&s| js.at(s) == 0).count();
        if clear == 3 {
            return 2;
        }
        if clear > 0 {
            status = 1;
        }
    }
    status
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CastlingUrgency {
    pub live_readiness: i32,
    pub complete_history: i32,
    pub aborted_history: i32,
    pub historical_total: i32,
    pub total: i32,
}

fn castling_urgency(js: &Js) -> CastlingUrgency {
    if !should_evaluate_castling_urgency(js) {
        return CastlingUrgency::default();
    }
    let mut live = 0;
    let mut complete = 0;
    let mut aborted = 0;
    for white in [true, false] {
        let sign = if white { 1 } else { -1 };
        let (n1, n2, b1, b2, home) = if white {
            (57, 62, 58, 61, 60)
        } else {
            (1, 6, 2, 5, 4)
        };
        let (n, b) = if white { (WN, WB) } else { (BN, BB) };
        let started = js.at(n1) != n || js.at(n2) != n || js.at(b1) != b || js.at(b2) != b;
        if is_castled(js, white) {
            complete += sign * CASTLING_COMPLETE;
        } else if js.king[side(white)] != home {
            aborted += sign * castling_aborted_value(js, white);
        } else if started {
            match castling_lane_status(js, white) {
                2 => live += sign * CASTLING_READY,
                1 => live += sign * CASTLING_PARTIAL,
                _ => {}
            }
        }
    }
    let historical = complete + aborted;
    CastlingUrgency {
        live_readiness: live,
        complete_history: complete,
        aborted_history: aborted,
        historical_total: historical,
        total: live + historical,
    }
}

// ---------------------------------------------------------------- position

/// A side's passed pawns in ascending a8 order, held inline (a side has at
/// most eight pawns), so an evaluation allocates nothing for them.
struct Passed {
    squares: [i32; 8],
    len: usize,
}

impl std::ops::Deref for Passed {
    type Target = [i32];

    fn deref(&self) -> &[i32] {
        &self.squares[..self.len]
    }
}

fn passed_squares(js: &Js, white: bool) -> Passed {
    // Released quirk: the "in front" test compares raw a8-indexed squares,
    // so an adjacent-file enemy pawn on the same rank but a lower index also
    // blocks. Reproduced exactly; Muse's passed_rank candidate is separate.
    // Bit form of the scan below: enemy pawns on the same or an adjacent
    // file with a lower (White) or higher (Black) raw square index.
    let enemy_bits = js.pawn_bits[side(!white)];
    let mut passed = Passed {
        squares: [0; 8],
        len: 0,
    };
    for &square in js.list(white, WP) {
        let index_side = if white {
            (1u64 << square) - 1
        } else {
            (u64::MAX << square) << 1
        };
        if enemy_bits & ADJACENT_FILES[(square & 7) as usize] & index_side == 0 {
            passed.squares[passed.len] = square;
            passed.len += 1;
        }
    }
    #[cfg(debug_assertions)]
    {
        let enemy = js.list(!white, WP);
        let scan: Vec<i32> = js
            .list(white, WP)
            .iter()
            .copied()
            .filter(|&square| {
                let file = square & 7;
                !enemy.iter().any(|&e| {
                    (e & 7).abs_diff(file) <= 1 && if white { e < square } else { e > square }
                })
            })
            .collect();
        debug_assert_eq!(&*passed, scan.as_slice());
    }
    passed
}

fn rook_mobility_limited(js: &Js, square: i32, white: bool, limit: i32) -> i32 {
    let (rank, file) = (square >> 3, square & 7);
    let mut n = 0;
    for (dr, df) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let (mut r, mut f) = (rank + dr, file + df);
        while on_board(r, f) {
            let p = js.sq[(r * 8 + f) as usize];
            if p == 0 {
                n += 1;
            } else {
                if if white { p < 0 } else { p > 0 } {
                    n += 1;
                }
                break;
            }
            if n > limit {
                return n;
            }
            r += dr;
            f += df;
        }
        if n > limit {
            return n;
        }
    }
    n
}

fn trapped_rook_units(js: &Js, white: bool) -> i32 {
    let king = js.king[side(white)];
    let k_rank = king >> 3;
    let k_rel = if white { 7 - k_rank } else { k_rank };
    if k_rel > 1 {
        return 0;
    }
    let kf = king & 7;
    let rooks = js.list(white, WR);
    if rooks.is_empty() {
        return 0;
    }
    let (ks, qs) = if white {
        (js.white_king_side, js.white_queen_side)
    } else {
        (js.black_king_side, js.black_queen_side)
    };
    let home = if white { 60 } else { 4 };
    let mut units = 0;
    for &rq in rooks {
        let rf = rq & 7;
        if (kf < 4) != (rf < kf) {
            continue;
        }
        if rf == kf {
            continue;
        }
        let r_rel = if white { 7 - (rq >> 3) } else { rq >> 3 };
        if r_rel > 1 {
            continue;
        }
        let castle_rook = if rf > kf { home + 3 } else { home - 4 };
        if king == home && rq == castle_rook && if rf > kf { ks } else { qs } {
            continue;
        }
        if rook_mobility_limited(js, rq, white, TRAPPED_ROOK_MAX_MOB) > TRAPPED_ROOK_MAX_MOB {
            continue;
        }
        units += if ks || qs { 1 } else { 2 };
    }
    units
}

fn trapped_rook_score(js: &Js) -> i32 {
    let w = trapped_rook_units(js, true);
    let b = trapped_rook_units(js, false);
    if w == b {
        return 0;
    }
    let phase = js.phase;
    let per = f64::from(TRAPPED_ROOK_MG * phase + TRAPPED_ROOK_EG * (24 - phase)) / 24.0;
    let d = f64::from(b - w) * per;
    if d < 0.0 {
        -js_round(-d)
    } else {
        js_round(d)
    }
}

fn rook_file_activity(js: &Js) -> i32 {
    let mut white_files = [0; 8];
    let mut black_files = [0; 8];
    for &s in js.list(true, WP) {
        white_files[(s & 7) as usize] += 1;
    }
    for &s in js.list(false, BP) {
        black_files[(s & 7) as usize] += 1;
    }
    let mut score = 0;
    for &s in js.list(true, WR) {
        let file = (s & 7) as usize;
        if white_files[file] != 0 {
            continue;
        }
        score += if black_files[file] == 0 {
            ROOK_OPEN_FILE
        } else {
            ROOK_HALF_OPEN_FILE
        };
    }
    for &s in js.list(false, BR) {
        let file = (s & 7) as usize;
        if black_files[file] != 0 {
            continue;
        }
        score -= if white_files[file] == 0 {
            ROOK_OPEN_FILE
        } else {
            ROOK_HALF_OPEN_FILE
        };
    }
    score + trapped_rook_score(js)
}

fn rook_activity(js: &Js, white_passers: &[i32], black_passers: &[i32]) -> i32 {
    let mut score = 0;
    let mut white_behind = 0;
    let mut black_behind = 0;
    for &square in js.list(true, WR) {
        let (rank, file) = (square >> 3, square & 7);
        if rank == 1 {
            score += ROOK_ON_SEVENTH;
        }
        if white_passers
            .iter()
            .any(|&p| (p & 7) == file && (p >> 3) < rank)
        {
            score += ROOK_BEHIND_PASSER;
            white_behind += 1;
        }
    }
    for &square in js.list(false, BR) {
        let (rank, file) = (square >> 3, square & 7);
        if rank == 6 {
            score -= ROOK_ON_SEVENTH;
        }
        if black_passers
            .iter()
            .any(|&p| (p & 7) == file && (p >> 3) > rank)
        {
            score -= ROOK_BEHIND_PASSER;
            black_behind += 1;
        }
    }
    if white_behind != black_behind {
        score += taper_symmetric(
            0,
            ROOK_BEHIND_PASSER_EG_EXTRA * (white_behind - black_behind),
            js.phase,
        );
    }
    score
}

fn king_rook_coordination_side(js: &Js, white: bool) -> i32 {
    if is_castled(js, white) {
        return 0;
    }
    if js.count(!white, WQ) + js.count(!white, WR) == 0 {
        return 0;
    }
    let k = js.king[side(white)];
    let blocked = if white {
        (k == 61 && js.at(63) == WR) || (k == 59 && js.at(56) == WR)
    } else {
        (k == 5 && js.at(7) == BR) || (k == 3 && js.at(0) == BR)
    };
    if blocked {
        KING_BLOCKS_ROOK
    } else {
        0
    }
}

fn king_rook_coordination(js: &Js) -> i32 {
    if js.phase < 8 {
        return 0;
    }
    let diff = king_rook_coordination_side(js, true) - king_rook_coordination_side(js, false);
    // Math.round(diff * phase / 24) on an exact rational.
    taper_js(diff, 0, js.phase)
}

/// Squares each side's pawns attack, as bits in the released a8 numbering
/// (bit i = square i). White pawns attack `sq - 9` and `sq - 7`, Black pawns
/// `sq + 7` and `sq + 9`, never across the a or h file and never off the
/// board, exactly as the released per-pawn loop below marks them.
fn pawn_attack_maps(js: &Js) -> PawnMaps {
    const NOT_FILE_A: u64 = !0x0101_0101_0101_0101;
    const NOT_FILE_H: u64 = !0x8080_8080_8080_8080;
    let (white, black) = (js.pawn_bits[0], js.pawn_bits[1]);
    let maps = (
        ((white & NOT_FILE_A) >> 9) | ((white & NOT_FILE_H) >> 7),
        ((black & NOT_FILE_A) << 7) | ((black & NOT_FILE_H) << 9),
    );
    #[cfg(debug_assertions)]
    {
        let (w, b) = pawn_attack_maps_scan(js);
        let bits = |m: [bool; 64]| {
            m.iter()
                .enumerate()
                .fold(0u64, |acc, (i, &on)| acc | (u64::from(on) << i))
        };
        debug_assert_eq!(maps, (bits(w), bits(b)), "pawn map drift");
    }
    maps
}

/// The released per-pawn loop (reference for the shifts above).
#[cfg(debug_assertions)]
fn pawn_attack_maps_scan(js: &Js) -> ([bool; 64], [bool; 64]) {
    let mut w = [false; 64];
    let mut b = [false; 64];
    for &sq in js.list(true, WP) {
        let f = sq & 7;
        if f > 0 && sq >= 9 {
            w[(sq - 9) as usize] = true;
        }
        if f < 7 && sq >= 7 {
            w[(sq - 7) as usize] = true;
        }
    }
    for &sq in js.list(false, BP) {
        let f = sq & 7;
        if f > 0 && sq + 7 < 64 {
            b[(sq + 7) as usize] = true;
        }
        if f < 7 && sq + 9 < 64 {
            b[(sq + 9) as usize] = true;
        }
    }
    (w, b)
}

/// White and Black pawn attack bits (a8 numbering).
type PawnMaps = (u64, u64);

fn on_map(map: u64, sq: i32) -> bool {
    map & (1u64 << sq) != 0
}

fn outposts(js: &Js, maps: &PawnMaps) -> i32 {
    let (w, b) = maps;
    let safe_from = |sq: i32, enemy_white: bool| {
        let (f, row) = (sq & 7, sq >> 3);
        !js.list(enemy_white, WP).iter().any(|&p| {
            let pf = p & 7;
            (pf == f - 1 || pf == f + 1)
                && if enemy_white {
                    (p >> 3) > row
                } else {
                    (p >> 3) < row
                }
        })
    };
    let mut score = 0;
    for (code, value) in [(WN, KNIGHT_OUTPOST), (WB, BISHOP_OUTPOST)] {
        for &sq in js.list(true, code) {
            let row = sq >> 3;
            if (2..=4).contains(&row) && on_map(*w, sq) && safe_from(sq, false) {
                score += value;
            }
        }
    }
    for (code, value) in [(BN, KNIGHT_OUTPOST), (BB, BISHOP_OUTPOST)] {
        for &sq in js.list(false, code) {
            let row = sq >> 3;
            if (3..=5).contains(&row) && on_map(*b, sq) && safe_from(sq, true) {
                score -= value;
            }
        }
    }
    score
}

// ---------------------------------------------------------------- tactics

fn hanging(js: &Js) -> i32 {
    // Attack maps of both sides (index by `side`), built once per evaluation.
    let attacks = [attack_map(js, true), attack_map(js, false)];
    let attacked = |square: i32, by_white: bool| {
        let hit = attacks[side(by_white)] & (1u64 << (square ^ 56)) != 0;
        debug_assert_eq!(
            hit,
            is_square_attacked(js, square, by_white),
            "attack map drift"
        );
        hit
    };
    let mut score = 0;
    for white in [true, false] {
        for (code, penalty) in [
            (WN, HANGING_KNIGHT),
            (WB, HANGING_BISHOP),
            (WR, HANGING_ROOK),
            (WQ, HANGING_QUEEN),
        ] {
            for &square in js.list(white, code) {
                if !attacked(square, !white) {
                    continue;
                }
                if !attacked(square, white) {
                    score += if white { penalty } else { -penalty };
                }
            }
        }
    }
    score
}

fn threats(js: &Js, maps: &PawnMaps) -> i32 {
    let (w, b) = maps;
    let mut score = 0;
    for (code, value) in [
        (WN, THREAT_PAWN_ON_MINOR),
        (WB, THREAT_PAWN_ON_MINOR),
        (WR, THREAT_PAWN_ON_ROOK),
        (WQ, THREAT_PAWN_ON_QUEEN),
    ] {
        score += value
            * js.list(false, code)
                .iter()
                .filter(|&&s| on_map(*w, s))
                .count() as i32;
        score -= value
            * js.list(true, code)
                .iter()
                .filter(|&&s| on_map(*b, s))
                .count() as i32;
    }
    score
}

// ---------------------------------------------------------------- pawns

fn square_distance(a: i32, b: i32) -> i32 {
    ((a >> 3) - (b >> 3)).abs().max(((a & 7) - (b & 7)).abs())
}

fn knight_attacks_square(from: i32, target: i32) -> bool {
    let rd = ((from >> 3) - (target >> 3)).abs();
    let fd = ((from & 7) - (target & 7)).abs();
    (rd == 2 && fd == 1) || (rd == 1 && fd == 2)
}

/// Released quirk: delta-only geometry with no file guard, so a defender
/// pawn on the a/h file "attacks" a square that wraps to the far file.
/// Muse's edge_wrap candidate is separate and not applied here.
fn pawn_attacks_square(from: i32, white: bool, target: i32) -> bool {
    if !(0..=63).contains(&target) {
        return false;
    }
    let delta = target - from;
    if white {
        delta == -7 || delta == -9
    } else {
        delta == 7 || delta == 9
    }
}

fn slider_attacks_square(js: &Js, from: i32, target: i32, directions: &[(i32, i32)]) -> bool {
    let (fr, ff) = (from >> 3, from & 7);
    for &(dr, df) in directions {
        let (mut r, mut f) = (fr + dr, ff + df);
        while on_board(r, f) {
            let square = r * 8 + f;
            if square == target {
                return true;
            }
            if js.sq[square as usize] != 0 {
                break;
            }
            r += dr;
            f += df;
        }
    }
    false
}

const DIAGONALS: [(i32, i32); 4] = [(-1, -1), (-1, 1), (1, -1), (1, 1)];
const STRAIGHTS: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

fn bishop_attacks_square(js: &Js, from: i32, target: i32) -> bool {
    slider_attacks_square(js, from, target, &DIAGONALS)
}
fn rook_attacks_square(js: &Js, from: i32, target: i32) -> bool {
    slider_attacks_square(js, from, target, &STRAIGHTS)
}
fn queen_attacks_square(js: &Js, from: i32, target: i32) -> bool {
    bishop_attacks_square(js, from, target) || rook_attacks_square(js, from, target)
}

fn is_defended_by_own_pawn(js: &Js, square: i32, white: bool) -> bool {
    let file = square & 7;
    if white {
        (file > 0 && js.at(square + 7) == WP) || (file < 7 && js.at(square + 9) == WP)
    } else {
        (file < 7 && js.at(square - 7) == BP) || (file > 0 && js.at(square - 9) == BP)
    }
}

fn advancement(square: i32, white: bool) -> i32 {
    if white {
        8 - (square >> 3)
    } else {
        (square >> 3) + 1
    }
}

fn rank_value(table: &[i32; 8], index: i32) -> i32 {
    // `table[i] || 0` in the source: out-of-range reads become 0.
    usize::try_from(index)
        .ok()
        .and_then(|i| table.get(i).copied())
        .unwrap_or(0)
}

fn passed_pawn_bonus(js: &Js, square: i32, white: bool, own_passed: &[i32]) -> i32 {
    let phase = js.phase;
    let adv = advancement(square, white);
    let mut bonus = taper_js(
        rank_value(&PASSED_PAWN_BY_RANK_MG, adv),
        rank_value(&PASSED_PAWN_BY_RANK_EG, adv),
        phase,
    );
    let (file, rank) = (square & 7, square >> 3);
    let front = if white { square - 8 } else { square + 8 };
    let mut connected = false;
    for &other in own_passed {
        if other == square {
            continue;
        }
        if ((other & 7) - file).abs() == 1 && ((other >> 3) - rank).abs() <= 1 {
            bonus += CONNECTED_PASSED_PAWN;
            connected = true;
            break;
        }
    }
    if is_square_attacked(js, square, white) {
        bonus += PROTECTED_PASSED_PAWN;
    }
    let endgame_weight = f64::from(24 - phase) / 24.0;
    let mut king_supported = false;
    if adv >= 5 {
        let king = js.king[side(white)];
        let to_pawn = square_distance(king, square);
        let to_front = if (0..=63).contains(&front) {
            square_distance(king, front)
        } else {
            to_pawn
        };
        if to_pawn.min(to_front) <= 2 {
            king_supported = true;
            bonus += js_round(f64::from(KING_SUPPORTS_PASSED_PAWN) * endgame_weight);
        }
    }
    if (0..=63).contains(&front) {
        let piece = js.at(front);
        if piece != 0 && if white { piece < 0 } else { piece > 0 } {
            bonus += if front == js.king[side(!white)] {
                PASSED_PAWN_BLOCKED_BY_KING
            } else {
                PASSED_PAWN_BLOCKED
            };
        }
    }
    if adv >= LONE_RUNNER_MIN_ADVANCEMENT
        && phase <= LONE_RUNNER_PHASE_MAX
        && !king_supported
        && !connected
        && js.count(!white, WR) > 0
        && !is_defended_by_own_pawn(js, square, white)
    {
        bonus += js_round(f64::from(LONE_RUNNER_ENDGAME * (adv - 5)) * endgame_weight);
    }
    bonus.max(0)
}

fn promotion_danger(js: &Js, square: i32, white: bool) -> i32 {
    let phase = js.phase;
    let adv = advancement(square, white);
    if adv < 5 {
        return 0;
    }
    let mut bonus = taper_js(
        rank_value(&PROMOTION_DANGER_BY_RANK_MG, adv),
        rank_value(&PROMOTION_DANGER_BY_RANK_EG, adv),
        phase,
    );
    let step = if white { -8 } else { 8 };
    let front = square + step;
    let promotion = if white { square & 7 } else { 56 + (square & 7) };
    let mut target = front;
    while (0..=63).contains(&target) {
        if js.at(target) != 0 {
            break;
        }
        bonus += PROMOTION_PATH_CLEAR;
        if target == promotion {
            break;
        }
        target += step;
    }
    if (0..=63).contains(&front) {
        let own = is_square_attacked(js, front, white);
        let enemy = is_square_attacked(js, front, !white);
        if own {
            bonus += PROMOTION_FRONT_CONTROL;
        }
        if enemy && !own {
            bonus += PROMOTION_FRONT_CONTESTED;
        }
    }
    let own = is_square_attacked(js, promotion, white);
    let enemy = is_square_attacked(js, promotion, !white);
    if own {
        bonus += PROMOTION_SQUARE_CONTROL;
    }
    if enemy && !own {
        bonus += PROMOTION_SQUARE_CONTESTED;
    }
    let enemy_king = js.king[side(!white)];
    let to_front = if (0..=63).contains(&front) {
        square_distance(enemy_king, front)
    } else {
        8
    };
    if to_front <= 1 || square_distance(enemy_king, promotion) <= 1 {
        bonus += PROMOTION_ENEMY_KING_NEAR;
    }
    for &knight in js.list(!white, WN) {
        if square_distance(knight, front) + square_distance(knight, promotion) <= 8 {
            continue;
        }
        if !knight_attacks_square(knight, front) && !knight_attacks_square(knight, promotion) {
            bonus += PROMOTION_ENEMY_KNIGHT_OFFSIDE;
        }
    }
    bonus.max(0)
}

#[derive(Default)]
struct StopperResources {
    pawn_attack: i32,
    front_control: i32,
    second_control: i32,
    promotion_only_control: i32,
    heavy_setup: bool,
}

fn stopper_quality(js: &Js, square: i32, white: bool, own_passed: &[i32]) -> i32 {
    if advancement(square, white) < 5 {
        return 0;
    }
    let step = if white { -8 } else { 8 };
    let front = square + step;
    if !(0..=63).contains(&front) {
        return 0;
    }
    let promotion = if white { square & 7 } else { 56 + (square & 7) };
    let second = if front == promotion { -1 } else { front + step };
    let second_valid = (0..=63).contains(&second);
    let defender = !white;
    let non_pawn: i32 = [true, false]
        .iter()
        .map(|&w| js.count(w, WN) + js.count(w, WB) + js.count(w, WR) + js.count(w, WQ))
        .sum();
    let has_rook = js.count(defender, WR) > 0;
    let has_stopper = has_rook
        || (non_pawn <= 2
            && (js.count(defender, WP) > 0
                || js.count(defender, WN) > 0
                || js.count(defender, WB) > 0));
    if !has_stopper {
        return 0;
    }
    let blockade = {
        let piece = js.at(front);
        piece != 0
            && if defender {
                piece > 0 && piece != WK
            } else {
                piece < 0 && piece != BK
            }
    };
    let mut r = StopperResources::default();
    for code in [WP, WN, WB, WR, WQ] {
        let heavy = code == WR || code == WQ;
        for &from in js.list(defender, code) {
            let attacks = |target: i32| -> bool {
                match code {
                    WP => pawn_attacks_square(from, defender, target),
                    WN => knight_attacks_square(from, target),
                    WB => bishop_attacks_square(js, from, target),
                    WR => rook_attacks_square(js, from, target),
                    _ => queen_attacks_square(js, from, target),
                }
            };
            let attacks_pawn = attacks(square);
            let controls_front = attacks(front);
            let controls_second = second_valid && attacks(second);
            let controls_promotion = attacks(promotion);
            if attacks_pawn {
                r.pawn_attack += 1;
            }
            if controls_front {
                r.front_control += 1;
            }
            if controls_second {
                r.second_control += 1;
            }
            let real = attacks_pawn || controls_front || controls_second;
            if !real && controls_promotion {
                r.promotion_only_control += 1;
            }
            if heavy && controls_promotion && (controls_front || controls_second) {
                r.heavy_setup = true;
            }
        }
    }
    let mut score = 0;
    if blockade {
        score -= STOPPER_BLOCKADE;
    }
    score -= r.front_control.min(2) * STOPPER_FRONT_CONTROL;
    if second_valid {
        score -= r.second_control.min(2) * STOPPER_SECOND_CONTROL;
    }
    score -= r.pawn_attack.min(2) * STOPPER_ATTACKS_PAWN;
    if r.heavy_setup {
        score -= STOPPER_HEAVY_SETUP;
    }
    let real_stopper = blockade || r.front_control > 0 || r.second_control > 0 || r.pawn_attack > 0;
    if front != promotion && has_rook && !real_stopper && r.promotion_only_control > 0 {
        score += r.promotion_only_control.min(2) * STOPPER_FAKE_PROMOTION_CONTROL;
    }
    if score < 0 {
        let worth =
            passed_pawn_bonus(js, square, white, own_passed) + promotion_danger(js, square, white);
        let floor = -js_round(f64::from(worth.max(0)) * STOPPER_CAP_FRACTION);
        if score < floor {
            score = floor;
        }
    }
    if white {
        score
    } else {
        -score
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pawns {
    pub passed: i32,
    pub promotion_danger: i32,
    pub stopper_quality: i32,
    pub advance: i32,
    pub distant_king: i32,
    pub isolated: i32,
    pub doubled: i32,
    pub backward: i32,
    pub connected: i32,
    pub total: i32,
}

/// Doubled, isolated and connected pawn counts of one side, from its pawn
/// bits (a8 numbering). Every pawn of a kind adds the same amount in the
/// released per-pawn loop, so its total is that amount times the count.
fn pawn_shape_counts(pawns: u64) -> (i32, i32, i32) {
    const NOT_FILE_A: u64 = !0x0101_0101_0101_0101;
    const NOT_FILE_H: u64 = !0x8080_8080_8080_8080;
    // Squares below (lower index) and above some pawn on the same file.
    let mut below = pawns >> 8;
    below |= below >> 8;
    below |= below >> 16;
    below |= below >> 32;
    let mut above = pawns << 8;
    above |= above << 8;
    above |= above << 16;
    above |= above << 32;
    let doubled = (pawns & (below | above)).count_ones() as i32;
    // Files holding a pawn, one bit per file.
    let mut folded = pawns;
    folded |= folded >> 32;
    folded |= folded >> 16;
    folded |= folded >> 8;
    let files = folded & 0xFF;
    let lonely_files = files & !((files << 1) | (files >> 1)) & 0xFF;
    let isolated = (pawns & (lonely_files * 0x0101_0101_0101_0101)).count_ones() as i32;
    // A pawn is connected when a pawn stands on a neighbouring file at most
    // one rank away: beside it, or beside the squares above or below it.
    let beside = ((pawns & NOT_FILE_A) >> 1) | ((pawns & NOT_FILE_H) << 1);
    let near = beside | (beside << 8) | (beside >> 8);
    let connected = (pawns & near).count_ones() as i32;
    (doubled, isolated, connected)
}

/// The released per-pawn loop (reference for the masks above).
#[cfg(debug_assertions)]
fn pawn_shape_counts_scan(pawns: &[i32]) -> (i32, i32, i32) {
    let mut files = [0; 8];
    for &s in pawns {
        files[(s & 7) as usize] += 1;
    }
    let (mut doubled, mut isolated, mut connected) = (0, 0, 0);
    for &square in pawns {
        let file = square & 7;
        let rank = square >> 3;
        if files[file as usize] > 1 {
            doubled += 1;
        }
        if (file == 0 || files[(file - 1) as usize] == 0)
            && (file == 7 || files[(file + 1) as usize] == 0)
        {
            isolated += 1;
        }
        if pawns
            .iter()
            .any(|&o| ((o & 7) - file).abs() == 1 && ((o >> 3) - rank).abs() <= 1)
        {
            connected += 1;
        }
    }
    (doubled, isolated, connected)
}

fn pawn_structure(js: &Js, white_passed: &[i32], black_passed: &[i32]) -> Pawns {
    let mut p = Pawns::default();
    for white in [true, false] {
        let sign = if white { 1 } else { -1 };
        let counts = pawn_shape_counts(js.pawn_bits[side(white)]);
        #[cfg(debug_assertions)]
        debug_assert_eq!(
            counts,
            pawn_shape_counts_scan(js.list(white, WP)),
            "pawn shape drift"
        );
        let (doubled, isolated, connected) = counts;
        p.doubled += sign * DOUBLED_PAWN * doubled;
        p.isolated += sign * ISOLATED_PAWN * isolated;
        p.connected += sign * CONNECTED_PAWN * connected;
    }
    for &square in js.list(true, WP) {
        if white_passed.contains(&square) {
            p.passed += passed_pawn_bonus(js, square, true, white_passed);
            p.promotion_danger += promotion_danger(js, square, true);
            p.stopper_quality += stopper_quality(js, square, true, white_passed);
        }
    }
    for &square in js.list(false, BP) {
        if black_passed.contains(&square) {
            p.passed -= passed_pawn_bonus(js, square, false, black_passed);
            p.promotion_danger -= promotion_danger(js, square, false);
            p.stopper_quality += stopper_quality(js, square, false, black_passed);
        }
    }
    let advance_diff: i32 = white_passed
        .iter()
        .map(|&s| (8 - (s >> 3) - 2).max(0))
        .sum::<i32>()
        - black_passed
            .iter()
            .map(|&s| ((s >> 3) + 1 - 2).max(0))
            .sum::<i32>();
    p.advance = taper_symmetric(
        PASSED_PAWN_ADVANCE_MG * advance_diff,
        PASSED_PAWN_ADVANCE_EG * advance_diff,
        js.phase,
    );
    let distant_diff: i32 = white_passed
        .iter()
        .map(|&s| (square_distance(js.king[1], s & 7) - PASSED_PAWN_DISTANT_KING_FREE).max(0))
        .sum::<i32>()
        - black_passed
            .iter()
            .map(|&s| {
                (square_distance(js.king[0], 56 + (s & 7)) - PASSED_PAWN_DISTANT_KING_FREE).max(0)
            })
            .sum::<i32>();
    p.distant_king = taper_symmetric(
        PASSED_PAWN_DISTANT_KING_MG * distant_diff,
        PASSED_PAWN_DISTANT_KING_EG * distant_diff,
        js.phase,
    );
    p.total = p.passed
        + p.promotion_danger
        + p.stopper_quality
        + p.advance
        + p.distant_king
        + p.connected
        + p.isolated
        + p.doubled
        + p.backward;
    p
}

// ---------------------------------------------------------------- total

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Opening {
    pub center_occupation: i32,
    pub development: i32,
    pub bishop_freedom: i32,
    pub queen_discipline: i32,
    pub castling: CastlingUrgency,
    pub coordination: i32,
    pub total: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Position {
    pub piece_squares: i32,
    pub activity: i32,
    pub open_files: i32,
    pub bishop_pair: i32,
    pub rook_connection: i32,
    pub outposts: i32,
    pub total: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tactics {
    pub hanging: i32,
    pub threats: i32,
    pub total: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FullEvaluation {
    pub foundation: Foundation,
    pub opening: Opening,
    pub position: Position,
    pub king: KingTerms,
    pub pawns: Pawns,
    pub mobility: Mobility,
    pub tactics: Tactics,
    pub raw_total: i32,
    pub endgame_scale: i32,
    pub total: i32,
}

/// Released Evaluation.evaluate() with every default category, White-relative.
pub fn evaluate(board: &Board) -> FullEvaluation {
    evaluate_with_piece_squares(board, piece_square_sums(board))
}

/// `evaluate` given the board's midgame and endgame piece-square sums, for a
/// caller that keeps them up to date move by move.
pub fn evaluate_with_piece_squares(board: &Board, sums: (i32, i32)) -> FullEvaluation {
    // The snapshot's piece lists give every piece count, so the foundation
    // and the endgame scale skip counting bits. Its phase is set once the
    // foundation has it.
    let mut js = Js::new(board, 0);
    let counts = js.piece_counts();
    let f = foundation_with_counts(board, sums, &counts);
    js.phase = f.phase;
    let castling = castling_urgency(&js);
    let mut opening = Opening {
        center_occupation: center_occupation(&js),
        development: development(&js),
        bishop_freedom: bishop_freedom(&js),
        queen_discipline: queen_discipline(&js),
        castling,
        coordination: opening_principles(&js),
        total: 0,
    };
    opening.total = opening.center_occupation
        + opening.development
        + opening.bishop_freedom
        + opening.queen_discipline
        + castling.total
        + opening.coordination;
    let white_passed = passed_squares(&js, true);
    let black_passed = passed_squares(&js, false);
    // Both outposts and threats read the same pawn attack maps; build once.
    let pawn_maps = pawn_attack_maps(&js);
    let mut position = Position {
        piece_squares: f.piece_squares,
        activity: rook_activity(&js, &white_passed, &black_passed),
        open_files: rook_file_activity(&js),
        bishop_pair: bishop_pair_counted(&counts, f.phase),
        rook_connection: king_rook_coordination(&js),
        outposts: outposts(&js, &pawn_maps),
        total: 0,
    };
    position.total = position.piece_squares
        + position.activity
        + position.open_files
        + position.bishop_pair
        + position.rook_connection
        + position.outposts;
    let king = king_terms(board, f.phase);
    let pawns = pawn_structure(&js, &white_passed, &black_passed);
    let mobility = mobility(board);
    let mut tactics = Tactics {
        hanging: hanging(&js),
        threats: threats(&js, &pawn_maps),
        total: 0,
    };
    tactics.total = tactics.hanging + tactics.threats;
    let raw_total = f.material
        + opening.total
        + position.total
        + king.total
        + pawns.total
        + mobility.total
        + tactics.total;
    let scale = endgame_scale_counted(board, raw_total, &counts);
    let total = if scale == 64 {
        raw_total
    } else {
        // Math.trunc(total * scale / 64)
        (i64::from(raw_total) * i64::from(scale) / 64) as i32
    };
    FullEvaluation {
        foundation: f,
        opening,
        position,
        king,
        pawns,
        mobility,
        tactics,
        raw_total,
        endgame_scale: scale,
        total,
    }
}

/// Released passer sets in a8-indexed squares, for probe/diagnostic output.
pub fn passed_pawn_squares(board: &Board) -> (Vec<usize>, Vec<usize>) {
    let js = Js::new(board, 0);
    let convert = |v: Passed| v.iter().map(|&s| (s as usize) ^ 56).collect();
    (
        convert(passed_squares(&js, true)),
        convert(passed_squares(&js, false)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn totals(fen: &str) -> ([i32; 7], i32, i32) {
        let board: Board = fen.parse().expect("fixture FEN");
        let e = evaluate(&board);
        let categories = [
            e.foundation.material,
            e.opening.total,
            e.position.total,
            e.king.total,
            e.pawns.total,
            e.mobility.total,
            e.tactics.total,
        ];
        assert_eq!(e.raw_total, categories.iter().sum::<i32>());
        (categories, e.endgame_scale, e.total)
    }

    #[test]
    fn start_position_is_balanced() {
        let (categories, scale, total) =
            totals("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
        assert_eq!((categories, scale, total), ([0; 7], 64, 0));
    }

    /// Category totals, scale and final total observed from released Coach2
    /// v2.0.0 Evaluation.evaluate() on positions that exercise each new term.
    #[test]
    fn released_reference_positions() {
        let cases: [(&str, [i32; 7], i32, i32); 9] = [
            (
                "rnb2b1r/1pp1k2p/p2p3n/4Ppp1/Q1P5/1P2K3/P4P1P/RNB2BNR w - - 1 12",
                [800, -26, 123, 0, -36, 32, 0],
                64,
                893,
            ),
            (
                "rn3b1r/1bp1k2p/pp1P3n/5pp1/1QP5/1P2K3/P3NP1P/RNB2B1R b - - 0 14",
                [900, -26, 177, 0, -40, 16, -16],
                64,
                1011,
            ),
            (
                "7r/5k1p/r2p1B1n/8/PnP3p1/1P6/5K1P/RN3B1R w - - 2 25",
                [420, -40, -26, 0, 108, 4, 6],
                64,
                472,
            ),
            (
                "4n3/4k1Bp/8/2p5/N7/8/2n1K2p/7B w - - 4 41",
                [20, 0, -15, 0, -235, 40, -10],
                64,
                -200,
            ),
            (
                "8/1B1k4/7p/8/5K2/6n1/7p/8 b - - 4 48",
                [-190, 0, -26, 0, -225, 12, 10],
                64,
                -419,
            ),
            (
                "3k4/8/8/7K/8/8/2B5/8 w - - 15 65",
                [310, 0, -8, 0, 0, 36, 0],
                8,
                42,
            ),
            (
                "rnbq1b1r/pp2k1pp/8/4n3/2pP4/2P4P/P1P2PP1/RNQ1K1NR b KQ - 1 13",
                [-420, 58, -24, 0, -24, -44, 42],
                64,
                -412,
            ),
            (
                "rn1k1b1r/7p/pp1p2pn/8/1P2P3/1B4P1/P2P1K1P/RNBQ3R b - - 2 14",
                [1010, 12, 123, 0, -4, 44, 0],
                64,
                1185,
            ),
            (
                "r2q1k2/p1p1p3/1p4Q1/2npr3/6PP/P6R/5P2/2B1KB2 w - - 2 20",
                [-280, -64, 11, 0, 19, 60, 0],
                64,
                -254,
            ),
        ];
        for (fen, categories, scale, total) in cases {
            assert_eq!(totals(fen), (categories, scale, total), "{fen}");
        }
    }
}
