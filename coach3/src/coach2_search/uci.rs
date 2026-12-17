//! Opt-in UCI front end for the ported Coach2 search (released
//! js/uci/uciengine.js `UciSession` at efc9907, minus OpeningVariety).
//!
//! Synchronous like the released session: a search runs to its own
//! deadlines and `stop` is a no-op. Scores are printed from the side to
//! move, mates as `mate N`. Unreachable FENs that the board parser refuses
//! answer `info string` plus `bestmove 0000`, as the released stdin loop
//! does for any command that throws.

use super::clock::{
    js_parse_int, tracked_full_move_number, ClockSession, ClockSettings, GoPlan, PlateauGateMode,
    MOVE_OVERHEAD_DEFAULT_MS, MOVE_OVERHEAD_MAX_MS, MOVE_OVERHEAD_MIN_MS,
};
use super::pos::Pos;
use super::search::{now_ms, Bound, Search, SearchResult};
use super::tt::{MATE, MATE_THRESHOLD};

pub const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
pub const HASH_DEFAULT_MB: usize = 256;
pub const HASH_MIN_MB: usize = 1;
pub const HASH_MAX_MB: usize = 512;
const SOFT_ITERATION_PCT_MIN: i32 = 45;
const SOFT_ITERATION_PCT_MAX: i32 = 90;
const MIDDLEGAME_BOOST_MIN_PCT: f64 = -50.0;
const MIDDLEGAME_BOOST_MAX_PCT: f64 = 100.0;
const PLATEAU_GATE_SCALE_PCT_MIN: f64 = 10.0;
const PLATEAU_GATE_SCALE_PCT_MAX: f64 = 75.0;
const PLATEAU_GATE_FLOOR_SEC_MIN: f64 = 5.0;
const PLATEAU_GATE_FLOOR_SEC_MAX: f64 = 90.0;

pub struct UciSession {
    search: Search,
    full_move_number: f64,
    clock: ClockSession,
    /// False after a `position fen` that the board parser refused, until the
    /// next accepted `position`. Released JS would have searched such a FEN;
    /// here `go` answers `bestmove 0000` instead of searching the previous
    /// position.
    position_valid: bool,
    pub quit_requested: bool,
}

impl Default for UciSession {
    fn default() -> Self {
        Self::new(HASH_DEFAULT_MB)
    }
}

/// `formatUciScore` for a side-to-move score.
pub fn format_uci_score(score: i32) -> String {
    if score.abs() < MATE_THRESHOLD {
        return format!("cp {score}");
    }
    let plies = MATE - score.abs();
    let moves = (plies + 1) / 2;
    format!("mate {}", if score > 0 { moves } else { -moves })
}

fn clamp_int(value: &str, min: f64, max: f64) -> Option<f64> {
    js_parse_int(value).map(|v| v.clamp(min, max))
}

impl UciSession {
    pub fn new(hash_mb: usize) -> Self {
        let pos = Pos::from_fen(START_FEN).expect("start position");
        Self {
            search: Search::new(pos, hash_mb),
            full_move_number: 1.0,
            clock: ClockSession::new(ClockSettings::default()),
            position_valid: true,
            quit_requested: false,
        }
    }

    pub fn settings(&self) -> &ClockSettings {
        &self.clock.settings
    }

    pub fn pos(&self) -> &Pos {
        &self.search.pos
    }

    /// One stdin line in, response lines out. Errors become
    /// `info string <message>` and `bestmove 0000`, as in released uci.js.
    pub fn handle_line(&mut self, line: &str) -> Vec<String> {
        match self.handle_command(line) {
            Ok(lines) => lines,
            Err(message) => vec![
                format!("info string {message}"),
                "bestmove 0000".to_string(),
            ],
        }
    }

