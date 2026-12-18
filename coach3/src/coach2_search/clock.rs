//! Released Coach2 clock policy (js/uci/uciengine.js at efc9907).
//!
//! Pure port of `go` time management: phase and moves-to-go estimate,
//! complexity multiplier with opening throttle and late-opening reinvestment,
//! low-clock reserve, `allocateMoveTime`, soft iteration fraction, the
//! scaled plateau gate and the single-move / mate-in-one depth-1 shortcut.
//! Arithmetic follows the JavaScript order of operations on `f64` so every
//! budget is bit-identical. Opening variety (random book moves) is not part
//! of this port.
use super::pos::Pos;
use super::search::{Options, PlateauGate};
use cozy_chess::Piece;

pub const MOVE_OVERHEAD_DEFAULT_MS: f64 = 50.0;
pub const MOVE_OVERHEAD_MIN_MS: f64 = 0.0;
pub const MOVE_OVERHEAD_MAX_MS: f64 = 1000.0;
const MAX_MOVES_TO_GO: f64 = 100.0;
pub const STARTING_MATERIAL_TOTAL: f64 = 7840.0;
const MIN_MOVES_TO_GO_FLOOR: f64 = 24.0;
const OPENING_FULLMOVE_FLOOR: f64 = 10.0;
const COMPLEXITY_MAX_MULTIPLIER: f64 = 1.6;

const OPENING_THROTTLE_STRONG_FULLMOVE: f64 = 6.0;
const OPENING_THROTTLE_LIGHT_FULLMOVE: f64 = 8.0;
const OPENING_THROTTLE_STRONG_FACTOR: f64 = 0.30;
const OPENING_THROTTLE_LIGHT_FACTOR: f64 = 0.55;
const OPENING_THROTTLE_LOW_LEGAL_MOVE_COUNT: f64 = 8.0;
const OPENING_THROTTLE_CAPTURE_COUNT: f64 = 5.0;

const LATE_TACTICAL_FULLMOVE_MIN: f64 = 9.0;
const LATE_TACTICAL_FULLMOVE_MAX: f64 = 28.0;
const LATE_TACTICAL_LEGAL_MOVE_COUNT: f64 = 20.0;
const LATE_TACTICAL_SIGNAL_BONUS: f64 = 0.05;
const LATE_TACTICAL_CORE_FULLMOVE_MIN: f64 = 10.0;
const LATE_TACTICAL_CORE_FULLMOVE_MAX: f64 = 28.0;
const LATE_TACTICAL_CORE_BASE_BONUS: f64 = 0.15;
const LATE_TACTICAL_HIGH_LEGAL_MOVE_COUNT: f64 = 25.0;
const LATE_TACTICAL_HIGH_MOBILITY_BONUS: f64 = 0.10;

const LOW_CLOCK_RESERVE_TIER1_MS: f64 = 5000.0;
const LOW_CLOCK_RESERVE_TIER1_FRACTION: f64 = 0.20;
const LOW_CLOCK_RESERVE_TIER2_MS: f64 = 15000.0;
const LOW_CLOCK_RESERVE_TIER2_FRACTION: f64 = 0.08;

pub const UCI_SOFT_ITERATION_FRACTION: f64 = 0.55;
pub const SOFT_ITERATION_PCT_DEFAULT: i32 = 55;

const MIDDLEGAME_BOOST_FULLMOVE_MIN: f64 = 9.0;
const MIDDLEGAME_BOOST_FULLMOVE_MAX: f64 = 20.0;
const MIDDLEGAME_BOOST_MIN_CLOCK_MS: f64 = 8000.0;

pub const PLATEAU_GATE_MIN_FRACTION: f64 = 0.40;
pub const PLATEAU_GATE_SCORE_BAND_CP: i32 = 20;
pub const PLATEAU_GATE_MIN_CLOCK_MS: f64 = 90000.0;
pub const PLATEAU_GATE_SCALE_PCT_DEFAULT: f64 = 40.0;
pub const PLATEAU_GATE_FLOOR_SEC_DEFAULT: f64 = 30.0;

fn opening_material_floor() -> f64 {
    STARTING_MATERIAL_TOTAL * 0.85
}
fn middlegame_material_floor() -> f64 {
    STARTING_MATERIAL_TOTAL * 0.60
}
fn late_middlegame_material_floor() -> f64 {
    STARTING_MATERIAL_TOTAL * 0.35
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Opening,
    Middlegame,
    LateMiddlegame,
    Endgame,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Self::Opening => "opening",
            Self::Middlegame => "middlegame",
            Self::LateMiddlegame => "lateMiddlegame",
            Self::Endgame => "endgame",
        }
    }
}

pub fn game_phase(total_material: f64, full_move_number: f64) -> Phase {
    if full_move_number <= OPENING_FULLMOVE_FLOOR || total_material >= opening_material_floor() {
        Phase::Opening
    } else if total_material >= middlegame_material_floor() {
        Phase::Middlegame
    } else if total_material >= late_middlegame_material_floor() {
        Phase::LateMiddlegame
    } else {
        Phase::Endgame
    }
}

