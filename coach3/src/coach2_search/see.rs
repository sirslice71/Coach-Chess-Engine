//! Literal port of released Coach2 `see.js` and the move-ordering
//! `givesCheck` geometry, on Coach2's a8 = 0 mailbox.
use super::pos::{JsMove, Pos, BISHOP, EMPTY, KING, KNIGHT, PAWN, QUEEN, ROOK};
use cozy_chess::{
    get_between_rays, get_bishop_moves, get_rook_moves, BitBoard, Color, Piece, Square,
};
use std::sync::LazyLock;

pub struct Tables {
    /// `RAY[sq * 8 + d]` in Coach2 direction order.
    pub ray: Vec<Vec<u8>>,
    pub knight_from: Vec<Vec<u8>>,
    pub king_from: Vec<Vec<u8>>,
    pub pawn_from_white: Vec<Vec<u8>>,
    pub pawn_from_black: Vec<Vec<u8>>,
    /// The same attacker lists as a8-numbered bit sets, so the exchange can
    /// skip a list whose squares hold none of the wanted pieces.
    pub knight_mask: Vec<u64>,
    pub king_mask: Vec<u64>,
    pub pawn_mask_white: Vec<u64>,
    pub pawn_mask_black: Vec<u64>,
}

pub static TABLES: LazyLock<Tables> = LazyLock::new(|| {
    let on = |r: i32, f: i32| (0..8).contains(&r) && (0..8).contains(&f);
    let dirs = [
        (-1, -1),
        (-1, 1),
        (1, -1),
        (1, 1),
        (-1, 0),
        (0, -1),
        (0, 1),
        (1, 0),
    ];
    let mut ray = Vec::with_capacity(512);
    let mut knight_from = Vec::with_capacity(64);
    let mut king_from = Vec::with_capacity(64);
    for sq in 0..64i32 {
        let (r, f) = (sq >> 3, sq & 7);
        for (dr, df) in dirs {
            let mut list = Vec::new();
            let (mut rr, mut ff) = (r + dr, f + df);
            while on(rr, ff) {
                list.push((rr * 8 + ff) as u8);
                rr += dr;
                ff += df;
            }
            ray.push(list);
        }
        let mut kn = Vec::new();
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
            if on(r + dr, f + df) {
                kn.push(((r + dr) * 8 + f + df) as u8);
            }
        }
        let mut kg = Vec::new();
        for (dr, df) in dirs {
            if on(r + dr, f + df) {
                kg.push(((r + dr) * 8 + f + df) as u8);
            }
        }
        knight_from.push(kn);
        king_from.push(kg);
    }
    // see.js PAWN_FROM: white attackers at sq+7, sq+9; black at sq-7, sq-9.
    let mut pawn_from_white = Vec::with_capacity(64);
    let mut pawn_from_black = Vec::with_capacity(64);
    for sq in 0..64i32 {
        let mut w = Vec::new();
        let mut b = Vec::new();
        for o in [7, 9] {
            let t = sq + o;
            if (0..=63).contains(&t) && ((t & 7) - (sq & 7)).abs() == 1 {
                w.push(t as u8);
            }
        }
        for o in [-7, -9] {
            let t = sq + o;
            if (0..=63).contains(&t) && ((t & 7) - (sq & 7)).abs() == 1 {
                b.push(t as u8);
            }
        }
        pawn_from_white.push(w);
        pawn_from_black.push(b);
    }
    let masks = |lists: &Vec<Vec<u8>>| -> Vec<u64> {
        lists
            .iter()
            .map(|list| list.iter().fold(0u64, |m, &q| m | (1u64 << q)))
            .collect()
    };
    let knight_mask = masks(&knight_from);
    let king_mask = masks(&king_from);
    let pawn_mask_white = masks(&pawn_from_white);
    let pawn_mask_black = masks(&pawn_from_black);
    Tables {
        ray,
        knight_mask,
        king_mask,
        pawn_mask_white,
        pawn_mask_black,
        knight_from,
        king_from,
        pawn_from_white,
        pawn_from_black,
    }
});

