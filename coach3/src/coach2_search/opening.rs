//! Released Coach2 opening table,parser,weighted choice and Caro-Kann guard.
//! Source: js/uci/uciengine.js at efc9907 (MIT). No environment rollbacks.
use super::pos::{JsMove, Pos, BISHOP, KING, KNIGHT, PAWN, QUEEN, ROOK};
use super::see;
use super::uci::START_FEN;
use std::collections::{hash_map::RandomState, HashMap};
use std::hash::BuildHasher;

pub const DEFAULT_WEIGHTS: &str = "start: e4 30, d4 30, c4 20, Nf3 20; e4: c6 50, e5 25, c5 25; d4: d5 50, Nf6 50; c4: Nf6 40, e5 30, c5 30; Nf3: d5 50, Nf6 50";

#[derive(Debug)]
struct Entry {
    uci: String,
    weight: f64,
}
#[derive(Debug, Default)]
struct Table {
    start: Option<Vec<Entry>>,
    replies: HashMap<String, Vec<Entry>>,
}

pub struct Opening {
    pub enabled: bool,
    pub caro_d5: bool,
    pub line: Option<Vec<String>>,
    table: Table,
    random: RandomState,
    counter: u64,
}

fn resolve(pos: &Pos, token: &str) -> Option<String> {
    let moves = pos.legal_moves();
    if token.is_ascii() && (token.len() == 4 || token.len() == 5) {
        return moves.iter().find(|m| m.uci() == token).map(JsMove::uci);
    }
    if !token.is_ascii() || !(2..=3).contains(&token.len()) {
        return None;
    }
    let (prefix, target) = token.split_at(token.len() - 2);
    let piece = match prefix {
        "" => PAWN,
        "N" => KNIGHT,
        "B" => BISHOP,
        "R" => ROOK,
        "Q" => QUEEN,
        "K" => KING,
        _ => return None,
    };
    let found: Vec<_> = moves
        .iter()
        .filter(|m| m.piece.abs() == piece && !m.is_capture() && &m.uci()[2..4] == target)
        .collect();
    (found.len() == 1).then(|| found[0].uci())
}

/// ECMAScript whitespace (not Rust's larger Unicode White_Space set).
pub fn is_space(c: char) -> bool {
    c.is_ascii_whitespace()
        || c == '\u{b}'
        || matches!(
            c,
            '\u{a0}' | '\u{1680}' | '\u{2000}'
                ..='\u{200a}'
                    | '\u{2028}'
                    | '\u{2029}'
                    | '\u{202f}'
                    | '\u{205f}'
                    | '\u{3000}'
                    | '\u{feff}'
        )
}

/// Convert an arbitrarily long radix integer with one ties-to-even rounding,
/// rather than rounding after each digit (which can lose a later carry).
fn radix_number(digits: &str, radix: u32) -> f64 {
    if digits.is_empty() {
        return f64::NAN;
    }
    let width = radix.trailing_zeros();
    let (mut top, mut bits, mut guard, mut sticky) = (0_u64, 0_usize, false, false);
    for c in digits.chars() {
        let Some(digit) = c.to_digit(radix) else {
            return f64::NAN;
        };
        for shift in (0..width).rev() {
            let bit = (digit >> shift) & 1;
            if bits == 0 && bit == 0 {
                continue;
            }
            if bits < 53 {
                top = (top << 1) | u64::from(bit);
            } else if bits == 53 {
                guard = bit != 0;
            } else {
                sticky |= bit != 0;
            }
            bits += 1;
        }
    }
    if bits <= 53 {
        return top as f64;
    }
    if guard && (sticky || top & 1 != 0) {
        top += 1;
    }
    top as f64 * 2.0_f64.powi(i32::try_from(bits - 53).unwrap_or(i32::MAX))
}

/// Number(token),not parseInt: decimal/exponent and unsigned radix prefixes.
fn number(token: &str) -> f64 {
    for (prefix, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0b", 2),
        ("0B", 2),
        ("0o", 8),
        ("0O", 8),
    ] {
        if let Some(digits) = token.strip_prefix(prefix) {
            return radix_number(digits, radix);
        }
    }
    token.parse().unwrap_or(f64::NAN)
}

