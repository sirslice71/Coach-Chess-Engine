//! Released Coach2 board state for the isolated search port.
//!
//! Squares use Coach2's a8 = 0 numbering (`js = cozy ^ 56`). Pieces use
//! Coach2's codes: pawn 1, knight 2, bishop 3, rook 4, queen 5, king 6,
//! black negative. Legal moves come from cozy-chess; everything Coach2's
//! search observes (hash, en-passant square, repetition stack, mailbox)
//! follows the released JavaScript board.
use crate::coach2_eval;
use cozy_chess::{Board, Color, Move, Piece, Square};
use std::sync::LazyLock;

pub const EMPTY: i8 = 0;
pub const PAWN: i8 = 1;
pub const KNIGHT: i8 = 2;
pub const BISHOP: i8 = 3;
pub const ROOK: i8 = 4;
pub const QUEEN: i8 = 5;
pub const KING: i8 = 6;

pub const FLAG_CAPTURE: u8 = 1;
pub const FLAG_EN_PASSANT: u8 = 2;
pub const FLAG_CASTLE_KING: u8 = 4;
pub const FLAG_CASTLE_QUEEN: u8 = 8;
pub const FLAG_PROMOTION: u8 = 16;
pub const FLAG_DOUBLE_PAWN: u8 = 32;

/// One Coach2 move with the cozy-chess move that plays it.
#[derive(Clone, Copy, Debug)]
pub struct JsMove {
    pub from: u8,
    pub to: u8,
    pub piece: i8,
    pub captured: i8,
    pub promoted: i8,
    pub flags: u8,
    pub cozy: Move,
    /// Move-ordering score written by the last scoring pass.
    pub score: i32,
    /// SEE value cached by capture scoring (`move.seeScore`).
    pub see: Option<i32>,
}

impl JsMove {
    pub fn square_key(&self) -> i32 {
        (i32::from(self.from) << 6) | i32::from(self.to)
    }

    pub fn key(&self) -> i32 {
        let promo = match self.promoted.abs() {
            KNIGHT => 1,
            BISHOP => 2,
            ROOK => 3,
            QUEEN => 4,
            _ => 0,
        };
        self.square_key() | (promo << 12)
    }

    pub fn is_capture(&self) -> bool {
        self.flags & (FLAG_CAPTURE | FLAG_EN_PASSANT) != 0
    }

    pub fn is_promotion(&self) -> bool {
        self.flags & FLAG_PROMOTION != 0
    }

    pub fn is_castle(&self) -> bool {
        self.flags & (FLAG_CASTLE_KING | FLAG_CASTLE_QUEEN) != 0
    }

    pub fn is_en_passant(&self) -> bool {
        self.flags & FLAG_EN_PASSANT != 0
    }

    /// Coach2 lab UCI text (castling as king two squares).
    pub fn uci(&self) -> String {
        let name = |s: u8| {
            let file = (b'a' + (s & 7)) as char;
            let rank = (b'8' - (s >> 3)) as char;
            format!("{file}{rank}")
        };
        let mut text = name(self.from) + &name(self.to);
        match self.promoted.abs() {
            QUEEN => text.push('q'),
            ROOK => text.push('r'),
            BISHOP => text.push('b'),
            KNIGHT => text.push('n'),
            _ => {}
        }
        text
    }
}

pub struct Zobrist {
    pub pieces: [[u64; 64]; 12],
    pub side: u64,
    pub castling: [u64; 16],
    pub ep: [u64; 8],
}

pub static ZOBRIST: LazyLock<Zobrist> = LazyLock::new(|| {
    let mut seed: u32 = 0xC934_5525;
    let mut next = || {
        let mut x = seed;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        seed = x;
        x
    };
    let mut random64 = || {
        let hi = u64::from(next());
        let lo = u64::from(next());
        (hi << 32) | lo
    };
    let mut pieces = [[0; 64]; 12];
    for row in &mut pieces {
        for value in row.iter_mut() {
            *value = random64();
        }
    }
    let side = random64();
    let mut castling = [0; 16];
    for value in &mut castling {
        *value = random64();
    }
    let mut ep = [0; 8];
    for value in &mut ep {
        *value = random64();
    }
    Zobrist {
        pieces,
        side,
        castling,
        ep,
    }
});