pub fn estimate_moves_to_go(total_material: f64, full_move_number: f64) -> f64 {
    let by_phase = match game_phase(total_material, full_move_number) {
        Phase::Opening => 30.0,
        Phase::Middlegame => 24.0,
        Phase::LateMiddlegame => 19.0,
        Phase::Endgame => 15.0,
    };
    MIN_MOVES_TO_GO_FLOOR.max(by_phase)
}

/// Cheap root signals the released allocator reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RootFacts {
    pub white_to_move: bool,
    pub full_move_number: f64,
    pub total_material: f64,
    pub in_check: bool,
    pub legal_move_count: f64,
    pub capture_count: f64,
}

impl RootFacts {
    /// `full_move_number` is the UCI session's tracked fullmove (see
    /// [`tracked_full_move_number`]), not the board's.
    pub fn from_pos(pos: &Pos, full_move_number: f64) -> Self {
        let moves = pos.legal_moves();
        let captures = moves.iter().filter(|m| m.is_capture()).count();
        Self {
            white_to_move: pos.white_to_move(),
            full_move_number,
            total_material: total_material(pos),
            in_check: pos.in_check(),
            legal_move_count: moves.len() as f64,
            capture_count: captures as f64,
        }
    }
}

/// Released board material bookkeeping: P100 N300 B310 R500 Q900, kings excluded.
pub fn total_material(pos: &Pos) -> f64 {
    let mut total = 0;
    for white in [true, false] {
        total += 100 * pos.count(white, Piece::Pawn)
            + 300 * pos.count(white, Piece::Knight)
            + 310 * pos.count(white, Piece::Bishop)
            + 500 * pos.count(white, Piece::Rook)
            + 900 * pos.count(white, Piece::Queen);
    }
    total as f64
}

/// UCI `position` fullmove tracking: FEN fullmove plus completed Black moves.
pub fn tracked_full_move_number(
    start_full_move: f64,
    start_white_to_move: bool,
    plies: usize,
) -> f64 {
    let black_moves = if start_white_to_move {
        plies / 2
    } else {
        plies.div_ceil(2)
    };
    start_full_move + black_moves as f64
}

fn late_opening_middlegame_bonus(facts: &RootFacts) -> f64 {
    let in_window = facts.full_move_number >= LATE_TACTICAL_FULLMOVE_MIN
        && facts.full_move_number <= LATE_TACTICAL_FULLMOVE_MAX;
    let many_pieces_remain = facts.total_material >= middlegame_material_floor();
    if !in_window || !many_pieces_remain {
        return 0.0;
    }
    let mut bonus = 0.0;
    if facts.legal_move_count >= LATE_TACTICAL_LEGAL_MOVE_COUNT {
        bonus += LATE_TACTICAL_SIGNAL_BONUS;
    }
    if facts.capture_count >= 1.0 {
        bonus += LATE_TACTICAL_SIGNAL_BONUS;
    }
    if facts.in_check {
        bonus += LATE_TACTICAL_SIGNAL_BONUS;
    }
    let in_core_window = facts.full_move_number >= LATE_TACTICAL_CORE_FULLMOVE_MIN
        && facts.full_move_number <= LATE_TACTICAL_CORE_FULLMOVE_MAX;
    if in_core_window {
        bonus += LATE_TACTICAL_CORE_BASE_BONUS;
        if facts.legal_move_count >= LATE_TACTICAL_HIGH_LEGAL_MOVE_COUNT {
            bonus += LATE_TACTICAL_HIGH_MOBILITY_BONUS;
        }
    }
    bonus
}

pub fn complexity_multiplier(facts: &RootFacts, remaining_time: f64) -> f64 {
    let mut multiplier = 1.0;
    if facts.in_check {
        multiplier += 0.15;
    }
    if facts.legal_move_count >= 35.0 {
        multiplier += 0.20;
    } else if facts.legal_move_count >= 25.0 {
        multiplier += 0.10;
    }
    if facts.capture_count >= 6.0 {
        multiplier += 0.15;
    } else if facts.capture_count >= 3.0 {
        multiplier += 0.08;
    }
    let phase = game_phase(facts.total_material, facts.full_move_number);
    if matches!(phase, Phase::Middlegame | Phase::LateMiddlegame) {
        multiplier += 0.10;
    }
    multiplier += late_opening_middlegame_bonus(facts);
    multiplier = multiplier.min(COMPLEXITY_MAX_MULTIPLIER);
    if remaining_time <= 3000.0 {
        multiplier = multiplier.min(1.05);
    } else if remaining_time <= 8000.0 {
        multiplier = multiplier.min(1.20);
    }
    let tactically_urgent = facts.in_check
        || facts.legal_move_count <= OPENING_THROTTLE_LOW_LEGAL_MOVE_COUNT
        || facts.capture_count >= OPENING_THROTTLE_CAPTURE_COUNT;
    if !tactically_urgent {
        if facts.full_move_number <= OPENING_THROTTLE_STRONG_FULLMOVE {
            multiplier *= OPENING_THROTTLE_STRONG_FACTOR;
        } else if facts.full_move_number <= OPENING_THROTTLE_LIGHT_FULLMOVE {
            multiplier *= OPENING_THROTTLE_LIGHT_FACTOR;
        }
    }
    multiplier
}

