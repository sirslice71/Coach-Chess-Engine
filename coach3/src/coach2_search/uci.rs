//! Opt-in UCI front end for the ported Coach2 search (released
//! js/uci/uciengine.js `UciSession` at efc9907, including OpeningVariety.
//! Environment rollback switches are intentionally omitted.
//!
//! The executable owns stdin and cancellation. This session is accessed
//! exclusively by one thread at a time. Scores are printed from the side to
//! move, mates as `mate N`. Other commands that throw answer `info string`
//! plus `bestmove 0000`, as the released stdin loop does. A refused
//! `position` command (bad FEN, illegal move, unsupported form) is the one
//! deliberate exception (user decision, 2026-12-17): it prints nothing, and
//! the next `go` answers `info string No valid position...` and
//! `bestmove 0000`, so a GUI never sees a bestmove it did not ask for.

use super::clock::{
    js_parse_int, soft_iteration_fraction, tracked_full_move_number, ClockSession, ClockSettings,
    GoPlan, PlateauGateMode, MOVE_OVERHEAD_DEFAULT_MS, MOVE_OVERHEAD_MAX_MS, MOVE_OVERHEAD_MIN_MS,
};
use super::opening::{is_standard_start, Opening, DEFAULT_WEIGHTS};
use super::pos::Pos;
use super::search::{Bound, Search, SearchResult, VirtualClock};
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
    threads: usize,
    opening: Opening,
    full_move_number: f64,
    clock: ClockSession,
    /// False after any refused `position` command (FEN the board parser
    /// refuses, illegal move, unsupported form), until the next accepted
    /// `position` or `ucinewgame`. Released JS would have searched the
    /// previous or partly applied position; here `go` answers
    /// `bestmove 0000` instead (user decision, 2026-12-17).
    position_valid: bool,
    pub quit_requested: bool,
    /// `setoption name Telemetry`: print released `formatTimingTelemetry`
    /// between the info line and `bestmove`.
    telemetry: bool,
    clock_lead_extension: bool,
    /// Test-only clock for every `go` (see [`VirtualClock`]); `None` in play.
    pub virtual_clock: Option<VirtualClock>,
}

/// Released `this.lastTiming` for the last `go`.
#[derive(Clone, Copy, Debug)]
struct Timing {
    mode: &'static str,
    alloc: Option<f64>,
    soft: Option<f64>,
    start: f64,
    stop: Option<&'static str>,
    gate: bool,
    gate_min: Option<f64>,
    fullmove: Option<f64>,
    boost: f64,
}

/// JavaScript `Math.round`: the nearest integer, halves toward +infinity.
fn js_round(value: f64) -> f64 {
    let floor = value.floor();
    if value - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    }
}

/// Telemetry `ms()`: a rounded integer, or `-` for a missing value.
fn telemetry_ms(value: Option<f64>) -> String {
    match value {
        Some(v) if v.is_finite() => format!("{}", js_round(v) as i64),
        _ => "-".to_string(),
    }
}

/// `Math.round(Number(value.toFixed(2)))` for a finite value.
fn js_round_fixed2(value: f64) -> f64 {
    if value.is_nan() || value < 0.0 {
        return js_round(value);
    }
    // The exact decimal expansion of a double ends well inside 1100 digits.
    let text = format!("{value:.1100}");
    let (int_part, frac) = text.split_once('.').expect("fixed point");
    let digit = |i: usize| f64::from(frac.as_bytes()[i] - b'0');
    let whole: f64 = int_part.parse().expect("integer part");
    // toFixed(2) picks the nearer hundredth, the larger one on a tie.
    let mut hundredths = digit(0) * 10.0 + digit(1);
    if digit(2) >= 5.0 {
        hundredths += 1.0;
    }
    whole + if hundredths >= 50.0 { 1.0 } else { 0.0 }
}