fn piece_index(piece: i8) -> usize {
    if piece > 0 {
        (piece - 1) as usize
    } else {
        (5 - piece) as usize
    }
}

/// Coach2 piece code (either colour) to the cozy-chess piece type.
#[cfg(feature = "coach4-nnue")]
fn cozy_piece(code: i8) -> Piece {
    match code.abs() {
        PAWN => Piece::Pawn,
        KNIGHT => Piece::Knight,
        BISHOP => Piece::Bishop,
        ROOK => Piece::Rook,
        QUEEN => Piece::Queen,
        _ => Piece::King,
    }
}

fn js_piece(piece: Piece, color: Color) -> i8 {
    let code = match piece {
        Piece::Pawn => PAWN,
        Piece::Knight => KNIGHT,
        Piece::Bishop => BISHOP,
        Piece::Rook => ROOK,
        Piece::Queen => QUEEN,
        Piece::King => KING,
    };
    if color == Color::White {
        code
    } else {
        -code
    }
}

pub fn js_square(square: Square) -> u8 {
    (square as u8) ^ 56
}

pub fn cozy_square(js: u8) -> Square {
    Square::index(usize::from(js ^ 56))
}

fn castling_index(board: &Board) -> usize {
    let white = board.castle_rights(Color::White);
    let black = board.castle_rights(Color::Black);
    usize::from(white.short.is_some())
        | (usize::from(white.long.is_some()) << 1)
        | (usize::from(black.short.is_some()) << 2)
        | (usize::from(black.long.is_some()) << 3)
}

#[derive(Clone)]
pub struct State {
    pub board: Board,
    pub sq: [i8; 64],
    pub ep: i8,
    pub hash: u64,
    pub halfmove: u32,
    /// Released `[midgame, endgame]` piece-square sums, White-relative, kept
    /// up to date by `make` alongside the Zobrist key.
    pub piece_squares: (i32, i32),
}

impl State {
    fn rehash(&mut self) {
        let z = &*ZOBRIST;
        let mut hash = 0;
        for (square, &piece) in self.sq.iter().enumerate() {
            if piece != EMPTY {
                hash ^= z.pieces[piece_index(piece)][square];
            }
        }
        if self.board.side_to_move() == Color::Black {
            hash ^= z.side;
        }
        hash ^= z.castling[castling_index(&self.board)];
        if self.ep >= 0 {
            hash ^= z.ep[(self.ep & 7) as usize];
        }
        self.hash = hash;
        self.piece_squares = coach2_eval::piece_square_sums(&self.board);
    }
}

/// Adds (or, with `sign` = -1, removes) one piece's piece-square terms.
fn shift_piece_squares(sums: &mut (i32, i32), piece: i8, square: usize, sign: i32) {
    let [midgame, endgame] = coach2_eval::PIECE_SQUARE_A8[piece_index(piece)][square];
    sums.0 += sign * midgame;
    sums.1 += sign * endgame;
}

/// Coach2 board: copy-make state stack plus the released repetition stack.
#[derive(Clone)]
pub struct Pos {
    stack: Vec<State>,
    rep: Vec<u64>,
    moves_made: usize,
    /// Coach 4.0 NNUE accumulators, one pair per entry of `stack`, kept only
    /// while a network is attached.
    #[cfg(feature = "coach4-nnue")]
    nnue: Option<crate::nnue::NnueStack>,
}

#[derive(Debug)]
pub struct PosError(pub String);