fn low_clock_reserve(remaining_time: f64) -> f64 {
    if remaining_time <= LOW_CLOCK_RESERVE_TIER1_MS {
        remaining_time * LOW_CLOCK_RESERVE_TIER1_FRACTION
    } else if remaining_time <= LOW_CLOCK_RESERVE_TIER2_MS {
        remaining_time * LOW_CLOCK_RESERVE_TIER2_FRACTION
    } else {
        0.0
    }
}

pub fn middlegame_boost_applies(
    full_move_number: f64,
    total_material: f64,
    remaining_time: f64,
) -> bool {
    (MIDDLEGAME_BOOST_FULLMOVE_MIN..=MIDDLEGAME_BOOST_FULLMOVE_MAX).contains(&full_move_number)
        && total_material >= middlegame_material_floor()
        && remaining_time > MIDDLEGAME_BOOST_MIN_CLOCK_MS
}

/// Parsed `go` clock fields after the released `parseInt(...) || 0` handling.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GoClock {
    pub wtime: f64,
    pub btime: f64,
    pub winc: f64,
    pub binc: f64,
    /// Raw `parseInt` result (`None` when absent or NaN).
    pub movestogo: Option<f64>,
}

/// `allocateMoveTime`: milliseconds for this move (may be fractional at tiny clocks).
pub fn allocate_move_time(
    facts: &RootFacts,
    clock: &GoClock,
    move_overhead_ms: f64,
    middlegame_boost_pct: f64,
) -> f64 {
    let remaining_time = if facts.white_to_move {
        clock.wtime
    } else {
        clock.btime
    };
    let increment = if facts.white_to_move {
        clock.winc
    } else {
        clock.binc
    };
    if remaining_time <= 0.0 {
        return 1.0;
    }
    let overhead = MOVE_OVERHEAD_MIN_MS.max(MOVE_OVERHEAD_MAX_MS.min(move_overhead_ms.floor()));
    let safety_buffer = if remaining_time > 1000.0 { 100.0 } else { 50.0 };
    let reserved_time = safety_buffer + overhead + low_clock_reserve(remaining_time);
    let usable_time = 1.0_f64.max(remaining_time - reserved_time);
    let moves_to_go = match clock.movestogo {
        Some(n) if n.fract() == 0.0 && n.is_finite() && n > 0.0 => MAX_MOVES_TO_GO.min(n),
        _ => estimate_moves_to_go(facts.total_material, facts.full_move_number),
    };
    let multiplier = complexity_multiplier(facts, remaining_time);
    let base = (usable_time / moves_to_go) * multiplier;
    let increment_part = increment * 0.75;
    let minimum_floor = if remaining_time <= 500.0 {
        10.0
    } else if remaining_time <= 2000.0 {
        25.0
    } else {
        50.0
    };
    let minimum_budget = usable_time.min(minimum_floor);
    let max_percentage = 0.20_f64.min(0.10 * multiplier);
    let maximum_budget = minimum_budget.max((usable_time * max_percentage).floor());
    let mut raw_budget = (base + increment_part).floor();
    if middlegame_boost_pct != 0.0
        && middlegame_boost_applies(facts.full_move_number, facts.total_material, remaining_time)
    {
        raw_budget = (raw_budget * (1.0 + middlegame_boost_pct / 100.0)).floor();
    }
    1.0_f64.max(maximum_budget.min(minimum_budget.max(raw_budget)))
}

/// Increments to keep in reserve before ClockUse spends more (15 x increment).
pub const CLOCK_USE_RESERVE_INCREMENTS: f64 = 15.0;
/// How much more ClockUse gives a move while the clock is above the reserve.
pub const CLOCK_USE_FACTOR: f64 = 1.5;
/// ClockUse never gives one move more than this share of the clock.
pub const CLOCK_USE_MAX_SHARE: f64 = 0.20;

