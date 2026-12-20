use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Color {
    White,
    Black,
}

impl Color {
    const fn opp(self) -> Self {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PieceKind {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Piece {
    color: Color,
    kind: PieceKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Position {
    board: [Option<Piece>; 64],
    side: Color,
    castling: [bool; 4], // K, Q, k, q
    ep: Option<u8>,
    halfmove: u32,
    fullmove: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Move {
    from: u8,
    to: u8,
    promo: Option<PieceKind>,
    is_ep: bool,
    is_castle: bool,
}

fn alg_to_sq(s: &str) -> Option<u8> {
    let b = s.as_bytes();
    if b.len() != 2 || b[0] < b'a' || b[0] > b'h' || b[1] < b'1' || b[1] > b'8' {
        return None;
    }
    Some((b[1] - b'1') * 8 + (b[0] - b'a'))
}

fn sq_to_alg(sq: u8) -> String {
    let f = (b'a' + (sq & 7)) as char;
    let r = (b'1' + (sq >> 3)) as char;
    format!("{f}{r}")
}

fn startpos() -> Position {
    parse_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1").unwrap()
}

fn parse_fen(fen: &str) -> Result<Position, String> {
    let parts: Vec<&str> = fen.split_whitespace().collect();
    if parts.len() < 2 {
        return Err(format!("invalid FEN: {fen}"));
    }
    let rows: Vec<&str> = parts[0].split('/').collect();
    if rows.len() != 8 {
        return Err(format!("invalid FEN rank count: {fen}"));
    }
    let mut board = [None; 64];
    for (r_top, row) in rows.iter().enumerate() {
        let rank = 7 - r_top;
        let mut file = 0usize;
        for ch in row.chars() {
            if let Some(n) = ch.to_digit(10) {
                file += n as usize;
            } else {
                if file >= 8 {
                    return Err(format!("FEN file overflow: {fen}"));
                }
                let sq = rank * 8 + file;
                let (color, kind) = match ch {
                    'P' => (Color::White, PieceKind::Pawn),
                    'N' => (Color::White, PieceKind::Knight),
                    'B' => (Color::White, PieceKind::Bishop),
                    'R' => (Color::White, PieceKind::Rook),
                    'Q' => (Color::White, PieceKind::Queen),
                    'K' => (Color::White, PieceKind::King),
                    'p' => (Color::Black, PieceKind::Pawn),
                    'n' => (Color::Black, PieceKind::Knight),
                    'b' => (Color::Black, PieceKind::Bishop),
                    'r' => (Color::Black, PieceKind::Rook),
                    'q' => (Color::Black, PieceKind::Queen),
                    'k' => (Color::Black, PieceKind::King),
                    _ => return Err(format!("invalid FEN piece: {ch}")),
                };
                board[sq] = Some(Piece { color, kind });
                file += 1;
            }
        }
        if file != 8 {
            return Err(format!("FEN rank {} width != 8", 8 - r_top));
        }
    }

    let side = match parts[1] {
        "w" => Color::White,
        "b" => Color::Black,
        _ => return Err(format!("invalid side to move: {}", parts[1])),
    };

    let mut castling = [false; 4];
    if parts.len() >= 3 && parts[2] != "-" {
        for ch in parts[2].chars() {
            match ch {
                'K' => castling[0] = true,
                'Q' => castling[1] = true,
                'k' => castling[2] = true,
                'q' => castling[3] = true,
                _ => return Err(format!("invalid castling field: {}", parts[2])),
            }
        }
    }

    let ep = if parts.len() >= 4 && parts[3] != "-" {
        Some(alg_to_sq(parts[3]).ok_or_else(|| format!("invalid ep square: {}", parts[3]))?)
    } else {
        None
    };

    let halfmove = parts.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
    let fullmove = parts.get(5).and_then(|s| s.parse().ok()).unwrap_or(1);

    Ok(Position {
        board,
        side,
        castling,
        ep,
        halfmove,
        fullmove,
    })
}

fn has_legal_ep_capture(pos: &Position, ep_sq: u8) -> bool {
    let f = (ep_sq & 7) as i8;
    let r = (ep_sq >> 3) as i8;
    let pawn_rank = match pos.side {
        Color::White => r - 1,
        Color::Black => r + 1,
    };
    if !(0..8).contains(&pawn_rank) {
        return false;
    }
    let pawn = Piece {
        color: pos.side,
        kind: PieceKind::Pawn,
    };
    for df in [-1i8, 1i8] {
        let nf = f + df;
        if !(0..8).contains(&nf) {
            continue;
        }
        let from = (pawn_rank * 8 + nf) as u8;
        if pos.board[from as usize] == Some(pawn) {
            let m = Move {
                from,
                to: ep_sq,
                promo: None,
                is_ep: true,
                is_castle: false,
            };
            let next = apply_move(pos, m);
            if !in_check(&next, pos.side) {
                return true;
            }
        }
    }
    false
}

fn to_fen(pos: &Position) -> String {
    let mut rows = Vec::with_capacity(8);
    for r_top in 0..8 {
        let rank = 7 - r_top;
        let mut s = String::new();
        let mut empty = 0u8;
        for file in 0..8 {
            match pos.board[rank * 8 + file] {
                None => empty += 1,
                Some(p) => {
                    if empty > 0 {
                        s.push((b'0' + empty) as char);
                        empty = 0;
                    }
                    let mut ch = match p.kind {
                        PieceKind::Pawn => 'p',
                        PieceKind::Knight => 'n',
                        PieceKind::Bishop => 'b',
                        PieceKind::Rook => 'r',
                        PieceKind::Queen => 'q',
                        PieceKind::King => 'k',
                    };
                    if p.color == Color::White {
                        ch = ch.to_ascii_uppercase();
                    }
                    s.push(ch);
                }
            }
        }
        if empty > 0 {
            s.push((b'0' + empty) as char);
        }
        rows.push(s);
    }

    let side = if pos.side == Color::White { "w" } else { "b" };
    let mut cast = String::new();
    if pos.castling[0] { cast.push('K'); }
    if pos.castling[1] { cast.push('Q'); }
    if pos.castling[2] { cast.push('k'); }
    if pos.castling[3] { cast.push('q'); }
    if cast.is_empty() { cast.push('-'); }

    let ep = match pos.ep {
        Some(sq) if has_legal_ep_capture(pos, sq) => sq_to_alg(sq),
        _ => "-".to_string(),
    };
    format!("{} {} {} {} {} {}", rows.join("/"), side, cast, ep, pos.halfmove, pos.fullmove)
}

fn fen_key_4(fen: &str) -> String {
    fen.split_whitespace().take(4).collect::<Vec<_>>().join(" ")
}

fn find_king(pos: &Position, color: Color) -> Option<u8> {
    (0..64u8).find(|&sq| {
        pos.board[sq as usize]
            == Some(Piece {
                color,
                kind: PieceKind::King,
            })
    })
}

fn is_square_attacked(pos: &Position, sq: u8, by: Color) -> bool {
    let f = (sq & 7) as i8;
    let r = (sq >> 3) as i8;

    let p_dir = if by == Color::White { -1 } else { 1 };
    for df in [-1i8, 1i8] {
        let nf = f + df;
        let nr = r + p_dir;
        if (0..8).contains(&nf) && (0..8).contains(&nr) {
            let idx = (nr * 8 + nf) as usize;
            if pos.board[idx] == Some(Piece { color: by, kind: PieceKind::Pawn }) {
                return true;
            }
        }
    }

    for (df, dr) in [
        (-2, -1), (-2, 1), (-1, -2), (-1, 2),
        (1, -2), (1, 2), (2, -1), (2, 1),
    ] {
        let nf = f + df;
        let nr = r + dr;
        if (0..8).contains(&nf) && (0..8).contains(&nr) {
            let idx = (nr * 8 + nf) as usize;
            if pos.board[idx] == Some(Piece { color: by, kind: PieceKind::Knight }) {
                return true;
            }
        }
    }

    for df in -1i8..=1 {
        for dr in -1i8..=1 {
            if df == 0 && dr == 0 {
                continue;
            }
            let nf = f + df;
            let nr = r + dr;
            if (0..8).contains(&nf) && (0..8).contains(&nr) {
                let idx = (nr * 8 + nf) as usize;
                if pos.board[idx] == Some(Piece { color: by, kind: PieceKind::King }) {
                    return true;
                }
            }
        }
    }

    for (df, dr) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let mut nf = f + df;
        let mut nr = r + dr;
        while (0..8).contains(&nf) && (0..8).contains(&nr) {
            let idx = (nr * 8 + nf) as usize;
            if let Some(p) = pos.board[idx] {
                if p.color == by && (p.kind == PieceKind::Rook || p.kind == PieceKind::Queen) {
                    return true;
                }
                break;
            }
            nf += df;
            nr += dr;
        }
    }

    for (df, dr) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
        let mut nf = f + df;
        let mut nr = r + dr;
        while (0..8).contains(&nf) && (0..8).contains(&nr) {
            let idx = (nr * 8 + nf) as usize;
            if let Some(p) = pos.board[idx] {
                if p.color == by && (p.kind == PieceKind::Bishop || p.kind == PieceKind::Queen) {
                    return true;
                }
                break;
            }
            nf += df;
            nr += dr;
        }
    }

    false
}

fn in_check(pos: &Position, color: Color) -> bool {
    match find_king(pos, color) {
        Some(ksq) => is_square_attacked(pos, ksq, color.opp()),
        None => false,
    }
}

fn apply_move(pos: &Position, m: Move) -> Position {
    let mut next = pos.clone();
    let piece = next.board[m.from as usize].unwrap();
    next.board[m.from as usize] = None;
    next.ep = None;

    if m.is_ep {
        let cap_sq = if piece.color == Color::White { m.to - 8 } else { m.to + 8 };
        next.board[cap_sq as usize] = None;
    }

    if m.is_castle {
        match m.to {
            6 => { next.board[5] = next.board[7]; next.board[7] = None; }
            2 => { next.board[3] = next.board[0]; next.board[0] = None; }
            62 => { next.board[61] = next.board[63]; next.board[63] = None; }
            58 => { next.board[59] = next.board[56]; next.board[56] = None; }
            _ => {}
        }
    }

    if piece.kind == PieceKind::Pawn && (m.from as i8 - m.to as i8).abs() == 16 {
        let ep_sq = if piece.color == Color::White { m.from + 8 } else { m.from - 8 };
        next.ep = Some(ep_sq);
    }

    if piece.kind == PieceKind::King {
        if piece.color == Color::White {
            next.castling[0] = false;
            next.castling[1] = false;
        } else {
            next.castling[2] = false;
            next.castling[3] = false;
        }
    }
    for (sq, idx) in [(0u8, 1usize), (7, 0), (56, 3), (63, 2)] {
        if m.from == sq || m.to == sq {
            next.castling[idx] = false;
        }
    }

    let placed = Piece {
        color: piece.color,
        kind: m.promo.unwrap_or(piece.kind),
    };
    next.board[m.to as usize] = Some(placed);

    if piece.color == Color::Black {
        next.fullmove += 1;
    }
    if piece.kind == PieceKind::Pawn || pos.board[m.to as usize].is_some() || m.is_ep {
        next.halfmove = 0;
    } else {
        next.halfmove += 1;
    }
    next.side = piece.color.opp();
    next
}

fn generate_pseudo_legal(pos: &Position) -> Vec<Move> {
    let mut moves = Vec::new();
    let side = pos.side;
    let opp = side.opp();

    for from in 0..64u8 {
        let Some(p) = pos.board[from as usize] else { continue };
        if p.color != side {
            continue;
        }
        let f = (from & 7) as i8;
        let r = (from >> 3) as i8;

        match p.kind {
            PieceKind::Pawn => {
                let dir: i8 = if side == Color::White { 1 } else { -1 };
                let start_rank: i8 = if side == Color::White { 1 } else { 6 };
                let promo_rank: i8 = if side == Color::White { 7 } else { 0 };

                let nr = r + dir;
                if (0..8).contains(&nr) {
                    let to = (nr * 8 + f) as u8;
                    if pos.board[to as usize].is_none() {
                        if nr == promo_rank {
                            for pk in [PieceKind::Queen, PieceKind::Rook, PieceKind::Bishop, PieceKind::Knight] {
                                moves.push(Move { from, to, promo: Some(pk), is_ep: false, is_castle: false });
                            }
                        } else {
                            moves.push(Move { from, to, promo: None, is_ep: false, is_castle: false });
                            if r == start_rank {
                                let to2 = ((r + 2 * dir) * 8 + f) as u8;
                                if pos.board[to2 as usize].is_none() {
                                    moves.push(Move { from, to: to2, promo: None, is_ep: false, is_castle: false });
                                }
                            }
                        }
                    }
                    for df in [-1i8, 1i8] {
                        let nf = f + df;
                        if !(0..8).contains(&nf) {
                            continue;
                        }
                        let to = (nr * 8 + nf) as u8;
                        if let Some(target) = pos.board[to as usize] {
                            if target.color == opp {
                                if nr == promo_rank {
                                    for pk in [PieceKind::Queen, PieceKind::Rook, PieceKind::Bishop, PieceKind::Knight] {
                                        moves.push(Move { from, to, promo: Some(pk), is_ep: false, is_castle: false });
                                    }
                                } else {
                                    moves.push(Move { from, to, promo: None, is_ep: false, is_castle: false });
                                }
                            }
                        } else if pos.ep == Some(to) {
                            moves.push(Move { from, to, promo: None, is_ep: true, is_castle: false });
                        }
                    }
                }
            }
            PieceKind::Knight => {
                for (df, dr) in [
                    (-2, -1), (-2, 1), (-1, -2), (-1, 2),
                    (1, -2), (1, 2), (2, -1), (2, 1),
                ] {
                    let nf = f + df;
                    let nr = r + dr;
                    if (0..8).contains(&nf) && (0..8).contains(&nr) {
                        let to = (nr * 8 + nf) as u8;
                        if pos.board[to as usize].is_none_or(|t| t.color == opp) {
                            moves.push(Move { from, to, promo: None, is_ep: false, is_castle: false });
                        }
                    }
                }
            }
            PieceKind::Bishop | PieceKind::Rook | PieceKind::Queen => {
                let dirs: &[(i8, i8)] = match p.kind {
                    PieceKind::Bishop => &[(1, 1), (1, -1), (-1, 1), (-1, -1)],
                    PieceKind::Rook => &[(1, 0), (-1, 0), (0, 1), (0, -1)],
                    _ => &[
                        (1, 1), (1, -1), (-1, 1), (-1, -1),
                        (1, 0), (-1, 0), (0, 1), (0, -1),
                    ],
                };
                for &(df, dr) in dirs {
                    let mut nf = f + df;
                    let mut nr = r + dr;
                    while (0..8).contains(&nf) && (0..8).contains(&nr) {
                        let to = (nr * 8 + nf) as u8;
                        match pos.board[to as usize] {
                            None => moves.push(Move { from, to, promo: None, is_ep: false, is_castle: false }),
                            Some(t) => {
                                if t.color == opp {
                                    moves.push(Move { from, to, promo: None, is_ep: false, is_castle: false });
                                }
                                break;
                            }
                        }
                        nf += df;
                        nr += dr;
                    }
                }
            }
            PieceKind::King => {
                for df in -1i8..=1 {
                    for dr in -1i8..=1 {
                        if df == 0 && dr == 0 {
                            continue;
                        }
                        let nf = f + df;
                        let nr = r + dr;
                        if (0..8).contains(&nf) && (0..8).contains(&nr) {
                            let to = (nr * 8 + nf) as u8;
                            if pos.board[to as usize].is_none_or(|t| t.color == opp) {
                                moves.push(Move { from, to, promo: None, is_ep: false, is_castle: false });
                            }
                        }
                    }
                }
                if side == Color::White && from == 4 && !in_check(pos, Color::White) {
                    if pos.castling[0]
                        && pos.board[5].is_none()
                        && pos.board[6].is_none()
                        && !is_square_attacked(pos, 5, Color::Black)
                        && !is_square_attacked(pos, 6, Color::Black)
                    {
                        moves.push(Move { from: 4, to: 6, promo: None, is_ep: false, is_castle: true });
                    }
                    if pos.castling[1]
                        && pos.board[3].is_none()
                        && pos.board[2].is_none()
                        && pos.board[1].is_none()
                        && !is_square_attacked(pos, 3, Color::Black)
                        && !is_square_attacked(pos, 2, Color::Black)
                    {
                        moves.push(Move { from: 4, to: 2, promo: None, is_ep: false, is_castle: true });
                    }
                }
                if side == Color::Black && from == 60 && !in_check(pos, Color::Black) {
                    if pos.castling[2]
                        && pos.board[61].is_none()
                        && pos.board[62].is_none()
                        && !is_square_attacked(pos, 61, Color::White)
                        && !is_square_attacked(pos, 62, Color::White)
                    {
                        moves.push(Move { from: 60, to: 62, promo: None, is_ep: false, is_castle: true });
                    }
                    if pos.castling[3]
                        && pos.board[59].is_none()
                        && pos.board[58].is_none()
                        && pos.board[57].is_none()
                        && !is_square_attacked(pos, 59, Color::White)
                        && !is_square_attacked(pos, 58, Color::White)
                    {
                        moves.push(Move { from: 60, to: 58, promo: None, is_ep: false, is_castle: true });
                    }
                }
            }
        }
    }
    moves
}

fn generate_legal_moves(pos: &Position) -> Vec<Move> {
    let side = pos.side;
    generate_pseudo_legal(pos)
        .into_iter()
        .filter(|m| {
            let next = apply_move(pos, *m);
            !in_check(&next, side)
        })
        .collect()
}

fn resolve_san_move(pos: &Position, san_raw: &str) -> Result<Move, String> {
    let san = san_raw.trim_end_matches(&['+', '#', '!', '?'][..]);
    let legal = generate_legal_moves(pos);

    if san == "O-O" || san == "0-0" {
        let target_to = if pos.side == Color::White { 6 } else { 62 };
        return legal
            .into_iter()
            .find(|m| m.is_castle && m.to == target_to)
            .ok_or_else(|| format!("illegal kingside castle: {san_raw}"));
    }
    if san == "O-O-O" || san == "0-0-0" {
        let target_to = if pos.side == Color::White { 2 } else { 58 };
        return legal
            .into_iter()
            .find(|m| m.is_castle && m.to == target_to)
            .ok_or_else(|| format!("illegal queenside castle: {san_raw}"));
    }

    let (base, promo) = if let Some((b, p)) = san.split_once('=') {
        let pk = match p.chars().next().unwrap_or('Q').to_ascii_uppercase() {
            'Q' => PieceKind::Queen,
            'R' => PieceKind::Rook,
            'B' => PieceKind::Bishop,
            'N' => PieceKind::Knight,
            _ => return Err(format!("bad promotion piece in {san_raw}")),
        };
        (b, Some(pk))
    } else {
        (san, None)
    };

    let bytes = base.as_bytes();
    if bytes.len() < 2 {
        return Err(format!("invalid SAN: {san_raw}"));
    }
    let dest_sq = alg_to_sq(&base[bytes.len() - 2..])
        .ok_or_else(|| format!("invalid destination square in SAN: {san_raw}"))?;
    let prefix = &base[..bytes.len() - 2];

    let (piece_kind, disamb) = if prefix.is_empty() {
        (PieceKind::Pawn, "")
    } else {
        let first = prefix.chars().next().unwrap();
        match first {
            'N' => (PieceKind::Knight, &prefix[1..]),
            'B' => (PieceKind::Bishop, &prefix[1..]),
            'R' => (PieceKind::Rook, &prefix[1..]),
            'Q' => (PieceKind::Queen, &prefix[1..]),
            'K' => (PieceKind::King, &prefix[1..]),
            'a'..='h' => (PieceKind::Pawn, prefix),
            _ => return Err(format!("invalid piece prefix in SAN: {san_raw}")),
        }
    };

    let disamb_clean = disamb.trim_end_matches('x');
    let mut disamb_file: Option<u8> = None;
    let mut disamb_rank: Option<u8> = None;
    for ch in disamb_clean.chars() {
        if ('a'..='h').contains(&ch) {
            disamb_file = Some(ch as u8 - b'a');
        } else if ('1'..='8').contains(&ch) {
            disamb_rank = Some(ch as u8 - b'1');
        }
    }

    let matches: Vec<Move> = legal
        .into_iter()
        .filter(|m| {
            if m.to != dest_sq || m.promo != promo {
                return false;
            }
            let Some(p) = pos.board[m.from as usize] else { return false };
            if p.kind != piece_kind {
                return false;
            }
            if let Some(f) = disamb_file {
                if (m.from & 7) != f {
                    return false;
                }
            }
            if let Some(r) = disamb_rank {
                if (m.from >> 3) != r {
                    return false;
                }
            }
            true
        })
        .collect();

    if matches.len() != 1 {
        return Err(format!("ambiguous or illegal SAN '{san_raw}' (matches={})", matches.len()));
    }
    Ok(matches[0])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScoreComment {
    Cp(i32),
    Mate(i32),
}

fn parse_score_comment(raw: &str) -> Option<ScoreComment> {
    let inner = raw.trim().trim_start_matches('{').trim_end_matches('}').trim();
    if inner.is_empty() || inner.eq_ignore_ascii_case("book") {
        return None;
    }
    let first_tok = inner.split_whitespace().next()?;
    let score_tok = first_tok.split('/').next()?.trim();
    let upper = score_tok.to_ascii_uppercase();
    if let Some(rest) = upper.strip_prefix("+M").or_else(|| upper.strip_prefix('M')) {
        if let Ok(n) = rest.parse::<i32>() {
            return Some(ScoreComment::Mate(n.abs()));
        }
    }
    if let Some(rest) = upper.strip_prefix("-M") {
        if let Ok(n) = rest.parse::<i32>() {
            return Some(ScoreComment::Mate(-n.abs()));
        }
    }
    if score_tok.contains('.') {
        if let Ok(pawns) = score_tok.parse::<f64>() {
            return Some(ScoreComment::Cp((pawns * 100.0).round() as i32));
        }
    } else if let Ok(cp) = score_tok.parse::<i32>() {
        return Some(ScoreComment::Cp(cp));
    }
    None
}

#[derive(Clone, Debug)]
struct PgnMove {
    san: String,
    score: Option<ScoreComment>,
    /// The first comment after the move, as written ("{+0.31/14 0.212s}", "{book}").
    comment: Option<String>,
}

#[derive(Clone, Debug)]
struct PgnGame {
    white: String,
    black: String,
    result: String,
    fen_tag: Option<String>,
    moves: Vec<PgnMove>,
    tags: HashMap<String, String>,
}

fn parse_pgn_moves(movetext: &str) -> Vec<PgnMove> {
    let mut moves: Vec<PgnMove> = Vec::new();
    let bytes = movetext.as_bytes();
    let mut i = 0usize;
    let mut variation_depth = 0usize;
    let mut attach_to_last = false;

    while i < bytes.len() {
        while i < bytes.len() && (bytes[i] as char).is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b'{' {
            let start = i;
            while i < bytes.len() && bytes[i] != b'}' {
                i += 1;
            }
            let end = if i < bytes.len() { i + 1 } else { i };
            if variation_depth == 0 && attach_to_last {
                if let Some(last) = moves.last_mut() {
                    if last.score.is_none() {
                        last.score = parse_score_comment(&movetext[start..end]);
                    }
                    if last.comment.is_none() {
                        last.comment = Some(movetext[start..end].to_string());
                    }
                }
                attach_to_last = false;
            }
            i = end;
            continue;
        }
        if bytes[i] == b'(' {
            variation_depth += 1;
            attach_to_last = false;
            i += 1;
            continue;
        }
        if bytes[i] == b')' {
            variation_depth = variation_depth.saturating_sub(1);
            attach_to_last = false;
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len()
            && !(bytes[i] as char).is_ascii_whitespace()
            && bytes[i] != b'{'
            && bytes[i] != b'('
            && bytes[i] != b')'
        {
            i += 1;
        }
        let tok = &movetext[start..i];
        if variation_depth > 0 {
            continue;
        }
        if tok.starts_with('$') && tok[1..].chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if tok == "1-0" || tok == "0-1" || tok == "1/2-1/2" || tok == "*" {
            attach_to_last = false;
            continue;
        }
        if tok.ends_with('.') && tok.trim_end_matches('.').chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        moves.push(PgnMove {
            san: tok.to_string(),
            score: None,
            comment: None,
        });
        attach_to_last = true;
    }
    moves
}

fn game_from_blocks(tags: &HashMap<String, String>, movetext: &str) -> PgnGame {
    PgnGame {
        white: tags.get("White").cloned().unwrap_or_else(|| "?".to_string()),
        black: tags.get("Black").cloned().unwrap_or_else(|| "?".to_string()),
        result: tags.get("Result").cloned().unwrap_or_else(|| "*".to_string()),
        fen_tag: tags.get("FEN").cloned(),
        moves: parse_pgn_moves(movetext),
        tags: tags.clone(),
    }
}

fn stream_pgn_games<R: BufRead, F>(reader: R, mut on_game: F) -> io::Result<()>
where
    F: FnMut(PgnGame),
{
    let mut tags: HashMap<String, String> = HashMap::new();
    let mut movetext = String::new();
    let mut in_moves = false;

    for line_res in reader.lines() {
        let raw_line = line_res?;
        let line = raw_line.trim();
        if line.is_empty() {
            if in_moves && !movetext.trim().is_empty() {
                on_game(game_from_blocks(&tags, &movetext));
                tags.clear();
                movetext.clear();
                in_moves = false;
            }
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            if in_moves && !movetext.trim().is_empty() {
                on_game(game_from_blocks(&tags, &movetext));
                tags.clear();
                movetext.clear();
                in_moves = false;
            }
            if let Some(sp) = line.find(' ') {
                let key = line[1..sp].trim().to_string();
                let val = line[sp..]
                    .trim()
                    .trim_matches('"')
                    .trim_end_matches(']')
                    .trim_matches('"')
                    .to_string();
                tags.insert(key, val);
            }
        } else {
            in_moves = true;
            if !movetext.is_empty() {
                movetext.push(' ');
            }
            movetext.push_str(line);
        }
    }
    if !tags.is_empty() || !movetext.trim().is_empty() {
        on_game(game_from_blocks(&tags, &movetext));
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
enum SearchLimit {
    Depth(u32),
    Nodes(u64),
}

#[derive(Clone, Copy, Debug)]
enum RefScore {
    Cp(i32),
    Mate(i32),
}

#[derive(Clone, Copy, Debug)]
struct RefEval {
    score_stm: RefScore,
    best_move_is_capture: bool,
}

trait ReferenceEvaluator {
    fn eval_position(&mut self, pos: &Position, limit: SearchLimit) -> Result<RefEval, String>;
    fn restart(&mut self) -> Result<(), String>;
}

struct UciEngine {
    path: String,
    threads: usize,
    hash_mb: usize,
    id_name: String,
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<String>,
}

impl UciEngine {
    fn spawn(path: &str, threads: usize) -> io::Result<Self> {
        Self::spawn_with_hash(path, threads, 16)
    }

    fn spawn_with_hash(path: &str, threads: usize, hash_mb: usize) -> io::Result<Self> {
        let mut child = Command::new(path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let stdin = child.stdin.take().ok_or_else(|| io::Error::other("no stdin"))?;
        let stdout: ChildStdout = child.stdout.take().ok_or_else(|| io::Error::other("no stdout"))?;
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut eng = Self {
            path: path.to_string(),
            threads,
            hash_mb,
            id_name: String::new(),
            child,
            stdin,
            rx,
        };
        eng.handshake()?;
        Ok(eng)
    }

    fn handshake(&mut self) -> io::Result<()> {
        self.send("uci")?;
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let rem = deadline.saturating_duration_since(Instant::now());
            let line = self.rx.recv_timeout(rem).map_err(|_| {
                io::Error::new(io::ErrorKind::TimedOut, "UCI handshake timeout")
            })?;
            let t = line.trim();
            if let Some(name) = t.strip_prefix("id name ") {
                self.id_name = name.to_string();
            }
            if t == "uciok" {
                break;
            }
        }
        self.send(&format!("setoption name Threads value {}", self.threads))?;
        self.send(&format!("setoption name Hash value {}", self.hash_mb))?;
        self.send("isready")?;
        self.wait_for("readyok", Duration::from_secs(5))?;
        Ok(())
    }

    fn send(&mut self, cmd: &str) -> io::Result<()> {
        writeln!(self.stdin, "{cmd}")?;
        self.stdin.flush()
    }

    fn wait_for(&mut self, token: &str, timeout: Duration) -> io::Result<()> {
        let deadline = Instant::now() + timeout;
        loop {
            let rem = deadline.saturating_duration_since(Instant::now());
            if rem.is_zero() {
                return Err(io::Error::new(io::ErrorKind::TimedOut, "UCI handshake timeout"));
            }
            let line = self.rx.recv_timeout(rem).map_err(|_| {
                io::Error::new(io::ErrorKind::TimedOut, "UCI handshake timeout")
            })?;
            if line.trim() == token {
                return Ok(());
            }
        }
    }

    fn drain_until_bestmove(&mut self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            let rem = deadline.saturating_duration_since(Instant::now());
            if rem.is_zero() {
                return false;
            }
            let Ok(line) = self.rx.recv_timeout(rem) else {
                return false;
            };
            if line.trim().starts_with("bestmove ") || line.trim() == "bestmove" {
                return true;
            }
        }
    }

    fn kill_and_wait(&mut self) {
        let _ = self.send("stop");
        let _ = self.send("quit");
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl ReferenceEvaluator for UciEngine {
    fn eval_position(&mut self, pos: &Position, limit: SearchLimit) -> Result<RefEval, String> {
        let fen = to_fen(pos);
        self.send("ucinewgame").map_err(|e| e.to_string())?;
        self.send("isready").map_err(|e| e.to_string())?;
        self.wait_for("readyok", Duration::from_secs(5))
            .map_err(|e| e.to_string())?;
        self.send(&format!("position fen {fen}")).map_err(|e| e.to_string())?;
        match limit {
            SearchLimit::Depth(d) => self.send(&format!("go depth {d}")),
            SearchLimit::Nodes(n) => self.send(&format!("go nodes {n}")),
        }
        .map_err(|e| e.to_string())?;

        let deadline = Instant::now() + Duration::from_secs(60);
        let mut last_score = RefScore::Cp(0);

        loop {
            let rem = deadline.saturating_duration_since(Instant::now());
            if rem.is_zero() {
                let _ = self.send("stop");
                if !self.drain_until_bestmove(Duration::from_secs(2)) {
                    return Err("reference engine timeout; no bestmove after stop".to_string());
                }
                return Err("reference engine timeout".to_string());
            }
            let Ok(line) = self.rx.recv_timeout(rem) else {
                continue;
            };
            let t = line.trim();
            if t.starts_with("info ") {
                let toks: Vec<&str> = t.split_whitespace().collect();
                let mut i = 0;
                while i + 2 < toks.len() {
                    if toks[i] == "score" {
                        if toks[i + 1] == "cp" {
                            if let Ok(v) = toks[i + 2].parse::<i32>() {
                                last_score = RefScore::Cp(v);
                            }
                        } else if toks[i + 1] == "mate" {
                            if let Ok(m) = toks[i + 2].parse::<i32>() {
                                last_score = RefScore::Mate(m);
                            }
                        }
                    }
                    i += 1;
                }
            } else if let Some(rest) = t.strip_prefix("bestmove ") {
                let best_uci = rest.split_whitespace().next().unwrap_or("");
                let is_capture = is_uci_capture(pos, best_uci);
                return Ok(RefEval {
                    score_stm: last_score,
                    best_move_is_capture: is_capture,
                });
            }
        }
    }

    fn restart(&mut self) -> Result<(), String> {
        self.kill_and_wait();
        *self = Self::spawn_with_hash(&self.path, self.threads, self.hash_mb).map_err(|e| e.to_string())?;
        Ok(())
    }
}

fn is_uci_capture(pos: &Position, uci_move: &str) -> bool {
    if uci_move.len() < 4 || uci_move == "0000" {
        return false;
    }
    let Some(from) = alg_to_sq(&uci_move[0..2]) else { return false };
    let Some(to) = alg_to_sq(&uci_move[2..4]) else { return false };
    let promo = uci_move.as_bytes().get(4).and_then(|&b| match b.to_ascii_lowercase() {
        b'q' => Some(PieceKind::Queen),
        b'r' => Some(PieceKind::Rook),
        b'b' => Some(PieceKind::Bishop),
        b'n' => Some(PieceKind::Knight),
        _ => None,
    });
    generate_legal_moves(pos)
        .into_iter()
        .find(|m| m.from == from && m.to == to && m.promo == promo)
        .is_some_and(|m| pos.board[m.to as usize].is_some() || m.is_ep)
}

fn win_prob(cp: i32) -> f64 {
    1.0 / (1.0 + (-(cp as f64) / 400.0).exp())
}

#[derive(Clone, Copy, Debug)]
struct MinerOptions {
    min_gap: i32,
    min_wp_gap: f64,
    all_games: bool,
    limit: SearchLimit,
    jobs: usize,
    max_positions: Option<usize>,
}

impl Default for MinerOptions {
    fn default() -> Self {
        Self {
            min_gap: 150,
            min_wp_gap: 0.15,
            all_games: false,
            limit: SearchLimit::Depth(12),
            jobs: 1,
            max_positions: None,
        }
    }
}

#[derive(Clone, Debug, Default)]
struct MinerStats {
    games_read: usize,
    games_skipped_no_coach_eval: usize,
    games_skipped_illegal_or_missing_eval: usize,
    positions_kept: usize,
    max_positions_reached: bool,
    engine_restarts: usize,
    gap_sum: f64,
    top_gaps: Vec<(i32, f64, String)>,
}

struct GameCandidateLine {
    fen: String,
    ref_cp_white: i32,
    result_white: &'static str,
    cp_gap: i32,
    wp_gap: f64,
}

enum GameOutcome {
    Ignored,
    SkippedNoCoachEval,
    SkippedIllegal,
    Kept {
        lines: Vec<GameCandidateLine>,
        restarts: usize,
    },
}

type JobSlice<'a, E> = (&'a [PgnGame], &'a mut [Option<GameOutcome>], &'a mut E);

fn eval_with_retry<E: ReferenceEvaluator>(
    evaluator: &mut E,
    pos: &Position,
    limit: SearchLimit,
    restarts: &mut usize,
) -> Result<RefEval, String> {
    match evaluator.eval_position(pos, limit) {
        Ok(r) => Ok(r),
        Err(_) => {
            *restarts += 1;
            evaluator.restart()?;
            evaluator.eval_position(pos, limit)
        }
    }
}

fn mine_single_game<E: ReferenceEvaluator>(
    g: &PgnGame,
    engine_prefix: &str,
    opts: MinerOptions,
    evaluator: &mut E,
) -> GameOutcome {
    let coach_white = g.white.starts_with(engine_prefix);
    let coach_black = g.black.starts_with(engine_prefix);
    if !coach_white && !coach_black {
        return GameOutcome::Ignored;
    }

    let (result_white, coach_won, coach_lost_or_draw) = match g.result.as_str() {
        "1-0" => ("1.0", coach_white, !coach_white),
        "0-1" => ("0.0", coach_black, !coach_black),
        "1/2-1/2" => ("0.5", false, true),
        _ => return GameOutcome::Ignored,
    };
    if coach_won && !opts.all_games {
        return GameOutcome::Ignored;
    }
    if !coach_won && !coach_lost_or_draw {
        return GameOutcome::Ignored;
    }

    let mut pos = match &g.fen_tag {
        Some(f) => match parse_fen(f) {
            Ok(p) => p,
            Err(_) => return GameOutcome::SkippedIllegal,
        },
        None => startpos(),
    };

    struct PlyEntry {
        ply: usize,
        side: Color,
        fen: String,
        pos: Position,
        in_check: bool,
        coach_score: Option<ScoreComment>,
    }

    let mut entries: Vec<PlyEntry> = Vec::new();
    let mut any_coach_eval = false;

    for (idx, m) in g.moves.iter().enumerate() {
        let ply = idx + 1;
        let mv = match resolve_san_move(&pos, &m.san) {
            Ok(v) => v,
            Err(_) => return GameOutcome::SkippedIllegal,
        };
        let is_coach_turn = (pos.side == Color::White && coach_white)
            || (pos.side == Color::Black && coach_black);
        let coach_score = if is_coach_turn {
            if m.score.is_some() {
                any_coach_eval = true;
            }
            m.score
        } else {
            None
        };
        entries.push(PlyEntry {
            ply,
            side: pos.side,
            fen: to_fen(&pos),
            pos: pos.clone(),
            in_check: in_check(&pos, pos.side),
            coach_score,
        });
        pos = apply_move(&pos, mv);
    }

    if !any_coach_eval {
        return GameOutcome::SkippedNoCoachEval;
    }

    let mut restarts = 0usize;
    let mut anchor_indices: Vec<(usize, i32, f64)> = Vec::new();
    let mut ref_cache: Vec<Option<RefEval>> = vec![None; entries.len()];

    for (i, e) in entries.iter().enumerate() {
        let Some(coach_sc) = e.coach_score else { continue };
        let ScoreComment::Cp(coach_cp) = coach_sc else { continue };

        let ref_eval = match eval_with_retry(evaluator, &e.pos, opts.limit, &mut restarts) {
            Ok(r) => r,
            Err(_) => return GameOutcome::SkippedIllegal,
        };
        ref_cache[i] = Some(ref_eval);

        let RefScore::Cp(ref_cp) = ref_eval.score_stm else { continue };
        let cp_gap = (coach_cp - ref_cp).abs();
        let wp_gap = (win_prob(coach_cp) - win_prob(ref_cp)).abs();

        if e.ply > 8
            && !e.in_check
            && !ref_eval.best_move_is_capture
            && wp_gap >= opts.min_wp_gap
            && cp_gap >= opts.min_gap
        {
            anchor_indices.push((i, cp_gap, wp_gap));
        }
    }

    let mut keep_anchor_meta: Vec<Option<(i32, f64)>> = vec![None; entries.len()];
    for (anchor_idx, cp_gap, wp_gap) in anchor_indices {
        let start = anchor_idx.saturating_sub(4);
        for j in start..=anchor_idx {
            let e = &entries[j];
            if e.ply <= 8 || e.in_check {
                continue;
            }
            if ref_cache[j].is_none() {
                match eval_with_retry(evaluator, &e.pos, opts.limit, &mut restarts) {
                    Ok(r) => ref_cache[j] = Some(r),
                    Err(_) => return GameOutcome::SkippedIllegal,
                }
            }
            let Some(ref r) = ref_cache[j] else { continue };
            if r.best_move_is_capture {
                continue;
            }
            let prev = keep_anchor_meta[j].unwrap_or((0i32, 0.0f64));
            if wp_gap > prev.1 || (wp_gap == prev.1 && cp_gap > prev.0) {
                keep_anchor_meta[j] = Some((cp_gap, wp_gap));
            }
        }
    }

    let mut out = Vec::new();
    for (j, e) in entries.iter().enumerate() {
        let Some((cp_gap, wp_gap)) = keep_anchor_meta[j] else { continue };
        let Some(ref r) = ref_cache[j] else { continue };
        let raw_ref_cp = match r.score_stm {
            RefScore::Cp(cp) => cp,
            RefScore::Mate(m) => {
                if m >= 0 { 2000 } else { -2000 }
            }
        };
        let clamped_stm = raw_ref_cp.clamp(-2000, 2000);
        let ref_cp_white = if e.side == Color::White {
            clamped_stm
        } else {
            -clamped_stm
        };
        out.push(GameCandidateLine {
            fen: e.fen.clone(),
            ref_cp_white,
            result_white,
            cp_gap,
            wp_gap,
        });
    }

    GameOutcome::Kept {
        lines: out,
        restarts,
    }
}

fn mine_games_with_eval<E, F>(
    games: &[PgnGame],
    engine_prefix: &str,
    opts: MinerOptions,
    mut make_evaluator: F,
) -> (Vec<String>, MinerStats)
where
    E: ReferenceEvaluator + Send,
    F: FnMut(usize) -> E,
{
    let jobs = opts.jobs.max(1);
    let mut outcomes: Vec<Option<GameOutcome>> = (0..games.len()).map(|_| None).collect();

    if jobs == 1 || games.is_empty() {
        let mut eval = make_evaluator(0);
        for (idx, g) in games.iter().enumerate() {
            outcomes[idx] = Some(mine_single_game(g, engine_prefix, opts, &mut eval));
        }
    } else {
        let chunk_size = games.len().div_ceil(jobs);
        let mut evaluators: Vec<E> = (0..jobs).map(&mut make_evaluator).collect();
        thread::scope(|scope| {
            let mut chunks_vec: Vec<JobSlice<'_, E>> = Vec::new();
            let mut rest = outcomes.as_mut_slice();
            let mut eval_iter = evaluators.iter_mut();
            for chunk in games.chunks(chunk_size) {
                let Some(ev) = eval_iter.next() else { break };
                let (head, tail) = rest.split_at_mut(chunk.len());
                rest = tail;
                chunks_vec.push((chunk, head, ev));
            }
            for (chunk, out_slot, ev) in chunks_vec {
                scope.spawn(move || {
                    for (g, slot) in chunk.iter().zip(out_slot.iter_mut()) {
                        *slot = Some(mine_single_game(g, engine_prefix, opts, ev));
                    }
                });
            }
        });
    }

    let mut stats = MinerStats {
        games_read: games.len(),
        ..MinerStats::default()
    };
    let mut seen_fens: HashSet<String> = HashSet::new();
    let mut output_lines = Vec::new();
    let mut all_gaps: Vec<(i32, f64, String)> = Vec::new();

    'outer: for outcome in outcomes.into_iter().flatten() {
        match outcome {
            GameOutcome::Ignored => {}
            GameOutcome::SkippedNoCoachEval => stats.games_skipped_no_coach_eval += 1,
            GameOutcome::SkippedIllegal => stats.games_skipped_illegal_or_missing_eval += 1,
            GameOutcome::Kept { lines, restarts } => {
                stats.engine_restarts += restarts;
                for item in lines {
                    if let Some(limit) = opts.max_positions {
                        if output_lines.len() >= limit {
                            stats.max_positions_reached = true;
                            break 'outer;
                        }
                    }
                    let key = fen_key_4(&item.fen);
                    if !seen_fens.insert(key) {
                        continue;
                    }
                    output_lines.push(format!(
                        "{} | {} | {}",
                        item.fen, item.ref_cp_white, item.result_white
                    ));
                    stats.positions_kept += 1;
                    stats.gap_sum += item.cp_gap as f64;
                    all_gaps.push((item.cp_gap, item.wp_gap, item.fen));
                }
            }
        }
    }

    all_gaps.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| b.0.cmp(&a.0)));
    all_gaps.truncate(10);
    stats.top_gaps = all_gaps;
    (output_lines, stats)
}

mod turning;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if env::args().nth(1).as_deref() == Some("--turning-points") {
        return turning::run(env::args().skip(2).collect());
    }
    let mut pgn_files: Vec<String> = Vec::new();
    let mut engine_prefix: Option<String> = None;
    let mut engine_path: Option<String> = None;
    let mut out_path = String::from("mined.txt");
    let mut threads: usize = 1;
    let mut depth: Option<u32> = None;
    let mut nodes: Option<u64> = None;
    let mut opts = MinerOptions::default();

    let mut args = env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--pgn" => pgn_files.push(args.next().ok_or("missing --pgn")?),
            "--engine-prefix" => engine_prefix = args.next(),
            "--engine" => engine_path = args.next(),
            "--out" => out_path = args.next().ok_or("missing --out")?,
            "--threads" => threads = args.next().ok_or("missing --threads")?.parse()?,
            "--depth" => depth = Some(args.next().ok_or("missing --depth")?.parse()?),
            "--nodes" => nodes = Some(args.next().ok_or("missing --nodes")?.parse()?),
            "--min-gap" => opts.min_gap = args.next().ok_or("missing --min-gap")?.parse()?,
            "--min-wp-gap" => opts.min_wp_gap = args.next().ok_or("missing --min-wp-gap")?.parse()?,
            "--jobs" => opts.jobs = args.next().ok_or("missing --jobs")?.parse()?,
            "--max-positions" => {
                opts.max_positions = Some(args.next().ok_or("missing --max-positions")?.parse()?)
            }
            "--all-games" => opts.all_games = true,
            other => return Err(format!("unknown flag: {other}").into()),
        }
    }

    if pgn_files.is_empty() {
        return Err("at least one --pgn is required".into());
    }
    let prefix = engine_prefix.ok_or("--engine-prefix is required")?;
    let engine_file = engine_path.ok_or("--engine is required")?;
    opts.limit = match (nodes, depth) {
        (Some(n), _) => SearchLimit::Nodes(n),
        (None, Some(d)) => SearchLimit::Depth(d),
        (None, None) => SearchLimit::Depth(12),
    };

    let mut games = Vec::new();
    for path in &pgn_files {
        let f = fs::File::open(path)?;
        let reader = BufReader::new(f);
        stream_pgn_games(reader, |g| games.push(g))?;
    }

    let (lines, stats) = mine_games_with_eval(&games, &prefix, opts, |_job_idx| {
        UciEngine::spawn(&engine_file, threads).expect("failed to spawn UCI engine")
    });

    let out_file = fs::File::create(&out_path)?;
    let mut writer = BufWriter::new(out_file);
    for line in &lines {
        writeln!(writer, "{line}")?;
    }
    writer.flush()?;

    let avg_gap = if stats.positions_kept == 0 {
        0.0
    } else {
        stats.gap_sum / stats.positions_kept as f64
    };
    println!(
        "games_read={} positions_kept={} max_positions_reached={} avg_cp_gap={avg_gap:.1} engine_restarts={} skipped_no_coach_eval={} skipped_bad={}",
        stats.games_read,
        stats.positions_kept,
        stats.max_positions_reached,
        stats.engine_restarts,
        stats.games_skipped_no_coach_eval,
        stats.games_skipped_illegal_or_missing_eval,
    );
    println!("Top gaps:");
    for (cp_gap, wp_gap, fen) in &stats.top_gaps {
        println!("  {cp_gap} cp / wp_gap={wp_gap:.3} | {fen}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockEval {
        by_ply: HashMap<usize, (RefScore, bool)>,
    }

    impl ReferenceEvaluator for MockEval {
        fn eval_position(&mut self, pos: &Position, _limit: SearchLimit) -> Result<RefEval, String> {
            let ply = ((pos.fullmove - 1) * 2 + if pos.side == Color::Black { 2 } else { 1 }) as usize;
            let (score_stm, best_move_is_capture) = self
                .by_ply
                .get(&ply)
                .copied()
                .unwrap_or((RefScore::Cp(0), false));
            Ok(RefEval {
                score_stm,
                best_move_is_capture,
            })
        }
        fn restart(&mut self) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn book_comments_and_lead_in_both_sides_and_white_flip() {
        let pgn = "\
[Event \"Test\"]
[White \"new-coach\"]
[Black \"base\"]
[Result \"0-1\"]

1. e4 {book} e5 {book} 2. Nf3 {book} Nc6 {book} 3. Bb5 {book} a6 {book} 4. Ba4 {book} Nf6 {book} 5. O-O {+2.00/12 0.1s} Be7 {+0.10/12 0.1s} 0-1
";
        let mut games = Vec::new();
        stream_pgn_games(BufReader::new(pgn.as_bytes()), |g| games.push(g)).unwrap();

        let mut map = HashMap::new();
        map.insert(9usize, (RefScore::Cp(-50), false));
        let opts = MinerOptions {
            min_gap: 150,
            min_wp_gap: 0.15,
            all_games: false,
            limit: SearchLimit::Depth(12),
            jobs: 1,
            max_positions: None,
        };
        let (lines, stats) = mine_games_with_eval(&games, "new-", opts, |_| MockEval {
            by_ply: map.clone(),
        });
        assert_eq!(stats.games_skipped_no_coach_eval, 0);
        // Only ply 9 is kept because the lead-in plies are all 8 or below.
        assert_eq!(lines.len(), 1);
        assert!(lines[0].ends_with("| -50 | 0.0"));
    }

    #[test]
    fn mate_score_skipped_as_anchor() {
        let pgn = "\
[Event \"Test\"]
[White \"new-coach\"]
[Black \"base\"]
[Result \"0-1\"]

1. e4 {+0.1} e5 {+0.1} 2. Nf3 {+0.1} Nc6 {+0.1} 3. Bb5 {+0.1} a6 {+0.1} 4. Ba4 {+0.1} Nf6 {+0.1} 5. O-O {+M3/12 0.1s} Be7 {+0.1} 0-1
";
        let mut games = Vec::new();
        stream_pgn_games(BufReader::new(pgn.as_bytes()), |g| games.push(g)).unwrap();

        let opts = MinerOptions {
            min_gap: 150,
            min_wp_gap: 0.15,
            all_games: false,
            limit: SearchLimit::Depth(12),
            jobs: 1,
            max_positions: None,
        };
        let (lines, stats) = mine_games_with_eval(&games, "new-", opts, |_| MockEval {
            by_ply: HashMap::new(),
        });
        assert!(lines.is_empty());
        assert_eq!(stats.positions_kept, 0);
    }

    #[test]
    fn wp_gap_filter_rejects_small_wp_delta() {
        let pgn = "\
[Event \"Test\"]
[White \"new-coach\"]
[Black \"base\"]
[Result \"0-1\"]

1. e4 {+0.1} e5 {+0.1} 2. Nf3 {+0.1} Nc6 {+0.1} 3. Bb5 {+0.1} a6 {+0.1} 4. Ba4 {+0.1} Nf6 {+0.1} 5. O-O {+0.30/12 0.1s} Be7 {+0.1} 0-1
";
        let mut games = Vec::new();
        stream_pgn_games(BufReader::new(pgn.as_bytes()), |g| games.push(g)).unwrap();

        let mut map = HashMap::new();
        map.insert(9usize, (RefScore::Cp(140), false));
        let opts = MinerOptions {
            min_gap: 150,
            min_wp_gap: 0.15,
            all_games: false,
            limit: SearchLimit::Depth(12),
            jobs: 1,
            max_positions: None,
        };
        let (lines, _) = mine_games_with_eval(&games, "new-", opts, |_| MockEval {
            by_ply: map.clone(),
        });
        assert!(lines.is_empty());
    }

    #[test]
    fn jobs_1_and_4_identical_output_order() {
        let pgn = "\
[Event \"Test\"]
[White \"new-coach\"]
[Black \"base\"]
[Result \"0-1\"]

1. e4 {+0.1} e5 {+0.1} 2. Nf3 {+0.1} Nc6 {+0.1} 3. Bb5 {+0.1} a6 {+0.1} 4. Ba4 {+0.1} Nf6 {+0.1} 5. O-O {+2.50/12 0.1s} Be7 {+0.1} 0-1
";
        let mut games = Vec::new();
        for _ in 0..8 {
            stream_pgn_games(BufReader::new(pgn.as_bytes()), |g| games.push(g)).unwrap();
        }
        let mut map = HashMap::new();
        map.insert(9usize, (RefScore::Cp(-100), false));

        let opts1 = MinerOptions { jobs: 1, ..MinerOptions::default() };
        let opts4 = MinerOptions { jobs: 4, ..MinerOptions::default() };
        let (lines1, _) = mine_games_with_eval(&games, "new-", opts1, |_| MockEval {
            by_ply: map.clone(),
        });
        let (lines4, _) = mine_games_with_eval(&games, "new-", opts4, |_| MockEval {
            by_ply: map.clone(),
        });
        assert_eq!(lines1, lines4);
    }

    #[test]
    fn anchor_at_ply_14_keeps_lead_in_both_sides_white_view() {
        let pgn = "\
[Event \"Test\"]
[White \"base\"]
[Black \"new-coach\"]
[Result \"1-0\"]

1. e4 {+0.1} e5 {+0.1} 2. Nf3 {+0.1} Nc6 {+0.1} 3. Bb5 {+0.1} a6 {+0.1} 4. Ba4 {+0.1} Nf6 {+0.1} 5. O-O {+0.1} Be7 {+0.1} 6. Re1 {+0.1} b5 {+0.1} 7. Bb3 {+0.1} d6 {-2.50/12 0.1s} 1-0
";
        let mut games = Vec::new();
        stream_pgn_games(BufReader::new(pgn.as_bytes()), |g| games.push(g)).unwrap();

        let mut map = HashMap::new();
        map.insert(14usize, (RefScore::Cp(120), false));
        map.insert(10usize, (RefScore::Cp(40), false));
        map.insert(11usize, (RefScore::Cp(55), false));
        map.insert(12usize, (RefScore::Cp(-30), false));
        map.insert(13usize, (RefScore::Cp(70), false));

        let opts = MinerOptions {
            min_gap: 150,
            min_wp_gap: 0.15,
            all_games: false,
            limit: SearchLimit::Depth(12),
            jobs: 1,
            max_positions: None,
        };
        let (lines, stats) = mine_games_with_eval(&games, "new-", opts, |_| MockEval {
            by_ply: map.clone(),
        });
        assert_eq!(stats.positions_kept, 5);
        assert!(lines[0].ends_with(" b kq - 3 5 | -40 | 1.0"));
        assert!(lines[1].ends_with(" w kq - 4 6 | 55 | 1.0"));
        assert!(lines[2].ends_with(" b kq - 5 6 | 30 | 1.0"));
        assert!(lines[3].ends_with(" w kq - 0 7 | 70 | 1.0"));
        assert!(lines[4].ends_with(" b kq - 1 7 | -120 | 1.0"));
    }
}