impl Pos {
    pub fn from_fen(fen: &str) -> Result<Self, PosError> {
        let board = Board::from_fen(fen, false).map_err(|e| PosError(format!("{e:?}")))?;
        // cozy-chess accepts kings on touching squares (only the side to move's
        // check is tested), but the side to move could then capture the other
        // king and eval would have no king to find. Refuse it like the other
        // impossible boards.
        if cozy_chess::get_king_moves(board.king(Color::White)).has(board.king(Color::Black)) {
            return Err(PosError("adjacent kings".into()));
        }
        let fields: Vec<&str> = fen.split_whitespace().collect();
        let ep = match fields.get(3) {
            Some(&"-") | None => -1,
            Some(text) => {
                let bytes = text.as_bytes();
                if bytes.len() != 2 {
                    return Err(PosError("bad en-passant field".into()));
                }
                let file = i8::try_from(bytes[0].wrapping_sub(b'a')).unwrap_or(-1);
                let rank = i8::try_from(bytes[1].wrapping_sub(b'1')).unwrap_or(-1);
                if !(0..8).contains(&file) || !(0..8).contains(&rank) {
                    return Err(PosError("bad en-passant field".into()));
                }
                (7 - rank) * 8 + file
            }
        };
        let halfmove = fields
            .get(4)
            .and_then(|t| t.parse::<u32>().ok())
            .unwrap_or(0);
        let mut sq = [EMPTY; 64];
        for square in board.occupied() {
            let piece = board.piece_on(square).expect("occupied");
            let color = board.color_on(square).expect("occupied");
            sq[js_square(square) as usize] = js_piece(piece, color);
        }
        let mut state = State {
            board,
            sq,
            ep,
            hash: 0,
            halfmove,
            piece_squares: (0, 0),
        };
        state.rehash();
        let rep = vec![state.hash];
        Ok(Self {
            stack: vec![state],
            rep,
            moves_made: 0,
            #[cfg(feature = "coach4-nnue")]
            nnue: None,
        })
    }

    pub fn startpos() -> Self {
        Self::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1")
            .expect("start position")
    }

    pub fn state(&self) -> &State {
        self.stack.last().expect("state")
    }

    pub fn board(&self) -> &Board {
        &self.state().board
    }

    pub fn hash(&self) -> u64 {
        self.state().hash
    }

    pub fn at(&self, square: u8) -> i8 {
        self.state().sq[square as usize]
    }

    pub fn white_to_move(&self) -> bool {
        self.board().side_to_move() == Color::White
    }

    pub fn side_sign(&self) -> i32 {
        if self.white_to_move() {
            1
        } else {
            -1
        }
    }

    pub fn halfmove(&self) -> u32 {
        self.state().halfmove
    }

    pub fn moves_made(&self) -> usize {
        self.moves_made
    }

    pub fn king_square(&self, white: bool) -> u8 {
        let color = if white { Color::White } else { Color::Black };
        js_square(self.board().king(color))
    }

    pub fn in_check(&self) -> bool {
        !self.board().checkers().is_empty()
    }

    /// Whether the legal move `mv`, which captures and promotes nothing,
    /// leaves the side to move next in check: what `make`, `in_check` and
    /// `undo` report, without building and dropping a state. Only the moved
    /// piece changes square, so the test is the enemy king's attack lookups
    /// on the board after the move. Castling, where a rook moves too, plays
    /// the move on a copy of the board instead.
    pub fn quiet_move_gives_check(&self, mv: &JsMove) -> bool {
        debug_assert!(!mv.is_capture() && !mv.is_promotion());
        let board = self.board();
        let checks = if mv.is_castle() {
            Self::played_gives_check(board, mv)
        } else {
            let us = board.side_to_move();
            let king = board.king(!us);
            let (from, to) = (mv.cozy.from, mv.cozy.to);
            let shift = from.bitboard() | to.bitboard();
            let occupied = board.occupied() ^ shift;
            let ours = |piece: Piece| {
                let bits = board.colored_pieces(us, piece);
                if bits.has(from) {
                    bits ^ shift
                } else {
                    bits
                }
            };
            let queens = ours(Piece::Queen);
            !(cozy_chess::get_pawn_attacks(king, !us) & ours(Piece::Pawn)).is_empty()
                || !(cozy_chess::get_knight_moves(king) & ours(Piece::Knight)).is_empty()
                || !(cozy_chess::get_bishop_moves(king, occupied) & (ours(Piece::Bishop) | queens))
                    .is_empty()
                || !(cozy_chess::get_rook_moves(king, occupied) & (ours(Piece::Rook) | queens))
                    .is_empty()
        };
        debug_assert_eq!(
            checks,
            Self::played_gives_check(board, mv),
            "quiet check test drift"
        );
        checks
    }

