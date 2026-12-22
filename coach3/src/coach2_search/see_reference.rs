//! Frozen 06ee4c7 SEE implementation for per-call diagnostics and rollback builds.
use super::*;

fn nearest_on_ray(occupied: u64, square: usize, d: usize) -> Option<usize> {
    let hit = RAY_MASKS[square][d] & occupied;
    if hit == 0 {
        None
    } else if matches!(d, 2 | 3 | 6 | 7) {
        Some(hit.trailing_zeros() as usize)
    } else {
        Some(63 - hit.leading_zeros() as usize)
    }
}

pub(super) fn exchange(pos: &Pos, mv: &JsMove) -> i32 {
    // Gains on the stack: each capture in the sequence removes a piece from
    // the board, so the sequence is never longer than the 64 squares.
    let mut gains = [0i32; 64];
    let mut occ = pos.state().sq;
    // Occupancy bits kept in step with `occ`, so ray scans can jump straight
    // to the first piece. The board's bits flipped by rank are a8 numbering.
    let mut bits = pos.board().occupied().0.swap_bytes();
    #[cfg(debug_assertions)]
    debug_assert_eq!(bits, occupancy_bits(&occ));
    let captured = if mv.is_en_passant() {
        if mv.piece > 0 {
            -PAWN
        } else {
            PAWN
        }
    } else if mv.is_capture() {
        mv.captured
    } else {
        EMPTY
    };
    let promotion_gain = if mv.is_promotion() {
        piece_value(mv.promoted) - piece_value(mv.piece)
    } else {
        0
    };
    gains[0] = piece_value(captured) + promotion_gain;
    let target = mv.to as usize;
    let mut on_square = if mv.is_promotion() {
        mv.promoted
    } else {
        mv.piece
    };
    occ[mv.from as usize] = EMPTY;
    bits &= !(1u64 << mv.from);
    if mv.is_en_passant() {
        let pawn_square = if mv.piece > 0 { target + 8 } else { target - 8 };
        occ[pawn_square] = EMPTY;
        bits &= !(1u64 << pawn_square);
    }
    // Bishops-or-queens and rooks-or-queens of each side (index 0 = White)
    // as native bitboards, kept in step with `occ`, so the king exposure
    // test is two magic lookups instead of eight ray walks.
    let board = pos.board();
    let slider_sets = |color: Color| {
        let own = board.colors(color);
        let queens = board.pieces(Piece::Queen);
        [
            ((board.pieces(Piece::Bishop) | queens) & own).0,
            ((board.pieces(Piece::Rook) | queens) & own).0,
        ]
    };
    let mut sliders = [slider_sets(Color::White), slider_sets(Color::Black)];
    // Each side's pawns and knights before the exchange, a8 numbered. Only
    // the target square is ever refilled, and it is in none of its own
    // attacker lists, so these sets masked by `bits` hold exactly the
    // pawns and knights still standing on any list square.
    let leapers = |color: Color| {
        let own = board.colors(color);
        [
            (board.pieces(Piece::Pawn) & own).0.swap_bytes(),
            (board.pieces(Piece::Knight) & own).0.swap_bytes(),
        ]
    };
    let leapers = [leapers(Color::White), leapers(Color::Black)];
    remove_slider(&mut sliders, mv.from as usize);
    place_slider(&mut sliders, target, on_square);
    occ[target] = on_square;
    bits |= 1u64 << target;
    let mut wk = i32::from(pos.king_square(true));
    let mut bk = i32::from(pos.king_square(false));
    let mut side: i32 = if mv.piece > 0 { -1 } else { 1 };
    let mut depth = 0usize;
    loop {
        let attacker =
            least_valuable_attacker(&occ, bits, &sliders, &leapers, target, side, wk, bk);
        #[cfg(debug_assertions)]
        {
            debug_assert_eq!(bits, occupancy_bits(&occ));
            debug_assert_eq!(
                attacker,
                least_valuable_attacker_scan(&mut occ, target, side, wk, bk)
            );
        }
        let Some((square, piece)) = attacker else {
            break;
        };
        depth += 1;
        gains[depth] = piece_value(on_square) - gains[depth - 1];
        occ[square] = EMPTY;
        bits &= !(1u64 << square);
        remove_slider(&mut sliders, square);
        on_square = piece;
        if piece == KING {
            wk = target as i32;
        } else if piece == -KING {
            bk = target as i32;
        }
        place_slider(&mut sliders, target, on_square);
        occ[target] = on_square;
        side = -side;
    }
    while depth > 0 {
        gains[depth - 1] = -((-gains[depth - 1]).max(gains[depth]));
        depth -= 1;
    }
    gains[0]
}