fn parse(text: &str) -> Result<Table, String> {
    let rows: Vec<_> = text
        .split(';')
        .map(|r| r.trim_matches(is_space))
        .filter(|r| !r.is_empty())
        .collect();
    if rows.is_empty() {
        return Err("empty table".into());
    }
    let mut table = Table::default();
    for row in rows {
        let Some((key, values)) = row.split_once(':') else {
            return Err(format!("row \"{row}\" has no \":\""));
        };
        let key = key.trim_matches(is_space);
        let start = key.eq_ignore_ascii_case("start");
        let mut pos = Pos::from_fen(START_FEN).expect("start");
        let key_uci = if start {
            None
        } else {
            let mv = resolve(&pos, key)
                .ok_or_else(|| format!("\"{key}\" is not a legal White first move"))?;
            pos.apply_uci(&mv).expect("resolved legal move");
            Some(mv)
        };
        let mut entries = Vec::new();
        for part in values.split(',') {
            let part = part.trim_matches(is_space);
            let bits: Vec<_> = part.split(is_space).filter(|s| !s.is_empty()).collect();
            if bits.len() != 2 {
                return Err(format!("entry \"{part}\" must be \"<move> <weight>\""));
            }
            let weight = number(bits[1]);
            if !weight.is_finite() || weight < 0.0 {
                return Err(format!("bad weight in \"{part}\""));
            }
            let uci = resolve(&pos, bits[0]).ok_or_else(|| {
                format!(
                    "\"{}\" is not legal after {}",
                    bits[0],
                    if start { "the start" } else { key }
                )
            })?;
            entries.push(Entry { uci, weight });
        }
        if entries.iter().fold(0.0, |sum, e| sum + e.weight) <= 0.0 {
            return Err(format!("row \"{key}\" has no positive weight"));
        }
        if let Some(key) = key_uci {
            table.replies.insert(key, entries);
        } else {
            table.start = Some(entries);
        }
    }
    Ok(table)
}

fn pick(entries: &[Entry], unit: f64) -> &str {
    let mut roll = unit
        * entries
            .iter()
            .filter(|e| e.weight > 0.0)
            .fold(0.0, |sum, e| sum + e.weight);
    let mut last = None;
    for entry in entries.iter().filter(|e| e.weight > 0.0) {
        last = Some(entry.uci.as_str());
        if roll < entry.weight {
            return &entry.uci;
        }
        roll -= entry.weight;
    }
    last.expect("validated positive row")
}

pub fn is_standard_start(fen: &str) -> bool {
    fen.split_whitespace()
        .take(4)
        .eq(START_FEN.split_whitespace().take(4))
}

fn caro_safe(line: &[String]) -> Result<bool, String> {
    let mut pos = Pos::from_fen(START_FEN).expect("start");
    for mv in line {
        pos.apply_uci(mv)
            .map_err(|_| format!("Illegal UCI move: {mv}"))?;
    }
    if pos.in_check() {
        return Ok(false);
    }
    let Some(d5) = pos.legal_moves().into_iter().find(|m| m.uci() == "d7d5") else {
        return Ok(false);
    };
    pos.make(&d5);
    Ok(!pos
        .legal_moves()
        .iter()
        .any(|m| m.is_capture() && m.to == 27 && see::evaluate_capture(&pos, m) > 0))
}