/// A JavaScript number's string form, for the integral values printed here.
fn js_number(value: f64) -> String {
    format!("{value}")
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
        #[allow(unused_mut)]
        let mut search = Search::new(pos, hash_mb);
        #[cfg(feature = "coach4-nnue")]
        search.set_network(crate::nnue_uci::default_network());
        Self {
            search,
            threads: 1,
            opening: Opening::new(),
            full_move_number: 1.0,
            clock: ClockSession::new(ClockSettings::default()),
            position_valid: true,
            quit_requested: false,
            telemetry: false,
            // On by default since Dec 20 (gauntlet: +14.3 +/- 13.0 Elo at 8+0.1).
            clock_lead_extension: true,
            virtual_clock: None,
        }
    }

    pub fn search(&self) -> &Search {
        &self.search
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
        let tokens: Vec<&str> = line
            .split(super::opening::is_space)
            .filter(|t| !t.is_empty())
            .collect();
        let Some(&command) = tokens.first() else {
            return Ok(Vec::new());
        };
        Ok(match command {
            "uci" => {
                let s = self.settings();
                vec![
                    format!("id name Coach {}", env!("CARGO_PKG_VERSION")),
                    "id author Sir Slice".to_string(),
                    format!(
                        "option name Hash type spin default {HASH_DEFAULT_MB} min {HASH_MIN_MB} max {HASH_MAX_MB}"
                    ),
                    format!(
                        "option name Move Overhead type spin default {MOVE_OVERHEAD_DEFAULT_MS} min {MOVE_OVERHEAD_MIN_MS} max {MOVE_OVERHEAD_MAX_MS}"
                    ),
                    "option name Threads type spin default 1 min 1 max 64".to_string(),
                    "option name Ponder type check default false".to_string(),
                    "option name Clear Hash type button".to_string(),
                    format!("option name OpeningVariety type check default {}",self.opening.enabled),
                    "option name OpeningCaroD5 type check default true".to_string(),
                    format!("option name OpeningWeights type string default {DEFAULT_WEIGHTS}"),
                    "option name Telemetry type check default false".to_string(),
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
                    // EvalFile sits before TimeManagerV2, which tests expect
                    // just above uciok.
                    #[cfg(feature = "coach4-nnue")]
                    format!("option name EvalFile type string default {}", crate::nnue_uci::default_name()),
                    #[cfg(feature = "coach4-nnue")]
                    "option name NNUELazy type check default true".to_string(),
                    "option name ClockLeadExtension type check default true".to_string(),
                    #[cfg(feature = "coach3-king-safety")]
                    "option name KingSafety type check default true".to_string(),
                    "option name TimeManagerV2 type check default false".to_string(),
                    "uciok".to_string(),
                ]
            }
            #[cfg(feature = "coach4-nnue")]
            "eval" => crate::nnue_uci::eval_lines(&mut self.search),
            "isready" => vec!["readyok".to_string()],
            "ucinewgame" => {
                #[cfg(feature = "coach3-corrhist")]
                self.search.clear_corrhist();
                self.reset(START_FEN)?;
                self.opening.line = None;
                self.clock.new_game();
                Vec::new()
            }
            "setoption" => self.set_option(&tokens[1..]),
            "position" => {
                // Silent on refusal; the next `go` reports it.
                if self.position(&tokens[1..]).is_err() {
                    self.position_valid = false;
                }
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
        self.opening.line = None;
        match tokens.first() {
            Some(&"startpos") => {
                self.reset(START_FEN)?;
                self.opening.line = Some(moves.iter().map(|m| m.to_string()).collect());
            }
            Some(&"fen") => {
                let end = moves_index.unwrap_or(tokens.len());
                let fen = tokens[1..end].join(" ");
                self.reset(&fen)?;
                if is_standard_start(&fen) {
                    self.opening.line = Some(moves.iter().map(|m| m.to_string()).collect());
                }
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
            "OpeningVariety" | "OpeningCaroD5" => match value.to_lowercase().as_str() {
                "true" | "false" => {
                    let enabled = value.to_lowercase() == "true";
                    if name == "OpeningVariety" {
                        self.opening.enabled = enabled;
                    } else {
                        self.opening.caro_d5 = enabled;
                    }
                }
                _ => {}
            },
            "OpeningWeights" => {
                if let Err(error) = self.opening.set_weights(&value) {
                    return vec![format!(
                        "info string OpeningWeights rejected ({error}); keeping previous table"
                    )];
                }
            }
            "Threads" => {
                let Ok(count @ 1..=64) = value.parse::<usize>() else {
                    return rejected("Threads");
                };
                if (count == 1) != (self.threads == 1) {
                    self.search.allocate_hash(self.search.hash_mb(), count > 1);
                }
                self.threads = count;
            }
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
            "ClockLeadExtension" => match value.to_lowercase().as_str() {
                "true" => self.clock_lead_extension = true,
                "false" => self.clock_lead_extension = false,
                _ => return rejected("ClockLeadExtension"),
            },
            "TimeManagerV2" => match value.to_lowercase().as_str() {
                "true" => s.time_manager_v2 = true,
                "false" => s.time_manager_v2 = false,
                _ => return rejected("TimeManagerV2"),
            },
            #[cfg(feature = "coach3-king-safety")]
            "KingSafety" => match value.to_lowercase().as_str() {
                "true" => self.search.set_king_safety(true),
                "false" => self.search.set_king_safety(false),
                _ => return rejected("KingSafety"),
            },
            "Clear Hash" => self.search.clear_hash(),
            #[cfg(feature = "coach4-nnue")]
            "NNUELazy" => match value.to_lowercase().as_str() {
                "true" => self.search.set_nnue_lazy(true),
                "false" => self.search.set_nnue_lazy(false),
                _ => return rejected("NNUELazy"),
            },
            #[cfg(feature = "coach4-nnue")]
            "EvalFile" => return crate::nnue_uci::set_eval_file(&mut self.search, &value),
            "Telemetry" => self.telemetry = value.to_lowercase() == "true",
            _ => {}
        }
        Vec::new()
    }

    pub fn search_command(
        &mut self,
        line: &str,
        cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> Vec<String> {
        // The asynchronous executable supports node budgets. The frozen
        // synchronous lab protocol still rejects unsupported go variants.
        let mut words = line.split_whitespace();
        let line = if words.any(|s| s == "nodes") {
            let Some(limit) = words.next().and_then(|s| s.parse().ok()) else {
                return vec!["info string invalid nodes".into(), "bestmove 0000".into()];
            };
            self.search.node_limit = limit;
            "go depth 96"
        } else {
            line
        };
        self.search.cancel = cancel;
        let result = self.handle_line(line);
        self.search.cancel = Default::default();
        self.search.node_limit = u64::MAX;
        result
    }

    fn go(&mut self, tokens: &[&str]) -> Result<Vec<String>, String> {
        if !self.position_valid {
            return Err("No valid position: the last position command was refused".to_string());
        }

        let has_value = |name: &str| {
            tokens
                .iter()
                .position(|&t| t == name)
                .is_some_and(|i| i + 1 < tokens.len())
        };
        let recognized = has_value("movetime") || (has_value("wtime") && has_value("btime"));
        let unsupported = ["infinite", "nodes", "mate", "searchmoves", "ponder"]
            .iter()
            .any(|t| tokens.contains(t));
        if recognized && !has_value("depth") && !unsupported {
            if let Some(mv) = self.opening.choose(&self.search.pos)? {
                let best = mv.uci();
                self.search.last_search_score = 0;
                let mut lines = vec![
                    "info string OpeningVariety move (no search)".to_string(),
                    format!("info depth 1 score cp 0 nodes 1 pv {best}"),
                ];
                if self.telemetry {
                    lines.push("info string time mode depth alloc - soft - elapsed - depth 1 aborted none stop depth gate off deferred 0 fullmove - boost 0".to_string());
                }
                lines.push(format!("bestmove {best}"));
                return Ok(lines);
            }
        }
        let plan = self
            .clock
            .plan(&self.search.pos, self.full_move_number, tokens);
        self.search.virtual_clock = self.virtual_clock;
        let start = self.search.clock_ms();
        let settings = self.clock.settings;
        let timing = match plan {
            GoPlan::DepthOne { mate_in_one } => Some(Timing {
                mode: "clock",
                alloc: None,
                soft: None,
                start,
                stop: Some(if mate_in_one {
                    "mate-in-1"
                } else {
                    "single-move"
                }),
                gate: false,
                gate_min: None,
                fullmove: None,
                boost: 0.0,
            }),
            GoPlan::Clock {
                alloc,
                gate_min_clock_ms,
                gate_min_stop_ms,
                boost_pct,
                ..
            } => Some(Timing {
                mode: "clock",
                alloc: Some(alloc),
                soft: Some(
                    0.0_f64.max(alloc - 5.0) * soft_iteration_fraction(settings.soft_iteration_pct),
                ),
                start,
                stop: None,
                gate: gate_min_stop_ms.is_some(),
                gate_min: (settings.plateau_gate_mode == PlateauGateMode::Scaled)
                    .then_some(gate_min_clock_ms),
                fullmove: Some(self.full_move_number),
                boost: boost_pct,
            }),
            GoPlan::Movetime { alloc, .. } => Some(Timing {
                mode: "movetime",
                alloc: Some(alloc),
                soft: None,
                start,
                stop: None,
                gate: false,
                gate_min: None,
                fullmove: None,
                boost: 0.0,
            }),
            _ => None,
        };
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
                let (depth, mut options) = plan.search(start, &settings).expect("searchable plan");
                options.clock_lead_extension = self.clock_lead_extension
                    && matches!(plan, GoPlan::Clock { .. })
                    && super::clock::clock_lead_eligible(
                        self.search.pos.white_to_move(),
                        self.full_move_number,
                        tokens,
                    );
                Some(self.search.team_search(self.threads, depth, &options))
            }
        };
        let mut lines = self.report(result.as_ref(), timing.as_ref());
        if self.telemetry && self.clock_lead_extension {
            let detail = format!(
                "info string clocklead extensions {} finalsoft {}",
                self.search.clock_lead_extensions,
                telemetry_ms(self.search.clock_lead_final_soft_ms)
            );
            let at = lines.len().saturating_sub(1);
            lines.insert(at, detail);
        }
        Ok(lines)
    }

    /// Released `formatTimingTelemetry`.
    fn telemetry_line(&self, result: Option<&SearchResult>, timing: Option<&Timing>) -> String {
        let mode = timing.map_or("depth", |t| t.mode);
        let elapsed = match (timing, result) {
            (Some(t), _) => Some(self.search.clock_ms() - t.start),
            (None, Some(r)) => Some(js_round_fixed2(r.elapsed_ms)),
            (None, None) => None,
        };
        let stop = timing
            .and_then(|t| t.stop)
            .or(result.map(|r| r.stop_reason))
            .unwrap_or(if mode == "depth" { "depth" } else { "-" });
        let mut line = format!(
            "info string time mode {mode} alloc {} soft {} elapsed {} depth {} aborted {} stop {stop} gate {} deferred {} fullmove {} boost {}",
            telemetry_ms(timing.and_then(|t| t.alloc)),
            telemetry_ms(timing.and_then(|t| t.soft)),
            telemetry_ms(elapsed),
            result.map_or(0, |r| r.completed_depth),
            result
                .and_then(|r| r.interrupted_depth)
                .map_or("none".to_string(), |d| d.to_string()),
            if timing.is_some_and(|t| t.gate) { "on" } else { "off" },
            result.map_or(0, |r| r.plateau_deferred),
            timing
                .and_then(|t| t.fullmove)
                .map_or("-".to_string(), js_number),
            js_number(timing.map_or(0.0, |t| t.boost)),
        );
        if let Some(gate_min) = timing.and_then(|t| t.gate_min).filter(|v| v.is_finite()) {
            line.push_str(&format!(" gatemin {}", js_round(gate_min) as i64));
        }
        line
    }

    fn report(&self, result: Option<&SearchResult>, timing: Option<&Timing>) -> Vec<String> {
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
        if self.threads > 1 {
            let elapsed = result.map_or(0.0, |r| r.elapsed_ms).max(1.0);
            info.push_str(&format!(
                " time {} nps {}",
                elapsed as u64,
                (nodes as f64 * 1000.0 / elapsed) as u64
            ));
        }
        if !pv.is_empty() {
            info.push_str(&format!(" pv {pv}"));
        }
        let mut lines = vec![info];
        if self.telemetry {
            lines.push(self.telemetry_line(result, timing));
        }
        lines.push(format!("bestmove {best}"));
        lines
    }
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "coach4-nnue")]
    #[test]
    fn lazy_option_is_strict_persistent_and_defaults_on() {
        let mut s = super::UciSession::new(16);
        assert!(s.search.nnue_lazy());
        s.handle_line("setoption name NNUELazy value false");
        assert!(!s.search.nnue_lazy());
        assert!(s
            .handle_line("uci")
            .iter()
            .any(|l| l == "option name NNUELazy type check default true"));
        assert_eq!(
            s.handle_line("setoption name NNUELazy value 1"),
            vec!["info string NNUELazy rejected: 1"]
        );
        for command in [
            "setoption name NNUELazy value TRUE",
            "position startpos moves e2e4",
            "ucinewgame",
            "setoption name Hash value 32",
            "setoption name Clear Hash",
            "setoption name EvalFile value none",
        ] {
            s.handle_line(command);
            assert!(s.search.nnue_lazy(), "{command}");
        }
        let net = std::sync::Arc::new(
            crate::nnue::Network::from_bytes(&crate::nnue::tests::random_net_bytes(32, 7), "test")
                .unwrap(),
        );
        s.search.set_network(Some(net.clone()));
        assert!(s.search.pos.nnue().unwrap().lazy());
        s.handle_line("position startpos moves e2e4 e7e5");
        assert!(s.search.pos.nnue().unwrap().lazy());
        s.handle_line("setoption name NNUELazy value false");
        assert!(!s.search.nnue_lazy());
        assert!(!s.search.pos.nnue().unwrap().lazy());
        assert_eq!(
            s.search.pos.nnue_eval().unwrap(),
            net.evaluate_board(s.search.pos.board())
        );
    }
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
        // A refused position prints nothing (user decision, 2026-12-17), and
        // the next `go` reports it instead of searching another position.
        let no_position = vec![
            "info string No valid position: the last position command was refused",
            "bestmove 0000",
        ];
        for refused in [
            "position foo",
            "position startpos moves e2e5",
            "position startpos moves e2e4 e7e5 e1e3",
            // An unreachable FEN that released JS accepts is refused here.
            "position fen 4B3/1P5P/8/PBQ5/K6P/P3k3/P2P1P2/8 b - - 0 1",
        ] {
            run(&mut s, "position startpos");
            assert!(run(&mut s, refused).is_empty(), "{refused}");
            assert_eq!(run(&mut s, "go depth 1"), no_position, "{refused}");
            assert_eq!(run(&mut s, "go depth 1"), no_position, "{refused}");
        }
        run(&mut s, "position startpos");
        assert_ne!(run(&mut s, "go depth 1").last().unwrap(), "bestmove 0000");
        run(&mut s, "position foo");
        run(&mut s, "ucinewgame");
        assert_ne!(run(&mut s, "go depth 1").last().unwrap(), "bestmove 0000");
        // Kings on touching squares pass cozy-chess but would let the side to
        // move capture a king; refuse them instead of crashing in eval.
        assert!(run(&mut s, "position fen 8/8/8/8/8/8/4k3/4K3 w - - 0 1").is_empty());
        assert_eq!(run(&mut s, "go depth 1"), no_position);
        assert_eq!(run(&mut s, "isready"), vec!["readyok"]);
        run(&mut s, "position fen 8/8/8/8/8/4k3/8/4K3 w - - 0 1");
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
        run(&mut s, "setoption name OpeningVariety value false");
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

    #[test]
    fn opening_book_reports_without_search_or_position_mutation() {
        let mut s = UciSession::new(1);
        run(
            &mut s,
            "setoption name OpeningWeights value start: d4 1; d4: Nf6 1",
        );
        run(&mut s, "position startpos");
        run(&mut s, "setoption name Telemetry value true");
        let hash = s.pos().hash();
        assert_eq!(run(&mut s,"go movetime 100"),vec![
            "info string OpeningVariety move (no search)",
            "info depth 1 score cp 0 nodes 1 pv d2d4",
            "info string time mode depth alloc - soft - elapsed - depth 1 aborted none stop depth gate off deferred 0 fullmove - boost 0",
            "bestmove d2d4",
        ]);
        assert_eq!(s.pos().hash(), hash);
        assert_eq!(s.search.stats.nodes, 0);
        run(&mut s, "position startpos moves d2d4");
        assert_eq!(
            run(&mut s, "go wtime abc btime 100").last().unwrap(),
            "bestmove g8f6"
        );
        run(&mut s, "ucinewgame");
        assert!(s.opening.line.is_none());
        assert!(s.opening.enabled);
    }
    #[test]
    fn opening_depth_search_remains_identical_to_off() {
        let mut on = UciSession::new(1);
        let mut off = UciSession::new(1);
        run(&mut off, "setoption name OpeningVariety value false");
        for position in [
            "position startpos",
            "position startpos moves e2e4",
            "position startpos moves e2e4 c7c6 d2d4",
        ] {
            run(&mut on, position);
            run(&mut off, position);
            assert_eq!(run(&mut on, "go depth 2"), run(&mut off, "go depth 2"));
        }
        run(&mut on, "setoption name OpeningVariety value maybe");
        assert!(on.opening.enabled);
        run(&mut on, "setoption name OpeningCaroD5 value FALSE");
        run(&mut on, "setoption name OpeningCaroD5 value 1");
        assert!(!on.opening.caro_d5);
    }

    #[test]
    fn js_rounding_helpers() {
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
        assert_eq!(js_round(0.499_999_999_999_999_94), 0.0);
        assert_eq!(telemetry_ms(Some(-0.4)), "0");
        assert_eq!(telemetry_ms(None), "-");
        // toFixed(2) first: 2.495 is stored just above 2.495, so "2.50"
        // and then 3, where a plain round gives 2; 1.005 is stored below.
        assert_eq!(js_round_fixed2(2.495), 3.0);
        assert_eq!(js_round_fixed2(1.005), 1.0);
        assert_eq!(js_round_fixed2(2.4951), 3.0);
        assert_eq!(js_round_fixed2(0.125), 0.0);
        assert_eq!(js_round_fixed2(99.995), 100.0);
    }

    /// Released `formatTimingTelemetry` lines, on the virtual clock the
    /// released fallback fixtures used (rows 1 and 2 of that pack).
    #[test]
    fn telemetry_matches_released_virtual_clock_rows() {
        for (k, base, info, time, best) in [
            (
                1000.0,
                1e7,
                "info depth 1 score cp 62 nodes 20 pv e2e4",
                "info string time mode clock alloc 166 soft 89 elapsed 20000 depth 1 aborted none stop soft gate off deferred 0 fullmove 1 boost 0 gatemin 30000",
                "bestmove e2e4",
            ),
            (
                0.0805,
                2e7,
                "info depth 3 score cp 63 nodes 2048 pv d2d4 d7d5 g1f3 g8f6",
                "info string time mode clock alloc 166 soft 89 elapsed 165 depth 3 aborted 4 stop hard gate off deferred 0 fullmove 1 boost 0 gatemin 30000",
                "bestmove d2d4",
            ),
        ] {
            let mut s = UciSession::new(32);
            // The released rows: clock-lead off (it is on by default now).
            for line in ["uci", "setoption name OpeningVariety value false", "setoption name ClockLeadExtension value false", "setoption name Telemetry value TRUE", "ucinewgame", "position startpos"] {
                run(&mut s, line);
            }
            s.virtual_clock = Some(VirtualClock {
                base_ms: base,
                ms_per_node: k,
            });
            assert_eq!(
                run(&mut s, "go wtime 10100 btime 10100 winc 100 binc 100"),
                vec![info, time, best]
            );
        }
    }

    #[test]
    fn telemetry_modes_without_a_budget() {
        let mut s = UciSession::new(1);
        run(&mut s, "setoption name OpeningVariety value false");
        // The released telemetry rows: clock-lead off (it is on by default now).
        run(&mut s, "setoption name ClockLeadExtension value false");
        let uci = run(&mut s, "uci");
        let at = |name: &str| {
            uci.iter()
                .position(|l| l.starts_with(&format!("option name {name} ")))
        };
        assert!(at("Clear Hash") < at("Telemetry") && at("Telemetry") < at("MiddlegameBoost"));
        run(&mut s, "position startpos");
        assert_eq!(run(&mut s, "go depth 1").len(), 2);
        run(&mut s, "setoption name Telemetry value true");
        s.virtual_clock = Some(VirtualClock {
            base_ms: 0.0,
            ms_per_node: 0.125,
        });
        // Depth mode: no timing record, elapsed from the search's own clock.
        let out = run(&mut s, "go depth 1");
        assert_eq!(
            out[1],
            "info string time mode depth alloc - soft - elapsed 3 depth 1 aborted none stop depth gate off deferred 0 fullmove - boost 0"
        );
        // Movetime: alloc is the movetime; the search runs to its deadline.
        let out = run(&mut s, "go movetime 500");
        assert!(
            out[1].starts_with("info string time mode movetime alloc 500 soft - elapsed ")
                && out[1].contains(" stop hard gate off deferred 0 fullmove - boost 0"),
            "{out:?}"
        );
        // One legal move: a depth-1 clock search with a fixed stop label.
        run(&mut s, "position fen 7k/8/8/8/8/8/6q1/K7 w - - 0 1");
        let out = run(&mut s, "go wtime 5000 btime 5000");
        assert!(
            out[1].starts_with("info string time mode clock alloc - soft - elapsed ")
                && out[1].ends_with(
                    " depth 1 aborted none stop single-move gate off deferred 0 fullmove - boost 0"
                ),
            "{out:?}"
        );
        // No legal moves: nothing was timed and nothing searched.
        run(&mut s, "position fen 7k/5Q2/6K1/8/8/8/8/8 b - - 0 1");
        assert_eq!(
            run(&mut s, "go wtime 5000 btime 5000"),
            vec![
                "info depth 0 score cp 0 nodes 0",
                "info string time mode depth alloc - soft - elapsed - depth 0 aborted none stop depth gate off deferred 0 fullmove - boost 0",
                "bestmove 0000"
            ]
        );
    }
}