    fn handle_command(&mut self, line: &str) -> Result<Vec<String>, String> {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let Some(&command) = tokens.first() else {
            return Ok(Vec::new());
        };
        Ok(match command {
            "uci" => {
                let s = self.settings();
                vec![
                    format!("id name Coach3 {} (Coach2 port)", env!("CARGO_PKG_VERSION")),
                    "id author Sir Slice".to_string(),
                    format!(
                        "option name Hash type spin default {HASH_DEFAULT_MB} min {HASH_MIN_MB} max {HASH_MAX_MB}"
                    ),
                    format!(
                        "option name Move Overhead type spin default {MOVE_OVERHEAD_DEFAULT_MS} min {MOVE_OVERHEAD_MIN_MS} max {MOVE_OVERHEAD_MAX_MS}"
                    ),
                    "option name Clear Hash type button".to_string(),
                    format!(
                        "option name MiddlegameBoost type spin default {} min {MIDDLEGAME_BOOST_MIN_PCT} max {MIDDLEGAME_BOOST_MAX_PCT}",
                        s.middlegame_boost_pct
                    ),
                    format!(
                        "option name SoftIterationPct type spin default {} min {SOFT_ITERATION_PCT_MIN} max {SOFT_ITERATION_PCT_MAX}",
                        s.soft_iteration_pct
                    ),
                    format!(
                        "option name PlateauGateMode type combo default {} var Fixed var Scaled",
                        if s.plateau_gate_mode == PlateauGateMode::Scaled { "Scaled" } else { "Fixed" }
                    ),
                    format!(
                        "option name PlateauGateScalePct type spin default {} min {PLATEAU_GATE_SCALE_PCT_MIN} max {PLATEAU_GATE_SCALE_PCT_MAX}",
                        s.plateau_gate_scale_pct
                    ),
                    format!(
                        "option name PlateauGateFloorSec type spin default {} min {PLATEAU_GATE_FLOOR_SEC_MIN} max {PLATEAU_GATE_FLOOR_SEC_MAX}",
                        s.plateau_gate_floor_sec
                    ),
                    "uciok".to_string(),
                ]
            }
            "isready" => vec!["readyok".to_string()],
            "ucinewgame" => {
                self.reset(START_FEN)?;
                self.clock.new_game();
                Vec::new()
            }
            "setoption" => self.set_option(&tokens[1..]),
            "position" => {
                self.position(&tokens[1..])?;
                Vec::new()
            }
            "go" => self.go(&tokens)?,
            "quit" => {
                self.quit_requested = true;
                Vec::new()
            }
            // stop/ponderhit/debug/register and unknown commands: no output.
            _ => Vec::new(),
        })
    }

    fn reset(&mut self, fen: &str) -> Result<(), String> {
        let pos = Pos::from_fen(fen).map_err(|e| {
            self.position_valid = false;
            format!("invalid FEN {fen}: {e:?}")
        })?;
        self.position_valid = true;
        self.full_move_number = fen
            .split_whitespace()
            .nth(5)
            .and_then(|t| t.parse::<f64>().ok())
            .unwrap_or(1.0);
        self.search.reset_position(pos);
        Ok(())
    }

    fn position(&mut self, tokens: &[&str]) -> Result<(), String> {
        let moves_index = tokens.iter().position(|t| *t == "moves");
        let moves: &[&str] = moves_index.map_or(&[], |i| &tokens[i + 1..]);
        match tokens.first() {
            Some(&"startpos") => self.reset(START_FEN)?,
            Some(&"fen") => {
                let end = moves_index.unwrap_or(tokens.len());
                self.reset(&tokens[1..end].join(" "))?;
            }
            _ => {
                return Err(format!(
                    "Unsupported position command: {}",
                    tokens.join(" ")
                ))
            }
        }
        let start_full = self.full_move_number;
        let start_white = self.search.pos.white_to_move();
        for mv in moves {
            self.search
                .pos
                .apply_uci(mv)
                .map_err(|_| format!("Illegal UCI move: {mv}"))?;
        }
        self.full_move_number = tracked_full_move_number(start_full, start_white, moves.len());
        Ok(())
    }