impl Opening {
    pub fn new() -> Self {
        Self {
            enabled: true,
            caro_d5: true,
            line: None,
            table: parse(DEFAULT_WEIGHTS).expect("default table"),
            random: RandomState::new(),
            counter: 0,
        }
    }
    pub fn set_weights(&mut self, text: &str) -> Result<(), String> {
        let table = parse(text)?;
        self.table = table;
        Ok(())
    }
    pub fn choose(&mut self, pos: &Pos) -> Result<Option<JsMove>, String> {
        if !self.enabled {
            return Ok(None);
        }
        let Some(line) = self.line.as_ref() else {
            return Ok(None);
        };
        let row = if line.is_empty() && pos.white_to_move() {
            self.table.start.as_ref()
        } else if line.len() == 1 && !pos.white_to_move() {
            self.table.replies.get(&line[0])
        } else {
            None
        };
        let uci = if let Some(row) = row {
            // Uniform53-bit fraction;Math.random's platform-specific sequence is not portable.
            self.counter = self.counter.wrapping_add(1);
            let unit = (self.random.hash_one(self.counter) >> 11) as f64 / 9007199254740992.0;
            Some(pick(row, unit).to_string())
        } else if line.len() == 3
            && self.caro_d5
            && line[0] == "e2e4"
            && line[1] == "c7c6"
            && caro_safe(line)?
        {
            Some("d7d5".to_string())
        } else {
            None
        };
        Ok(uci.and_then(|uci| pos.legal_moves().into_iter().find(|m| m.uci() == uci)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_weights_boundaries_and_zeroes() {
        let table = parse(DEFAULT_WEIGHTS).unwrap();
        let start = table.start.unwrap();
        for (unit, want) in [
            (0.0, "e2e4"),
            (0.2999, "e2e4"),
            (0.3, "d2d4"),
            (0.6, "c2c4"),
            (0.8, "g1f3"),
            (0.999999, "g1f3"),
        ] {
            assert_eq!(pick(&start, unit), want);
        }
        let start = parse("start: e4 0, d4 0x5").unwrap().start.unwrap();
        for unit in [0.0, 0.5, 0.99999] {
            assert_eq!(pick(&start, unit), "d2d4");
        }
        for (text, expected) in [
            ("0b10", 2.0),
            ("0o10", 8.0),
            ("1e2", 100.0),
            ("+.5", 0.5),
            ("-0", 0.0),
        ] {
            assert_eq!(number(text), expected);
        }
        for text in ["Infinity", "NaN", "-0x1", "0x", "1_0"] {
            assert!(!number(text).is_finite());
        }
        let overflow = parse("start: e4 1e308, d4 1e308").unwrap().start.unwrap();
        assert_eq!(pick(&overflow, 0.0), "d2d4");
        assert_eq!(pick(&overflow, 0.5), "d2d4");
    }

    #[test]
    fn weighted_grid_matches_every_released_default_row() {
        let table = parse(DEFAULT_WEIGHTS).unwrap();
        for (row, expected) in [
            (table.start.as_ref().unwrap(), vec![30, 30, 20, 20]),
            (&table.replies["e2e4"], vec![50, 25, 25]),
            (&table.replies["d2d4"], vec![50, 50]),
            (&table.replies["c2c4"], vec![40, 30, 30]),
            (&table.replies["g1f3"], vec![50, 50]),
        ] {
            assert_eq!(
                row.iter().map(|e| e.weight).collect::<Vec<_>>(),
                expected.iter().map(|&v| f64::from(v)).collect::<Vec<_>>()
            );
            let mut counts = vec![0; row.len()];
            for i in 0..10000 {
                let selected = pick(row, (f64::from(i) + 0.5) / 10000.0);
                let index = row.iter().position(|e| e.uci == selected).unwrap();
                counts[index] += 1;
            }
            assert_eq!(counts, expected.iter().map(|v| v * 100).collect::<Vec<_>>());
        }
    }
    #[test]
    fn javascript_radix_rounding_and_whitespace() {
        assert_eq!(number("0x200000000000011"), 144115188075855904.0);
        assert_eq!(number("0x200000000000001"), 144115188075855872.0);
        assert_eq!(number("0x0000"), 0.0);
        assert!(is_space('\u{feff}'));
        assert!(!is_space('\u{85}'));
        assert!(parse("start:\u{a0}e4\u{a0}1").is_ok());
    }
    #[test]
    fn parser_replacement_is_transactional_and_duplicates_replace() {
        let mut o = Opening::new();
        o.set_weights("start: d4 1; start: Nf3 1; g1f3: g8f6 1")
            .unwrap();
        assert_eq!(pick(o.table.start.as_ref().unwrap(), 0.0), "g1f3");
        for text in [
            "",
            "start e4 1",
            "start: e4",
            "start: e4 -1",
            "start: e4 0",
            "Qh5: e5 1",
            "start: e5 1",
        ] {
            assert!(o.set_weights(text).is_err());
            assert_eq!(pick(o.table.start.as_ref().unwrap(), 0.0), "g1f3");
        }
    }
    #[test]
    fn caro_guard_retains_all_three_release_sentinels() {
        for (moves, want) in [
            ("e2e4 c7c6 d2d4", true),
            ("e2e4 c7c6 c2c4 c6c5 a2a3", false),
            ("e2e4 c7c6 d2d4 d7d6 g1f3", false),
            ("e2e4 e7e5 d1h5 b8c6 h5e5", false),
        ] {
            assert_eq!(
                caro_safe(
                    &moves
                        .split_whitespace()
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                )
                .unwrap(),
                want
            );
        }
    }
}
