//! Literal port of the released Coach2 `search.js` default path.
//!
//! Default released switches are hard-wired: staged ordering, lazy quiet
//! generation, quiescence TT, late-move pruning, singular extensions
//! (mode 1), SEE pruning, stability time, static-eval cache, razoring
//! (400 + 300 * depth), PV legality guard and mate-aware root ties.
use super::audit::{self, AuditOptions, AuditStats, EvalHistory};
use super::clock::{time_v2_factors, time_v2_soft_deadline, TIME_V2_MIN_DEPTH};
use super::ordering::{order, recycle_moves, resort, History, StagedPicker};
use super::pos::{JsMove, Pos, KING, PAWN, QUEEN};
use super::see::{evaluate_capture, evaluate_move, gives_check, piece_value};
use super::tt::{score_from_tt, score_to_tt, Flag, Table, INFINITY, MATE, MATE_THRESHOLD};
use crate::coach2_eval;
use cozy_chess::Piece;
use std::collections::HashSet;
use std::sync::LazyLock;
use std::time::Instant;

const DRAW: i32 = 0;
const MAX_Q_PLY: i32 = 16;
const ROOT_PLATEAU_EARLY_STOP_MIN_DEPTH: i32 = 7;
const ROOT_PLATEAU_EARLY_STOP_MIN_TIED_ROWS: usize = 8;
const ROOT_PLATEAU_EARLY_STOP_MAX_BAND_CP: i32 = 0;
const QSEARCH_SEE_PRUNE_THRESHOLD: i32 = -250;
const MAX_Q_QUIET_FORCING_PLY: i32 = 1;
const QSEARCH_QUIET_QUEEN_MIN_NON_KING_PIECES: usize = 4;
const QSEARCH_QUIET_QUEEN_MAX_NON_KING_PIECES: usize = 6;
const LAZY_QUIET_MIN_NON_KING_PIECES: usize = 10;
const PVS_MIN_DEPTH: i32 = 3;
const LMR_MIN_DEPTH: i32 = 3;
const LMR_MIN_MOVE_INDEX: i32 = 3;
const LMR_PV_MIN_MOVE_INDEX: i32 = 5;
const LMR_V1_MIN_DEPTH: i32 = 5;
const LMR_V1_MIN_MOVE_INDEX: i32 = 4;
const LMR_V1_REDUCTION: i32 = 1;
const NULL_MOVE_MIN_DEPTH: i32 = 3;
const NULL_MOVE_BASE_R: i32 = 3;
const RAZOR_MAX_DEPTH: i32 = 2;
const RAZOR_MARGIN_BASE: i32 = 400;
const RAZOR_MARGIN_PER_DEPTH: i32 = 300;
const ASPIRATION_WINDOW: i32 = 25;
const ASPIRATION_MAX_DELTA: i32 = 400;
const SEE_PRUNE_CAPTURE_MAX_DEPTH: i32 = 6;
const SEE_PRUNE_CAPTURE_MARGIN: i32 = 100;
const SEE_PRUNE_QUIET_MAX_DEPTH: i32 = 4;
const SEE_PRUNE_QUIET_MARGIN: i32 = 50;
const HISTORY_MAX: i32 = 3000;
const HISTORY_MAX_BONUS: i32 = 400;
const NULL_MOVE_DECISIVE_MARGIN: i32 = 500;
const REVERSE_FUTILITY_DEPTH: i32 = 1;
const REVERSE_FUTILITY_MARGIN: i32 = 300;
const LATE_MOVE_PRUNING_DEPTH: i32 = 1;
const LATE_MOVE_PRUNING_MIN_INDEX: i32 = 7;
const LATE_MOVE_PRUNING_STATIC_MARGIN: i32 = 200;
const LATE_MOVE_PRUNING_MIN_NON_KING_PIECES: usize = 10;
const QSEARCH_TT_MIN_NON_KING_PIECES: usize = 10;
const QSEARCH_TT_HASH_MIX: u64 = 0x9e37_79b9_7f4a_7c15;
const MAX_CHECK_EXTENSIONS: i32 = 1;
const ROOT_CHECK_ORDER_BONUS: i32 = 48_000;
const ROOT_CHECK_EXTENSION: i32 = 3;
const ROOT_CHECK_MAX_REPLIES: usize = 8;
const ROOT_BARE_KING_ROOK_PAWN_MIN_DEPTH: i32 = 8;
const ROOT_BARE_KING_ROOK_PAWN_MAX_MOVES: usize = 5;
const ROOT_BARE_KING_ROOK_PAWN_EXTENSION: i32 = 1;
const CHECK_EXTENSION_MAX_DEPTH: i32 = 3;
const ROOT_TIE_VERIFY_MIN_DEPTH: i32 = 6;
const ROOT_TIE_VERIFY_SCORE_FLOOR: i32 = 300;
const ROOT_PAWN_ENDING_TIE_VERIFY_SCORE_FLOOR: i32 = 150;
const ROOT_EXTENDED_ENDING_TIE_VERIFY_SCORE_FLOOR: i32 = 1000;
const ROOT_TIE_VERIFY_MAX_MOVES: usize = 6;
const ROOT_TIE_VERIFY_LOW_NON_PAWN_MAX_MOVES: usize = 8;
const ROOT_TIE_VERIFY_SCORE_TOLERANCE: i32 = 10;
const ROOT_TIE_VERIFY_MAX_NON_PAWN_MATERIAL: usize = 4;
const STATIC_EVAL_CACHE_ENTRIES: usize = 1 << 17;
const SINGULAR_MIN_DEPTH: i32 = 6;
const SINGULAR_TT_DEPTH_SLACK: i32 = 3;
const SINGULAR_MARGIN: i32 = 2;
const SE_SLOTS: usize = 256;
pub const DEFAULT_HASH_MB: usize = 32;

/// `LMR_TABLE[d][m] = floor(0.75 + ln d * ln m / 2.25)` (0 for d < 1 or m = 0).
pub static LMR_TABLE: LazyLock<[[i32; 64]; 64]> = LazyLock::new(|| {
    let mut table = [[0; 64]; 64];
    for (d, row) in table.iter_mut().enumerate() {
        for (m, value) in row.iter_mut().enumerate().skip(1) {
            if d >= 1 {
                *value = (0.75 + (d as f64).ln() * (m as f64).ln() / 2.25).floor() as i32;
            }
        }
    }
    table
});

fn lmr_reduction(depth: i32, move_index: i32, pv_node: bool) -> i32 {
    let r = LMR_TABLE[depth.min(63) as usize][(move_index + 1).min(63) as usize];
    (r - i32::from(pv_node)).max(0)
}

/// NNUE scores are clamped well inside the mate range.
#[cfg(feature = "coach4-nnue")]
const NNUE_SCORE_LIMIT: i32 = 20_000;

pub fn qsearch_table_size_mb(hash_mb: usize) -> usize {
    (hash_mb / 4).clamp(1, 8)
}

static CLOCK_ORIGIN: LazyLock<Instant> = LazyLock::new(Instant::now);

/// Milliseconds on a monotonic clock (stands in for `performance.now()`).
pub fn now_ms() -> f64 {
    CLOCK_ORIGIN.elapsed().as_secs_f64() * 1000.0
}

/// Test-only clock: `base + nodes * ms_per_node` in place of
/// [`now_ms`], the way the released fallback fixtures replaced
/// `performance.now()`. Every read stays where the wall clock is read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VirtualClock {
    pub base_ms: f64,
    pub ms_per_node: f64,
}

#[derive(Debug)]
pub struct Timeout;

type Score = Result<i32, Timeout>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    Upper,
    Lower,
    Exact,
}

impl Bound {
    pub fn name(self) -> &'static str {
        match self {
            Bound::Upper => "upper",
            Bound::Lower => "lower",
            Bound::Exact => "exact",
        }
    }
}