/// Coach2 ray directions, in the same order as `Tables::ray`.
const RAY_DIRECTIONS: [(i32, i32); 8] = [
    (-1, -1),
    (-1, 1),
    (1, -1),
    (1, 1),
    (-1, 0),
    (0, -1),
    (0, 1),
    (1, 0),
];

const fn build_ray_masks() -> [[u64; 8]; 64] {
    let mut table = [[0u64; 8]; 64];
    let mut sq = 0;
    while sq < 64 {
        let (r, f) = (sq / 8, sq % 8);
        let mut d = 0;
        while d < 8 {
            let (dr, df) = RAY_DIRECTIONS[d];
            let (mut rr, mut ff) = (r + dr, f + df);
            let mut mask = 0u64;
            while rr >= 0 && rr < 8 && ff >= 0 && ff < 8 {
                mask |= 1u64 << (rr * 8 + ff);
                rr += dr;
                ff += df;
            }
            table[sq as usize][d] = mask;
            d += 1;
        }
        sq += 1;
    }
    table
}

/// `Tables::ray` as bit sets in the a8 numbering (bit i = square i).
static RAY_MASKS: [[u64; 8]; 64] = build_ray_masks();

/// The first occupied square walking ray `d` out from `square`, the square
/// the released scan stops on. Rays 2, 3, 6 and 7 run toward higher indices.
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

/// Mailbox occupancy as a8-numbered bits.
#[cfg(debug_assertions)]
fn occupancy_bits(occ: &[i8; 64]) -> u64 {
    occ.iter()
        .enumerate()
        .filter(|(_, &p)| p != EMPTY)
        .fold(0u64, |bits, (i, _)| bits | (1u64 << i))
}

pub fn piece_value(piece: i8) -> i32 {
    match piece.abs() {
        PAWN => 100,
        KNIGHT => 300,
        BISHOP => 310,
        ROOK => 500,
        QUEEN => 900,
        KING => 30_000,
        _ => 0,
    }
}

/// `SEE.evaluateCapture`.
pub fn evaluate_capture(pos: &Pos, mv: &JsMove) -> i32 {
    if !mv.is_capture() {
        return 0;
    }
    exchange(pos, mv)
}

/// `SEE.evaluateMove`.
pub fn evaluate_move(pos: &Pos, mv: &JsMove) -> i32 {
    exchange(pos, mv)
}