/// `ClockUse`: in an increment game, while the clock holds more than
/// [`CLOCK_USE_RESERVE_INCREMENTS`] increments, give the move
/// [`CLOCK_USE_FACTOR`] times the released allocation, never more than
/// [`CLOCK_USE_MAX_SHARE`] of what is left after Move Overhead and the
/// released 100 ms safety buffer, and never less than the released
/// allocation. Otherwise the released allocation stands.
pub fn clock_use_allocation(
    alloc: f64,
    remaining: f64,
    increment: f64,
    move_overhead_ms: f64,
) -> f64 {
    if increment.is_nan()
        || increment <= 0.0
        || remaining <= CLOCK_USE_RESERVE_INCREMENTS * increment
    {
        return alloc;
    }
    let overhead = MOVE_OVERHEAD_MIN_MS.max(MOVE_OVERHEAD_MAX_MS.min(move_overhead_ms.floor()));
    let cap = (CLOCK_USE_MAX_SHARE * (remaining - overhead - 100.0)).floor();
    alloc.max(cap.min((alloc * CLOCK_USE_FACTOR).floor()))
}

pub fn soft_iteration_fraction(pct: i32) -> f64 {
    if pct == SOFT_ITERATION_PCT_DEFAULT {
        UCI_SOFT_ITERATION_FRACTION
    } else {
        f64::from(pct) / 100.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlateauGateMode {
    Fixed,
    Scaled,
}

pub fn plateau_gate_min_clock_ms(
    mode: PlateauGateMode,
    start_clock_ms: f64,
    scale_pct: f64,
    floor_sec: f64,
) -> f64 {
    match mode {
        PlateauGateMode::Fixed => PLATEAU_GATE_MIN_CLOCK_MS,
        PlateauGateMode::Scaled => PLATEAU_GATE_MIN_CLOCK_MS
            .min((floor_sec * 1000.0).max((scale_pct / 100.0) * start_clock_ms)),
    }
}

/// `plateauGateFor`, with the minimum stop as an offset from search start.
pub fn plateau_gate_offset(
    remaining_time: f64,
    increment: f64,
    budget_ms: f64,
    enabled: bool,
    no_increment: bool,
    min_clock_ms: f64,
) -> Option<f64> {
    if !enabled || remaining_time < min_clock_ms {
        return None;
    }
    // `!(increment > 0) && !noIncrement`
    if (increment.is_nan() || increment <= 0.0) && !no_increment {
        return None;
    }
    let inc = if increment > 0.0 { increment } else { 0.0 };
    Some(inc.max(PLATEAU_GATE_MIN_FRACTION * budget_ms))
}

/// Released UCI defaults for the clock policy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClockSettings {
    pub move_overhead_ms: f64,
    pub soft_iteration_pct: i32,
    pub middlegame_boost_pct: f64,
    pub plateau_gate: bool,
    pub plateau_gate_no_increment: bool,
    pub plateau_gate_mode: PlateauGateMode,
    pub plateau_gate_scale_pct: f64,
    pub plateau_gate_floor_sec: f64,
    pub mate_stop: bool,
    pub time_manager_v2: bool,
    /// `ClockUse` (feature `coach3-clock-use`): spend more of a healthy clock.
    pub clock_use: bool,
}

impl Default for ClockSettings {
    fn default() -> Self {
        Self {
            move_overhead_ms: MOVE_OVERHEAD_DEFAULT_MS,
            soft_iteration_pct: SOFT_ITERATION_PCT_DEFAULT,
            middlegame_boost_pct: 0.0,
            plateau_gate: true,
            plateau_gate_no_increment: false,
            plateau_gate_mode: PlateauGateMode::Scaled,
            plateau_gate_scale_pct: PLATEAU_GATE_SCALE_PCT_DEFAULT,
            plateau_gate_floor_sec: PLATEAU_GATE_FLOOR_SEC_DEFAULT,
            mate_stop: true,
            time_manager_v2: false,
            clock_use: false,
        }
    }
}

/// What a released `go` would run, with times relative to search start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GoPlan {
    /// No legal moves: no search.
    NoLegalMoves,
    /// `go depth N`.
    Depth(i32),
    /// Clock mode with one legal move or a mate in one: depth-1 search.
    DepthOne { mate_in_one: bool },
    /// Clock mode budget.
    Clock {
        alloc: f64,
        hard_ms: f64,
        soft_ms: f64,
        gate_min_clock_ms: f64,
        gate_min_stop_ms: Option<f64>,
        /// Telemetry `boost`: the MiddlegameBoost percentage when it applies
        /// to this move, else 0.
        boost_pct: f64,
    },
    /// `go movetime X`.
    Movetime { alloc: f64, hard_ms: f64 },
    /// `go infinite`, `nodes`, `mate`, `searchmoves`, `ponder` or no limit.
    Unsupported,
}