    fn played_gives_check(board: &Board, mv: &JsMove) -> bool {
        let mut after = board.clone();
        after.play_unchecked(mv.cozy);
        !after.checkers().is_empty()
    }

    /// Coach2 `pieceCount()`: every non-king piece of both colours.
    pub fn piece_count(&self) -> usize {
        self.board().occupied().len() as usize - 2
    }

    pub fn count(&self, white: bool, piece: Piece) -> usize {
        let color = if white { Color::White } else { Color::Black };
        self.board().colored_pieces(color, piece).len() as usize
    }

    pub fn non_pawn_count(&self, white: bool) -> usize {
        self.count(white, Piece::Knight)
            + self.count(white, Piece::Bishop)
            + self.count(white, Piece::Rook)
            + self.count(white, Piece::Queen)
    }

    pub fn legal_moves(&self) -> Vec<JsMove> {
        let state = self.state();
        let mut moves = super::ordering::pooled_moves();
        state.board.generate_moves(|piece_moves| {
            for mv in piece_moves {
                moves.push(convert(state, mv));
            }
            false
        });
        moves
    }

    /// `legal_moves()` filtered to captures (including en passant), in the
    /// same order, without converting the non-capturing moves.
    pub fn legal_captures(&self) -> Vec<JsMove> {
        let state = self.state();
        let board = &state.board;
        let us = board.side_to_move();
        let mut targets = board.colors(!us);
        if let Some(file) = board.en_passant() {
            let rank = if us == Color::White {
                cozy_chess::Rank::Sixth
            } else {
                cozy_chess::Rank::Third
            };
            targets |= cozy_chess::Square::new(file, rank).bitboard();
        }
        let mut moves = super::ordering::pooled_moves();
        board.generate_moves(|mut piece_moves| {
            piece_moves.to &= targets;
            for mv in piece_moves {
                let mv = convert(state, mv);
                if mv.is_capture() {
                    moves.push(mv);
                }
            }
            false
        });
        debug_assert!(
            moves.iter().map(JsMove::key).eq(self
                .legal_moves()
                .iter()
                .filter(|m| m.is_capture())
                .map(JsMove::key)),
            "capture generation drift"
        );
        moves
    }

