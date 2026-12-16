use cozy_chess::{util, Board, Color, Move, Piece, Rank, Square};

pub const MAX_MOVES: usize = 256;
const EMPTY_MOVE: Move = Move {
    from: Square::A1,
    to: Square::A1,
    promotion: None,
};

/// Search move generation uses stack storage, not a fresh Vec at every node.
pub struct MoveList {
    moves: [Move; MAX_MOVES],
    len: usize,
}

impl MoveList {
    pub fn new(board: &Board) -> Self {
        let mut list = Self {
            moves: [EMPTY_MOVE; MAX_MOVES],
            len: 0,
        };
        board.generate_moves(|batch| {
            for mv in batch {
                assert!(list.len < MAX_MOVES, "legal move buffer exhausted");
                list.moves[list.len] = mv;
                list.len += 1;
            }
            false
        });
        list
    }

    #[cfg(any(feature = "q-legal-probe", test))]
    pub(crate) fn empty() -> Self {
        Self {
            moves: [EMPTY_MOVE; MAX_MOVES],
            len: 0,
        }
    }

    #[cfg(any(feature = "q-legal-probe", test))]
    pub(crate) fn push(&mut self, mv: Move) {
        assert!(self.len < MAX_MOVES, "legal move buffer exhausted");
        self.moves[self.len] = mv;
        self.len += 1;
    }