/// Native bit of the a8-numbered square `square`.
fn native_bit(square: usize) -> u64 {
    1u64 << (square ^ 56)
}

/// Clears `square` from every slider set (the square is emptied or retaken).
fn remove_slider(sliders: &mut [[u64; 2]; 2], square: usize) {
    let keep = !native_bit(square);
    for side in sliders.iter_mut() {
        side[0] &= keep;
        side[1] &= keep;
    }
}

/// Puts `piece` on `square` in the slider sets, replacing whatever was there.
fn place_slider(sliders: &mut [[u64; 2]; 2], square: usize, piece: i8) {
    remove_slider(sliders, square);
    let bit = native_bit(square);
    let side = &mut sliders[usize::from(piece < 0)];
    match piece.abs() {
        BISHOP => side[0] |= bit,
        ROOK => side[1] |= bit,
        QUEEN => {
            side[0] |= bit;
            side[1] |= bit;
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn least_valuable_attacker(
    occ: &[i8; 64],
    bits: u64,
    sliders: &[[u64; 2]; 2],
    leapers: &[[u64; 2]; 2],
    square: usize,
    side: i32,
    wk: i32,
    bk: i32,
) -> Option<(usize, i8)> {
    let t = &*TABLES;
    let sign: i8 = if side > 0 { 1 } else { -1 };
    let own_leapers = &leapers[usize::from(side < 0)];
    let pawn = PAWN * sign;
    let (pawns, pawn_mask) = if side > 0 {
        (&t.pawn_from_white[square], t.pawn_mask_white[square])
    } else {
        (&t.pawn_from_black[square], t.pawn_mask_black[square])
    };
    if own_leapers[0] & bits & pawn_mask != 0 {
        for &from in pawns {
            let from = from as usize;
            if occ[from] == pawn && !exposes_own_king(bits, sliders, from, square, side, wk, bk) {
                return Some((from, pawn));
            }
        }
    }
    let knight = KNIGHT * sign;
    if own_leapers[1] & bits & t.knight_mask[square] != 0 {
        for &from in &t.knight_from[square] {
            let from = from as usize;
            if occ[from] == knight && !exposes_own_king(bits, sliders, from, square, side, wk, bk) {
                return Some((from, knight));
            }
        }
    }
    // The nearest piece on each ray from `square` is exactly what a magic
    // attack set holds, so when no own bishop-or-queen (rook-or-queen) is
    // in that set, every diagonal (straight) ray below would come up empty.
    let at = Square::index(square ^ 56);
    let native = BitBoard(bits.swap_bytes());
    let own = &sliders[usize::from(side < 0)];
    let diagonal = get_bishop_moves(at, native).0 & own[0] != 0;
    let straight = get_rook_moves(at, native).0 & own[1] != 0;
    for pass in 0..3 {
        let piece = match pass {
            0 => BISHOP,
            1 => ROOK,
            _ => QUEEN,
        } * sign;
        let d0 = if pass == 1 || !diagonal { 4 } else { 0 };
        let d1 = if pass == 0 || !straight { 4 } else { 8 };
        for d in d0..d1 {
            if let Some(from) = nearest_on_ray(bits, square, d) {
                if occ[from] == piece
                    && !exposes_own_king(bits, sliders, from, square, side, wk, bk)
                {
                    return Some((from, piece));
                }
            }
        }
    }
    // Only `side`'s own king can stand on a list square holding its king.
    let king = KING * sign;
    let own_king = if side > 0 { wk } else { bk };
    if own_king >= 0
        && t.king_mask[square] & (1u64 << own_king) != 0
        && occ[own_king as usize] == king
    {
        return Some((own_king as usize, king));
    }
    None
}

/// Whether moving `side`'s piece from `from` onto the occupied `target` leaves
/// `side`'s king seen by an enemy slider: the released ray walk from the king
/// stops on the first piece of each ray, which is exactly what a magic
/// attack set includes. The enemy piece on `target`, if any, is captured.
fn exposes_own_king(
    bits: u64,
    sliders: &[[u64; 2]; 2],
    from: usize,
    target: usize,
    side: i32,
    wk: i32,
    bk: i32,
) -> bool {
    let king = if side > 0 { wk } else { bk };
    if king < 0 {
        return false;
    }
    let moved = (bits & !(1u64 << from)) | (1u64 << target);
    let occupied = BitBoard(moved.swap_bytes());
    let at = Square::index(king as usize ^ 56);
    let enemy = &sliders[usize::from(side > 0)];
    let alive = !native_bit(target);
    (get_bishop_moves(at, occupied).0 & enemy[0] & alive) != 0
        || (get_rook_moves(at, occupied).0 & enemy[1] & alive) != 0
}