fn exchange(pos: &Pos, mv: &JsMove) -> i32 {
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

#[cfg(debug_assertions)]
fn least_valuable_attacker_scan(
    occ: &mut [i8; 64],
    square: usize,
    side: i32,
    wk: i32,
    bk: i32,
) -> Option<(usize, i8)> {
    let t = &*TABLES;
    let sign: i8 = if side > 0 { 1 } else { -1 };
    let pawn = PAWN * sign;
    let pawns = if side > 0 {
        &t.pawn_from_white[square]
    } else {
        &t.pawn_from_black[square]
    };
    for &from in pawns {
        let from = from as usize;
        if occ[from] == pawn && !exposes_own_king_scan(occ, from, square, pawn, side, wk, bk) {
            return Some((from, pawn));
        }
    }
    let knight = KNIGHT * sign;
    for &from in &t.knight_from[square] {
        let from = from as usize;
        if occ[from] == knight && !exposes_own_king_scan(occ, from, square, knight, side, wk, bk) {
            return Some((from, knight));
        }
    }
    for pass in 0..3 {
        let piece = match pass {
            0 => BISHOP,
            1 => ROOK,
            _ => QUEEN,
        } * sign;
        let d0 = if pass == 1 { 4 } else { 0 };
        let d1 = if pass == 0 { 4 } else { 8 };
        for d in d0..d1 {
            for &from in &t.ray[square * 8 + d] {
                let from = from as usize;
                let p = occ[from];
                if p == EMPTY {
                    continue;
                }
                if p == piece && !exposes_own_king_scan(occ, from, square, piece, side, wk, bk) {
                    return Some((from, piece));
                }
                break;
            }
        }
    }
    let king = KING * sign;
    for &from in &t.king_from[square] {
        if occ[from as usize] == king {
            return Some((from as usize, king));
        }
    }
    None
}

#[cfg(debug_assertions)]
fn exposes_own_king_scan(
    occ: &mut [i8; 64],
    from: usize,
    target: usize,
    piece: i8,
    side: i32,
    wk: i32,
    bk: i32,
) -> bool {
    let king = if side > 0 { wk } else { bk };
    if king < 0 {
        return false;
    }
    let captured = occ[target];
    occ[from] = EMPTY;
    occ[target] = piece;
    let exposed = king_exposed_to_slider_scan(occ, king as usize, side);
    occ[from] = piece;
    occ[target] = captured;
    exposed
}

#[cfg(debug_assertions)]
fn king_exposed_to_slider_scan(occ: &[i8; 64], king: usize, side: i32) -> bool {
    let t = &*TABLES;
    let enemy: i8 = if side > 0 { -1 } else { 1 };
    for d in 0..8 {
        let slider = if d < 4 { BISHOP * enemy } else { ROOK * enemy };
        for &sq in &t.ray[king * 8 + d] {
            let p = occ[sq as usize];
            if p == EMPTY {
                continue;
            }
            if p == slider || p == QUEEN * enemy {
                return true;
            }
            break;
        }
    }
    false
}

// ------------------------------------------------------------ givesCheck

fn step_is_valid(previous: i32, current: i32, direction: i32) -> bool {
    let (pr, pf) = (previous >> 3, previous & 7);
    let (cr, cf) = (current >> 3, current & 7);
    match direction {
        -1 => cr == pr && cf == pf - 1,
        1 => cr == pr && cf == pf + 1,
        -8 => cf == pf && cr == pr - 1,
        8 => cf == pf && cr == pr + 1,
        -9 => cr == pr - 1 && cf == pf - 1,
        -7 => cr == pr - 1 && cf == pf + 1,
        7 => cr == pr + 1 && cf == pf - 1,
        9 => cr == pr + 1 && cf == pf + 1,
        _ => false,
    }
}

/// `MoveOrdering.givesCheck`, evaluated on the position before the move.
pub fn gives_check(pos: &Pos, mv: &JsMove) -> bool {
    let checks = gives_check_bits(pos, mv);
    debug_assert_eq!(checks, gives_check_scan(pos, mv), "gives_check drift");
    checks
}

/// `gives_check_scan` with magic lookups on the pre-move occupancy. The
/// released walks test the squares strictly between two squares on the
/// pre-move board (the moving piece still on `from`, en passant and castling
/// rook moves ignored); a slider attack set from the king includes a square
/// exactly when those squares are empty, so the answers are identical.
fn gives_check_bits(pos: &Pos, mv: &JsMove) -> bool {
    let white = mv.piece > 0;
    let king = i32::from(pos.king_square(!white));
    let kind = if mv.promoted != EMPTY {
        mv.promoted.abs()
    } else {
        mv.piece.abs()
    };
    let to = i32::from(mv.to);
    if kind == KNIGHT && is_knight_hop(to, king) {
        return true;
    }
    if kind == PAWN && is_pawn_attack(to, king, white) {
        return true;
    }
    let native = |square: i32| Square::index((square ^ 56) as usize);
    let occupied = pos.board().occupied();
    let (k, t, f) = (native(king), native(to), native(i32::from(mv.from)));
    if (kind == ROOK || kind == QUEEN) && get_rook_moves(k, occupied).has(t) {
        return true;
    }
    if (kind == BISHOP || kind == QUEEN) && get_bishop_moves(k, occupied).has(t) {
        return true;
    }
    // Discovered check: `from` on a line from the king with nothing between,
    // `to` not between them, and the first piece beyond `from` on that line
    // (pre-move board) is the mover's slider of the matching kind.
    let straight = k.rank() == f.rank() || k.file() == f.file();
    let diagonal = !straight
        && (k.rank() as i32 - f.rank() as i32).abs() == (k.file() as i32 - f.file() as i32).abs();
    if !straight && !diagonal {
        return false;
    }
    let between = get_between_rays(k, f);
    if between.has(t) || !(between & occupied).is_empty() {
        return false;
    }
    let attacks = |occ: BitBoard| {
        if straight {
            get_rook_moves(k, occ)
        } else {
            get_bishop_moves(k, occ)
        }
    };
    let beyond = attacks(occupied ^ f.bitboard()) & !attacks(occupied);
    let Some(square) = (beyond & occupied).next_square() else {
        return false;
    };
    let piece = pos.at(((square as usize) ^ 56) as u8);
    if (piece > 0) != white {
        return false;
    }
    slider_attacks_along(piece, if straight { 1 } else { 9 })
}

/// What `gives_check` reads from a position, gathered once for every move of
/// the side to move: the enemy king's attack sets on the pre-move board and
/// the pieces whose move uncovers a slider of the mover on that king.
pub struct CheckContext {
    white: bool,
    king: Square,
    knight: BitBoard,
    pawn: BitBoard,
    bishop: BitBoard,
    rook: BitBoard,
    /// Squares on a line from the king with nothing between, whose next
    /// piece beyond (pre-move board) is the mover's slider of that line.
    discoverers: BitBoard,
}

impl CheckContext {
    pub fn new(pos: &Pos) -> Self {
        let board = pos.board();
        let mover = board.side_to_move();
        let king = board.king(!mover);
        let occupied = board.occupied();
        let own = board.colors(mover);
        let queens = board.pieces(Piece::Queen);
        let straight_sliders = own & (board.pieces(Piece::Rook) | queens);
        let diagonal_sliders = own & (board.pieces(Piece::Bishop) | queens);
        let rook = get_rook_moves(king, occupied);
        let bishop = get_bishop_moves(king, occupied);
        let mut discoverers = BitBoard::EMPTY;
        for from in rook & occupied {
            let beyond = get_rook_moves(king, occupied ^ from.bitboard()) & !rook;
            if !(beyond & occupied & straight_sliders).is_empty() {
                discoverers |= from.bitboard();
            }
        }
        for from in bishop & occupied {
            let beyond = get_bishop_moves(king, occupied ^ from.bitboard()) & !bishop;
            if !(beyond & occupied & diagonal_sliders).is_empty() {
                discoverers |= from.bitboard();
            }
        }
        Self {
            white: mover == Color::White,
            king,
            knight: cozy_chess::get_knight_moves(king),
            pawn: cozy_chess::get_pawn_attacks(king, !mover),
            bishop,
            rook,
            discoverers,
        }
    }
}

/// `gives_check` for a move of the side to move, read from `ctx` (built on
/// the same position); debug builds check it against the released walk.
pub fn gives_check_in(ctx: &CheckContext, pos: &Pos, mv: &JsMove) -> bool {
    debug_assert_eq!(mv.piece > 0, ctx.white, "check context side drift");
    let kind = if mv.promoted != EMPTY {
        mv.promoted.abs()
    } else {
        mv.piece.abs()
    };
    let native = |square: u8| Square::index(usize::from(square ^ 56));
    let (to, from) = (native(mv.to), native(mv.from));
    let direct = match kind {
        KNIGHT => ctx.knight.has(to),
        PAWN => ctx.pawn.has(to),
        BISHOP => ctx.bishop.has(to),
        ROOK => ctx.rook.has(to),
        QUEEN => ctx.bishop.has(to) || ctx.rook.has(to),
        _ => false,
    };
    let checks = direct || (ctx.discoverers.has(from) && !get_between_rays(ctx.king, from).has(to));
    debug_assert_eq!(checks, gives_check_scan(pos, mv), "gives_check_in drift");
    checks
}

/// Literal port of the released check test (reference for the lookup above).
fn gives_check_scan(pos: &Pos, mv: &JsMove) -> bool {
    let white = mv.piece > 0;
    let king = i32::from(pos.king_square(!white));
    let kind = if mv.promoted != EMPTY {
        mv.promoted.abs()
    } else {
        mv.piece.abs()
    };
    let to = i32::from(mv.to);
    if kind == KNIGHT && is_knight_hop(to, king) {
        return true;
    }
    if kind == PAWN && is_pawn_attack(to, king, white) {
        return true;
    }
    if (kind == BISHOP || kind == ROOK || kind == QUEEN) && ray_connects(pos, to, king, kind) {
        return true;
    }
    gives_discovered_check(pos, mv, king)
}

fn gives_discovered_check(pos: &Pos, mv: &JsMove, king: i32) -> bool {
    let from = i32::from(mv.from);
    let direction = ray_direction_from_king(king, from);
    if direction == 0 {
        return false;
    }
    if square_blocks_ray(king, i32::from(mv.to), direction, from) {
        return false;
    }
    let mut current = king + direction;
    while current != from {
        if !(0..=63).contains(&current)
            || !step_is_valid(current - direction, current, direction)
            || pos.at(current as u8) != EMPTY
        {
            return false;
        }
        current += direction;
    }
    current += direction;
    while (0..=63).contains(&current) && step_is_valid(current - direction, current, direction) {
        let piece = pos.at(current as u8);
        if piece == EMPTY {
            current += direction;
            continue;
        }
        if (piece > 0) != (mv.piece > 0) {
            return false;
        }
        return slider_attacks_along(piece, direction);
    }
    false
}

fn ray_direction_from_king(king: i32, blocker: i32) -> i32 {
    let rank_delta = (blocker >> 3) - (king >> 3);
    let file_delta = (blocker & 7) - (king & 7);
    if rank_delta == 0 && file_delta != 0 {
        return if file_delta > 0 { 1 } else { -1 };
    }
    if file_delta == 0 && rank_delta != 0 {
        return if rank_delta > 0 { 8 } else { -8 };
    }
    if rank_delta.abs() == file_delta.abs() && rank_delta != 0 {
        if rank_delta > 0 {
            return if file_delta > 0 { 9 } else { 7 };
        }
        return if file_delta > 0 { -7 } else { -9 };
    }
    0
}

fn square_blocks_ray(king: i32, square: i32, direction: i32, stop: i32) -> bool {
    let mut current = king + direction;
    while current != stop {
        if !(0..=63).contains(&current) || !step_is_valid(current - direction, current, direction) {
            return false;
        }
        if current == square {
            return true;
        }
        current += direction;
    }
    false
}

fn slider_attacks_along(piece: i8, direction: i32) -> bool {
    let kind = piece.abs();
    if kind == QUEEN {
        return true;
    }
    if matches!(direction, -1 | 1 | -8 | 8) {
        return kind == ROOK;
    }
    kind == BISHOP
}

fn is_knight_hop(a: i32, b: i32) -> bool {
    let rd = ((a >> 3) - (b >> 3)).abs();
    let fd = ((a & 7) - (b & 7)).abs();
    (rd == 1 && fd == 2) || (rd == 2 && fd == 1)
}

fn is_pawn_attack(pawn: i32, target: i32, white: bool) -> bool {
    if ((pawn & 7) - (target & 7)).abs() != 1 {
        return false;
    }
    let step = if white { -1 } else { 1 };
    (target >> 3) == (pawn >> 3) + step
}

fn ray_connects(pos: &Pos, from: i32, king: i32, kind: i8) -> bool {
    let rank_delta = (king >> 3) - (from >> 3);
    let file_delta = (king & 7) - (from & 7);
    let direction = if kind != BISHOP && rank_delta == 0 && file_delta != 0 {
        if file_delta > 0 {
            1
        } else {
            -1
        }
    } else if kind != BISHOP && file_delta == 0 && rank_delta != 0 {
        if rank_delta > 0 {
            8
        } else {
            -8
        }
    } else if kind != ROOK && rank_delta.abs() == file_delta.abs() && rank_delta != 0 {
        if rank_delta > 0 {
            if file_delta > 0 {
                9
            } else {
                7
            }
        } else if file_delta > 0 {
            -7
        } else {
            -9
        }
    } else {
        0
    };
    if direction == 0 {
        return false;
    }
    let mut current = from;
    loop {
        let previous = current;
        current += direction;
        if !(0..=63).contains(&current) {
            return false;
        }
        if !step_is_valid(previous, current, direction) {
            return false;
        }
        if current == king {
            return true;
        }
        if pos.at(current as u8) != EMPTY {
            return false;
        }
    }
}
