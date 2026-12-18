//! King danger, a deliberate change from released 2.0.0 (see
//! `KING-SAFETY-PLAN.md`). Built only with the `coach3-king-safety` feature
//! and enabled by default in playing builds; UCI KingSafety=false disables it.
//!
//! For each king, enemy knights, bishops, rooks and queens that reach its
//! zone (the king's square, its neighbours and one rank further toward the
//! enemy) add danger by their count and weight, by the zone squares they hit,
//! by safe checking squares, and by shelter files without a friendly pawn.
//! The danger counts only with two or more attackers and an enemy queen, is
//! turned into centipawns quadratically, capped, and faded out with the
//! game phase so it does nothing in endgames.

use cozy_chess::{
    get_bishop_moves, get_king_moves, get_knight_moves, get_pawn_attacks, get_rook_moves, BitBoard,
    Board, Color, File, Piece,
};

/// Attacker weights by piece (pawn, knight, bishop, rook, queen, king).
const ATTACK_WEIGHT: [i32; 6] = [0, 2, 2, 3, 5, 0];
/// Danger per (attacker count x summed attacker weight).
const ATTACKER_UNIT: i32 = 16;
/// Danger per king-zone square hit (counted once per attacking piece).
const ZONE_HIT: i32 = 25;
/// Danger when the attacker has a piece of this type that can reach a safe
/// checking square (counted once per type).
const SAFE_CHECK: [i32; 6] = [0, 60, 45, 70, 60, 0];
/// Danger per shelter file (the king's file and its neighbours) with no
/// friendly pawn.
const OPEN_SHELTER_FILE: i32 = 40;
/// Quadratic scale: penalty = danger * danger / DANGER_DIVISOR.
const DANGER_DIVISOR: i32 = 4096;
/// Largest middlegame penalty, in centipawns.
const MAX_PENALTY: i32 = 400;
/// Coach 2's phase weights (knight, bishop 1; rook 2; queen 4), 24 at the start.
const PHASE_WEIGHT: [i32; 6] = [0, 1, 1, 2, 4, 0];

const ATTACKERS: [Piece; 4] = [Piece::Knight, Piece::Bishop, Piece::Rook, Piece::Queen];

fn attacks(piece: Piece, square: cozy_chess::Square, color: Color, occupied: BitBoard) -> BitBoard {
    match piece {
        Piece::Pawn => get_pawn_attacks(square, color),
        Piece::Knight => get_knight_moves(square),
        Piece::Bishop => get_bishop_moves(square, occupied),
        Piece::Rook => get_rook_moves(square, occupied),
        Piece::Queen => get_bishop_moves(square, occupied) | get_rook_moves(square, occupied),
        Piece::King => get_king_moves(square),
    }
}

fn all_attacks(board: &Board, color: Color) -> BitBoard {
    let occupied = board.occupied();
    let mut result = BitBoard::EMPTY;
    for piece in Piece::ALL {
        for square in board.colored_pieces(color, piece) {
            result |= attacks(piece, square, color, occupied);
        }
    }
    result
}

/// The king zone: the king, its neighbours, and those squares moved one rank
/// toward the enemy.
fn king_zone(board: &Board, color: Color) -> BitBoard {
    let king = board.king(color);
    let near = get_king_moves(king) | king.bitboard();
    let forward = if color == Color::White {
        BitBoard(near.0 << 8)
    } else {
        BitBoard(near.0 >> 8)
    };
    near | forward
}

/// The defender's danger in centipawns (0 or more), before the phase fade.
pub fn danger(board: &Board, defender: Color) -> i32 {
    let attacker = !defender;
    if board.colored_pieces(attacker, Piece::Queen).is_empty() {
        return 0;
    }
    let king = board.king(defender);
    let occupied = board.occupied();
    let zone = king_zone(board, defender);

    let mut count = 0;
    let mut weight = 0;
    let mut hits = 0;
    let mut by_type = [BitBoard::EMPTY; 6];
    for piece in ATTACKERS {
        for square in board.colored_pieces(attacker, piece) {
            let reach = attacks(piece, square, attacker, occupied);
            by_type[piece as usize] |= reach;
            let in_zone = (reach & zone).len() as i32;
            if in_zone > 0 {
                count += 1;
                weight += ATTACK_WEIGHT[piece as usize];
                hits += in_zone;
            }
        }
    }
    if count < 2 {
        return 0;
    }

    let safe = !(all_attacks(board, defender) | board.colors(attacker));
    let knight_checks = get_knight_moves(king) & safe;
    let bishop_checks = get_bishop_moves(king, occupied) & safe;
    let rook_checks = get_rook_moves(king, occupied) & safe;
    let mut checks = 0;
    for (piece, targets) in [
        (Piece::Knight, knight_checks),
        (Piece::Bishop, bishop_checks),
        (Piece::Rook, rook_checks),
        (Piece::Queen, bishop_checks | rook_checks),
    ] {
        if !(by_type[piece as usize] & targets).is_empty() {
            checks += SAFE_CHECK[piece as usize];
        }
    }

    let pawns = board.colored_pieces(defender, Piece::Pawn);
    let king_file = king.file() as usize;
    let mut open_files = 0;
    for file in king_file.saturating_sub(1)..=(king_file + 1).min(7) {
        if (pawns & File::index(file).bitboard()).is_empty() {
            open_files += 1;
        }
    }

    let d =
        ATTACKER_UNIT * count * weight + ZONE_HIT * hits + checks + OPEN_SHELTER_FILE * open_files;
    (d * d / DANGER_DIVISOR).min(MAX_PENALTY)
}