impl GoPlan {
    /// Search depth and options with deadlines anchored at `start_ms`
    /// (a [`super::search::now_ms`] reading).
    pub fn search(&self, start_ms: f64, settings: &ClockSettings) -> Option<(i32, Options)> {
        match *self {
            Self::NoLegalMoves | Self::Unsupported => None,
            Self::Depth(depth) => Some((depth, Options::default())),
            Self::DepthOne { .. } => Some((1, Options::default())),
            Self::Clock {
                hard_ms,
                soft_ms,
                gate_min_stop_ms,
                ..
            } => Some((
                64,
                Options {
                    deadline_ms: Some(start_ms + hard_ms),
                    soft_deadline_ms: Some(start_ms + soft_ms),
                    mate_stop: settings.mate_stop,
                    time_manager_v2: settings.time_manager_v2,
                    root_plateau_early_stop: true,
                    plateau_gate: gate_min_stop_ms.map(|offset| PlateauGate {
                        score_band_cp: Some(PLATEAU_GATE_SCORE_BAND_CP),
                        min_stop_ms: Some(start_ms + offset),
                    }),
                },
            )),
            Self::Movetime { hard_ms, .. } => Some((
                64,
                Options {
                    deadline_ms: Some(start_ms + hard_ms),
                    ..Options::default()
                },
            )),
        }
    }
}

/// JavaScript `parseInt(text, 10)`; `None` stands for NaN.
pub fn js_parse_int(text: &str) -> Option<f64> {
    let trimmed = text.trim_start();
    let (negative, rest) = match trimmed.as_bytes().first() {
        Some(b'-') => (true, &trimmed[1..]),
        Some(b'+') => (false, &trimmed[1..]),
        _ => (false, trimmed),
    };
    let digits: &str = &rest[..rest.bytes().take_while(u8::is_ascii_digit).count()];
    if digits.is_empty() {
        return None;
    }
    let value: f64 = digits.parse().ok()?;
    Some(if negative { -value } else { value })
}

fn or_zero(value: Option<f64>) -> f64 {
    match value {
        Some(v) if v != 0.0 => v,
        _ => 0.0,
    }
}

/// One UCI session's clock state (`gameStartClockMs` survives until `ucinewgame`).
#[derive(Clone, Debug, Default)]
pub struct ClockSession {
    pub settings: ClockSettings,
    pub game_start_clock_ms: f64,
}

impl ClockSession {
    pub fn new(settings: ClockSettings) -> Self {
        Self {
            settings,
            game_start_clock_ms: 0.0,
        }
    }

    pub fn new_game(&mut self) {
        self.game_start_clock_ms = 0.0;
    }

    /// Port of the time-management part of `handleGo` (tokens include `go`).
    pub fn plan(&mut self, pos: &Pos, full_move_number: f64, tokens: &[&str]) -> GoPlan {
        if tokens.contains(&"infinite") {
            return GoPlan::Unsupported;
        }
        if ["nodes", "mate", "searchmoves", "ponder"]
            .iter()
            .any(|t| tokens.contains(t))
        {
            return GoPlan::Unsupported;
        }
        let index = |name: &str| tokens.iter().position(|t| *t == name);
        let value_after = |name: &str| {
            index(name)
                .filter(|&i| i + 1 < tokens.len())
                .map(|i| tokens[i + 1])
        };
        let has_depth = value_after("depth").is_some();
        let has_clock = value_after("wtime").is_some() && value_after("btime").is_some();
        let has_movetime = value_after("movetime").is_some();
        if !(has_depth || has_clock || has_movetime) {
            return GoPlan::Unsupported;
        }
        let moves = pos.legal_moves();
        if moves.is_empty() {
            return GoPlan::NoLegalMoves;
        }
        if has_depth {
            let depth = or_zero(value_after("depth").and_then(js_parse_int));
            let depth = if depth == 0.0 { 1.0 } else { depth };
            return GoPlan::Depth(depth.max(1.0).min(f64::from(i32::MAX)) as i32);
        }
        if has_clock {
            let mate_in_one =
                moves.len() > 1 && self.settings.mate_stop && has_mate_in_one(pos, &moves);
            if moves.len() == 1 || mate_in_one {
                return GoPlan::DepthOne { mate_in_one };
            }
            let field = |name: &str| or_zero(value_after(name).and_then(js_parse_int));
            let clock = GoClock {
                wtime: field("wtime"),
                btime: field("btime"),
                winc: field("winc"),
                binc: field("binc"),
                movestogo: value_after("movestogo").and_then(js_parse_int),
            };
            let facts = RootFacts::from_pos(pos, full_move_number);
            let alloc = allocate_move_time(
                &facts,
                &clock,
                self.settings.move_overhead_ms,
                self.settings.middlegame_boost_pct,
            );
            let alloc = if self.settings.clock_use && clock.movestogo.is_none() {
                let (own, own_inc) = if facts.white_to_move {
                    (clock.wtime, clock.winc)
                } else {
                    (clock.btime, clock.binc)
                };
                clock_use_allocation(alloc, own, own_inc, self.settings.move_overhead_ms)
            } else {
                alloc
            };
            let budget = 0.0_f64.max(alloc - 5.0);
            let soft = budget * soft_iteration_fraction(self.settings.soft_iteration_pct);
            let (own, own_inc) = if facts.white_to_move {
                (clock.wtime, clock.winc)
            } else {
                (clock.btime, clock.binc)
            };
            self.game_start_clock_ms = self.game_start_clock_ms.max(own);
            let gate_min_clock_ms = plateau_gate_min_clock_ms(
                self.settings.plateau_gate_mode,
                self.game_start_clock_ms,
                self.settings.plateau_gate_scale_pct,
                self.settings.plateau_gate_floor_sec,
            );
            let gate_min_stop_ms = plateau_gate_offset(
                own,
                own_inc,
                budget,
                self.settings.plateau_gate,
                self.settings.plateau_gate_no_increment,
                gate_min_clock_ms,
            );
            let boost_pct = if self.settings.middlegame_boost_pct != 0.0
                && middlegame_boost_applies(full_move_number, facts.total_material, own)
            {
                self.settings.middlegame_boost_pct
            } else {
                0.0
            };
            return GoPlan::Clock {
                alloc,
                hard_ms: budget,
                soft_ms: soft,
                gate_min_clock_ms,
                gate_min_stop_ms,
                boost_pct,
            };
        }
        let movetime = or_zero(value_after("movetime").and_then(js_parse_int));
        let movetime = if movetime == 0.0 { 1.0 } else { movetime }.max(1.0);
        GoPlan::Movetime {
            alloc: movetime,
            hard_ms: 0.0_f64.max(movetime - self.settings.move_overhead_ms - 5.0),
        }
    }
}