    pub fn as_slice(&self) -> &[Move] {
        &self.moves[..self.len]
    }
    pub fn as_mut_slice(&mut self) -> &mut [Move] {
        &mut self.moves[..self.len]
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn len(&self) -> usize {
        self.len
    }

    pub(crate) fn retain(&mut self, mut keep: impl FnMut(Move) -> bool) {
        let mut retained = 0;
        for index in 0..self.len {
            let mv = self.moves[index];
            if keep(mv) {
                self.moves[retained] = mv;
                retained += 1;
            }
        }
        self.len = retained;
    }
}

#[derive(Clone)]
struct PositionSnapshot {
    board: Board,
    halfmove_clock: u64,
}

#[derive(Clone, Default)]
pub struct Position {
    board: Board,
    previous: Vec<PositionSnapshot>,
    halfmove_clock: u64,
}

impl Position {
    pub fn from_fen(fen: &str) -> Result<Self, String> {
        let mut fields: Vec<&str> = fen.split_whitespace().collect();
        let extended = if fields.len() == 6
            && !fields[4].is_empty()
            && fields[4].bytes().all(|byte| byte.is_ascii_digit())
        {
            fields[4].parse::<u64>().ok().filter(|&clock| clock > 100)
        } else {
            None
        };
        let board = if extended.is_some() {
            // Cozy caps its internal rule-50 clock; keep the real FEN counter separately.
            fields[4] = "100";
            Board::from_fen(&fields.join(" "), false)
        } else {
            Board::from_fen(fen, false)
        }
        .map_err(|error| error.to_string())?;
        let halfmove_clock = extended.unwrap_or(u64::from(board.halfmove_clock()));
        Ok(Self {
            board,
            previous: Vec::new(),
            halfmove_clock,
        })
    }
    /// Original FEN counter, not Cozy's bounded rule-50 counter.
    pub fn halfmove_clock(&self) -> u64 {
        self.halfmove_clock
    }
    /// Serialize the actual halfmove metadata, including counters above 100.
    pub fn fen(&self) -> String {
        let fen = self.board.to_string();
        if self.halfmove_clock == u64::from(self.board.halfmove_clock()) {
            return fen;
        }
        let mut fields: Vec<String> = fen.split_whitespace().map(str::to_owned).collect();
        fields[4] = self.halfmove_clock.to_string();
        fields.join(" ")
    }
    /// Legal board; its internal halfmove counter is capped at 100 by Cozy.
    pub fn board(&self) -> &Board {
        &self.board
    }
    pub fn play_uci(&mut self, text: &str) -> Result<Move, String> {
        let mv = parse_move(&self.board, text)?;
        let reversible = self.board.piece_on(mv.from) != Some(Piece::Pawn)
            && !self.board.colors(!self.board.side_to_move()).has(mv.to);
        let next_clock = if reversible {
            self.halfmove_clock
                .checked_add(1)
                .ok_or("halfmove counter overflow")?
        } else {
            0
        };
        self.previous.push(PositionSnapshot {
            board: self.board.clone(),
            halfmove_clock: self.halfmove_clock,
        });
        self.board.play_unchecked(mv);
        self.halfmove_clock = next_clock;
        Ok(mv)
    }
    pub fn undo(&mut self) -> bool {
        if let Some(snapshot) = self.previous.pop() {
            self.board = snapshot.board;
            self.halfmove_clock = snapshot.halfmove_clock;
            true
        } else {
            false
        }
    }
    pub fn history_keys(&self) -> Vec<u64> {
        self.previous
            .iter()
            .map(|snapshot| &snapshot.board)
            .chain(std::iter::once(&self.board))
            .map(repetition_key)
            .collect()
    }
    pub fn is_threefold(&self) -> bool {
        let keys = self.history_keys();
        keys.iter()
            .rev()
            .take(
                usize::try_from(self.halfmove_clock)
                    .unwrap_or(usize::MAX)
                    .saturating_add(1),
            )
            .filter(|&&key| key == *keys.last().unwrap())
            .count()
            >= 3
    }
}

pub fn parse_move(board: &Board, text: &str) -> Result<Move, String> {
    let mv = util::parse_uci_move(board, text).map_err(|_| format!("invalid UCI move: {text}"))?;
    if !board.is_legal(mv) {
        return Err(format!("illegal move: {text}"));
    }
    Ok(mv)
}

pub fn move_text(board: &Board, mv: Move) -> String {
    util::display_uci_move(board, mv).to_string()
}

pub fn is_tactical(board: &Board, mv: Move) -> bool {
    mv.promotion.is_some()
        || board.colors(!board.side_to_move()).has(mv.to)
        || (board.piece_on(mv.from) == Some(Piece::Pawn) && mv.from.file() != mv.to.file())
}

/// An uncapturable EP field must not distinguish otherwise identical positions.
pub fn repetition_key(board: &Board) -> u64 {
    if let Some(file) = board.en_passant() {
        let target = Square::new(file, Rank::Sixth.relative_to(board.side_to_move()));
        let mut capturable = false;
        board.generate_moves_for(
            board.colored_pieces(board.side_to_move(), Piece::Pawn),
            |batch| {
                if batch.from.file() != file && batch.to.has(target) {
                    capturable = true;
                }
                capturable
            },
        );
        if !capturable {
            return board.hash_without_ep();
        }
    }
    board.hash()
}

pub fn insufficient_material(board: &Board) -> bool {
    if !(board.pieces(Piece::Pawn) | board.pieces(Piece::Rook) | board.pieces(Piece::Queen))
        .is_empty()
    {
        return false;
    }
    let knights = board.pieces(Piece::Knight);
    let bishops = board.pieces(Piece::Bishop);
    if (knights | bishops).len() <= 1 {
        return true;
    }
    if !knights.is_empty() {
        return false;
    }
    let mut color = None;
    for sq in bishops {
        let light = (sq.file() as usize + sq.rank() as usize) % 2;
        if color.is_some_and(|c| c != light) {
            return false;
        }
        color = Some(light);
    }
    true
}

pub fn perft(board: &Board, depth: u8) -> u64 {
    if depth == 0 {
        return 1;
    }
    let mut nodes = 0;
    board.generate_moves(|batch| {
        if depth == 1 {
            nodes += batch.len() as u64;
        } else {
            for mv in batch {
                let mut child = board.clone();
                child.play_unchecked(mv);
                nodes += perft(&child, depth - 1);
            }
        }
        false
    });
    nodes
}

#[cfg(any(feature = "eval-tables", test))]
const EVAL_TABLES: [[(i32, i32); 64]; 6] = make_eval_tables();

#[cfg(any(feature = "eval-tables", test))]
const fn make_eval_tables() -> [[(i32, i32); 64]; 6] {
    let values = [100, 320, 330, 500, 900, 0];
    let mut tables = [[(0, 0); 64]; 6];
    let mut piece = 0;
    while piece < 6 {
        let mut square = 0;
        while square < 64 {
            let rank = (square / 8) as i32;
            let file = (square % 8) as i32;
            let central = 6 - (2 * file - 7).abs() / 2 - (2 * rank - 7).abs() / 2;
            let (mid, end) = match piece {
                0 => (rank * 5, rank * 12),
                1 => (central * 9, central * 6),
                2 => (central * 5, central * 5),
                3 => (rank * 2, central * 2),
                4 => (central * 2, central * 4),
                _ => (-central * 5, central * 10),
            };
            tables[piece][square] = (values[piece] + mid, values[piece] + end);
            square += 1;
        }
        piece += 1;
    }
    tables
}

pub fn evaluate(board: &Board) -> i32 {
    let mut mg = 0;
    let mut eg = 0;
    let mut phase = 0;
    for color in [Color::White, Color::Black] {
        let sign = if color == Color::White { 1 } else { -1 };
        for (piece, _value, weight) in [
            (Piece::Pawn, 100, 0),
            (Piece::Knight, 320, 1),
            (Piece::Bishop, 330, 1),
            (Piece::Rook, 500, 2),
            (Piece::Queen, 900, 4),
            (Piece::King, 0, 0),
        ] {
            let pieces = board.colored_pieces(color, piece);
            phase += pieces.len() as i32 * weight;
            for sq in pieces {
                #[cfg(feature = "eval-tables")]
                let (mid, end) = EVAL_TABLES[piece as usize]
                    [sq as usize ^ if color == Color::White { 0 } else { 56 }];
                #[cfg(not(feature = "eval-tables"))]
                let (mid, end) = {
                    let rank = sq.rank().relative_to(color) as i32;
                    let file = sq.file() as i32;
                    let central = 6 - (2 * file - 7).abs() / 2 - (2 * rank - 7).abs() / 2;
                    let (mid, end) = match piece {
                        Piece::Pawn => (rank * 5, rank * 12),
                        Piece::Knight => (central * 9, central * 6),
                        Piece::Bishop => (central * 5, central * 5),
                        Piece::Rook => (rank * 2, central * 2),
                        Piece::Queen => (central * 2, central * 4),
                        Piece::King => (-central * 5, central * 10),
                    };
                    (_value + mid, _value + end)
                };
                mg += sign * mid;
                eg += sign * end;
            }
        }
        if board.colored_pieces(color, Piece::Bishop).len() >= 2 {
            mg += sign * 25;
            eg += sign * 35;
        }
    }
    let phase = phase.min(24);
    let white = (mg * phase + eg * (24 - phase)) / 24;
    if board.side_to_move() == Color::White {
        white
    } else {
        -white
    }
}

#[cfg(test)]
mod evaluation_tests {
    use super::*;