    /// The legal captures (en passant included) and the quiet moves that
    /// quiescence considers as forcing candidates, each list in
    /// `legal_moves()` order, converting only those moves. A quiet move is
    /// a candidate when it promotes or castles, when its piece starts on a
    /// line through the enemy king (same file, rank or diagonal), or when
    /// its piece would attack that king from the destination by its own
    /// pattern (a pawn's diagonal step, a knight hop, a bishop diagonal,
    /// a rook line, or either for a queen; never for a king). Those are the
    /// released square tests, read from empty-board lookups.
    pub fn captures_and_quiet_candidates(&self) -> (Vec<JsMove>, Vec<JsMove>) {
        let state = self.state();
        let board = &state.board;
        let us = board.side_to_move();
        let own = board.colors(us);
        let enemy = board.colors(!us);
        let king = board.king(!us);
        let rook_rays = cozy_chess::get_rook_moves(king, cozy_chess::BitBoard::EMPTY);
        let bishop_rays = cozy_chess::get_bishop_moves(king, cozy_chess::BitBoard::EMPTY);
        let mut captures = super::ordering::pooled_moves();
        let mut quiets = super::ordering::pooled_moves();
        board.generate_moves(|piece_moves| {
            let from = piece_moves.from;
            let quiet_targets = if (rook_rays | bishop_rays).has(from) {
                cozy_chess::BitBoard::FULL
            } else {
                match piece_moves.piece {
                    Piece::Pawn => cozy_chess::get_pawn_attacks(king, !us),
                    Piece::Knight => cozy_chess::get_knight_moves(king),
                    Piece::Bishop => bishop_rays,
                    Piece::Rook => rook_rays,
                    Piece::Queen => rook_rays | bishop_rays,
                    Piece::King => own,
                }
            };
            let pawn = piece_moves.piece == Piece::Pawn;
            for mv in piece_moves {
                let capture = enemy.has(mv.to) || (pawn && mv.from.file() != mv.to.file());
                if capture {
                    captures.push(convert(state, mv));
                } else if mv.promotion.is_some() || quiet_targets.has(mv.to) {
                    quiets.push(convert(state, mv));
                }
            }
            false
        });
        #[cfg(debug_assertions)]
        {
            let (scan_captures, scan_quiets) = self.captures_and_quiet_candidates_scan();
            debug_assert!(
                captures
                    .iter()
                    .map(JsMove::key)
                    .eq(scan_captures.iter().map(JsMove::key)),
                "capture split drift"
            );
            debug_assert!(
                quiets
                    .iter()
                    .map(JsMove::key)
                    .eq(scan_quiets.iter().map(JsMove::key)),
                "quiet candidate drift"
            );
        }
        (captures, quiets)
    }

    /// The released square-by-square candidate test over `legal_moves()`
    /// (reference for `captures_and_quiet_candidates`).
    #[cfg(debug_assertions)]
    fn captures_and_quiet_candidates_scan(&self) -> (Vec<JsMove>, Vec<JsMove>) {
        let all = self.legal_moves();
        let captures: Vec<JsMove> = all.iter().filter(|m| m.is_capture()).copied().collect();
        let white = self.white_to_move();
        let enemy_king = i32::from(self.king_square(!white));
        let (kf, kr) = (enemy_king & 7, enemy_king >> 3);
        let mut quiets = Vec::new();
        for mv in all.iter().filter(|m| !m.is_capture()) {
            let mut candidate = mv.is_promotion() || mv.is_castle();
            if !candidate {
                let (from, to) = (i32::from(mv.from), i32::from(mv.to));
                let (fdf, fdr) = (((from & 7) - kf).abs(), ((from >> 3) - kr).abs());
                if fdf == 0 || fdr == 0 || fdf == fdr {
                    candidate = true;
                } else {
                    let (tf, tr) = (to & 7, to >> 3);
                    let (df, dr) = ((tf - kf).abs(), (tr - kr).abs());
                    candidate = match mv.piece.abs() {
                        2 => (df == 1 && dr == 2) || (df == 2 && dr == 1),
                        1 => df == 1 && if white { kr == tr - 1 } else { kr == tr + 1 },
                        3 => df == dr,
                        4 => df == 0 || dr == 0,
                        5 => df == 0 || dr == 0 || df == dr,
                        _ => false,
                    };
                }
            }
            if candidate {
                quiets.push(*mv);
            }
        }
        (captures, quiets)
    }

    /// `legal_moves().len()` without building the list.
    pub fn legal_move_count(&self) -> usize {
        let mut count = 0;
        self.board().generate_moves(|piece_moves| {
            count += piece_moves.len();
            false
        });
        debug_assert_eq!(count, self.legal_moves().len(), "move count drift");
        count
    }

    pub fn has_legal_move(&self) -> bool {
        self.board().generate_moves(|_| true)
    }