#[cfg(test)]
mod time_manager_v2_tests {
    use super::*;

    #[test]
    fn option_is_default_off_validated_and_persistent() {
        let mut session = UciSession::new(1);
        let options = session.handle_line("uci");
        assert_eq!(
            options[options.len() - 2],
            "option name TimeManagerV2 type check default false"
        );
        assert!(!session.settings().time_manager_v2);
        assert!(session
            .handle_line("setoption name TimeManagerV2 value TRUE")
            .is_empty());
        assert!(session.settings().time_manager_v2);
        assert_eq!(
            session.handle_line("setoption name TimeManagerV2 value yes"),
            vec!["info string TimeManagerV2 rejected: yes"]
        );
        assert!(session.settings().time_manager_v2);
        session.handle_line("ucinewgame");
        session.handle_line("position startpos");
        assert!(session.settings().time_manager_v2);
        session.handle_line("setoption name TimeManagerV2 value false");
        assert!(!session.settings().time_manager_v2);
    }

    #[test]
    fn fixed_limits_and_explicit_off_keep_the_existing_responses() {
        for command in ["go depth 5", "go movetime 100"] {
            let mut answers = Vec::new();
            for enabled in ["false", "true"] {
                let mut session = UciSession::new(1);
                session.virtual_clock = Some(VirtualClock {
                    base_ms: 1_000_000.0,
                    ms_per_node: 0.125,
                });
                session.handle_line("setoption name OpeningVariety value false");
                session.handle_line(&format!("setoption name TimeManagerV2 value {enabled}"));
                session.handle_line("position startpos");
                answers.push(session.handle_line(command));
            }
            assert_eq!(answers[0], answers[1], "{command}");
        }
    }
}