fn root_score_bound(score: i32, alpha: i32, beta: i32) -> Bound {
    if score <= alpha {
        Bound::Upper
    } else if score >= beta {
        Bound::Lower
    } else {
        Bound::Exact
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RootMove {
    pub mv: JsMove,
    pub score: i32,
    pub bound: Option<Bound>,
    pub depth: i32,
}

#[derive(Clone, Debug)]
struct Iteration {
    best: Option<JsMove>,
    score: i32,
    root_moves: Vec<RootMove>,
    bound: Option<Bound>,
    partial_depth: Option<i32>,
}

struct Partial {
    depth: i32,
    root_moves: Vec<RootMove>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PlateauGate {
    pub score_band_cp: Option<i32>,
    pub min_stop_ms: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    pub deadline_ms: Option<f64>,
    pub soft_deadline_ms: Option<f64>,
    pub time_manager_v2: bool,
    pub clock_lead_extension: bool,
    pub mate_stop: bool,
    pub root_plateau_early_stop: bool,
    pub plateau_gate: Option<PlateauGate>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub nodes: u64,
    pub leaf_nodes: u64,
    pub cutoffs: u64,
    pub killer_cutoffs: u64,
    pub razor_cutoffs: u64,
    pub pvs_researches: u64,
    pub root_pvs_researches: u64,
    pub lmr_reductions: u64,
    pub lmr_researches: u64,
    pub null_attempts: u64,
    pub null_cutoffs: u64,
    pub singular_tests: u64,
    pub singular_extensions: u64,
    pub reverse_futility_cutoffs: u64,
    pub qtt_probes: u64,
    pub qtt_hits: u64,
    pub qtt_cutoffs: u64,
    pub late_move_prunes: u64,
    pub see_prunes: u64,
    pub aspiration_researches: u64,
    pub partial_adoptions: u64,
}

#[derive(Clone, Debug)]
pub struct SearchResult {
    pub best: Option<JsMove>,
    /// White-relative score (`lastSearchScore`).
    pub score: i32,
    pub completed_depth: i32,
    pub interrupted_depth: Option<i32>,
    pub stop_reason: &'static str,
    pub plateau_deferred: u32,
    pub partial_depth: Option<i32>,
    pub root_bound: Option<Bound>,
    pub root_moves: Vec<RootMove>,
    pub pv: Vec<JsMove>,
    pub stats: Stats,
    /// `elapsedMs` of released `bestMove`: clock time from the statistics
    /// reset to the end of the search.
    pub elapsed_ms: f64,
}

enum Picker {
    Staged(StagedPicker),
    Lazy {
        captures: StagedPicker,
        quiets: Option<StagedPicker>,
    },
}

pub struct Search {
    pub pos: Pos,
    audit_options: AuditOptions,
    audit_evals: EvalHistory,
    audit_probe_nesting: u32,
    pub audit_stats: AuditStats,
    #[cfg(test)]
    audit_probe_trace: Vec<(i32, bool, i32)>,
    tt: Table,
    qtt: Table,
    history: Box<History>,
    killers: Vec<[i32; 2]>,
    se_excluded: [i32; SE_SLOTS],
    se_root_depth: i32,
    eval_cache: Vec<Option<(u64, i32)>>,
    deadline: Option<f64>,
    soft_deadline: Option<f64>,
    time_manager_v2: bool,
    clock_lead_extension: bool,
    pub clock_lead_extensions: u32,
    pub clock_lead_final_soft_ms: Option<f64>,
    root_nodes: Vec<(i32, u64)>,
    #[cfg(test)]
    time_v2_trace: Vec<(i32, [f64; 5], u64)>,
    partial: Option<Partial>,
    pub stats: Stats,
    pub last_search_score: i32,
    /// Released `this.stabilityFactor`: the last soft-deadline rescale
    /// factor, kept across searches on the same engine.
    pub stability_factor: Option<f64>,
    pub virtual_clock: Option<VirtualClock>,
    #[cfg(feature = "coach3-corrhist")]
    corrhist: super::corrhist::CorrectionHistory,
    #[cfg(feature = "coach3-king-safety")]
    king_safety: bool,
    /// Coach 4.0 network, attached to every position this search is given.
    #[cfg(feature = "coach4-nnue")]
    nnue: Option<std::sync::Arc<crate::nnue::Network>>,
}

impl Search {
    pub fn new(pos: Pos, hash_mb: usize) -> Self {
        Self::with_tables(
            pos,
            Table::new(hash_mb),
            Table::new(qsearch_table_size_mb(hash_mb)),
        )
    }

    /// Released UCI `resetEngine`: a new engine on `pos` that keeps the
    /// table allocations but resets both tables to fresh.
    pub fn reset_position(&mut self, pos: Pos) {
        let placeholder = || Table::new(0);
        let mut tt = std::mem::replace(&mut self.tt, placeholder());
        let mut qtt = std::mem::replace(&mut self.qtt, placeholder());
        tt.reset(true);
        qtt.reset(true);
        #[cfg(feature = "coach3-corrhist")]
        let corrhist = std::mem::take(&mut self.corrhist);
        #[cfg(feature = "coach3-king-safety")]
        let king_safety = self.king_safety;
        #[cfg(feature = "coach4-nnue")]
        let nnue = self.nnue.take();
        let audit_options = self.audit_options;
        *self = Self::with_tables(pos, tt, qtt);
        self.audit_options = audit_options;
        #[cfg(feature = "coach3-king-safety")]
        {
            self.king_safety = king_safety;
        }
        #[cfg(feature = "coach4-nnue")]
        self.set_network(nnue);
        // Correction history learns across the moves of one game; only
        // `ucinewgame` clears it.
        #[cfg(feature = "coach3-corrhist")]
        {
            self.corrhist = corrhist;
        }
    }

    /// `setoption EvalFile`: use this network (or the hand-written
    /// evaluation with `None`) from now on.
    #[cfg(feature = "coach4-nnue")]
    pub fn set_network(&mut self, net: Option<std::sync::Arc<crate::nnue::Network>>) {
        self.pos.set_network(net.clone());
        self.nnue = net;
        self.eval_cache.iter_mut().for_each(|e| *e = None);
    }

    #[cfg(feature = "coach4-nnue")]
    pub fn network(&self) -> Option<&std::sync::Arc<crate::nnue::Network>> {
        self.nnue.as_ref()
    }

    /// `ucinewgame`: forget what correction history learned last game.
    #[cfg(feature = "coach3-corrhist")]
    pub fn clear_corrhist(&mut self) {
        self.corrhist.clear();
    }

    /// `setoption Hash`: new main and qsearch tables of the given size.
    pub fn resize_hash(&mut self, hash_mb: usize) {
        self.tt = Table::new(hash_mb);
        self.qtt = Table::new(qsearch_table_size_mb(hash_mb));
    }

    /// `setoption Clear Hash`.
    pub fn clear_hash(&mut self) {
        self.tt.reset(false);
        self.qtt.reset(false);
    }

    pub fn audit_options(&self) -> AuditOptions {
        self.audit_options
    }

    pub fn set_audit_options(&mut self, options: AuditOptions) {
        if self.audit_options != options {
            self.audit_options = options;
            self.audit_evals.clear();
            self.audit_probe_nesting = 0;
            self.forget_evaluation();
        }
    }

    pub fn hash_mb(&self) -> usize {
        self.tt.size_mb
    }

    fn with_tables(pos: Pos, tt: Table, qtt: Table) -> Self {
        Self {
            pos,
            audit_options: AuditOptions::default(),
            audit_evals: EvalHistory::default(),
            audit_probe_nesting: 0,
            audit_stats: AuditStats::default(),
            #[cfg(test)]
            audit_probe_trace: Vec::new(),
            tt,
            qtt,
            history: Box::new([[0; 64]; 64]),
            killers: Vec::new(),
            se_excluded: [-1; SE_SLOTS],
            se_root_depth: 0,
            eval_cache: vec![None; STATIC_EVAL_CACHE_ENTRIES],
            deadline: None,
            soft_deadline: None,
            time_manager_v2: false,
            clock_lead_extension: false,
            clock_lead_extensions: 0,
            clock_lead_final_soft_ms: None,
            root_nodes: Vec::new(),
            #[cfg(test)]
            time_v2_trace: Vec::new(),
            partial: None,
            stats: Stats::default(),
            last_search_score: 0,
            stability_factor: None,
            virtual_clock: None,
            #[cfg(feature = "coach3-corrhist")]
            corrhist: super::corrhist::CorrectionHistory::new(),
            #[cfg(feature = "coach4-nnue")]
            nnue: None,
            #[cfg(feature = "coach3-king-safety")]
            king_safety: true,
        }
    }

    /// `setoption KingSafety`. Changing it forgets everything learned with
    /// the other evaluation: both tables, the static-eval cache and the
    /// correction history.
    #[cfg(feature = "coach3-king-safety")]
    pub fn set_king_safety(&mut self, on: bool) {
        if self.king_safety != on {
            self.king_safety = on;
            self.forget_evaluation();
        }
    }

    /// Clears what holds scores from the current evaluation, for a change of
    /// evaluation (KingSafety or EvalFile) between searches.
    pub fn forget_evaluation(&mut self) {
        self.clear_hash();
        self.eval_cache.fill(None);
        #[cfg(feature = "coach3-corrhist")]
        self.corrhist.clear();
    }

    #[cfg(feature = "coach3-king-safety")]
    pub fn king_safety(&self) -> bool {
        self.king_safety
    }

    /// The search's clock: [`now_ms`], or the virtual clock when one is set.
    pub fn clock_ms(&self) -> f64 {
        match self.virtual_clock {
            None => now_ms(),
            Some(clock) => clock.base_ms + self.stats.nodes as f64 * clock.ms_per_node,
        }
    }

    fn white_relative_eval(&mut self) -> i32 {
        let hash = self.pos.hash();
        let index = (hash as usize) & (STATIC_EVAL_CACHE_ENTRIES - 1);
        if let Some((key, score)) = self.eval_cache[index] {
            if key == hash {
                return score;
            }
        }
        #[cfg(feature = "coach4-nnue")]
        if let Some(stm) = self.pos.nnue_eval() {
            let stm = stm.clamp(-NNUE_SCORE_LIMIT, NNUE_SCORE_LIMIT);
            let score = if self.pos.white_to_move() { stm } else { -stm };
            self.eval_cache[index] = Some((hash, score));
            return score;
        }
        let state = self.pos.state();
        #[allow(unused_mut)]
        let mut score =
            coach2_eval::evaluate_with_piece_squares(&state.board, state.piece_squares).total;
        #[cfg(feature = "coach3-king-safety")]
        if self.king_safety {
            score += super::king_safety::white_relative(&state.board);
        }
        self.eval_cache[index] = Some((hash, score));
        score
    }

    fn side_eval(&mut self) -> i32 {
        let white = self.white_relative_eval();
        if self.pos.white_to_move() {
            white
        } else {
            -white
        }
    }

    /// The static evaluation that search decisions read: the raw evaluation,
    /// plus the learned correction when `coach3-corrhist` is built.
    #[inline]
    fn corrected(&self, raw: i32) -> i32 {
        #[cfg(feature = "coach3-corrhist")]
        {
            (raw + self.corrhist.correction(self.pos.board()))
                .clamp(-MATE_THRESHOLD + 1, MATE_THRESHOLD - 1)
        }
        #[cfg(not(feature = "coach3-corrhist"))]
        {
            raw
        }
    }

    fn has_repetition_history(&self) -> bool {
        self.pos.repeats_at_least(2)
    }

    fn killers_at(&mut self, ply: i32) -> [i32; 2] {
        let ply = ply as usize;
        if self.killers.len() <= ply {
            self.killers.resize(ply + 1, [-1, -1]);
        }
        self.killers[ply]
    }

    fn check_deadline(&self) -> Result<(), Timeout> {
        match self.deadline {
            Some(deadline)
                if (self.time_manager_v2
                    || self.clock_lead_extension
                    || self.stats.nodes & 1023 == 0)
                    && self.clock_ms() >= deadline =>
            {
                Err(Timeout)
            }
            _ => Ok(()),
        }
    }

    fn update_history(&mut self, mv: &JsMove, bonus: i32) {
        let h = &mut self.history[mv.from as usize][mv.to as usize];
        // Math.trunc(h * |bonus| / 3000) on exact small integers.
        *h = *h + bonus - (*h * bonus.abs()) / HISTORY_MAX;
    }

    fn has_promotion_ready_pawn(&self) -> bool {
        let white = self.pos.white_to_move();
        let (pawn, start) = if white { (PAWN, 8u8) } else { (-PAWN, 48u8) };
        (start..start + 8).any(|sq| self.pos.at(sq) == pawn)
    }

    fn total_non_pawn(&self) -> usize {
        self.pos.non_pawn_count(true) + self.pos.non_pawn_count(false)
    }

    fn is_low_material_ending(&self) -> bool {
        self.total_non_pawn() <= 2
    }

    fn side_has_only_king_and_pawns(&self) -> bool {
        self.pos.non_pawn_count(self.pos.white_to_move()) == 0
    }

    fn has_reverse_futility_material(&self) -> bool {
        let white = self.pos.white_to_move();
        self.pos.count(white, Piece::Rook) + self.pos.count(white, Piece::Queen) > 0
    }

    fn picker_next(&mut self, picker: &mut Picker, ply: i32) -> Option<JsMove> {
        let killers = self.killers_at(ply);
        match picker {
            Picker::Staged(p) => p.next(&self.pos, killers, &self.history),
            Picker::Lazy { captures, quiets } => {
                if let Some(mv) = captures.next(&self.pos, killers, &self.history) {
                    return Some(mv);
                }
                if quiets.is_none() {
                    let mut list = self.pos.legal_moves();
                    list.retain(|m| !m.is_capture());
                    *quiets = Some(StagedPicker::new(list, killers, None, true, false));
                }
                quiets
                    .as_mut()
                    .expect("quiet picker")
                    .next(&self.pos, killers, &self.history)
            }
        }
    }

    // ------------------------------------------------------------ root

    pub fn best_move(&mut self, depth: i32, options: &Options) -> SearchResult {
        if !self.pos.has_legal_move() {
            let score = if self.pos.in_check() { -MATE } else { 0 };
            self.last_search_score = score * self.pos.side_sign();
            return SearchResult {
                best: None,
                score: self.last_search_score,
                completed_depth: 0,
                interrupted_depth: None,
                stop_reason: "nomoves",
                plateau_deferred: 0,
                partial_depth: None,
                root_bound: None,
                root_moves: Vec::new(),
                pv: Vec::new(),
                stats: Stats::default(),
                elapsed_ms: 0.0,
            };
        }
        self.search_root(depth, options)
    }

    pub fn search_root(&mut self, max_depth: i32, options: &Options) -> SearchResult {
        let root_sign = self.pos.side_sign();
        self.deadline = options.deadline_ms;
        self.soft_deadline = options.soft_deadline_ms;
        self.time_manager_v2 = options.time_manager_v2
            && options.deadline_ms.is_some_and(f64::is_finite)
            && options.soft_deadline_ms.is_some_and(f64::is_finite);
        self.clock_lead_extension = options.clock_lead_extension
            && options.deadline_ms.is_some_and(f64::is_finite)
            && options.soft_deadline_ms.is_some_and(f64::is_finite);
        self.clock_lead_extensions = 0;
        self.clock_lead_final_soft_ms = None;
        let mut lead_changed_depth = 0;
        self.root_nodes.clear();
        self.audit_stats = AuditStats::default();
        #[cfg(test)]
        self.audit_probe_trace.clear();
        self.audit_probe_nesting = 0;
        if self.audit_options.tracks_evaluation() {
            self.audit_evals.clear();
        }
        #[cfg(test)]
        self.time_v2_trace.clear();
        let stability_start = self.clock_ms();
        let stability_base_span = self
            .soft_deadline
            .map_or(0.0, |soft| (soft - stability_start).max(0.0));
        let mut stability_best_key: Option<i32> = None;
        let mut stability_count = 0;
        let mut stability_prev_score: Option<i32> = None;
        self.eval_cache.fill(None);
        self.killers.clear();
        *self.history = [[0; 64]; 64];
        self.stats = Stats::default();
        let start_time = self.clock_ms();
        let mut result: Option<Iteration> = None;
        let mut completed_depth = 0;
        let mut interrupted_depth = None;
        let mut stop_reason = "depth";
        let mut plateau_deferred = 0;
        let mut previous_score = 0;
        let mut previous_plateau_key: Option<i32> = None;
        let fallback_tt_move = self.pick_fallback_move(true, false);
        let checkpoint = self.pos.clone();

        for depth in 1..=max_depth {
            if self.time_manager_v2 {
                self.root_nodes.clear();
            }
            #[cfg(test)]
            let depth_visits_before = self.stats.nodes + self.stats.leaf_nodes;
            self.partial = None;
            let mut lead_defer_plateau = false;
            if depth > 1
                && result.is_some()
                && self
                    .soft_deadline
                    .is_some_and(|soft| self.clock_ms() >= soft)
            {
                stop_reason = "soft";
                break;
            }
            if self.check_deadline().is_err() {
                interrupted_depth = Some(depth);
                break;
            }
            self.tt.next_age();
            self.qtt.next_age();
            let (mut alpha, mut beta) = (-INFINITY, INFINITY);
            if depth > 1 {
                alpha = previous_score - ASPIRATION_WINDOW;
                beta = previous_score + ASPIRATION_WINDOW;
            }
            let mut iteration = match self.search_iteration(depth, alpha, beta) {
                Ok(it) => it,
                Err(Timeout) => {
                    self.recover(&checkpoint);
                    interrupted_depth = Some(depth);
                    stop_reason = "hard";
                    result = self.adopt_partial_iteration(result, depth);
                    break;
                }
            };
            let (mut asp_alpha, mut asp_beta) = (alpha, beta);
            let mut asp_delta = ASPIRATION_WINDOW;
            let mut timed_out = false;
            while depth > 1 && (iteration.score <= asp_alpha || iteration.score >= asp_beta) {
                self.stats.aspiration_researches += 1;
                asp_delta *= 2;
                if asp_delta > ASPIRATION_MAX_DELTA {
                    asp_alpha = -INFINITY;
                    asp_beta = INFINITY;
                } else if iteration.score <= asp_alpha {
                    asp_alpha = (-INFINITY).max(iteration.score - asp_delta);
                } else {
                    asp_beta = INFINITY.min(iteration.score + asp_delta);
                }
                match self.search_iteration(depth, asp_alpha, asp_beta) {
                    Ok(it) => iteration = it,
                    Err(Timeout) => {
                        self.recover(&checkpoint);
                        interrupted_depth = Some(depth);
                        stop_reason = "hard";
                        result = self.adopt_partial_iteration(result, depth);
                        timed_out = true;
                        break;
                    }
                }
                if asp_alpha == -INFINITY && asp_beta == INFINITY {
                    break;
                }
            }
            if timed_out {
                break;
            }
            let prev_iter_score = previous_score;
            let best_key = iteration.best.map(|m| m.key());
            let best_score = iteration.score;
            result = Some(iteration);
            if self.soft_deadline.is_some() && best_key.is_some() {
                if self.clock_lead_extension
                    && stability_best_key.is_some()
                    && best_key != stability_best_key
                {
                    lead_changed_depth = depth;
                }
                if best_key == stability_best_key {
                    stability_count += 1;
                } else {
                    stability_count = 0;
                    stability_best_key = best_key;
                }
                let mut factor = if depth <= 1 {
                    1.0
                } else if stability_count >= 3 {
                    0.6
                } else if stability_count >= 1 {
                    0.85
                } else {
                    1.3
                };
                if let Some(prev) = stability_prev_score {
                    if !self.time_manager_v2
                        && best_score.abs() < MATE_THRESHOLD
                        && prev - best_score >= 30
                    {
                        factor *= 1.25;
                    }
                }
                if self.time_manager_v2 && depth >= TIME_V2_MIN_DEPTH {
                    let total: u64 = self.root_nodes.iter().map(|(_, n)| *n).sum();
                    let share = (total > 0).then(|| {
                        self.root_nodes
                            .iter()
                            .find(|(key, _)| Some(*key) == best_key)
                            .map_or(0, |(_, n)| *n) as f64
                            / total as f64
                    });
                    let (nodes, falling) = time_v2_factors(share, stability_prev_score, best_score);
                    factor *= nodes * falling;
                    let hard = self.deadline.expect("V2 clock deadline");
                    self.soft_deadline = Some(time_v2_soft_deadline(
                        stability_start,
                        stability_base_span,
                        factor,
                        hard,
                    ));
                    #[cfg(test)]
                    {
                        assert_eq!(
                            total,
                            self.stats.nodes + self.stats.leaf_nodes - depth_visits_before
                        );
                        self.time_v2_trace.push((
                            depth,
                            [
                                share.unwrap_or(0.0),
                                nodes,
                                falling,
                                self.soft_deadline.unwrap(),
                                hard,
                            ],
                            total,
                        ));
                    }
                }
                let lead_unstable = self.clock_lead_extension
                    && depth >= 3
                    && super::clock::clock_lead_unstable(
                        lead_changed_depth > 0 && depth - lead_changed_depth <= 1,
                        stability_prev_score,
                        best_score,
                    );
                stability_prev_score = Some(best_score);
                let mut soft = stability_start + stability_base_span * factor;
                if let Some(deadline) = self.deadline {
                    soft = soft.min(deadline);
                }
                if !self.time_manager_v2 || depth < TIME_V2_MIN_DEPTH {
                    self.soft_deadline = Some(if self.time_manager_v2 {
                        time_v2_soft_deadline(
                            stability_start,
                            stability_base_span,
                            factor,
                            self.deadline.unwrap(),
                        )
                    } else {
                        soft
                    });
                }
                if lead_unstable {
                    if let (Some(soft), Some(hard)) = (self.soft_deadline, self.deadline) {
                        let extended = super::clock::clock_lead_soft(stability_start, soft, hard);
                        if extended > soft {
                            self.soft_deadline = Some(extended);
                            self.clock_lead_extensions += 1;
                            lead_defer_plateau = true;
                        }
                    }
                }
                if self.clock_lead_extension {
                    self.clock_lead_final_soft_ms = self.soft_deadline.map(|s| s - stability_start);
                }
                self.stability_factor = Some(factor);
            }
            previous_score = best_score;
            completed_depth = depth;
            if options.mate_stop
                && best_key.is_some()
                && best_score >= MATE_THRESHOLD
                && completed_depth >= 2 * ((MATE - best_score + 1) / 2) + 2
            {
                stop_reason = "mate";
                break;
            }
            let rows = &result.as_ref().expect("result").root_moves;
            if options.root_plateau_early_stop
                && self.deadline.is_some()
                && completed_depth >= ROOT_PLATEAU_EARLY_STOP_MIN_DEPTH - 1
                && best_key.is_some()
                && is_non_mate_root_plateau(rows)
            {
                if completed_depth >= ROOT_PLATEAU_EARLY_STOP_MIN_DEPTH
                    && previous_plateau_key == best_key
                {
                    if (!lead_defer_plateau
                        || self
                            .soft_deadline
                            .is_some_and(|soft| self.clock_ms() >= soft))
                        && self.plateau_gate_allows_stop(options, prev_iter_score, best_score)
                    {
                        stop_reason = "plateau";
                        break;
                    }
                    plateau_deferred += 1;
                }
                previous_plateau_key = best_key;
            } else {
                previous_plateau_key = None;
            }
        }

        let mut result = match result {
            Some(r) => r,
            None => {
                let fallback = fallback_tt_move.or_else(|| self.pick_fallback_move(false, true));
                Iteration {
                    best: fallback,
                    score: 0,
                    root_moves: fallback
                        .map(|mv| RootMove {
                            mv,
                            score: 0,
                            bound: None,
                            depth: 0,
                        })
                        .into_iter()
                        .collect(),
                    bound: None,
                    partial_depth: None,
                }
            }
        };
        result = self.verify_root_tie(completed_depth, result);
        let mut pv = if completed_depth > 0 && result.best.is_some() {
            self.build_pv()
        } else {
            result.best.into_iter().collect()
        };
        if let Some(best) = result.best {
            if pv.first().map(|m| m.key()) != Some(best.key()) {
                pv = vec![best];
            }
        }
        self.last_search_score = result.score * root_sign;
        self.deadline = None;
        self.soft_deadline = None;
        self.time_manager_v2 = false;
        self.clock_lead_extension = false;
        let elapsed_ms = self.clock_ms() - start_time;
        SearchResult {
            best: result.best,
            score: self.last_search_score,
            completed_depth,
            interrupted_depth,
            stop_reason,
            plateau_deferred,
            partial_depth: result.partial_depth,
            root_bound: result.bound,
            root_moves: result.root_moves,
            pv,
            stats: self.stats,
            elapsed_ms,
        }
    }

    fn recover(&mut self, checkpoint: &Pos) {
        self.pos = checkpoint.clone();
        self.se_excluded = [-1; SE_SLOTS];
    }

    fn plateau_gate_allows_stop(&self, options: &Options, prev: i32, score: i32) -> bool {
        let Some(gate) = options.plateau_gate else {
            return true;
        };
        if let Some(band) = gate.score_band_cp {
            if (score - prev).abs() > band {
                return false;
            }
        }
        if let Some(min_stop) = gate.min_stop_ms {
            let cap = self.soft_deadline.unwrap_or(f64::INFINITY);
            if self.clock_ms() < min_stop.min(cap) {
                return false;
            }
        }
        true
    }

    fn search_iteration(
        &mut self,
        depth: i32,
        mut alpha: i32,
        beta: i32,
    ) -> Result<Iteration, Timeout> {
        self.se_root_depth = depth;
        if self.audit_options.tracks_evaluation() {
            self.audit_evals.clear();
            self.audit_evals.enter(0);
            if !self.pos.in_check() {
                let raw = self.side_eval();
                self.audit_evals
                    .record(0, self.corrected(raw), self.pos.white_to_move());
            }
        }
        let mut best: Option<JsMove> = None;
        let mut best_score = -INFINITY;
        let alpha_original = alpha;
        self.partial = Some(Partial {
            depth,
            root_moves: Vec::new(),
        });
        let mut moves = self.pos.legal_moves();
        let tt_entry = if self.has_repetition_history() {
            None
        } else {
            self.tt.probe(self.pos.hash())
        };
        let tt_key = tt_entry.and_then(|e| e.mv).map(|m| m.key());
        order(
            &self.pos,
            &mut moves,
            [-1, -1],
            tt_key,
            Some(&self.history),
            false,
        );
        let white = self.pos.white_to_move();
        let pawn = if white { PAWN } else { -PAWN };
        let start = if white { 8u8 } else { 48u8 };
        let root_has_pawn_on_seventh = (start..start + 8).any(|sq| self.pos.at(sq) == pawn);
        let bare_king_conversion =
            depth >= ROOT_BARE_KING_ROOK_PAWN_MIN_DEPTH && self.is_bare_king_rook_pawn_root(&moves);
        let mut forcing_check_key: Option<i32> = None;
        if root_has_pawn_on_seventh {
            let mut count = 0;
            for mv in &moves {
                if !mv.is_capture() && !mv.is_promotion() && gives_check(&self.pos, mv) {
                    count += 1;
                    forcing_check_key = Some(mv.key());
                    if count > 1 {
                        forcing_check_key = None;
                        break;
                    }
                }
            }
        }
        if let Some(key) = forcing_check_key {
            for mv in moves.iter_mut() {
                if mv.key() == key {
                    mv.score += ROOT_CHECK_ORDER_BONUS;
                }
            }
            resort(&mut moves);
        }
        for (index, mv) in moves.iter().enumerate() {
            self.check_deadline()?;
            let visits_before = self
                .time_manager_v2
                .then(|| self.stats.nodes + self.stats.leaf_nodes);
            self.pos.make(mv);
            let window_alpha = alpha;
            let gives = self.pos.in_check();
            let quiet_check = gives
                && Some(mv.key()) == forcing_check_key
                && !mv.is_capture()
                && !mv.is_promotion();
            let reply_count = if quiet_check {
                self.pos.legal_move_count()
            } else {
                usize::MAX
            };
            let child_depth = depth - 1
                + if quiet_check && reply_count <= ROOT_CHECK_MAX_REPLIES {
                    ROOT_CHECK_EXTENSION
                } else {
                    0
                }
                + if bare_king_conversion {
                    ROOT_BARE_KING_ROOK_PAWN_EXTENSION
                } else {
                    0
                };
            let score = if index > 0 && depth >= 2 {
                let mut s = -self.negamax(
                    child_depth,
                    -alpha - 1,
                    -alpha,
                    1,
                    false,
                    MAX_CHECK_EXTENSIONS,
                    true,
                )?;
                if s > alpha && s < beta {
                    self.stats.root_pvs_researches += 1;
                    s = -self.negamax(
                        child_depth,
                        -beta,
                        -alpha,
                        1,
                        false,
                        MAX_CHECK_EXTENSIONS,
                        true,
                    )?;
                }
                s
            } else {
                -self.negamax(
                    child_depth,
                    -beta,
                    -alpha,
                    1,
                    false,
                    MAX_CHECK_EXTENSIONS,
                    true,
                )?
            };
            self.pos.undo();
            if let Some(before) = visits_before {
                let visits = self.stats.nodes + self.stats.leaf_nodes - before;
                if let Some((_, count)) =
                    self.root_nodes.iter_mut().find(|(key, _)| *key == mv.key())
                {
                    *count += visits;
                } else {
                    self.root_nodes.push((mv.key(), visits));
                }
            }
            let row = RootMove {
                mv: *mv,
                score,
                bound: Some(root_score_bound(score, window_alpha, beta)),
                depth,
            };
            self.partial.as_mut().expect("partial").root_moves.push(row);
            if score > best_score {
                best_score = score;
                best = Some(*mv);
                if score > alpha {
                    alpha = score;
                }
            }
            if alpha >= beta {
                break;
            }
        }
        let mut root_moves = self.partial.as_ref().expect("partial").root_moves.clone();
        root_moves.sort_by_key(|m| std::cmp::Reverse(m.score));
        let flag = if best_score <= alpha_original {
            Flag::Upper
        } else if best_score >= beta {
            Flag::Lower
        } else {
            Flag::Exact
        };
        if !self.has_repetition_history() {
            self.tt.store(
                self.pos.hash(),
                depth,
                score_to_tt(best_score, 0),
                flag,
                best,
            );
        }
        Ok(Iteration {
            best,
            score: best_score,
            root_moves,
            bound: Some(match flag {
                Flag::Exact => Bound::Exact,
                Flag::Lower => Bound::Lower,
                Flag::Upper => Bound::Upper,
            }),
            partial_depth: None,
        })
    }

    fn is_bare_king_rook_pawn_root(&self, moves: &[JsMove]) -> bool {
        if moves.len() > ROOT_BARE_KING_ROOK_PAWN_MAX_MOVES {
            return false;
        }
        let white = self.pos.white_to_move();
        let side = self.pos.count(white, Piece::Pawn) + self.pos.non_pawn_count(white);
        if side != 0 {
            return false;
        }
        let them = !white;
        self.pos.count(them, Piece::Rook) == 1
            && self.pos.count(them, Piece::Pawn) > 0
            && self.pos.count(them, Piece::Knight) == 0
            && self.pos.count(them, Piece::Bishop) == 0
            && self.pos.count(them, Piece::Queen) == 0
    }

    fn adopt_partial_iteration(
        &mut self,
        result: Option<Iteration>,
        depth: i32,
    ) -> Option<Iteration> {
        let partial = self.partial.take();
        let Some(p) = partial.filter(|p| p.depth == depth && !p.root_moves.is_empty()) else {
            return result;
        };
        let sorted = || {
            let mut rows = p.root_moves.clone();
            rows.sort_by_key(|m| std::cmp::Reverse(m.score));
            rows
        };
        let Some(current) = result.as_ref().filter(|r| r.best.is_some()) else {
            let mut candidate: Option<RootMove> = None;
            for row in &p.root_moves {
                if row.bound == Some(Bound::Exact) && candidate.is_none_or(|c| row.score > c.score)
                {
                    candidate = Some(*row);
                }
            }
            let Some(c) = candidate else {
                return result;
            };
            self.stats.partial_adoptions += 1;
            return Some(Iteration {
                best: Some(c.mv),
                score: c.score,
                root_moves: sorted(),
                bound: c.bound,
                partial_depth: Some(depth),
            });
        };
        if p.root_moves.len() < 2 {
            return result;
        }
        let first = p.root_moves[0];
        if Some(first.mv.key()) != current.best.map(|m| m.key())
            || first.bound != Some(Bound::Exact)
        {
            return result;
        }
        let mut candidate: Option<RootMove> = None;
        for row in &p.root_moves[1..] {
            if matches!(row.bound, Some(Bound::Exact | Bound::Lower))
                && row.score > first.score
                && candidate.is_none_or(|c| row.score > c.score)
            {
                candidate = Some(*row);
            }
        }
        let Some(c) = candidate else {
            return result;
        };
        self.stats.partial_adoptions += 1;
        let searched: HashSet<i32> = p.root_moves.iter().map(|r| r.mv.key()).collect();
        let mut rows = sorted();
        rows.extend(
            current
                .root_moves
                .iter()
                .filter(|r| !searched.contains(&r.mv.key()))
                .copied(),
        );
        Some(Iteration {
            best: Some(c.mv),
            score: c.score,
            root_moves: rows,
            bound: c.bound,
            partial_depth: Some(depth),
        })
    }

    fn root_tie_floor(&self) -> Option<i32> {
        let non_pawn = self.total_non_pawn();
        let pawns = self.pos.count(true, Piece::Pawn) + self.pos.count(false, Piece::Pawn);
        if non_pawn == 0 && pawns > 0 {
            return Some(ROOT_PAWN_ENDING_TIE_VERIFY_SCORE_FLOOR);
        }
        if non_pawn <= 2 {
            return Some(ROOT_TIE_VERIFY_SCORE_FLOOR);
        }
        if non_pawn <= ROOT_TIE_VERIFY_MAX_NON_PAWN_MATERIAL {
            return Some(ROOT_EXTENDED_ENDING_TIE_VERIFY_SCORE_FLOOR);
        }
        None
    }

    fn verify_root_tie(&mut self, depth: i32, result: Iteration) -> Iteration {
        let floor = self.root_tie_floor();
        let non_pawn = self.total_non_pawn();
        let Some(best_move) = result.best else {
            return result;
        };
        let Some(floor) = floor else {
            return result;
        };
        if depth < ROOT_TIE_VERIFY_MIN_DEPTH
            || result.root_moves.len() < 2
            || result.score.abs() < floor
            || non_pawn > ROOT_TIE_VERIFY_MAX_NON_PAWN_MATERIAL
        {
            return result;
        }
        let top = result.root_moves[0].score;
        let max_moves = if non_pawn <= 1 {
            ROOT_TIE_VERIFY_LOW_NON_PAWN_MAX_MOVES
        } else {
            ROOT_TIE_VERIFY_MAX_MOVES
        };
        let tied: Vec<RootMove> = result
            .root_moves
            .iter()
            .filter(|r| r.score == top)
            .take(max_moves)
            .copied()
            .collect();
        if tied.len() < 2 {
            return result;
        }
        let mut best_row = tied[0];
        let mut best_verified = -INFINITY;
        let mut verified: Vec<(i32, i32)> = Vec::new();
        let isolated = non_pawn <= 1;
        let checkpoint = self.pos.clone();
        // Isolated rows search on fresh tables. The first row allocates them;
        // later rows reset the same pair (every slot unused), which is what
        // a new table holds, instead of allocating and filling it again.
        let mut spare: Option<(Table, Table)> = None;
        for row in &tied {
            if (self.time_manager_v2 || self.clock_lead_extension) && self.check_deadline().is_err()
            {
                return result;
            }
            let saved = if isolated {
                let (mut tt, mut qtt) = match spare.take() {
                    Some((mut tt, mut qtt)) => {
                        tt.reset(true);
                        qtt.reset(true);
                        (tt, qtt)
                    }
                    None => (Table::new(self.tt.size_mb), Table::new(self.qtt.size_mb)),
                };
                tt.age = self.tt.age;
                qtt.age = self.qtt.age;
                Some((
                    std::mem::replace(&mut self.tt, tt),
                    std::mem::replace(&mut self.qtt, qtt),
                ))
            } else {
                None
            };
            self.pos.make(&row.mv);
            let outcome = self.negamax(
                depth,
                -INFINITY,
                INFINITY,
                1,
                false,
                MAX_CHECK_EXTENSIONS,
                true,
            );
            if let Some((tt, qtt)) = saved {
                spare = Some((
                    std::mem::replace(&mut self.tt, tt),
                    std::mem::replace(&mut self.qtt, qtt),
                ));
            }
            let score = match outcome {
                Ok(s) => {
                    self.pos.undo();
                    -s
                }
                Err(Timeout) => {
                    self.recover(&checkpoint);
                    return result;
                }
            };
            verified.push((row.mv.key(), score));
            let delta = score - best_verified;
            let tolerance =
                if score.abs() >= MATE_THRESHOLD || best_verified.abs() >= MATE_THRESHOLD {
                    0
                } else {
                    ROOT_TIE_VERIFY_SCORE_TOLERANCE
                };
            if delta > tolerance
                || (delta.abs() <= tolerance
                    && root_tie_preference(&row.mv) > root_tie_preference(&best_row.mv))
            {
                best_row = *row;
                best_verified = score;
            }
        }
        if best_row.mv.key() != best_move.key() || best_verified != result.score {
            let lookup = |key: i32| verified.iter().find(|(k, _)| *k == key).map(|(_, s)| *s);
            let mut rows: Vec<RootMove> = result
                .root_moves
                .iter()
                .map(|r| match lookup(r.mv.key()) {
                    Some(score) => RootMove {
                        score,
                        bound: Some(Bound::Exact),
                        ..*r
                    },
                    None => *r,
                })
                .collect();
            rows.sort_by_key(|m| std::cmp::Reverse(m.score));
            if !self.has_repetition_history() {
                self.tt.store(
                    self.pos.hash(),
                    depth,
                    score_to_tt(best_verified, 0),
                    Flag::Exact,
                    Some(best_row.mv),
                );
            }
            return Iteration {
                best: Some(best_row.mv),
                score: best_verified,
                root_moves: rows,
                ..result
            };
        }
        result
    }

    fn build_pv(&mut self) -> Vec<JsMove> {
        let mut pv = Vec::new();
        let start = self.pos.moves_made();
        let mut visited = HashSet::new();
        visited.insert(self.pos.hash());
        for _ in 0..64 {
            let Some(entry) = self.tt.probe(self.pos.hash()) else {
                break;
            };
            let Some(mv) = entry.mv else {
                break;
            };
            let Some(legal) = self
                .pos
                .legal_moves()
                .into_iter()
                .find(|m| m.key() == mv.key())
            else {
                break;
            };
            pv.push(mv);
            self.pos.make(&legal);
            // The game ends here (threefold with the game history, fifty
            // moves or dead material), so the line must not go on.
            if self.pos.is_rule_draw() || !visited.insert(self.pos.hash()) {
                break;
            }
        }
        while self.pos.moves_made() > start {
            self.pos.undo();
        }
        pv
    }

    fn pick_fallback_move(&mut self, use_tt: bool, use_static: bool) -> Option<JsMove> {
        let mut moves = self.pos.legal_moves();
        if moves.is_empty() {
            return None;
        }
        if use_tt && !self.has_repetition_history() {
            if let Some(key) = self
                .tt
                .probe(self.pos.hash())
                .and_then(|e| e.mv)
                .map(|m| m.key())
            {
                if let Some(mv) = moves.iter().find(|m| m.key() == key) {
                    return Some(*mv);
                }
            }
        }
        if !use_static {
            return None;
        }
        order(
            &self.pos,
            &mut moves,
            [-1, -1],
            None,
            Some(&self.history),
            false,
        );
        let root_white = self.pos.white_to_move();
        let mut best = moves[0];
        let mut best_score = -INFINITY;
        for mv in &moves {
            self.pos.make(mv);
            let white = self.white_relative_eval();
            self.pos.undo();
            let mut score = if root_white { white } else { -white };
            if mv.is_capture() && mv.see.unwrap_or(0) < 0 {
                score += mv.see.unwrap_or(0);
            }
            if score > best_score {
                best_score = score;
                best = *mv;
            }
        }
        Some(best)
    }

    // --------------------------------------------------------- interior

    #[allow(clippy::too_many_arguments)]
    fn negamax(
        &mut self,
        depth: i32,
        mut alpha: i32,
        mut beta: i32,
        ply: i32,
        is_root: bool,
        extensions_left: i32,
        null_allowed: bool,
    ) -> Score {
        self.check_deadline()?;
        self.stats.nodes += 1;
        // Keep the entry window for the opt-in guard even if a TT bound narrows it.
        let guarded_pv = self.audit_options.pv_reduction_guard && beta - alpha > 1;
        if self.audit_options.tracks_evaluation() {
            self.audit_evals.enter(ply as usize);
        }
        if self.pos.is_rule_draw() {
            // A mating move ends the game before a draw can be claimed.
            return Ok(if self.pos.in_check() && !self.pos.has_legal_move() {
                -MATE + ply
            } else {
                DRAW
            });
        }
        let alpha_original = alpha;
        let repetition_history = self.has_repetition_history();
        let se_excluded_key = if (ply as usize) < SE_SLOTS {
            self.se_excluded[ply as usize]
        } else {
            -1
        };
        let tt_entry = if repetition_history || se_excluded_key >= 0 {
            None
        } else {
            self.tt.probe(self.pos.hash())
        };
        let tt_move = tt_entry.and_then(|e| e.mv);
        if let Some(entry) = tt_entry {
            if !is_root && entry.depth >= depth {
                let tt_score = score_from_tt(entry.score, ply);
                match entry.flag {
                    Flag::Exact => return Ok(tt_score),
                    Flag::Lower => alpha = alpha.max(tt_score),
                    Flag::Upper => beta = beta.min(tt_score),
                }
                if alpha >= beta {
                    return Ok(tt_score);
                }
            }
        }
        if depth == 0 {
            return self.quiescence(alpha, beta, ply, 0);
        }
        let in_check = self.pos.in_check();
        // Store reduced-depth bounds at the depth actually searched, never the original depth.
        let depth = if self.audit_options.iir
            && !guarded_pv
            && self.audit_probe_nesting == 0
            && depth >= audit::IIR_MIN_DEPTH
            && !is_root
            && !in_check
            && null_allowed
            && se_excluded_key < 0
            && !repetition_history
            && tt_move.is_none()
            && beta == alpha + 1
            && alpha.abs() < MATE_THRESHOLD
            && beta.abs() < MATE_THRESHOLD
            && !self.is_low_material_ending()
        {
            self.audit_stats.iir_reductions += 1;
            depth - 1
        } else {
            depth
        };
        let mut static_eval: Option<i32> = None;
        macro_rules! static_eval {
            () => {{
                if static_eval.is_none() {
                    let raw = self.side_eval();
                    static_eval = Some(self.corrected(raw));
                }
                static_eval.expect("static eval")
            }};
        }
        let improving = if self.audit_options.tracks_evaluation()
            && !in_check
            && null_allowed
            && se_excluded_key < 0
        {
            let score = static_eval!();
            let improving = self
                .audit_evals
                .record(ply as usize, score, self.pos.white_to_move());
            if improving {
                self.audit_stats.improving_nodes += 1;
            }
            improving
        } else {
            false
        };
        let rfp_margin = if self.audit_options.improving_margins {
            audit::rfp_margin(REVERSE_FUTILITY_MARGIN, improving)
        } else {
            REVERSE_FUTILITY_MARGIN
        };
        let late_margin = if self.audit_options.improving_margins {
            audit::futility_margin(LATE_MOVE_PRUNING_STATIC_MARGIN, improving)
        } else {
            LATE_MOVE_PRUNING_STATIC_MARGIN
        };
        if se_excluded_key < 0
            && !is_root
            && depth == REVERSE_FUTILITY_DEPTH
            && beta == alpha + 1
            && !in_check
            && alpha.abs() < MATE_THRESHOLD
            && beta.abs() < MATE_THRESHOLD
            && self.has_reverse_futility_material()
            && !self.is_low_material_ending()
            && static_eval!() - rfp_margin >= beta
        {
            self.stats.reverse_futility_cutoffs += 1;
            return Ok(beta);
        }
        if !is_root
            && !in_check
            && depth <= RAZOR_MAX_DEPTH
            && se_excluded_key < 0
            && beta == alpha + 1
            && alpha.abs() < MATE_THRESHOLD
            && beta.abs() < MATE_THRESHOLD
            && static_eval!() + RAZOR_MARGIN_BASE + RAZOR_MARGIN_PER_DEPTH * depth < alpha
        {
            let razor = self.quiescence(alpha, alpha + 1, ply, 0)?;
            if razor <= alpha {
                self.stats.razor_cutoffs += 1;
                return Ok(razor);
            }
        }
        if !is_root
            && null_allowed
            && !guarded_pv
            && !in_check
            && beta == alpha + 1
            && depth >= NULL_MOVE_MIN_DEPTH
            && beta > -NULL_MOVE_DECISIVE_MARGIN
            && beta.abs() < MATE_THRESHOLD
        {
            let has_piece = self.pos.non_pawn_count(self.pos.white_to_move()) > 0;
            if has_piece && static_eval!() >= beta {
                self.stats.null_attempts += 1;
                let eval = static_eval!();
                self.pos.make_null();
                let r = NULL_MOVE_BASE_R + depth / 4 + 3.min((eval - beta).div_euclid(200));
                let null_score = -self.negamax(
                    (depth - r).max(0),
                    -beta,
                    -beta + 1,
                    ply + 1,
                    false,
                    extensions_left,
                    false,
                )?;
                self.pos.undo_null();
                if null_score >= beta {
                    self.stats.null_cutoffs += 1;
                    return Ok(beta);
                }
            }
        }
        if (self.audit_options.probcut || self.audit_options.multi_cut)
            && !guarded_pv
            && (audit::PruneGate {
                root: is_root,
                in_check,
                repetition: repetition_history,
                excluded: se_excluded_key >= 0,
                null_allowed,
                alpha,
                beta,
                non_pawn: self.total_non_pawn(),
                promotion_ready: self.has_promotion_ready_pawn(),
                probing: self.audit_probe_nesting > 0,
            })
            .allows()
        {
            if self.audit_options.probcut
                && depth >= audit::PROBCUT_MIN_DEPTH
                && beta + audit::PROBCUT_MARGIN < MATE_THRESHOLD
                && !tt_entry.is_some_and(|e| {
                    e.flag == Flag::Upper
                        && e.depth >= depth - 3
                        && score_from_tt(e.score, ply) < beta
                })
            {
                if let Some(score) =
                    self.audit_probe(depth, beta, ply, extensions_left, true, tt_move)?
                {
                    return Ok(score);
                }
            }
            if self.audit_options.multi_cut
                && depth >= audit::MULTICUT_MIN_DEPTH
                && !tt_entry.is_some_and(|e| {
                    e.flag == Flag::Upper
                        && e.depth >= depth - 3
                        && score_from_tt(e.score, ply) < beta
                })
            {
                if let Some(score) =
                    self.audit_probe(depth, beta, ply, extensions_left, false, tt_move)?
                {
                    return Ok(score);
                }
            }
        }
        let tt_is_capture = tt_move.is_some_and(|m| m.is_capture());
        let lazy = !in_check
            && self.pos.piece_count() >= LAZY_QUIET_MIN_NON_KING_PIECES
            && (tt_move.is_none() || tt_is_capture)
            && !self.has_promotion_ready_pawn();
        let tt_key = tt_move.map(|m| m.key());
        let killers = self.killers_at(ply);
        let mut picker = if lazy {
            let captures = self.pos.legal_captures();
            Picker::Lazy {
                captures: StagedPicker::new(captures, killers, tt_key, true, false),
                quiets: None,
            }
        } else {
            let moves = self.pos.legal_moves();
            if moves.is_empty() {
                return Ok(if in_check { -MATE + ply } else { DRAW });
            }
            Picker::Staged(StagedPicker::new(moves, killers, tt_key, true, false))
        };
        let mut se_tt_score = 0;
        let se_candidate = !is_root
            && se_excluded_key < 0
            && !in_check
            && tt_move.is_some()
            && !self.is_low_material_ending()
            && tt_entry.is_some()
            && depth >= SINGULAR_MIN_DEPTH
            && ply < 2 * self.se_root_depth
            && ply < 250
            && tt_entry.is_some_and(|e| {
                matches!(e.flag, Flag::Lower | Flag::Exact)
                    && e.depth >= depth - SINGULAR_TT_DEPTH_SLACK
            })
            && {
                se_tt_score = score_from_tt(tt_entry.expect("entry").score, ply);
                se_tt_score.abs() < MATE_THRESHOLD
            };
        let mut best_score = -INFINITY;
        let mut best_move: Option<JsMove> = None;
        let mut move_index = 0;
        let mut quiets_tried: Vec<JsMove> = Vec::new();
        let mut searched_quiets: usize = 0;
        while let Some(mv) = self.picker_next(&mut picker, ply) {
            if mv.key() == se_excluded_key {
                continue;
            }
            let mut se_extend = 0;
            if se_candidate && Some(mv.key()) == tt_key {
                let s_beta = se_tt_score - SINGULAR_MARGIN * depth;
                let s_depth = (depth - 1) >> 1;
                self.se_excluded[ply as usize] = mv.key();
                let saved_evals = self
                    .audit_options
                    .tracks_evaluation()
                    .then(|| self.audit_evals.clone());
                let outcome = self.negamax(
                    s_depth,
                    s_beta - 1,
                    s_beta,
                    ply,
                    false,
                    extensions_left,
                    false,
                );
                if let Some(saved) = saved_evals {
                    self.audit_evals = saved;
                }
                let s_score = outcome?;
                self.se_excluded[ply as usize] = -1;
                self.stats.singular_tests += 1;
                if s_score < s_beta {
                    se_extend = 1;
                    self.stats.singular_extensions += 1;
                }
            }
            let killers = self.killers_at(ply);
            let see_prune = self.can_see_prune(
                depth, alpha, beta, is_root, in_check, move_index, &mv, killers,
            );
            let lmp = (see_prune || {
                depth == LATE_MOVE_PRUNING_DEPTH
                    && beta == alpha + 1
                    && !is_root
                    && !in_check
                    && !repetition_history
                    && beta.abs() < MATE_THRESHOLD
                    && move_index >= LATE_MOVE_PRUNING_MIN_INDEX
                    && !mv.is_capture()
                    && !mv.is_promotion()
                    && mv.key() != killers[0]
                    && mv.key() != killers[1]
                    && self.pos.piece_count() >= LATE_MOVE_PRUNING_MIN_NON_KING_PIECES
                    && !self.has_promotion_ready_pawn()
                    && static_eval!() + late_margin <= alpha
            }) && (!self.audit_options.quiet_pruning_guard
                || mv.is_capture()
                || mv.is_promotion()
                || audit::quiet_pruning_allowed(depth, searched_quiets));
            self.pos.make(&mv);
            let gives_check = self.pos.in_check();
            let extend =
                i32::from(gives_check && extensions_left > 0 && depth <= CHECK_EXTENSION_MAX_DEPTH);
            let child_depth = depth - 1 + extend.max(se_extend);
            let child_extensions = extensions_left - extend;
            if lmp && !gives_check {
                if see_prune {
                    self.stats.see_prunes += 1;
                } else {
                    self.stats.late_move_prunes += 1;
                }
                self.pos.undo();
                move_index += 1;
                continue;
            }
            let use_scout = move_index > 0 && !in_check && depth >= PVS_MIN_DEPTH;
            let score = if use_scout {
                let pv_node = beta - alpha > 1;
                let low_material = self.is_low_material_ending();
                let r = if low_material {
                    LMR_V1_REDUCTION
                } else {
                    lmr_reduction(depth, move_index, pv_node)
                };
                let base_r = r;
                let r = if self.audit_options.improving_lmr_both && !pv_node {
                    audit::improving_lmr_both(r, improving, pv_node)
                } else if self.audit_options.improving_lmr {
                    audit::improving_lmr(r, improving)
                } else {
                    r
                };
                let min_depth = if low_material {
                    LMR_V1_MIN_DEPTH
                } else {
                    LMR_MIN_DEPTH
                };
                let min_index = if low_material {
                    LMR_V1_MIN_MOVE_INDEX
                } else if pv_node {
                    LMR_PV_MIN_MOVE_INDEX
                } else {
                    LMR_MIN_MOVE_INDEX
                };
                let reduce = r > 0
                    && depth >= min_depth
                    && move_index >= min_index
                    && !mv.is_capture()
                    && !mv.is_promotion()
                    && mv.key() != killers[0]
                    && mv.key() != killers[1]
                    && !gives_check
                    && audit::pv_lmr_allowed(pv_node, self.audit_options.pv_reduction_guard)
                    && !guarded_pv;
                if (self.audit_options.improving_lmr || self.audit_options.improving_lmr_both)
                    && !guarded_pv
                    && r != base_r
                    && depth >= min_depth
                    && move_index >= min_index
                    && !mv.is_capture()
                    && !mv.is_promotion()
                    && mv.key() != killers[0]
                    && mv.key() != killers[1]
                    && !gives_check
                {
                    self.audit_stats.lmr_adjustments += 1;
                }
                let mut s;
                if reduce {
                    self.stats.lmr_reductions += 1;
                    s = -self.negamax(
                        (child_depth - r).max(1),
                        -alpha - 1,
                        -alpha,
                        ply + 1,
                        false,
                        child_extensions,
                        true,
                    )?;
                    if s > alpha {
                        self.stats.lmr_researches += 1;
                        s = -self.negamax(
                            child_depth,
                            -alpha - 1,
                            -alpha,
                            ply + 1,
                            false,
                            child_extensions,
                            true,
                        )?;
                    }
                } else {
                    s = -self.negamax(
                        child_depth,
                        -alpha - 1,
                        -alpha,
                        ply + 1,
                        false,
                        child_extensions,
                        true,
                    )?;
                }
                if s > alpha && s < beta {
                    self.stats.pvs_researches += 1;
                    s = -self.negamax(
                        child_depth,
                        -beta,
                        -alpha,
                        ply + 1,
                        false,
                        child_extensions,
                        true,
                    )?;
                }
                s
            } else {
                -self.negamax(
                    child_depth,
                    -beta,
                    -alpha,
                    ply + 1,
                    false,
                    child_extensions,
                    true,
                )?
            };
            self.pos.undo();
            if !mv.is_capture() && !mv.is_promotion() {
                if self.audit_options.quiet_pruning_guard && !gives_check {
                    searched_quiets += 1;
                }
                quiets_tried.push(mv);
            }
            move_index += 1;
            if score > best_score {
                best_score = score;
                best_move = Some(mv);
            }
            if score > alpha {
                alpha = score;
            }
            if alpha >= beta {
                self.stats.cutoffs += 1;
                if !mv.is_capture() {
                    self.stats.killer_cutoffs += 1;
                    let key = mv.key();
                    let slot = &mut self.killers[ply as usize];
                    if slot[0] != key {
                        slot[1] = slot[0];
                        slot[0] = key;
                    }
                    if !mv.is_promotion() {
                        let bonus = HISTORY_MAX_BONUS.min(depth * depth);
                        self.update_history(&mv, bonus);
                        for quiet in &quiets_tried {
                            if quiet.key() != key {
                                self.update_history(quiet, -bonus);
                            }
                        }
                    }
                }
                break;
            }
        }
        if se_excluded_key >= 0 && move_index == 0 {
            return Ok(alpha);
        }
        if move_index == 0 {
            return Ok(if in_check { -MATE + ply } else { DRAW });
        }
        let flag = if best_score <= alpha_original {
            Flag::Upper
        } else if best_score >= beta {
            Flag::Lower
        } else {
            Flag::Exact
        };
        #[cfg(feature = "coach3-corrhist")]
        if !in_check
            && se_excluded_key < 0
            && best_score.abs() < MATE_THRESHOLD
            && best_move.is_none_or(|m| !m.is_capture() && !m.is_promotion())
        {
            let raw = self.side_eval();
            let eval = static_eval.unwrap_or_else(|| self.corrected(raw));
            let refuted = match flag {
                Flag::Lower => best_score <= eval,
                Flag::Upper => best_score >= eval,
                Flag::Exact => false,
            };
            if !refuted {
                self.corrhist
                    .update(self.pos.board(), depth, best_score, raw);
            }
        }
        if !repetition_history && se_excluded_key < 0 {
            self.tt.store(
                self.pos.hash(),
                depth,
                score_to_tt(best_score, ply),
                flag,
                best_move,
            );
        }
        Ok(best_score)
    }

    /// Reduced probes never recurse into IIR/ProbCut/multi-cut. On timeout the
    /// existing root recovery restores Pos; always unwind our policy-local state.
    fn audit_probe(
        &mut self,
        depth: i32,
        beta: i32,
        ply: i32,
        extensions: i32,
        captures_only: bool,
        tt_move: Option<JsMove>,
    ) -> Result<Option<i32>, Timeout> {
        let saved_evals = self.audit_evals.clone();
        let saved_excluded = self.se_excluded;
        self.audit_probe_nesting += 1;
        let result = self.audit_probe_moves(depth, beta, ply, extensions, captures_only, tt_move);
        self.audit_probe_nesting -= 1;
        self.audit_evals = saved_evals;
        self.se_excluded = saved_excluded;
        result
    }

    fn audit_probe_moves(
        &mut self,
        depth: i32,
        beta: i32,
        ply: i32,
        extensions: i32,
        captures_only: bool,
        tt_move: Option<JsMove>,
    ) -> Result<Option<i32>, Timeout> {
        if captures_only {
            self.audit_stats.probcut_attempts += 1;
        } else {
            self.audit_stats.multicut_attempts += 1;
        }
        let threshold = if captures_only {
            beta + audit::PROBCUT_MARGIN
        } else {
            beta
        };
        let mut moves = if captures_only {
            self.pos.legal_captures()
        } else {
            self.pos.legal_moves()
        };
        let killers = self.killers_at(ply);
        order(
            &self.pos,
            &mut moves,
            killers,
            tt_move.map(|m| m.key()),
            Some(&self.history),
            false,
        );
        if captures_only {
            moves.retain_mut(|mv| {
                if mv.is_promotion() {
                    return false;
                }
                // TT priority bypasses normal capture scoring, so its SEE can
                // still be missing. It must pass the same non-losing gate.
                let see = mv.see.unwrap_or_else(|| evaluate_capture(&self.pos, mv));
                mv.see = Some(see);
                see >= 0
            });
        }
        let limit = if captures_only {
            audit::PROBCUT_MAX_CAPTURES
        } else {
            audit::MULTICUT_MOVES
        };
        let mut fail_highs = 0;
        let mut searched = 0;
        for mv in &moves {
            if searched >= limit {
                break;
            }
            if mv.is_promotion() {
                continue;
            }
            self.pos.make(mv);
            if self.pos.in_check() {
                self.pos.undo();
                continue;
            }
            searched += 1;
            #[cfg(test)]
            self.audit_probe_trace.push((ply, captures_only, mv.key()));
            let outcome = if captures_only {
                self.quiescence(-threshold, -threshold + 1, ply + 1, 0)
                    .map(|s| -s)
            } else {
                Ok(threshold)
            };
            let qscore = outcome?;
            let score = if qscore >= threshold && qscore.abs() < MATE_THRESHOLD {
                -self.negamax(
                    (depth - 4).max(1),
                    -threshold,
                    -threshold + 1,
                    ply + 1,
                    false,
                    extensions,
                    false,
                )?
            } else {
                qscore
            };
            self.pos.undo();
            if score >= threshold && score.abs() < MATE_THRESHOLD && qscore.abs() < MATE_THRESHOLD {
                if captures_only {
                    self.audit_stats.probcut_cutoffs += 1;
                    return Ok(Some(beta));
                }
                fail_highs += 1;
                if fail_highs >= audit::MULTICUT_REQUIRED {
                    self.audit_stats.multicut_cutoffs += 1;
                    return Ok(Some(beta));
                }
            }
        }
        Ok(None)
    }

    #[allow(clippy::too_many_arguments)]
    fn can_see_prune(
        &self,
        depth: i32,
        alpha: i32,
        beta: i32,
        is_root: bool,
        in_check: bool,
        move_index: i32,
        mv: &JsMove,
        killers: [i32; 2],
    ) -> bool {
        if is_root
            || in_check
            || move_index == 0
            || beta != alpha + 1
            || mv.is_promotion()
            || alpha.abs() >= MATE_THRESHOLD
            || beta.abs() >= MATE_THRESHOLD
        {
            return false;
        }
        if mv.is_capture() {
            if depth > SEE_PRUNE_CAPTURE_MAX_DEPTH {
                return false;
            }
            let see = mv.see.unwrap_or_else(|| evaluate_capture(&self.pos, mv));
            return see < -SEE_PRUNE_CAPTURE_MARGIN * depth;
        }
        if depth > SEE_PRUNE_QUIET_MAX_DEPTH
            || mv.key() == killers[0]
            || mv.key() == killers[1]
            || mv.piece.abs() == KING
            || mv.is_castle()
        {
            return false;
        }
        let threshold = -SEE_PRUNE_QUIET_MARGIN * depth * depth;
        // A quiet move's exchange never loses more than the moved piece (the
        // mover may stop after the first recapture), so when that loss is
        // within the threshold the exchange cannot fall below it.
        if -piece_value(mv.piece) >= threshold {
            debug_assert!(evaluate_move(&self.pos, mv) >= threshold);
            return false;
        }
        evaluate_move(&self.pos, mv) < threshold
    }

    fn quiescence(&mut self, alpha: i32, beta: i32, ply: i32, q_ply: i32) -> Score {
        self.check_deadline()?;
        self.stats.leaf_nodes += 1;
        if self.pos.is_rule_draw() {
            // A mating move ends the game before a draw can be claimed.
            return Ok(if self.pos.in_check() && !self.pos.has_legal_move() {
                -MATE + ply
            } else {
                DRAW
            });
        }
        let alpha_original = alpha;
        let eligible = !self.has_repetition_history()
            && self.pos.piece_count() >= QSEARCH_TT_MIN_NON_KING_PIECES;
        let key = if eligible {
            let context = (q_ply as u64 + 1) | ((u64::from(self.pos.halfmove()) + 1) << 8);
            self.pos.hash() ^ context.wrapping_mul(QSEARCH_TT_HASH_MIX)
        } else {
            0
        };
        if eligible {
            self.stats.qtt_probes += 1;
            if let Some(entry) = self.qtt.probe(key) {
                self.stats.qtt_hits += 1;
                let score = score_from_tt(entry.score, ply);
                match entry.flag {
                    Flag::Exact => {
                        self.stats.qtt_cutoffs += 1;
                        return Ok(score);
                    }
                    Flag::Lower if score >= beta => {
                        self.stats.qtt_cutoffs += 1;
                        return Ok(beta);
                    }
                    Flag::Upper if score <= alpha => {
                        self.stats.qtt_cutoffs += 1;
                        return Ok(alpha);
                    }
                    _ => {}
                }
            }
        }
        let score = self.quiescence_node(alpha, beta, ply, q_ply)?;
        if eligible {
            let flag = if score <= alpha_original {
                Flag::Upper
            } else if score >= beta {
                Flag::Lower
            } else {
                Flag::Exact
            };
            self.qtt.store(key, 0, score_to_tt(score, ply), flag, None);
        }
        Ok(score)
    }

    fn quiescence_node(&mut self, mut alpha: i32, beta: i32, ply: i32, q_ply: i32) -> Score {
        let in_check = self.pos.in_check();
        if !in_check {
            let raw = self.side_eval();
            let stand_pat = self.corrected(raw);
            if stand_pat >= beta {
                return Ok(beta);
            }
            if q_ply >= MAX_Q_PLY
                && self.side_has_only_king_and_pawns()
                && !self.pos.has_legal_move()
            {
                return Ok(DRAW);
            }
            if stand_pat > alpha {
                alpha = stand_pat;
            }
            if q_ply >= MAX_Q_PLY {
                return Ok(alpha);
            }
        }
        let moves = if in_check {
            self.pos.legal_moves()
        } else {
            self.quiescence_moves(q_ply)
        };
        if in_check && moves.is_empty() {
            return Ok(-MATE + ply);
        }
        if !in_check && moves.is_empty() && !self.pos.has_legal_move() {
            return Ok(DRAW);
        }
        if in_check && q_ply >= MAX_Q_PLY {
            return Ok(self.side_eval());
        }
        let (killers, evasion) = if in_check {
            (self.killers_at(ply), true)
        } else {
            ([-1, -1], false)
        };
        let mut picker = StagedPicker::new(moves, killers, None, in_check, evasion);
        loop {
            let current = if in_check {
                self.killers_at(ply)
            } else {
                [-1, -1]
            };
            let Some(mv) = picker.next(&self.pos, current, &self.history) else {
                break;
            };
            if !in_check
                && mv.is_capture()
                && !mv.is_promotion()
                && mv.see.is_some_and(|s| s < QSEARCH_SEE_PRUNE_THRESHOLD)
            {
                if alpha >= beta {
                    return Ok(beta);
                }
                continue;
            }
            self.pos.make(&mv);
            let score = -self.quiescence(-beta, -alpha, ply + 1, q_ply + 1)?;
            self.pos.undo();
            if score >= beta {
                return Ok(beta);
            }
            if score > alpha {
                alpha = score;
            }
        }
        Ok(alpha)
    }

    fn quiescence_moves(&mut self, q_ply: i32) -> Vec<JsMove> {
        if q_ply >= MAX_Q_QUIET_FORCING_PLY {
            return self.pos.legal_captures();
        }
        let (mut captures, candidates) = self.pos.captures_and_quiet_candidates();
        let piece_count = self.pos.piece_count();
        // The forcing quiet moves follow every capture, in generation order.
        for mv in &candidates {
            if mv.is_promotion() {
                captures.push(*mv);
                continue;
            }
            let gives_check = self.pos.quiet_move_gives_check(mv);
            if gives_check
                && !(mv.piece.abs() == QUEEN
                    && (QSEARCH_QUIET_QUEEN_MIN_NON_KING_PIECES
                        ..=QSEARCH_QUIET_QUEEN_MAX_NON_KING_PIECES)
                        .contains(&piece_count))
            {
                captures.push(*mv);
            }
        }
        recycle_moves(candidates);
        captures
    }
}

fn root_tie_preference(mv: &JsMove) -> i32 {
    if mv.is_promotion() {
        4
    } else if mv.is_capture() {
        3
    } else if mv.piece.abs() == KING {
        2
    } else if mv.piece.abs() != PAWN {
        1
    } else {
        0
    }
}

fn is_non_mate_root_plateau(rows: &[RootMove]) -> bool {
    if rows.len() < ROOT_PLATEAU_EARLY_STOP_MIN_TIED_ROWS {
        return false;
    }
    let top = &rows[..ROOT_PLATEAU_EARLY_STOP_MIN_TIED_ROWS];
    let top_score = top[0].score;
    if top_score.abs() >= MATE_THRESHOLD || top.iter().any(|r| r.score.abs() >= MATE_THRESHOLD) {
        return false;
    }
    let band = top[0].score - top[top.len() - 1].score;
    band <= ROOT_PLATEAU_EARLY_STOP_MAX_BAND_CP
        && rows.iter().filter(|r| r.score == top_score).count()
            >= ROOT_PLATEAU_EARLY_STOP_MIN_TIED_ROWS
}

#[cfg(test)]
mod draw_fix_tests {
    use super::*;

    fn search(fen: &str) -> Search {
        Search::new(Pos::from_fen(fen).expect("legal FEN"), 1)
    }

    #[test]
    fn mate_on_halfmove_100_beats_draw_in_main_and_quiescence() {
        let mut s = search("7k/5Q2/6K1/8/8/8/8/8 w - - 99 1");
        s.pos.apply_uci("f7g7").expect("mating move");
        assert_eq!(s.pos.halfmove(), 100);
        assert!(s.pos.in_check());
        assert!(!s.pos.has_legal_move());
        assert_eq!(
            s.negamax(2, -INFINITY, INFINITY, 1, false, 0, false)
                .expect("search completes"),
            -MATE + 1
        );
        assert_eq!(
            s.quiescence(-INFINITY, INFINITY, 1, 0)
                .expect("search completes"),
            -MATE + 1
        );
        assert_eq!(s.best_move(2, &Options::default()).score, MATE);
    }

    #[test]
    fn root_search_finds_mate_at_fifty_move_boundary() {
        for halfmove in [98, 99] {
            for depth in [1, 3] {
                let mut s = search(&format!("7k/5Q2/6K1/8/8/8/8/8 w - - {halfmove} 1"));
                let result = s.best_move(depth, &Options::default());
                assert_eq!(result.score, MATE - 1);
                s.pos.make(&result.best.expect("mate move"));
                assert!(s.pos.in_check() && !s.pos.has_legal_move());
                assert_eq!(s.pos.halfmove(), halfmove + 1);
            }
        }
    }

    #[test]
    fn material_draws_are_zero_in_root_main_and_quiescence() {
        for pieces in ["8", "B7", "N7", "b7", "n7", "B1B5"] {
            for side in ["w", "b"] {
                let mut s = search(&format!("7k/8/8/8/8/8/{pieces}/K7 {side} - - 0 1"));
                assert!(s.pos.insufficient_material(), "{pieces} {side}");
                assert_eq!(
                    s.negamax(2, -INFINITY, INFINITY, 0, false, 0, false)
                        .expect("search completes"),
                    0
                );
                assert_eq!(
                    s.quiescence(-INFINITY, INFINITY, 0, 0)
                        .expect("search completes"),
                    0
                );
                assert_eq!(s.best_move(2, &Options::default()).score, 0);
            }
        }
        let mut same_color = search("7k/8/8/8/8/2b5/8/K3B3 w - - 0 1");
        assert!(same_color.pos.insufficient_material());
        assert_eq!(same_color.best_move(2, &Options::default()).score, 0);
    }

    #[test]
    fn mating_material_is_not_declared_dead() {
        for pieces in ["NN6", "BN6", "B2B4", "P7", "R7", "Q7", "Nn6", "Bb6"] {
            let s = search(&format!("7k/8/8/8/8/8/{pieces}/K7 w - - 0 1"));
            assert!(!s.pos.insufficient_material(), "{pieces}");
        }
    }

    #[test]
    fn nonmate_rule50_still_draws() {
        let mut s = search("7k/8/6K1/8/8/8/8/Q7 b - - 100 1");
        assert!(s.pos.has_legal_move());
        assert_eq!(
            s.negamax(2, -INFINITY, INFINITY, 1, false, 0, false)
                .expect("search completes"),
            0
        );
        assert_eq!(
            s.quiescence(-INFINITY, INFINITY, 1, 0)
                .expect("search completes"),
            0
        );
    }
}

#[cfg(test)]
mod time_manager_v2_tests {
    use super::*;
    use crate::coach2_search::clock::{ClockSession, ClockSettings, GoPlan};

    #[test]
    fn root_effort_and_clock_samples_are_bounded() {
        for (id, fen, fullmove, clock) in [
            (
                "start-10plus01",
                "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
                1.0,
                "go wtime 10000 btime 10000 winc 100 binc 100",
            ),
            (
                "middle-60plus2",
                "r3k2r/pppq1ppp/2npbn2/4p3/2B1P3/2NP1N2/PPPQ1PPP/R3K2R b KQkq - 6 9",
                9.0,
                "go wtime 60000 btime 60000 winc 2000 binc 2000",
            ),
            (
                "ending-120plus1",
                "r2k4/7b/2n5/3K4/1p6/8/1B4B1/8 w - - 2 34",
                34.0,
                "go wtime 120000 btime 120000 winc 1000 binc 1000",
            ),
        ] {
            let pos = Pos::from_fen(fen).unwrap();
            let settings = ClockSettings {
                time_manager_v2: true,
                ..ClockSettings::default()
            };
            let mut clock_session = ClockSession::new(settings);
            let tokens: Vec<&str> = clock.split_whitespace().collect();
            let plan = clock_session.plan(&pos, fullmove, &tokens);
            let GoPlan::Clock {
                hard_ms, soft_ms, ..
            } = plan
            else {
                panic!("expected clock mode")
            };
            let (depth, options) = plan.search(0.0, &settings).unwrap();
            assert!(options.time_manager_v2);
            let mut search = Search::new(pos, 1);
            search.virtual_clock = Some(VirtualClock {
                base_ms: 0.0,
                ms_per_node: 0.01,
            });
            let result = search.best_move(depth, &options);
            assert!(result.best.is_some());
            assert!(!search.time_v2_trace.is_empty());
            for (depth, [share, nodes, falling, soft, hard], visits) in &search.time_v2_trace {
                assert!(*depth >= 3 && *visits > 0);
                assert!((0.0..=1.0).contains(share));
                assert!((0.75 - 1e-12..=1.15 + 1e-12).contains(nodes));
                assert!((1.0..=1.5).contains(falling));
                assert!(*soft >= 0.0 && *soft <= *hard * 0.95);
                println!("TIME_MANAGER_V2_SAMPLE {{\"id\":\"{id}\",\"depth\":{depth},\"initialSoftMs\":{soft_ms},\"hardMs\":{hard},\"share\":{share},\"nodeFactor\":{nodes},\"fallingFactor\":{falling},\"softMs\":{soft},\"rootVisits\":{visits}}}");
            }
            assert!(
                result.elapsed_ms <= hard_ms + 0.01 + 1e-9,
                "{id}: {} > {hard_ms}",
                result.elapsed_ms
            );
            println!("TIME_MANAGER_V2_STOP {{\"id\":\"{id}\",\"hardMs\":{hard_ms},\"elapsedMs\":{},\"depth\":{},\"stop\":\"{}\"}}",
                result.elapsed_ms, result.completed_depth, result.stop_reason);
        }
    }

    #[test]
    fn v2_timeout_is_not_deferred_to_the_next_1024_node_boundary() {
        let mut search = Search::new(Pos::startpos(), 1);
        search.virtual_clock = Some(VirtualClock {
            base_ms: 0.0,
            ms_per_node: 1.0,
        });
        search.deadline = Some(5.0);
        search.stats.nodes = 5;
        assert!(search.check_deadline().is_ok());
        search.time_manager_v2 = true;
        assert!(search.check_deadline().is_err());
    }
}

#[cfg(test)]
mod clock_lead_search_tests {
    use super::*;
    #[test]
    fn option_on_polls_inside_the_unchanged_hard_deadline() {
        let mut search = Search::new(Pos::startpos(), 16);
        search.virtual_clock = Some(VirtualClock {
            base_ms: 0.0,
            ms_per_node: 0.5,
        });
        let options = Options {
            deadline_ms: Some(15.0),
            soft_deadline_ms: Some(5.0),
            clock_lead_extension: true,
            ..Options::default()
        };
        let result = search.best_move(64, &options);
        assert!(result.elapsed_ms <= 16.0, "{result:?}");
        assert_eq!(search.deadline, None);
    }
}

#[cfg(test)]
mod search_audit_tests {
    use super::*;
    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    const CAPTURE: &str = "r3k2r/ppp2ppp/2n5/3q4/3R4/2N5/PPP2PPP/R3K2R w KQkq - 0 12";
    fn search(fen: &str) -> Search {
        Search::new(Pos::from_fen(fen).unwrap(), 1)
    }
    #[test]
    fn existing_qtt_probes_and_stores_and_check_evasions_are_real() {
        let mut s = search(START);
        let hash = s.pos.hash();
        let a = s.quiescence(-INFINITY, INFINITY, 0, 0).unwrap();
        assert!(s.stats.qtt_probes > 0);
        let b = s.quiescence(-INFINITY, INFINITY, 0, 0).unwrap();
        assert_eq!(a, b);
        assert!(s.stats.qtt_hits > 0 && s.stats.qtt_cutoffs > 0);
        assert_eq!(s.pos.hash(), hash);
        let mut s = search("k3r3/8/8/8/8/8/8/4K3 w - - 0 1");
        assert!(s.pos.in_check());
        assert!(s.pos.legal_moves().iter().any(|m| !m.is_capture()));
        let hash = s.pos.hash();
        let score = s.quiescence(-INFINITY, INFINITY, 0, 0).unwrap();
        assert!(score.abs() < MATE_THRESHOLD);
        assert!(s.stats.leaf_nodes > 1);
        assert_eq!(s.pos.hash(), hash);
    }
    #[test]
    fn toggles_clear_score_caches_and_persist_across_position_resets() {
        let mut s = search(START);
        let hash = s.pos.hash();
        s.tt.store(hash, 7, 123, Flag::Exact, None);
        s.qtt.store(hash, 0, 456, Flag::Exact, None);
        let on = AuditOptions {
            probcut: true,
            ..AuditOptions::default()
        };
        s.set_audit_options(on);
        assert!(s.tt.probe(hash).is_none() && s.qtt.probe(hash).is_none());
        s.reset_position(Pos::from_fen(START).unwrap());
        assert_eq!(s.audit_options(), on);
        s.clear_hash();
        s.resize_hash(2);
        assert_eq!(s.audit_options(), on);
        s.set_audit_options(AuditOptions::default());
        assert_eq!(s.audit_options(), AuditOptions::default());
    }
    #[test]
    fn iir_is_selective_and_never_overstates_tt_depth() {
        let mut s = search(START);
        s.set_audit_options(AuditOptions {
            iir: true,
            ..AuditOptions::default()
        });
        s.negamax(6, -2001, -2000, 1, false, 1, true).unwrap();
        assert!(s.audit_stats.iir_reductions > 0);
        let entry = s.tt.probe(s.pos.hash());
        assert!(entry.is_none_or(|e| e.depth <= 5));
        let mut s = search(START);
        s.set_audit_options(AuditOptions {
            iir: true,
            ..AuditOptions::default()
        });
        s.negamax(5, -2001, -2000, 1, false, 1, true).unwrap();
        assert_eq!(s.audit_stats.iir_reductions, 0);
    }
    #[test]
    fn pv_guard_remembers_the_window_before_tt_narrowing() {
        for guard in [false, true] {
            let mut s = search(START);
            s.set_audit_options(AuditOptions {
                iir: true,
                pv_reduction_guard: guard,
                ..AuditOptions::default()
            });
            s.tt.store(s.pos.hash(), 6, -1999, Flag::Upper, None);
            s.negamax(6, -2000, 2000, 1, false, 1, true).unwrap();
            assert_eq!(s.audit_stats.iir_reductions > 0, !guard);
        }
    }
    #[test]
    fn probcut_requires_a_good_nonchecking_capture_and_confirmed_nonmate_bound() {
        let mut s = search(CAPTURE);
        s.set_audit_options(AuditOptions {
            probcut: true,
            ..AuditOptions::default()
        });
        let hash = s.pos.hash();
        assert_eq!(s.negamax(6, -1, 0, 1, false, 1, true).unwrap(), 0);
        assert!(s.audit_stats.probcut_attempts > 0 && s.audit_stats.probcut_cutoffs > 0);
        assert_eq!(s.pos.hash(), hash);
        // A speculative fail high must not be promoted to a full-depth TT bound.
        assert!(s.tt.probe(hash).is_none());
    }
    #[test]
    fn multicut_needs_three_reduced_fail_highs_and_keeps_the_board() {
        let mut s = search(START);
        s.set_audit_options(AuditOptions {
            multi_cut: true,
            ..AuditOptions::default()
        });
        let hash = s.pos.hash();
        assert_eq!(
            s.audit_probe(7, -2000, 1, 1, false, None).unwrap(),
            Some(-2000)
        );
        assert!(s.audit_stats.multicut_attempts > 0 && s.audit_stats.multicut_cutoffs > 0);
        assert_eq!(s.pos.hash(), hash);
        assert!(s.tt.probe(hash).is_none());
    }
    #[test]
    fn pruning_never_probes_pv_checks_repetition_low_material_or_mate_windows() {
        let options = AuditOptions {
            probcut: true,
            multi_cut: true,
            ..AuditOptions::default()
        };
        for (fen, alpha, beta) in [
            (START, -2000, 2000),
            ("k3r3/8/8/8/8/8/8/4K3 w - - 0 1", -1001, -1000),
            ("4k2r/8/8/8/8/8/8/R3K3 w - - 0 1", -1001, -1000),
            (START, MATE_THRESHOLD, MATE_THRESHOLD + 1),
        ] {
            let mut s = search(fen);
            s.set_audit_options(options);
            s.negamax(7, alpha, beta, 1, false, 1, true).unwrap();
            // The current node is guarded; descendants may independently qualify.
            // Pure PruneGate tests separately isolate every current-node guard.
            assert_eq!(s.pos.hash(), Pos::from_fen(fen).unwrap().hash());
        }
        let mut s = search(START);
        for mv in ["g1f3", "g8f6", "f3g1", "f6g8"] {
            s.pos.apply_uci(mv).unwrap();
        }
        s.set_audit_options(options);
        // Existing repetition rule guards both TT and the new speculative parent probes.
        assert!(s.has_repetition_history());
        s.negamax(7, -2001, -2000, 1, false, 1, false).unwrap();
        assert_eq!(s.pos.hash(), Pos::from_fen(START).unwrap().hash());
    }
    #[test]
    fn timeout_recovers_board_and_probe_policy_state() {
        let mut s = search(CAPTURE);
        s.set_audit_options(AuditOptions {
            probcut: true,
            ..AuditOptions::default()
        });
        let checkpoint = s.pos.clone();
        s.virtual_clock = Some(VirtualClock {
            base_ms: 0.0,
            ms_per_node: 1.0,
        });
        s.deadline = Some(0.5);
        s.time_manager_v2 = true;
        assert!(s.audit_probe(6, 0, 1, 1, true, None).is_err());
        assert_eq!(s.audit_probe_nesting, 0);
        assert_eq!(s.audit_stats.probcut_attempts, 1);
        assert!(!s.audit_probe_trace.is_empty());
        // Same recovery boundary used by interrupted root iterations.
        s.recover(&checkpoint);
        assert_eq!(s.pos.hash(), checkpoint.hash());
        assert_eq!(s.pos.halfmove(), checkpoint.halfmove());
    }
    #[test]
    fn null_move_gets_first_chance_before_speculative_probes() {
        let mut s = search(START);
        s.set_audit_options(AuditOptions {
            probcut: true,
            multi_cut: true,
            ..AuditOptions::default()
        });
        let hash = s.pos.hash();
        assert_eq!(s.negamax(7, -401, -400, 1, false, 1, true).unwrap(), -400);
        assert!(s.stats.null_cutoffs > 0);
        assert_eq!(s.audit_stats.probcut_attempts, 0);
        assert_eq!(s.audit_stats.multicut_attempts, 0);
        assert!(s.tt.probe(hash).is_none());
    }
    fn legal(s: &Search, text: &str) -> JsMove {
        s.pos
            .legal_moves()
            .into_iter()
            .find(|m| m.uci() == text)
            .expect("legal test move")
    }
    #[test]
    fn probe_order_uses_node_tt_move_killers_and_keeps_parent_tt_sentinel() {
        let mut s = search(START);
        let tt = legal(&s, "a2a3");
        let killer = legal(&s, "g1f3");
        s.killers.resize(2, [-1, -1]);
        s.killers[1] = [killer.key(), -1];
        let hash = s.pos.hash();
        s.tt.store(hash, 0, 123, Flag::Upper, Some(tt));
        assert_eq!(
            s.audit_probe(7, 20000, 1, 1, false, Some(tt)).unwrap(),
            None
        );
        let tried: Vec<_> = s
            .audit_probe_trace
            .iter()
            .filter(|x| x.0 == 1)
            .map(|x| x.2)
            .collect();
        assert_eq!(tried.len(), audit::MULTICUT_MOVES);
        assert_eq!(&tried[..2], &[tt.key(), killer.key()]);
        let kept = s.tt.probe(hash).expect("parent TT sentinel survived");
        assert_eq!(
            (kept.depth, kept.score, kept.flag, kept.mv.map(|m| m.key())),
            (0, 123, Flag::Upper, Some(tt.key()))
        );

        let mut s = search(CAPTURE);
        let tt = legal(&s, "c3d5");
        assert!(tt.see.is_none()); // TT scoring itself does not populate SEE.
        assert!(evaluate_capture(&s.pos, &tt) >= 0);
        let hash = s.pos.hash();
        s.tt.store(hash, 0, 321, Flag::Upper, Some(tt));
        assert_eq!(s.audit_probe(6, 20000, 1, 1, true, Some(tt)).unwrap(), None);
        assert_eq!(s.audit_probe_trace[0].2, tt.key());
        let kept =
            s.tt.probe(hash)
                .expect("capture probe kept parent TT sentinel");
        assert_eq!(
            (kept.depth, kept.score, kept.flag, kept.mv.map(|m| m.key())),
            (0, 321, Flag::Upper, Some(tt.key()))
        );
    }
    #[test]
    fn a_losing_capture_tt_move_is_not_a_probcut_candidate() {
        let mut s = search("3rk3/8/8/3p4/8/5Q2/8/4K3 w - - 0 1");
        let tt = legal(&s, "f3d5");
        assert!(evaluate_capture(&s.pos, &tt) < 0);
        s.audit_probe(6, 20000, 1, 1, true, Some(tt)).unwrap();
        assert!(s.audit_probe_trace.iter().all(|x| x.2 != tt.key()));
    }
    #[test]
    fn checking_tt_moves_do_not_consume_either_probe_limit() {
        let fen = "k7/8/qqqqqqqq/3P4/1NNNNNN1/8/6PP/7K w - - 0 1";
        for (captures, limit, depth) in [
            (true, audit::PROBCUT_MAX_CAPTURES, 6),
            (false, audit::MULTICUT_MOVES, 7),
        ] {
            let mut s = search(fen);
            let tt = legal(&s, "c4b6");
            assert!(evaluate_capture(&s.pos, &tt) >= 0);
            s.pos.make(&tt);
            assert!(s.pos.in_check());
            s.pos.undo();
            let hash = s.pos.hash();
            assert_eq!(
                s.audit_probe(depth, 20000, 1, 1, captures, Some(tt))
                    .unwrap(),
                None
            );
            let tried: Vec<_> = s
                .audit_probe_trace
                .iter()
                .filter(|x| x.0 == 1)
                .map(|x| x.2)
                .collect();
            assert_eq!(tried.len(), limit);
            assert!(!tried.contains(&tt.key()));
            for key in tried {
                let mv = s
                    .pos
                    .legal_moves()
                    .into_iter()
                    .find(|m| m.key() == key)
                    .unwrap();
                s.pos.make(&mv);
                assert!(!s.pos.in_check());
                s.pos.undo();
            }
            assert_eq!(s.pos.hash(), hash);
            assert!(s.tt.probe(hash).is_none());
        }
    }
    #[test]
    fn explicit_off_returns_to_default_search_observables() {
        let mut fresh = search(START);
        let a = fresh.best_move(4, &Options::default());
        let mut toggled = search(START);
        toggled.set_audit_options(AuditOptions {
            improving_lmr: true,
            improving_lmr_both: true,
            improving_margins: true,
            iir: true,
            probcut: true,
            multi_cut: true,
            pv_reduction_guard: true,
            quiet_pruning_guard: true,
        });
        toggled.best_move(3, &Options::default());
        toggled.set_audit_options(AuditOptions::default());
        toggled.reset_position(Pos::from_fen(START).unwrap());
        let b = toggled.best_move(4, &Options::default());
        assert_eq!(a.score, b.score);
        assert_eq!(a.stats.nodes, b.stats.nodes);
        assert_eq!(a.best.map(|m| m.uci()), b.best.map(|m| m.uci()));
        assert_eq!(
            a.pv.iter().map(|m| m.uci()).collect::<Vec<_>>(),
            b.pv.iter().map(|m| m.uci()).collect::<Vec<_>>()
        );
    }
}