    pub fn make(&mut self, mv: &JsMove) {
        let z = &*ZOBRIST;
        // Clone the current state straight into the stack's next slot and
        // update it there, rather than building it aside and moving it in.
        let top = self.stack.len() - 1;
        self.stack.extend_from_within(top..);
        let next = self.stack.last_mut().expect("state");
        let white = next.board.side_to_move() == Color::White;
        // Incremental Zobrist update; equal to a full State::rehash (checked in
        // debug builds and by the node-for-node parity gate).
        let mut hash = next.hash ^ z.side ^ z.castling[castling_index(&next.board)];
        if next.ep >= 0 {
            hash ^= z.ep[(next.ep & 7) as usize];
        }
        next.board.play_unchecked(mv.cozy);
        let from = mv.from as usize;
        let to = mv.to as usize;
        let mut sums = next.piece_squares;
        hash ^= z.pieces[piece_index(mv.piece)][from];
        shift_piece_squares(&mut sums, mv.piece, from, -1);
        next.sq[from] = EMPTY;
        let placed = if mv.is_promotion() {
            mv.promoted
        } else {
            mv.piece
        };
        let captured = next.sq[to];
        if captured != EMPTY {
            hash ^= z.pieces[piece_index(captured)][to];
            shift_piece_squares(&mut sums, captured, to, -1);
        }
        hash ^= z.pieces[piece_index(placed)][to];
        shift_piece_squares(&mut sums, placed, to, 1);
        next.sq[to] = placed;
        if mv.is_en_passant() {
            let victim = if white { to + 8 } else { to - 8 };
            hash ^= z.pieces[piece_index(next.sq[victim])][victim];
            shift_piece_squares(&mut sums, next.sq[victim], victim, -1);
            next.sq[victim] = EMPTY;
        }
        if mv.is_castle() {
            let rook = if white { ROOK } else { -ROOK };
            let (a, b) = if mv.flags & FLAG_CASTLE_KING != 0 {
                (from + 3, from + 1)
            } else {
                (from - 4, from - 1)
            };
            hash ^= z.pieces[piece_index(rook)][a] ^ z.pieces[piece_index(rook)][b];
            shift_piece_squares(&mut sums, rook, a, -1);
            shift_piece_squares(&mut sums, rook, b, 1);
            next.sq[a] = EMPTY;
            next.sq[b] = rook;
        }
        next.halfmove = if mv.piece.abs() == PAWN || mv.is_capture() {
            0
        } else {
            next.halfmove + 1
        };
        next.ep = -1;
        if mv.piece == PAWN && mv.from.wrapping_sub(mv.to) == 16 {
            next.ep = (mv.from - 8) as i8;
        }
        if mv.piece == -PAWN && mv.to.wrapping_sub(mv.from) == 16 {
            next.ep = (mv.from + 8) as i8;
        }
        hash ^= z.castling[castling_index(&next.board)];
        if next.ep >= 0 {
            hash ^= z.ep[(next.ep & 7) as usize];
        }
        next.hash = hash;
        next.piece_squares = sums;
        #[cfg(debug_assertions)]
        {
            let incremental = (next.hash, next.piece_squares);
            next.rehash();
            debug_assert_eq!(
                incremental,
                (next.hash, next.piece_squares),
                "incremental Zobrist or piece-square drift"
            );
        }
        self.rep.push(next.hash);
        self.moves_made += 1;
        #[cfg(feature = "coach4-nnue")]
        self.nnue_make(mv, white, captured);
    }

    pub fn undo(&mut self) {
        self.stack.pop();
        self.rep.pop();
        self.moves_made -= 1;
        #[cfg(feature = "coach4-nnue")]
        if let Some(nnue) = self.nnue.as_mut() {
            nnue.pop();
        }
    }

    /// Coach2 `makeNullMove`: clears en passant, flips side, keeps the
    /// halfmove clock and pushes nothing on the repetition stack.
    pub fn make_null(&mut self) {
        let mut next = self.state().clone();
        next.board = next
            .board
            .null_move()
            .expect("null move only when not in check");
        let z = &*ZOBRIST;
        if next.ep >= 0 {
            next.hash ^= z.ep[(next.ep & 7) as usize];
        }
        next.hash ^= z.side;
        next.ep = -1;
        self.stack.push(next);
        #[cfg(feature = "coach4-nnue")]
        if let Some(nnue) = self.nnue.as_mut() {
            nnue.push_null();
        }
    }