#[cfg(test)]
mod printed_line_tests {
    use super::*;

    /// Lichess pack game 524: the line read back from the table used to run
    /// one move past a threefold repetition with the game's earlier moves.
    const GAME_524: &str = "c2c4 e7e5 b1c3 d7d6 g1f3 f7f5 d2d4 e5e4 c1g5 g8f6 f3d2 f8e7 e2e3 e8g8 f1e2 c7c6 e1g1 c6c5 d4c5 d6c5 d2b3 b7b6 g5f4 b8c6 c3d5 c8b7 d5e7 c6e7 d1d6 d8d6 f4d6 f8e8 a2a4 a7a5 d6c7 f6d7 f1d1 b7c6 g2g4 h7h6 h2h3 a8a7 c7d6 f5g4 h3g4 d7f6 d6f4 a7d7 g4g5 d7d1 e2d1 h6g5 f4c7 e7c8 d1e2 e8e7 c7g3 e7d7 g3e5 c8d6 a1a3 g8f7 a3a1 d7d8 e5g3 f7e6 g1g2 e6d7 g3e5 d7c8 g2h2 d6f5 e5c3 g5g4 c3e5 d8e8 e5f4 e8h8 h2g1 f5h4 f4d6 h4f3 g1g2 f6d7 d6f4 d7e5 f4e5 f3e5 g2g3 h8f8 a1d1 c8b7 d1a1 b7c7 b3d2 e5f3 d2b1 f8d8 g3g4 f3g1 b1c3 g1e2 c3e2 d8d2 e2f4 d2f2 g4f5 f2b2 a1g1 c6a4 g1g7 c7d6 g7g6 d6d7 g6g7 d7e8 f5e4 b2b4 f4d5 b4c4 e4e5 b6b5 d5c7 e8d8 e5d6 d8c8 c7a6 c4c2 a6c5 c2d2 d6c6 c8d8 c6b6 d2e2 e3e4 a4c2 b6a5 c2e4 a5b5 e2g2 g7a7 e4f5 a7f7 f5g6 f7d7 d8c8 d7a7 c8b8 a7e7 g2b2 b5c4 b8c8 c4d4 b2d2 d4c4 c8d8 e7g7 g6f5 c4c3 d2d5 c3c4 d5d2 c4c3 d2c2 c3d4 d8e8 c5e4 f5e4 d4e4 c2e2 e4d5 e8f8 g7b7 f8e8 b7c7 e2d2 d5e6 e8d8 c7g7 d2e2 e6d6 e2d2 d6e6 d2e2 e6d6 e2d2 d6c6 d8e8 g7b7 e8d8 b7g7 d2c2 c6d5 c2d2 d5e5 d2d7 g7g4 d8c7 g4g2 d7d1 e5e6 d1a1 g2c2 c7d8 c2b2 d8c7 b2c2 c7b6 e6d5 a1d1 d5e5 b6b5 e5e6 b5b4 e6e5 d1d7 e5e4 b4b3 c2c8 d7e7 e4d4 e7d7 d4e3 d7e7 e3d4 e7d7";