    // Frozen pre-table arithmetic, intentionally independent of table construction.
    fn reference_terms(piece: Piece, rank: i32, file: i32) -> (i32, i32) {
        let central = 6 - (2 * file - 7).abs() / 2 - (2 * rank - 7).abs() / 2;
        let (value, mid, end) = match piece {
            Piece::Pawn => (100, rank * 5, rank * 12),
            Piece::Knight => (320, central * 9, central * 6),
            Piece::Bishop => (330, central * 5, central * 5),
            Piece::Rook => (500, rank * 2, central * 2),
            Piece::Queen => (900, central * 2, central * 4),
            Piece::King => (0, -central * 5, central * 10),
        };
        (value + mid, value + end)
    }

    fn reference_evaluate(board: &Board) -> i32 {
        let mut mg = 0;
        let mut eg = 0;
        let mut phase = 0;
        for color in [Color::White, Color::Black] {
            let sign = if color == Color::White { 1 } else { -1 };
            for (piece, weight) in [
                (Piece::Pawn, 0),
                (Piece::Knight, 1),
                (Piece::Bishop, 1),
                (Piece::Rook, 2),
                (Piece::Queen, 4),
                (Piece::King, 0),
            ] {
                let pieces = board.colored_pieces(color, piece);
                phase += pieces.len() as i32 * weight;
                for square in pieces {
                    let (mid, end) = reference_terms(
                        piece,
                        square.rank().relative_to(color) as i32,
                        square.file() as i32,
                    );
                    mg += sign * mid;
                    eg += sign * end;
                }
            }
            if board.colored_pieces(color, Piece::Bishop).len() >= 2 {
                mg += sign * 25;
                eg += sign * 35;
            }
        }
        let phase = phase.min(24);
        let white = (mg * phase + eg * (24 - phase)) / 24;
        if board.side_to_move() == Color::White {
            white
        } else {
            -white
        }
    }