    pub fn undo_null(&mut self) {
        self.stack.pop();
        #[cfg(feature = "coach4-nnue")]
        if let Some(nnue) = self.nnue.as_mut() {
            nnue.pop();
        }
    }

    /// Attaches a network (or detaches with `None`) and computes the
    /// accumulators of every position on the stack from scratch.
    #[cfg(feature = "coach4-nnue")]
    pub fn set_network(&mut self, net: Option<std::sync::Arc<crate::nnue::Network>>) {
        self.nnue = net.map(|net| {
            let mut stack = crate::nnue::NnueStack::new(net);
            for state in &self.stack {
                stack.push_refresh(&state.board);
            }
            stack
        });
    }

    /// The kept accumulators, when a network is attached.
    #[cfg(feature = "coach4-nnue")]
    pub fn nnue(&self) -> Option<&crate::nnue::NnueStack> {
        self.nnue.as_ref()
    }

    #[cfg(feature = "coach4-nnue")]
    pub fn set_nnue_lazy(&mut self, enabled: bool) {
        if let Some(stack) = self.nnue.as_mut() {
            stack.set_lazy(enabled);
        }
    }

    /// Side-to-move NNUE score of the current position, if a net is attached.
    #[cfg(feature = "coach4-nnue")]
    pub fn nnue_eval(&mut self) -> Option<i32> {
        let stm = self.board().side_to_move();
        self.nnue.as_mut().map(|n| n.evaluate(stm))
    }

    /// Incremental accumulator update for `mv`, already played on the top
    /// state. `captured` is what stood on `mv.to` before the move.
    #[cfg(feature = "coach4-nnue")]
    fn nnue_make(&mut self, mv: &JsMove, white: bool, captured: i8) {
        let Some(nnue) = self.nnue.as_mut() else {
            return;
        };
        let us = if white { Color::White } else { Color::Black };
        let them = !us;
        // Coach2 squares are a8 = 0; the net's are a1 = 0.
        let sq = |js: usize| js ^ 56;
        let from = mv.from as usize;
        let to = mv.to as usize;
        let mover = cozy_piece(mv.piece);
        let mut subs = [(us, mover, sq(from)); 2];
        let mut adds = [(us, mover, sq(to)); 2];
        let (mut n_sub, mut n_add) = (1, 1);
        if mv.is_promotion() {
            adds[0].1 = cozy_piece(mv.promoted);
        }
        if captured != EMPTY {
            subs[1] = (them, cozy_piece(captured), sq(to));
            n_sub = 2;
        }
        if mv.is_en_passant() {
            let victim = if white { to + 8 } else { to - 8 };
            subs[1] = (them, Piece::Pawn, sq(victim));
            n_sub = 2;
        }
        if mv.is_castle() {
            let (a, b) = if mv.flags & FLAG_CASTLE_KING != 0 {
                (from + 3, from + 1)
            } else {
                (from - 4, from - 1)
            };
            subs[1] = (us, Piece::Rook, sq(a));
            adds[1] = (us, Piece::Rook, sq(b));
            (n_sub, n_add) = (2, 2);
        }
        nnue.push_update(&subs[..n_sub], &adds[..n_add]);
        #[cfg(debug_assertions)]
        {
            let board = &self.stack.last().expect("state").board;
            let nnue = self.nnue.as_mut().expect("nnue");
            // Debug invariant checks deliberately realize the frame. Release
            // lazy builds only do this when evaluation requests it.
            nnue.materialize();
            let mut fresh = vec![0i16; nnue.top().len()];
            nnue.net.refresh(board, &mut fresh);
            debug_assert_eq!(nnue.top(), &fresh[..], "NNUE accumulator drift");
        }
    }