    #[test]
    fn printed_line_stops_where_the_game_would_end() {
        let mut session = UciSession::new(1);
        session.handle_line("setoption name OpeningVariety value false");
        session.handle_line("setoption name Hash value 16");
        session.handle_line("ucinewgame");
        session.handle_line(&format!("position startpos moves {GAME_524}"));
        let lines = session.handle_line("go depth 12");
        let mut checked = 0;
        for line in lines.iter().filter(|l| l.starts_with("info depth")) {
            let Some((_, pv)) = line.split_once(" pv ") else {
                continue;
            };
            let mut pos = Pos::startpos();
            for mv in GAME_524.split_whitespace() {
                pos.apply_uci(mv).expect("game move");
            }
            let moves: Vec<&str> = pv.split_whitespace().collect();
            for (i, mv) in moves.iter().enumerate() {
                assert!(!pos.is_rule_draw(), "{line}: move {i} after the game ended");
                pos.apply_uci(mv).expect("legal pv move");
            }
            checked += 1;
        }
        assert!(checked > 0);
    }
}

#[cfg(all(test, feature = "coach3-king-safety"))]
mod king_safety_option_tests {
    use super::*;

    fn search_lines(setting: Option<&str>, net: Option<&[u8]>) -> Vec<String> {
        let mut session = UciSession::new(1);
        session.handle_line("setoption name OpeningVariety value false");
        if let Some(value) = setting {
            session.handle_line(&format!("setoption name KingSafety value {value}"));
        }
        #[cfg(feature = "coach4-nnue")]
        if let Some(bytes) = net {
            let net = crate::nnue::Network::from_bytes(bytes, "test").unwrap();
            session.search.set_network(Some(std::sync::Arc::new(net)));
        }
        #[cfg(not(feature = "coach4-nnue"))]
        assert!(net.is_none());
        // A middlegame where king danger matters: open lines at the castled king.
        session.handle_line(&format!("position fen {DANGER_FEN}"));
        session.handle_line("go depth 7")
    }