    fn set_option(&mut self, tokens: &[&str]) -> Vec<String> {
        let Some(name_index) = tokens.iter().position(|t| *t == "name") else {
            return Vec::new();
        };
        let value_index = tokens.iter().position(|t| *t == "value");
        let name = match value_index {
            Some(v) if v > name_index => tokens[name_index + 1..v].join(" "),
            Some(_) => String::new(),
            None => tokens[name_index + 1..].join(" "),
        };
        let value = value_index.map_or(String::new(), |v| tokens[v + 1..].join(" "));
        let s = &mut self.clock.settings;
        let rejected = |name: &str| vec![format!("info string {name} rejected: {value}")];
        match name.as_str() {
            "Hash" => {
                let mb = js_parse_int(&value).map_or(HASH_DEFAULT_MB, |v| {
                    v.clamp(HASH_MIN_MB as f64, HASH_MAX_MB as f64) as usize
                });
                self.search.resize_hash(mb);
            }
            "Move Overhead" => {
                if let Some(v) = js_parse_int(&value) {
                    s.move_overhead_ms = v.clamp(MOVE_OVERHEAD_MIN_MS, MOVE_OVERHEAD_MAX_MS);
                }
            }
            "MiddlegameBoost" => {
                match clamp_int(&value, MIDDLEGAME_BOOST_MIN_PCT, MIDDLEGAME_BOOST_MAX_PCT) {
                    Some(v) => s.middlegame_boost_pct = v,
                    None => return rejected("MiddlegameBoost"),
                }
            }
            "SoftIterationPct" => match clamp_int(
                &value,
                f64::from(SOFT_ITERATION_PCT_MIN),
                f64::from(SOFT_ITERATION_PCT_MAX),
            ) {
                Some(v) => s.soft_iteration_pct = v as i32,
                None => return rejected("SoftIterationPct"),
            },
            "PlateauGateMode" => match value.trim().to_lowercase().as_str() {
                "scaled" => s.plateau_gate_mode = PlateauGateMode::Scaled,
                "fixed" => s.plateau_gate_mode = PlateauGateMode::Fixed,
                _ => return rejected("PlateauGateMode"),
            },
            "PlateauGateScalePct" => {
                match clamp_int(
                    &value,
                    PLATEAU_GATE_SCALE_PCT_MIN,
                    PLATEAU_GATE_SCALE_PCT_MAX,
                ) {
                    Some(v) => s.plateau_gate_scale_pct = v,
                    None => return rejected("PlateauGateScalePct"),
                }
            }
            "PlateauGateFloorSec" => {
                match clamp_int(
                    &value,
                    PLATEAU_GATE_FLOOR_SEC_MIN,
                    PLATEAU_GATE_FLOOR_SEC_MAX,
                ) {
                    Some(v) => s.plateau_gate_floor_sec = v,
                    None => return rejected("PlateauGateFloorSec"),
                }
            }
            "Clear Hash" => self.search.clear_hash(),
            _ => {}
        }
        Vec::new()
    }

    fn go(&mut self, tokens: &[&str]) -> Result<Vec<String>, String> {
        if !self.position_valid {
            return Err("No valid position: the last position command was refused".to_string());
        }
        let plan = self
            .clock
            .plan(&self.search.pos, self.full_move_number, tokens);
        let start = now_ms();
        let settings = self.clock.settings;
        let result = match plan {
            GoPlan::Unsupported => {
                let message = if tokens.contains(&"infinite") {
                    "Infinite search is not supported in the current synchronous UCI mode"
                } else if ["nodes", "mate", "searchmoves", "ponder"]
                    .iter()
                    .any(|t| tokens.contains(t))
                {
                    "This go variant is not supported in the current UCI mode"
                } else {
                    "Phase 4B supports 'go depth N', 'go movetime X', and basic wtime/btime/winc/binc'"
                };
                return Ok(vec![
                    format!("info string {message}"),
                    "bestmove 0000".to_string(),
                ]);
            }
            GoPlan::NoLegalMoves => None,
            _ => {
                let (depth, options) = plan.search(start, &settings).expect("searchable plan");
                Some(self.search.best_move(depth, &options))
            }
        };
        Ok(self.report(result.as_ref()))
    }