fn phase(board: &Board) -> i32 {
    let mut units = 0;
    for piece in Piece::ALL {
        units += PHASE_WEIGHT[piece as usize] * board.pieces(piece).len() as i32;
    }
    units.clamp(0, 24)
}

/// The king-danger term relative to White: Black's danger minus White's,
/// faded out with the game phase (full at phase 24, nothing at phase 0).
pub fn white_relative(board: &Board) -> i32 {
    let phase = phase(board);
    if phase == 0 {
        return 0;
    }
    let mg = danger(board, Color::Black) - danger(board, Color::White);
    let n = mg * phase;
    // Round half away from zero so the term stays colour-symmetric.
    if n >= 0 {
        (n + 12) / 24
    } else {
        -((-n + 12) / 24)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(fen: &str) -> Board {
        fen.parse().expect("valid FEN")
    }

    /// The same position with colours swapped and the board mirrored.
    fn mirrored(fen: &str) -> Board {
        let b = board(fen);
        let mut out = cozy_chess::BoardBuilder::empty();
        for square in b.occupied() {
            let piece = b.piece_on(square).unwrap();
            let color = b.color_on(square).unwrap();
            out.board[square.flip_rank() as usize] = Some((piece, !color));
        }
        out.side_to_move = !b.side_to_move();
        out.build().expect("mirrored board is legal")
    }

    #[test]
    fn start_position_and_queenless_positions_have_no_danger() {
        let start = board("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
        assert_eq!(danger(&start, Color::White), 0);
        assert_eq!(danger(&start, Color::Black), 0);
        assert_eq!(white_relative(&start), 0);
        // Rooks and bishops aimed at White's king but no black queen.
        let queenless = board("2b2rk1/p1p3pp/2p5/8/1b2N1Q1/4R2P/PPPP2PK/R1B2r2 w - - 3 20");
        assert_eq!(danger(&queenless, Color::White), 0);
    }

    #[test]
    fn exposed_king_under_attack_is_scored_as_danger() {
        // Black's knight, queen and rook all reach White's king zone and the
        // h-file is open; White has no queen, so Black's king is safe.
        let attacked = board("6k1/5ppp/8/8/6nq/7r/5PP1/6K1 w - - 0 1");
        let white = danger(&attacked, Color::White);
        assert!(white >= 100, "white king danger {white}");
        assert_eq!(danger(&attacked, Color::Black), 0);
        assert!(white_relative(&attacked) < 0);
        assert!(white <= MAX_PENALTY);
        // Take away the knight: only two attackers, less danger.
        let fewer = board("6k1/5ppp/8/8/7q/7r/5PP1/6K1 w - - 0 1");
        assert!(danger(&fewer, Color::White) < white);
    }

    #[test]
    fn colour_flip_gives_the_opposite_score() {
        for fen in [
            "2b2rk1/p1p3pp/2p5/8/1b1qN1Q1/4R2P/PPPP2PK/R1B2r2 w - - 3 20",
            "3rr1k1/5p2/2R3p1/pP1n4/1q1P3p/4P2P/1PQ2PP1/2R4K b - - 0 42",
            "r1bq1rk1/pp2bppp/2n1pn2/3p4/2PP4/2N1PN2/PP3PPP/R2QKB1R w KQ - 0 8",
            "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
        ] {
            let b = board(fen);
            let m = mirrored(fen);
            assert_eq!(white_relative(&b), -white_relative(&m), "{fen}");
            assert_eq!(danger(&b, Color::White), danger(&m, Color::Black), "{fen}");
        }
    }

    #[test]
    fn danger_fades_to_nothing_in_endgames() {
        // Queens alone: phase 8, so at most a third of the middlegame penalty.
        let b = board("6k1/5ppp/8/8/8/8/5PPP/3Q2K1 w - - 0 1");
        assert_eq!(white_relative(&b), 0);
        let bare = board("8/8/8/4k3/8/8/4K3/8 w - - 0 1");
        assert_eq!(white_relative(&bare), 0);
    }
}