    #[test]
    fn option_is_offered_default_on_validated_and_kept_across_positions() {
        let mut session = UciSession::new(1);
        let options = session.handle_line("uci");
        assert!(options
            .iter()
            .any(|line| line == "option name KingSafety type check default true"));
        // The test that pins TimeManagerV2 to the line before uciok still holds.
        assert_eq!(
            options[options.len() - 2],
            "option name TimeManagerV2 type check default false"
        );
        assert!(session.search.king_safety());
        assert!(session
            .handle_line("setoption name KingSafety value FALSE")
            .is_empty());
        assert!(!session.search.king_safety());
        assert_eq!(
            session.handle_line("setoption name KingSafety value maybe"),
            vec!["info string KingSafety rejected: maybe"]
        );
        assert!(!session.search.king_safety());
        session.handle_line("ucinewgame");
        session.handle_line("position startpos moves e2e4");
        assert!(!session.search.king_safety());
        session.handle_line("setoption name Clear Hash");
        assert!(!session.search.king_safety());
        session.handle_line("setoption name KingSafety value true");
        assert!(session.search.king_safety());
    }

    #[test]
    fn explicit_on_matches_the_default_search() {
        assert_eq!(search_lines(None, None), search_lines(Some("true"), None));
    }

    #[test]
    fn off_changes_the_hand_written_search() {
        // Sanity check that the option reaches the evaluation at all.
        assert_ne!(
            search_lines(Some("true"), None),
            search_lines(Some("false"), None)
        );
    }