fn has_mate_in_one(pos: &Pos, moves: &[super::JsMove]) -> bool {
    let mut probe = pos.clone();
    moves.iter().any(|mv| {
        probe.make(mv);
        let mates = probe.in_check() && !probe.has_legal_move();
        probe.undo();
        mates
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    fn facts(
        white: bool,
        full: f64,
        material: f64,
        legal: f64,
        captures: f64,
        in_check: bool,
    ) -> RootFacts {
        RootFacts {
            white_to_move: white,
            full_move_number: full,
            total_material: material,
            in_check,
            legal_move_count: legal,
            capture_count: captures,
        }
    }

    fn clock(wtime: f64, btime: f64, inc: f64, movestogo: Option<f64>) -> GoClock {
        GoClock {
            wtime,
            btime,
            winc: inc,
            binc: inc,
            movestogo,
        }
    }

    /// Expected values from released Coach2 `allocateMoveTime` /
    /// `complexityMultiplier` (js/uci/uciengine.js at efc9907).
    #[test]
    fn allocation_matches_released_coach2() {
        let cases = [
            (
                facts(true, 1.0, 7840.0, 20.0, 0.0, false),
                clock(300000.0, 300000.0, 0.0, None),
                2998.0,
                0.3,
            ),
            (
                facts(false, 19.0, 6200.0, 38.0, 4.0, false),
                clock(60000.0, 61000.0, 1000.0, None),
                4806.0,
                1.6,
            ),
            (
                facts(true, 40.0, 900.0, 12.0, 1.0, false),
                clock(131.0, 131.0, 0.0, None),
                4.799999999999997,
                1.0,
            ),
            (
                facts(true, 30.0, 2500.0, 7.0, 0.0, true),
                clock(4000.0, 4000.0, 100.0, None),
                221.0,
                1.15,
            ),
            (
                facts(true, 12.0, 7000.0, 30.0, 6.0, false),
                clock(120000.0, 120000.0, 0.0, Some(5.0)),
                19176.0,
                1.6,
            ),
            (
                facts(true, 12.0, 7000.0, 30.0, 6.0, false),
                clock(0.0, 5000.0, 0.0, None),
                1.0,
                1.05,
            ),
        ];
        for (f, c, alloc, multiplier) in cases {
            let own = if f.white_to_move { c.wtime } else { c.btime };
            assert_eq!(allocate_move_time(&f, &c, 50.0, 0.0), alloc, "{f:?} {c:?}");
            assert_eq!(complexity_multiplier(&f, own), multiplier, "{f:?} {c:?}");
        }
    }

    #[test]
    fn plateau_gate_clock_floor_matches_released_coach2() {
        let s = ClockSettings::default();
        let scaled = |start| {
            plateau_gate_min_clock_ms(
                PlateauGateMode::Scaled,
                start,
                s.plateau_gate_scale_pct,
                s.plateau_gate_floor_sec,
            )
        };
        assert_eq!(scaled(120000.0), 48000.0);
        assert_eq!(scaled(60000.0), 30000.0);
        assert_eq!(scaled(600000.0), 90000.0);
        assert_eq!(
            plateau_gate_min_clock_ms(PlateauGateMode::Fixed, 1.0, 40.0, 30.0),
            90000.0
        );
        assert_eq!(
            plateau_gate_offset(100000.0, 0.0, 4000.0, true, false, 90000.0),
            None
        );
        assert_eq!(
            plateau_gate_offset(100000.0, 2000.0, 4000.0, true, false, 90000.0),
            Some(2000.0)
        );
        assert_eq!(
            plateau_gate_offset(80000.0, 2000.0, 4000.0, true, false, 90000.0),
            None
        );
    }

    pub(super) fn plan_for(session: &mut ClockSession, fen: &str, moves: &str, go: &str) -> GoPlan {
        let mut pos = Pos::from_fen(fen).expect("fen");
        let start_full: f64 = fen.split_whitespace().nth(5).unwrap().parse().unwrap();
        let start_white = pos.white_to_move();
        let moves: Vec<&str> = moves.split_whitespace().collect();
        for mv in &moves {
            pos.apply_uci(mv).expect("move");
        }
        let full = tracked_full_move_number(start_full, start_white, moves.len());
        let tokens: Vec<&str> = go.split_whitespace().collect();
        session.plan(&pos, full, &tokens)
    }

    /// Rows c8, c15, c39, c47, c328, c332 and c335 of the released UciSession export.
    #[test]
    fn session_plans_match_released_coach2() {
        let mut session = ClockSession::new(ClockSettings::default());
        let plan = plan_for(
            &mut session,
            START,
            "a2a3 d7d5 g1h3 g7g5 b1c3 e7e6",
            "go wtime 300027 btime 298777 winc 2000 binc 2000",
        );
        assert_eq!(
            plan,
            GoPlan::Clock {
                alloc: 4498.0,
                hard_ms: 4493.0,
                soft_ms: 2471.15,
                gate_min_clock_ms: 90000.0,
                gate_min_stop_ms: Some(2000.0),
                boost_pct: 0.0,
            }
        );
        assert_eq!(session.game_start_clock_ms, 300027.0);
        assert_eq!(
            plan_for(
                &mut session,
                START,
                "f2f3 e7e5 g2g4",
                "go wtime 12076 btime 9597 winc 2000 binc 2000 movestogo 1"
            ),
            GoPlan::DepthOne { mate_in_one: true }
        );
        assert_eq!(
            plan_for(
                &mut session,
                "7k/8/8/8/8/8/6q1/7K w - - 0 1",
                "",
                "go wtime 6497 btime 10001 winc 100 binc 100"
            ),
            GoPlan::DepthOne { mate_in_one: false }
        );
        assert_eq!(
            plan_for(
                &mut session,
                "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1",
                "",
                "go wtime 0 btime 1062 movestogo 40"
            ),
            GoPlan::NoLegalMoves
        );
        let mut fresh = ClockSession::new(ClockSettings::default());
        assert_eq!(plan_for(&mut fresh, START, "", "go"), GoPlan::Unsupported);
        assert_eq!(
            plan_for(&mut fresh, START, "", "go infinite"),
            GoPlan::Unsupported
        );
        assert_eq!(
            plan_for(&mut fresh, START, "", "go depth 0"),
            GoPlan::Depth(1)
        );
        assert_eq!(
            plan_for(&mut fresh, START, "", "go movetime 0"),
            GoPlan::Movetime {
                alloc: 1.0,
                hard_ms: 0.0
            }
        );
    }
}

// Original, bounded experimental policy; not an implementation copied from another engine.
pub(crate) const TIME_V2_MIN_DEPTH: i32 = 3;
pub(crate) const TIME_V2_DOMINANT_SHARE: f64 = 0.90;
pub(crate) const TIME_V2_LOW_SHARE: f64 = 0.50;
pub(crate) const TIME_V2_EARLY_FACTOR: f64 = 0.75;
pub(crate) const TIME_V2_EXTRA_FACTOR: f64 = 1.15;
pub(crate) const TIME_V2_DROP_CP: f64 = 200.0;
pub(crate) const TIME_V2_MAX_FALLING_FACTOR: f64 = 1.50;
pub(crate) const TIME_V2_HARD_FRACTION: f64 = 0.95;

/// Applied to the original soft span, not compounded on the previous deadline.
pub(crate) fn time_v2_factors(share: Option<f64>, previous: Option<i32>, score: i32) -> (f64, f64) {
    let node_factor = share.map_or(1.0, |share| {
        let x = ((share - TIME_V2_LOW_SHARE) / (TIME_V2_DOMINANT_SHARE - TIME_V2_LOW_SHARE))
            .clamp(0.0, 1.0);
        TIME_V2_EXTRA_FACTOR + x * (TIME_V2_EARLY_FACTOR - TIME_V2_EXTRA_FACTOR)
    });
    let falling_factor = previous
        .filter(|p| p.abs() < super::tt::MATE_THRESHOLD && score.abs() < super::tt::MATE_THRESHOLD)
        .map_or(1.0, |p| {
            (1.0 + f64::from(p.saturating_sub(score).max(0)) / TIME_V2_DROP_CP)
                .min(TIME_V2_MAX_FALLING_FACTOR)
        });
    (node_factor, falling_factor)
}

pub(crate) fn time_v2_soft_deadline(start: f64, span: f64, factor: f64, hard: f64) -> f64 {
    (start + span.max(0.0) * factor).min(start + (hard - start).max(0.0) * TIME_V2_HARD_FRACTION)
}

#[cfg(test)]
mod time_v2_tests {
    use super::tests::plan_for;
    use super::*;

    #[test]
    fn shares_and_falling_eval_scale_without_compounding() {
        let (high, steady) = time_v2_factors(Some(0.90), Some(0), 0);
        let (low, falling) = time_v2_factors(Some(0.20), Some(0), -50);
        assert!((high - 0.75).abs() < 1e-12);
        assert_eq!(steady, 1.0);
        assert!((low - 1.15).abs() < 1e-12);
        assert_eq!(falling, 1.25);
        assert_eq!(time_v2_factors(None, Some(0), -400).1, 1.5);
        assert_eq!(time_v2_factors(None, Some(0), 50).1, 1.0);
        assert_eq!(time_v2_factors(None, None, -50).1, 1.0);
        assert_eq!(time_v2_factors(None, Some(90_000), 0).1, 1.0);
        assert_eq!(time_v2_factors(None, Some(0), -90_000).1, 1.0);
        assert_eq!(time_v2_soft_deadline(100.0, 550.0, high, 1100.0), 512.5);
        assert_eq!(
            time_v2_soft_deadline(100.0, 550.0, 1.3 * low * 1.5, 1100.0),
            1050.0
        );
    }

    #[test]
    fn soft_deadlines_stay_inside_hard_budget() {
        for hard_span in [0.0, 1.0, 10.0, 100.0, 1000.0, 120_000.0] {
            for share in 0..=100 {
                for drop in [0, 1, 29, 30, 50, 100, 400] {
                    let (nodes, falling) =
                        time_v2_factors(Some(f64::from(share) / 100.0), Some(0), -drop);
                    let soft = time_v2_soft_deadline(
                        77.0,
                        hard_span * 0.55,
                        1.3 * nodes * falling,
                        77.0 + hard_span,
                    );
                    assert!(soft >= 77.0 && soft <= 77.0 + hard_span * 0.95);
                    if hard_span > 0.0 {
                        assert!(soft < 77.0 + hard_span);
                    }
                }
            }
        }
    }

    #[test]
    fn only_clock_plans_enable_v2() {
        let settings = ClockSettings {
            time_manager_v2: true,
            ..ClockSettings::default()
        };
        assert!(!ClockSettings::default().time_manager_v2);
        for plan in [
            GoPlan::Depth(5),
            GoPlan::DepthOne { mate_in_one: false },
            GoPlan::Movetime {
                alloc: 100.0,
                hard_ms: 45.0,
            },
        ] {
            assert!(!plan.search(0.0, &settings).unwrap().1.time_manager_v2);
        }
    }

    #[test]
    fn clock_use_spends_more_only_above_the_reserve() {
        // 3+2: 60 s left is above the 30 s reserve, 25 s is below it.
        assert_eq!(clock_use_allocation(4000.0, 60000.0, 2000.0, 50.0), 6000.0);
        assert_eq!(clock_use_allocation(4000.0, 25000.0, 2000.0, 50.0), 4000.0);
        // No increment: unchanged.
        assert_eq!(clock_use_allocation(4000.0, 60000.0, 0.0, 50.0), 4000.0);
        // Never more than 20% of the clock after overhead and buffer.
        assert_eq!(clock_use_allocation(6000.0, 40000.0, 1000.0, 50.0), 7970.0);
        // Never less than the released allocation.
        assert_eq!(clock_use_allocation(9000.0, 30000.0, 1000.0, 50.0), 9000.0);
    }

    #[test]
    fn clock_use_is_off_by_default_and_changes_only_clock_plans() {
        assert!(!ClockSettings::default().clock_use);
        let mut on = ClockSession::new(ClockSettings {
            clock_use: true,
            ..ClockSettings::default()
        });
        let mut off = ClockSession::new(ClockSettings::default());
        let fen = "r1bqkb1r/pppp1ppp/2n2n2/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4";
        let moves = "";
        for go in [
            "go depth 5",
            "go movetime 500",
            "go wtime 20000 btime 20000 winc 2000 binc 2000",
            "go wtime 90000 btime 90000 movestogo 20",
            "go wtime 90000 btime 90000",
        ] {
            assert_eq!(
                plan_for(&mut on, fen, moves, go),
                plan_for(&mut off, fen, moves, go),
                "{go}"
            );
        }
        let healthy = "go wtime 120000 btime 120000 winc 2000 binc 2000";
        let (GoPlan::Clock { alloc: a_on, .. }, GoPlan::Clock { alloc: a_off, .. }) = (
            plan_for(&mut on, fen, moves, healthy),
            plan_for(&mut off, fen, moves, healthy),
        ) else {
            panic!("clock plans expected");
        };
        assert!(a_on > a_off, "{a_on} vs {a_off}");
    }
}