    fn report(&self, result: Option<&SearchResult>) -> Vec<String> {
        let white = self.search.pos.white_to_move();
        let (score, depth, nodes, bound, pv, best) = match result {
            Some(r) => (
                if white { r.score } else { -r.score },
                r.completed_depth,
                r.stats.nodes,
                r.root_bound,
                r.pv.iter().map(|m| m.uci()).collect::<Vec<_>>().join(" "),
                r.best.map_or_else(|| "0000".to_string(), |m| m.uci()),
            ),
            None => {
                let score = if self.search.pos.in_check() { -MATE } else { 0 };
                (score, 0, 0, None, String::new(), "0000".to_string())
            }
        };
        let mut info = format!("info depth {depth} score {}", format_uci_score(score));
        match bound {
            Some(Bound::Lower) => info.push_str(" lowerbound"),
            Some(Bound::Upper) => info.push_str(" upperbound"),
            _ => {}
        }
        info.push_str(&format!(" nodes {nodes}"));
        if !pv.is_empty() {
            info.push_str(&format!(" pv {pv}"));
        }
        vec![info, format!("bestmove {best}")]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(session: &mut UciSession, line: &str) -> Vec<String> {
        session.handle_line(line)
    }

    #[test]
    fn score_format_matches_released() {
        assert_eq!(format_uci_score(35), "cp 35");
        assert_eq!(format_uci_score(-89_999), "cp -89999");
        assert_eq!(format_uci_score(MATE - 1), "mate 1");
        assert_eq!(format_uci_score(MATE - 3), "mate 2");
        assert_eq!(format_uci_score(-(MATE - 2)), "mate -1");
    }

    #[test]
    fn protocol_basics() {
        let mut s = UciSession::new(1);
        let uci = run(&mut s, "uci");
        assert_eq!(uci.last().map(String::as_str), Some("uciok"));
        assert!(uci
            .iter()
            .any(|l| l == "option name Hash type spin default 256 min 1 max 512"));
        assert_eq!(run(&mut s, "isready"), vec!["readyok"]);
        assert!(run(&mut s, "stop").is_empty());
        assert_eq!(run(&mut s, "go infinite")[1], "bestmove 0000");
        assert_eq!(run(&mut s, "position foo")[1], "bestmove 0000");
        assert_eq!(
            run(&mut s, "position startpos moves e2e5")[1],
            "bestmove 0000"
        );
        // An unreachable FEN that released JS accepts is refused here.
        assert_eq!(
            run(
                &mut s,
                "position fen 4B3/1P5P/8/PBQ5/K6P/P3k3/P2P1P2/8 b - - 0 1"
            )[1],
            "bestmove 0000"
        );
        // A refused FEN must not leave the previous position searchable.
        assert_eq!(
            run(&mut s, "go depth 1"),
            vec![
                "info string No valid position: the last position command was refused",
                "bestmove 0000"
            ]
        );
        run(&mut s, "position startpos");
        assert_ne!(run(&mut s, "go depth 1").last().unwrap(), "bestmove 0000");
        assert_eq!(
            run(&mut s, "setoption name SoftIterationPct value x"),
            vec!["info string SoftIterationPct rejected: x"]
        );
        run(&mut s, "setoption name SoftIterationPct value 99");
        assert_eq!(s.settings().soft_iteration_pct, 90);
        run(&mut s, "setoption name Move Overhead value 30");
        assert_eq!(s.settings().move_overhead_ms, 30.0);
        run(&mut s, "quit");
        assert!(s.quit_requested);
    }

    #[test]
    fn go_reports_side_to_move_score_and_terminal_positions() {
        let mut s = UciSession::new(1);
        run(&mut s, "position fen 7k/8/6K1/8/8/8/8/1Q6 w - - 0 1");
        let out = run(&mut s, "go depth 3");
        assert_eq!(out[1], "bestmove b1b8");
        assert!(
            out[0].starts_with("info depth 3 score mate 1 nodes "),
            "{out:?}"
        );
        run(&mut s, "position fen 1Q5k/8/6K1/8/8/8/8/8 b - - 0 1");
        assert_eq!(
            run(&mut s, "go depth 2"),
            vec!["info depth 0 score mate 0 nodes 0", "bestmove 0000"]
        );
        run(&mut s, "position fen 7k/5Q2/6K1/8/8/8/8/8 b - - 0 1");
        assert_eq!(
            run(&mut s, "go movetime 50"),
            vec!["info depth 0 score cp 0 nodes 0", "bestmove 0000"]
        );
        run(&mut s, "position startpos moves e2e4");
        let out = run(&mut s, "go wtime 1000 btime 1000 winc 0 binc 0");
        assert!(
            out[1].starts_with("bestmove ") && out[1] != "bestmove 0000",
            "{out:?}"
        );
    }
}