    #[cfg(feature = "coach4-nnue")]
    #[test]
    fn a_loaded_net_ignores_king_safety() {
        for seed in [11, 12] {
            let bytes = crate::nnue::tests::random_net_bytes(64, seed);
            let on = search_lines(Some("true"), Some(&bytes));
            let off = search_lines(Some("false"), Some(&bytes));
            assert_eq!(on, off, "net seed {seed}");
            // And the net really is in use: its search differs from the
            // hand-written one.
            assert_ne!(on, search_lines(Some("true"), None), "net seed {seed}");
        }
    }

    const DANGER_FEN: &str = "r1bq1rk1/pp3ppp/2n1pn2/3p4/2PP4/2NB1N2/PP3PPP/R2QK2R w KQ - 0 9";

    #[test]
    fn toggling_between_searches_leaves_nothing_stale() {
        // Search once with king safety on, switch it off, search again
        // without a new position: the same as a fresh session that had it off.
        let mut toggled = UciSession::new(1);
        toggled.handle_line("setoption name OpeningVariety value false");
        toggled.handle_line(&format!("position fen {DANGER_FEN}"));
        toggled.handle_line("go depth 6");
        toggled.handle_line("setoption name KingSafety value false");
        let after = toggled.handle_line("go depth 6");
        let mut fresh = UciSession::new(1);
        fresh.handle_line("setoption name OpeningVariety value false");
        fresh.handle_line("setoption name KingSafety value false");
        fresh.handle_line(&format!("position fen {DANGER_FEN}"));
        assert_eq!(after, fresh.handle_line("go depth 6"));
    }

    #[cfg(feature = "coach4-nnue")]
    #[test]
    fn eval_shows_the_king_safety_term() {
        // Knight, queen and rook at White's king (king_safety.rs's own example).
        let fen = "6k1/5ppp/8/8/6nq/7r/5PP1/6K1 w - - 0 1";
        let mut session = UciSession::new(1);
        session.handle_line("setoption name EvalFile value none");
        session.handle_line(&format!("position fen {fen}"));
        let board: cozy_chess::Board = fen.parse().unwrap();
        let plain = crate::coach2_eval::evaluate(&board).total;
        let danger = crate::coach2_search::king_safety::white_relative(&board);
        assert_ne!(danger, 0, "the test position should have king danger");
        let on = session.handle_line("eval");
        assert!(
            on[0].contains(&format!("classical {} ", plain + danger)),
            "{on:?}"
        );
        session.handle_line("setoption name KingSafety value false");
        let off = session.handle_line("eval");
        assert!(off[0].contains(&format!("classical {plain} ")), "{off:?}");
    }

    #[cfg(feature = "coach4-nnue")]
    #[test]
    fn switching_eval_file_between_searches_leaves_nothing_stale() {
        let bytes = crate::nnue::tests::random_net_bytes(64, 21);
        let path = std::env::temp_dir().join(format!("coach4-ks-test-{}.bin", std::process::id()));
        std::fs::write(&path, &bytes).unwrap();
        let load = format!("setoption name EvalFile value {}", path.display());
        let fresh = |net: bool| {
            let mut s = UciSession::new(1);
            s.handle_line("setoption name OpeningVariety value false");
            if net {
                s.handle_line(&load);
            }
            s.handle_line(&format!("position fen {DANGER_FEN}"));
            s.handle_line("go depth 6")
        };
        // Net to hand-written.
        let mut s = UciSession::new(1);
        s.handle_line("setoption name OpeningVariety value false");
        s.handle_line(&load);
        s.handle_line(&format!("position fen {DANGER_FEN}"));
        s.handle_line("go depth 6");
        s.handle_line("setoption name EvalFile value none");
        assert_eq!(s.handle_line("go depth 6"), fresh(false));
        // Hand-written to net.
        let loaded = s.handle_line(&load);
        assert!(loaded[0].contains("loaded"), "{loaded:?}");
        assert_eq!(s.handle_line("go depth 6"), fresh(true));
        std::fs::remove_file(&path).ok();
    }