    #[test]
    fn every_table_entry_matches_original_formulas_for_both_colors() {
        for color in [Color::White, Color::Black] {
            for piece in Piece::ALL {
                for square in Square::ALL {
                    let index = square as usize ^ if color == Color::White { 0 } else { 56 };
                    assert_eq!(
                        EVAL_TABLES[piece as usize][index],
                        reference_terms(
                            piece,
                            square.rank().relative_to(color) as i32,
                            square.file() as i32
                        ),
                        "{color:?} {piece:?} {square}"
                    );
                }
            }
        }
    }

    #[test]
    fn evaluation_matches_original_across_fixtures_walks_and_promoted_material() {
        for fixture in crate::fixtures::suite() {
            let position = fixture.position().unwrap();
            assert_eq!(
                evaluate(position.board()),
                reference_evaluate(position.board()),
                "{}",
                fixture.id
            );
        }
        for fen in [
            "4k3/qqqq4/8/8/8/8/QQQQ4/4K3 w - - 0 1",
            "4k3/8/8/8/8/8/2BB4/4K3 b - - 0 1",
            "4k3/8/8/8/8/8/P7/4K3 w - - 0 1",
        ] {
            let board: Board = fen.parse().unwrap();
            assert_eq!(evaluate(&board), reference_evaluate(&board), "{fen}");
        }
        let mut checked = 0;
        for initial_seed in [1u64, 7, 42, 20261214, 0x123456789abcdef, u64::MAX] {
            let mut seed = initial_seed;
            let mut board = Board::default();
            for _ in 0..128 {
                assert_eq!(
                    evaluate(&board),
                    reference_evaluate(&board),
                    "seed {initial_seed}: {board}"
                );
                checked += 1;
                let moves = MoveList::new(&board);
                if moves.is_empty() {
                    break;
                }
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                board.play_unchecked(moves.as_slice()[seed as usize % moves.len()]);
            }
        }
        assert!(checked >= 200);
    }
}

#[cfg(test)]
mod tt_score_range_tests {
    use super::*;

    #[test]
    fn frozen_tables_and_bishop_bonus_prove_static_score_below_mate_threshold() {
        let mut nonking_bound = 0;
        let mut king_bound = 0;
        for piece in Piece::ALL {
            for (mid, end) in EVAL_TABLES[piece as usize] {
                let bound = mid.abs().max(end.abs());
                if piece == Piece::King {
                    king_bound = king_bound.max(bound);
                } else {
                    nonking_bound = nonking_bound.max(bound);
                }
            }
        }
        assert_eq!(nonking_bound, 924);
        assert_eq!(king_bound, 60);
        let bound = 2 * (15 * nonking_bound + king_bound + 35);
        assert_eq!(bound, 27910);
        assert!(bound < crate::search::MATE_THRESHOLD);
        assert!(bound + (crate::search::MAX_PLY as i32) < i32::from(i16::MAX));
    }

    #[test]
    fn locked_parser_enforces_piece_limits_and_high_promoted_material_stays_in_range() {
        for fen in [
            "7k/8/8/8/8/QQQQQQQQ/QQQQQQQ1/K7 b - - 0 1",
            "7k/1qqqqqqq/qqqqqqqq/8/8/8/8/K7 w - - 0 1",
        ] {
            let board: Board = fen.parse().unwrap();
            assert!(evaluate(&board).abs() < crate::search::MATE_THRESHOLD);
            for color in [Color::White, Color::Black] {
                assert!(board.colors(color).len() <= 16);
                assert!(board.colored_pieces(color, Piece::Pawn).len() <= 8);
            }
        }
        for fen in [
            "7k/8/8/8/8/QQQQQQQQ/QQQQQQQQ/K7 b - - 0 1",
            "7k/8/8/8/8/P7/PPPPPPPP/3K4 w - - 0 1",
            "7k/8/8/8/8/8/8/P2K4 w - - 0 1",
        ] {
            assert!(
                fen.parse::<Board>().is_err(),
                "accepted unsupported material: {fen}"
            );
        }
    }
}