    /// Coach2 `repetitionCount()` over the released stack layout.
    pub fn repetition_count(&self) -> usize {
        let Some(&current) = self.rep.last() else {
            return 0;
        };
        let len = self.rep.len() as i64;
        let stop = (len - 1 - i64::from(self.halfmove())).max(0);
        let mut count = 0;
        let mut i = len - 1;
        while i >= stop {
            if self.rep[i as usize] == current {
                count += 1;
            }
            i -= 2;
        }
        count
    }

    /// `repetition_count() >= at_least`, stopping the walk back through the
    /// history once that many matches are found.
    pub fn repeats_at_least(&self, at_least: usize) -> bool {
        let reached = 'walk: {
            let Some(&current) = self.rep.last() else {
                break 'walk at_least == 0;
            };
            let len = self.rep.len() as i64;
            let stop = (len - 1 - i64::from(self.halfmove())).max(0);
            let mut count = 0;
            let mut i = len - 1;
            while i >= stop {
                if self.rep[i as usize] == current {
                    count += 1;
                    if count >= at_least {
                        break 'walk true;
                    }
                }
                i -= 2;
            }
            count >= at_least
        };
        debug_assert_eq!(
            reached,
            self.repetition_count() >= at_least,
            "repetition drift"
        );
        reached
    }

    /// Sound material-only dead positions; deliberately not a fortress solver.
    pub fn insufficient_material(&self) -> bool {
        let board = self.board();
        if !(board.pieces(Piece::Pawn) | board.pieces(Piece::Rook) | board.pieces(Piece::Queen))
            .is_empty()
        {
            return false;
        }
        let knights = board.pieces(Piece::Knight);
        let bishops = board.pieces(Piece::Bishop);
        if knights.len() + bishops.len() <= 1 {
            return true;
        }
        if !knights.is_empty() {
            return false;
        }
        let mut colors = 0_u8;
        for square in bishops {
            let index = square as usize;
            colors |= 1 << ((index / 8 + index % 8) & 1);
        }
        colors != 3
    }

    pub fn is_rule_draw(&self) -> bool {
        self.insufficient_material() || self.halfmove() >= 100 || self.repeats_at_least(3)
    }

    pub fn find_uci(&self, text: &str) -> Option<JsMove> {
        self.legal_moves().into_iter().find(|m| m.uci() == text)
    }

    pub fn apply_uci(&mut self, text: &str) -> Result<(), PosError> {
        let mv = self
            .find_uci(text)
            .ok_or_else(|| PosError(format!("illegal move {text}")))?;
        self.make(&mv);
        Ok(())
    }
}

fn convert(state: &State, mv: Move) -> JsMove {
    let from = js_square(mv.from);
    let piece = state.sq[from as usize];
    let us = state.board.side_to_move();
    if piece.abs() == KING && state.board.colors(us).has(mv.to) {
        let king_side = mv.to.file() > mv.from.file();
        return JsMove {
            from,
            to: if king_side { from + 2 } else { from - 2 },
            piece,
            captured: EMPTY,
            promoted: EMPTY,
            flags: if king_side {
                FLAG_CASTLE_KING
            } else {
                FLAG_CASTLE_QUEEN
            },
            cozy: mv,
            score: 0,
            see: None,
        };
    }
    let to = js_square(mv.to);
    let mut captured = state.sq[to as usize];
    let mut flags = 0;
    if captured != EMPTY {
        flags |= FLAG_CAPTURE;
    }
    if piece.abs() == PAWN {
        if (from & 7) != (to & 7) && captured == EMPTY {
            flags |= FLAG_EN_PASSANT;
            captured = if piece > 0 { -PAWN } else { PAWN };
        }
        if from.abs_diff(to) == 16 {
            flags |= FLAG_DOUBLE_PAWN;
        }
    }
    let mut promoted = EMPTY;
    if let Some(p) = mv.promotion {
        promoted = js_piece(p, us);
        flags |= FLAG_PROMOTION;
    }
    JsMove {
        from,
        to,
        piece,
        captured,
        promoted,
        flags,
        cozy: mv,
        score: 0,
        see: None,
    }
}