    #[cfg(feature = "coach4-nnue")]
    #[test]
    fn king_safety_survives_eval_file_changes() {
        let mut session = UciSession::new(1);
        session.handle_line("setoption name KingSafety value false");
        session.handle_line("setoption name EvalFile value none");
        assert!(!session.search.king_safety());
        session.handle_line("setoption name KingSafety value true");
        session.handle_line("setoption name EvalFile value none");
        assert!(session.search.king_safety());
    }
}

#[cfg(test)]
mod clock_lead_option_tests {
    use super::*;
    #[test]
    fn strict_default_on_option_and_fixed_depth_parity() {
        let mut a = UciSession::new(16);
        let mut b = UciSession::new(16);
        assert!(a.clock_lead_extension);
        assert!(a
            .handle_line("uci")
            .iter()
            .any(|s| s == "option name ClockLeadExtension type check default true"));
        assert_eq!(
            a.handle_line("setoption name ClockLeadExtension value yes"),
            ["info string ClockLeadExtension rejected: yes"]
        );
        a.handle_line("setoption name ClockLeadExtension value FALSE");
        assert!(!a.clock_lead_extension);
        assert!(b.clock_lead_extension);
        for s in [&mut a, &mut b] {
            s.handle_line("setoption name OpeningVariety value false");
            s.handle_line("position startpos");
        }
        assert_eq!(a.handle_line("go depth 4"), b.handle_line("go depth 4"));
    }

    /// Move 23, white to move (44 plies from the start).
    const LATE: &str = "position startpos moves e2e3 d7d6 d1e2 c7c6 f2f3 d8b6 f3f4 c8h3 d2d3 g8f6 g2h3 e8d8 b1a3 b6e3 h3h4 e3d3 e1f2 d8e8 f2e1 c6c5 e2f2 f6d7 f2c5 e8d8 g1h3 f7f5 b2b4 d6d5 f1d3 b8a6 d3b5 a6b4 c5b4 g7g5 b5d7 h7h6 b4c4 d8d7 h4g5 d5c4 e1e2 h6g5 h1d1 d7e8";

    fn timed(on: bool, net: Option<&str>, position: &str, go: &str) -> (Vec<String>, u32) {
        let mut s = UciSession::new(16);
        s.handle_line("setoption name OpeningVariety value false");
        s.handle_line("setoption name Telemetry value true");
        if let Some(path) = net {
            s.handle_line(&format!("setoption name EvalFile value {path}"));
        }
        s.handle_line(&format!("setoption name ClockLeadExtension value {on}"));
        s.handle_line(position);
        s.virtual_clock = Some(VirtualClock {
            base_ms: 0.0,
            ms_per_node: 0.1,
        });
        let out = s
            .handle_line(go)
            .into_iter()
            .filter(|l| !l.starts_with("info string clocklead"))
            .collect();
        (out, s.search.clock_lead_extensions)
    }

    fn not_eligible_cases() -> Vec<(&'static str, &'static str)> {
        vec![
            // Level clocks, behind on the clock, and ahead before move 13.
            (LATE, "go wtime 20000 btime 20000 winc 300 binc 300"),
            (LATE, "go wtime 20000 btime 30000 winc 300 binc 300"),
            (
                "position startpos moves e2e4 e7e5 g1f3 b8c6",
                "go wtime 30000 btime 20000 winc 300 binc 300",
            ),
            // Ahead by less than 20% of our clock, and under 5 s left.
            (LATE, "go wtime 30000 btime 24001 winc 300 binc 300"),
            (LATE, "go wtime 4999 btime 1000 winc 300 binc 300"),
            // Not a clock search.
            (LATE, "go movetime 500"),
            (LATE, "go depth 5"),
        ]
    }

    #[test]
    fn on_changes_nothing_outside_the_gate() {
        for (position, go) in not_eligible_cases() {
            let (off, _) = timed(false, None, position, go);
            let (on, extensions) = timed(true, None, position, go);
            assert_eq!(off, on, "{go}");
            assert_eq!(extensions, 0, "{go}");
        }
    }

    #[cfg(feature = "coach4-nnue")]
    #[test]
    fn on_changes_nothing_outside_the_gate_with_a_net() {
        let dir = std::env::temp_dir().join(format!("coach4-clock-lead-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("net.bin");
        std::fs::write(&path, crate::nnue::tests::random_net_bytes(256, 21)).unwrap();
        let net = path.to_str().unwrap();
        for (position, go) in not_eligible_cases() {
            let (off, _) = timed(false, Some(net), position, go);
            let (on, extensions) = timed(true, Some(net), position, go);
            assert_eq!(off, on, "{go}");
            assert_eq!(extensions, 0, "{go}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn on_ahead_late_keeps_a_legal_move_and_the_same_allocation() {
        let go = "go wtime 30000 btime 20000 winc 300 binc 300";
        let (off, _) = timed(false, None, LATE, go);
        let (on, _) = timed(true, None, LATE, go);
        let best = on.last().unwrap();
        assert!(
            best.starts_with("bestmove ") && best != "bestmove 0000",
            "{on:?}"
        );
        // The time line's allocation is the same; only the soft stop moves.
        let alloc = |lines: &[String]| {
            let line = lines
                .iter()
                .find(|l| l.starts_with("info string time "))
                .unwrap()
                .clone();
            line.split_whitespace()
                .skip_while(|w| *w != "alloc")
                .nth(1)
                .unwrap()
                .to_string()
        };
        assert_eq!(alloc(&off), alloc(&on));
    }
}
