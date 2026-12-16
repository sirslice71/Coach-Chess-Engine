#[cfg(any(feature = "quiet-history", test))]
use crate::history::QuietHistory;
#[cfg(any(feature = "lazy-ordering", test))]
use crate::picker::LazyMovePicker;
#[cfg(all(not(feature = "reference-ordering"), not(feature = "packed-ordering")))]
use crate::position::MAX_MOVES;
use crate::position::{
    evaluate, insufficient_material, is_tactical, repetition_key, MoveList, Position,
};
use cozy_chess::{Board, Move, Piece};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

pub const MATE: i32 = 30_000;
pub const MATE_THRESHOLD: i32 = 29_000;
pub const MAX_PLY: usize = 96;
const INF: i32 = 32_000;
#[cfg(any(feature = "aspiration", test))]
const ASPIRATION_START_DEPTH: u8 = 5;
#[cfg(any(feature = "aspiration", test))]
const ASPIRATION_HALF_WIDTH: i32 = 25;

#[derive(Clone)]
pub struct Limits {
    pub depth: u8,
    pub nodes: Option<u64>,
    pub hard_time: Option<Duration>,
    pub soft_time: Option<Duration>,
    pub root_moves: Option<Vec<Move>>,
    pub wait_for_stop: bool,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            depth: 64,
            nodes: None,
            hard_time: None,
            soft_time: None,
            root_moves: None,
            wait_for_stop: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SearchInfo {
    pub depth: u8,
    pub score: i32,
    pub nodes: u64,
    pub elapsed: Duration,
    pub pv: Vec<Move>,
}

#[derive(Clone, Debug)]
pub struct SearchResult {
    pub best_move: Option<Move>,
    pub score: i32,
    pub depth: u8,
    pub nodes: u64,
    pub elapsed: Duration,
    pub pv: Vec<Move>,
}

#[derive(Clone, Debug, Default)]
pub struct SearchProfile {
    pub generation_calls: u64,
    pub evaluation_calls: u64,
    pub ordering_calls: u64,
    pub ordering_keys: u64,
    pub generated_moves: u64,
    pub quiescence_nodes: u64,
    pub tt_hits: u64,
    pub tt_cutoffs: u64,
    pub pvs_scouts: u64,
    pub pvs_researches: u64,
    pub pvs_root_scouts: u64,
    pub pvs_root_researches: u64,
    pub quiet_history_rewards: u64,
    pub quiet_history_penalties: u64,
    pub lazy_ordering_nodes: u64,
    pub lazy_ordering_picks: u64,
    pub lazy_ordering_comparisons: u64,
    pub lazy_unselected_moves: u64,
    pub generation_ns: u128,
    pub evaluation_ns: u128,
    pub ordering_ns: u128,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuiescenceProfile {
    pub buffered_moves: u64,
    pub q_legal_probes: u64,
    pub q_filter_checks: u64,
    pub q_filter_batches: u64,
    pub q_source_masks: u64,
    pub q_source_attack_calls: u64,
    pub q_source_candidates: u64,
    pub q_source_empty: u64,
    pub q_pawn_maps: u64,
    pub q_pawn_origins: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EvaluationProfile {
    pub computations: u64,
    pub cache_hits: u64,
    pub cache_misses: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AspirationProfile {
    pub direct_requests: u64,
    pub direct_interruptions: u64,
    pub narrow_attempts: u64,
    pub narrow_interruptions: u64,
    pub window_successes: u64,
    pub fail_lows: u64,
    pub fail_highs: u64,
    pub full_researches: u64,
    pub research_interruptions: u64,
    pub reported_iterations: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OrderingScratchProfile {
    pub sorts: u64,
    pub small_sorts: u64,
    pub large_sorts: u64,
    pub moves: u64,
    pub small_moves: u64,
    pub large_moves: u64,
    pub logical_scratch_slots: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OrderingOpportunityProfile {
    pub main_sorts: u64,
    pub main_moves: u64,
    pub tt_first_eligible: u64,
    pub tt_first_cutoffs: u64,
    pub tt_first_tail_keys: u64,
    pub root_eligible: u64,
    pub root_cutoffs: u64,
    pub root_tail_keys: u64,
    pub null_eligible: u64,
    pub null_cutoffs: u64,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Bound {
    #[default]
    Empty,
    Exact,
    Lower,
    Upper,
}

#[cfg(not(feature = "tt-compact"))]
type StoredTtScore = i32;
#[cfg(feature = "tt-compact")]
type StoredTtScore = i16;

#[derive(Clone, Copy, Default)]
struct EntryData<Score> {
    key: u64,
    score: Score,
    depth: u8,
    bound: Bound,
    best: Option<Move>,
}

type Entry = EntryData<StoredTtScore>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TtTableInfo {
    pub entries: u64,
    pub entry_bytes: u64,
    pub reference_entry_bytes: u64,
    pub table_bytes: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TtProfile {
    pub probes: u64,
    pub empty: u64,
    pub collisions: u64,
    pub root_hits: u64,
    pub depth_rejected: u64,
    pub exact_cutoffs: u64,
    pub lower_cutoffs: u64,
    pub upper_cutoffs: u64,
    pub bound_rejected: u64,
    pub stores: u64,
    pub empty_stores: u64,
    pub same_key_stores: u64,
    pub collision_stores: u64,
}

#[cfg(any(feature = "profile", test))]
impl TtProfile {
    fn record_probe(&mut self, entry: Entry, key: u64, depth: u8, ply: usize, window: (i32, i32)) {
        self.probes += 1;
        if entry.bound == Bound::Empty {
            self.empty += 1;
            return;
        }
        if entry.key != key {
            self.collisions += 1;
            return;
        }
        if ply == 0 {
            self.root_hits += 1;
            return;
        }
        if entry.depth < depth {
            self.depth_rejected += 1;
            return;
        }
        let score = score_from_tt(tt_decode_score(entry.score), ply);
        match entry.bound {
            Bound::Exact => self.exact_cutoffs += 1,
            Bound::Lower if score >= window.1 => self.lower_cutoffs += 1,
            Bound::Upper if score <= window.0 => self.upper_cutoffs += 1,
            _ => self.bound_rejected += 1,
        }
    }

    fn record_store(&mut self, previous: Entry, key: u64) {
        self.stores += 1;
        if previous.bound == Bound::Empty {
            self.empty_stores += 1;
        } else if previous.key == key {
            self.same_key_stores += 1;
        } else {
            self.collision_stores += 1;
        }
    }
}

#[derive(Debug)]
struct Interrupted;

pub struct Searcher {
    #[cfg(all(feature = "profile", not(feature = "reference-ordering")))]
    ordering_opportunities: OrderingOpportunityProfile,
    #[cfg(all(
        feature = "packed-ordering",
        feature = "profile",
        not(feature = "reference-ordering")
    ))]
    scratch_profile: OrderingScratchProfile,
    table: Vec<Entry>,
    #[cfg(all(feature = "aspiration", feature = "profile"))]
    aspiration_profile: AspirationProfile,
    #[cfg(feature = "static-eval-cache")]
    eval_cache: crate::eval_cache::EvalCache,
    #[cfg(all(feature = "static-eval-cache", feature = "profile"))]
    eval_profile: EvaluationProfile,
    stop: Arc<AtomicBool>,
    limits: Limits,
    started: Instant,
    nodes: u64,
    keys: Vec<u64>,
    pv: Vec<[Option<Move>; MAX_PLY]>,
    pv_len: [usize; MAX_PLY],
    root_best: Option<Move>,
    profile: SearchProfile,
    #[cfg(feature = "profile")]
    q_profile: QuiescenceProfile,
    #[cfg(feature = "profile")]
    tt_profile: TtProfile,
    #[cfg(any(feature = "quiet-history", test))]
    quiet_history: QuietHistory,
}

impl Searcher {
    pub fn new(hash_mb: usize) -> Self {
        let entries = tt_entry_count(hash_mb);
        Self {
            table: vec![Entry::default(); entries],
            #[cfg(all(feature = "profile", not(feature = "reference-ordering")))]
            ordering_opportunities: OrderingOpportunityProfile::default(),
            #[cfg(all(
                feature = "packed-ordering",
                feature = "profile",
                not(feature = "reference-ordering")
            ))]
            scratch_profile: OrderingScratchProfile::default(),
            #[cfg(all(feature = "aspiration", feature = "profile"))]
            aspiration_profile: AspirationProfile::default(),
            #[cfg(feature = "static-eval-cache")]
            eval_cache: crate::eval_cache::EvalCache::new(),
            #[cfg(all(feature = "static-eval-cache", feature = "profile"))]
            eval_profile: EvaluationProfile::default(),
            stop: Arc::new(AtomicBool::new(false)),
            limits: Limits::default(),
            started: Instant::now(),
            nodes: 0,
            keys: Vec::new(),
            pv: vec![[None; MAX_PLY]; MAX_PLY],
            pv_len: [0; MAX_PLY],
            root_best: None,
            profile: SearchProfile::default(),
            #[cfg(feature = "profile")]
            q_profile: QuiescenceProfile::default(),
            #[cfg(feature = "profile")]
            tt_profile: TtProfile::default(),
            #[cfg(any(feature = "quiet-history", test))]
            quiet_history: QuietHistory::default(),
        }
    }

    pub fn clear(&mut self) {
        self.table.fill(Entry::default());
        #[cfg(all(feature = "profile", not(feature = "reference-ordering")))]
        {
            self.ordering_opportunities = OrderingOpportunityProfile::default();
        }
        #[cfg(all(
            feature = "packed-ordering",
            feature = "profile",
            not(feature = "reference-ordering")
        ))]
        {
            self.scratch_profile = OrderingScratchProfile::default();
        }
        #[cfg(feature = "static-eval-cache")]
        self.eval_cache.clear();
        #[cfg(any(feature = "quiet-history", test))]
        self.quiet_history.clear();
    }

    pub fn profile(&self) -> &SearchProfile {
        &self.profile
    }

    pub fn quiescence_profile(&self) -> QuiescenceProfile {
        #[cfg(feature = "profile")]
        {
            self.q_profile
        }
        #[cfg(not(feature = "profile"))]
        {
            QuiescenceProfile::default()
        }
    }

    pub fn ordering_opportunity_profile(&self) -> OrderingOpportunityProfile {
        #[cfg(all(feature = "profile", not(feature = "reference-ordering")))]
        {
            self.ordering_opportunities
        }
        #[cfg(not(all(feature = "profile", not(feature = "reference-ordering"))))]
        {
            OrderingOpportunityProfile::default()
        }
    }

    pub fn tt_table_info(&self) -> TtTableInfo {
        debug_assert_eq!(self.table.capacity(), self.table.len());
        TtTableInfo {
            entries: self.table.len() as u64,
            entry_bytes: std::mem::size_of::<Entry>() as u64,
            reference_entry_bytes: std::mem::size_of::<EntryData<i32>>() as u64,
            table_bytes: (self.table.capacity() * std::mem::size_of::<Entry>()) as u64,
        }
    }

    pub fn tt_profile(&self) -> TtProfile {
        #[cfg(feature = "profile")]
        {
            self.tt_profile
        }
        #[cfg(not(feature = "profile"))]
        {
            TtProfile::default()
        }
    }

    pub fn evaluation_profile(&self) -> EvaluationProfile {
        #[cfg(all(feature = "static-eval-cache", feature = "profile"))]
        {
            self.eval_profile
        }
        #[cfg(not(all(feature = "static-eval-cache", feature = "profile")))]
        {
            EvaluationProfile {
                computations: self.profile.evaluation_calls,
                ..EvaluationProfile::default()
            }
        }
    }

    pub fn evaluation_cache_bytes(&self) -> usize {
        #[cfg(feature = "static-eval-cache")]
        {
            self.eval_cache.allocated_bytes()
        }
        #[cfg(not(feature = "static-eval-cache"))]
        {
            0
        }
    }

    pub fn aspiration_profile(&self) -> AspirationProfile {
        #[cfg(all(feature = "aspiration", feature = "profile"))]
        {
            self.aspiration_profile
        }
        #[cfg(not(all(feature = "aspiration", feature = "profile")))]
        {
            AspirationProfile::default()
        }
    }

    pub fn ordering_scratch_profile(&self) -> OrderingScratchProfile {
        #[cfg(all(
            feature = "packed-ordering",
            feature = "profile",
            not(feature = "reference-ordering")
        ))]
        {
            self.scratch_profile
        }
        #[cfg(not(all(
            feature = "packed-ordering",
            feature = "profile",
            not(feature = "reference-ordering")
        )))]
        {
            OrderingScratchProfile::default()
        }
    }

    #[cfg(all(
        feature = "packed-ordering",
        feature = "profile",
        not(feature = "reference-ordering")
    ))]
    fn record_ordering_scratch(&mut self, len: usize) {
        if len < 2 {
            return;
        }
        let capacity = packed_scratch_capacity(len);
        let profile = &mut self.scratch_profile;
        profile.sorts += 1;
        profile.moves += len as u64;
        profile.logical_scratch_slots += capacity as u64;
        if capacity == 16 {
            profile.small_sorts += 1;
            profile.small_moves += len as u64;
        } else {
            profile.large_sorts += 1;
            profile.large_moves += len as u64;
        }
    }

    fn generate(&mut self, board: &Board) -> MoveList {
        #[cfg(feature = "profile")]
        let start = Instant::now();
        let moves = MoveList::new(board);
        #[cfg(feature = "profile")]
        {
            self.profile.generation_calls += 1;
            self.profile.generated_moves += moves.len() as u64;
            self.q_profile.buffered_moves += moves.len() as u64;
            self.profile.generation_ns += start.elapsed().as_nanos();
        }
        moves
    }

    #[cfg(any(feature = "q-legal-probe", test))]
    fn q_legal_probe(&mut self, board: &Board) -> bool {
        #[cfg(feature = "profile")]
        let start = Instant::now();
        #[cfg(feature = "profile")]
        let mut generated = 0;
        let mut found = false;
        board.generate_moves(|batch| {
            #[cfg(feature = "profile")]
            {
                generated += batch.len() as u64;
            }
            found = batch.into_iter().next().is_some();
            found
        });
        #[cfg(feature = "profile")]
        {
            self.profile.generation_calls += 1;
            self.profile.generated_moves += generated;
            self.q_profile.q_legal_probes += 1;
            self.profile.generation_ns += start.elapsed().as_nanos();
        }
        found
    }

    #[cfg(any(not(feature = "q-batch-filter"), test))]
    #[cfg(any(feature = "q-legal-probe", test))]
    fn generate_q_tactical(&mut self, board: &Board) -> MoveList {
        #[cfg(feature = "profile")]
        let start = Instant::now();
        #[cfg(feature = "profile")]
        let mut generated = 0;
        let mut moves = MoveList::empty();
        board.generate_moves(|batch| {
            #[cfg(feature = "profile")]
            {
                generated += batch.len() as u64;
                self.q_profile.q_filter_batches += 1;
            }
            for mv in batch {
                #[cfg(feature = "profile")]
                {
                    self.q_profile.q_filter_checks += 1;
                }
                if is_tactical(board, mv) {
                    moves.push(mv);
                }
            }
            false
        });
        #[cfg(feature = "profile")]
        {
            self.profile.generation_calls += 1;
            self.profile.generated_moves += generated;
            self.q_profile.buffered_moves += moves.len() as u64;
            self.profile.generation_ns += start.elapsed().as_nanos();
        }
        moves
    }

    #[cfg(any(not(feature = "q-source-mask"), test))]
    #[cfg(any(feature = "q-batch-filter", test))]
    fn generate_q_tactical_batched(&mut self, board: &Board) -> MoveList {
        #[cfg(feature = "profile")]
        let start = Instant::now();
        #[cfg(feature = "profile")]
        let mut generated = 0;
        let captures = board.colors(!board.side_to_move());
        let pawns = board.pieces(Piece::Pawn);
        let promotion_rank = cozy_chess::Rank::Seventh.relative_to(board.side_to_move());
        let mut moves = MoveList::empty();
        board.generate_moves(|mut batch| {
            #[cfg(feature = "profile")]
            {
                generated += batch.len() as u64;
                self.q_profile.q_filter_batches += 1;
            }
            if pawns.has(batch.from) {
                // All legal off-file pawn moves are captures, including en-passant.
                if batch.from.rank() != promotion_rank {
                    batch.to &= !batch.from.file().bitboard();
                }
            } else {
                batch.to &= captures;
            }
            for mv in batch {
                moves.push(mv);
            }
            false
        });
        #[cfg(feature = "profile")]
        {
            self.profile.generation_calls += 1;
            self.profile.generated_moves += generated;
            self.q_profile.buffered_moves += moves.len() as u64;
            self.profile.generation_ns += start.elapsed().as_nanos();
        }
        moves
    }

    #[cfg(any(feature = "q-source-mask", test))]
    #[cfg(not(feature = "q-pawn-source"))]
    fn q_tactical_sources(&mut self, board: &Board) -> cozy_chess::BitBoard {
        #[cfg(feature = "profile")]
        {
            self.q_profile.q_source_masks += 1;
        }
        let color = board.side_to_move();
        let targets = board.colors(!color);
        let blockers = board.occupied();
        let pawns = board.colored_pieces(color, Piece::Pawn);
        let mut sources = pawns & cozy_chess::Rank::Seventh.relative_to(color).bitboard();
        if board.en_passant().is_some() {
            sources |= pawns;
        }
        for from in pawns & !sources {
            #[cfg(feature = "profile")]
            {
                self.q_profile.q_source_attack_calls += 1;
            }
            if !(cozy_chess::get_pawn_attacks(from, color) & targets).is_empty() {
                sources |= from.bitboard();
            }
        }
        for piece in [
            Piece::Knight,
            Piece::Bishop,
            Piece::Rook,
            Piece::Queen,
            Piece::King,
        ] {
            for from in board.colored_pieces(color, piece) {
                #[cfg(feature = "profile")]
                {
                    self.q_profile.q_source_attack_calls += 1 + u64::from(piece == Piece::Queen);
                }
                let attacks = match piece {
                    Piece::Knight => cozy_chess::get_knight_moves(from),
                    Piece::Bishop => cozy_chess::get_bishop_moves(from, blockers),
                    Piece::Rook => cozy_chess::get_rook_moves(from, blockers),
                    Piece::Queen => {
                        cozy_chess::get_bishop_moves(from, blockers)
                            | cozy_chess::get_rook_moves(from, blockers)
                    }
                    Piece::King => cozy_chess::get_king_moves(from),
                    Piece::Pawn => unreachable!("pawns handled separately"),
                };
                if !(attacks & targets).is_empty() {
                    sources |= from.bitboard();
                }
            }
        }
        #[cfg(feature = "profile")]
        {
            self.q_profile.q_source_candidates += sources.len() as u64;
        }
        sources
    }

    #[cfg(feature = "q-pawn-source")]
    fn q_tactical_sources(&mut self, board: &Board) -> cozy_chess::BitBoard {
        #[cfg(feature = "profile")]
        {
            self.q_profile.q_source_masks += 1;
        }
        let color = board.side_to_move();
        let targets = board.colors(!color);
        let blockers = board.occupied();
        let pawns = board.colored_pieces(color, Piece::Pawn);
        let mut sources = pawns & cozy_chess::Rank::Seventh.relative_to(color).bitboard();
        if board.en_passant().is_some() {
            sources |= pawns;
        }
        let remaining = pawns & !sources;
        if !remaining.is_empty() {
            #[cfg(feature = "profile")]
            {
                self.q_profile.q_pawn_maps += 1;
                self.q_profile.q_pawn_origins += remaining.len() as u64;
            }
            sources |= pawn_capture_sources(remaining, targets, color);
        }
        for piece in [
            Piece::Knight,
            Piece::Bishop,
            Piece::Rook,
            Piece::Queen,
            Piece::King,
        ] {
            for from in board.colored_pieces(color, piece) {
                #[cfg(feature = "profile")]
                {
                    self.q_profile.q_source_attack_calls += 1 + u64::from(piece == Piece::Queen);
                }
                let attacks = match piece {
                    Piece::Knight => cozy_chess::get_knight_moves(from),
                    Piece::Bishop => cozy_chess::get_bishop_moves(from, blockers),
                    Piece::Rook => cozy_chess::get_rook_moves(from, blockers),
                    Piece::Queen => {
                        cozy_chess::get_bishop_moves(from, blockers)
                            | cozy_chess::get_rook_moves(from, blockers)
                    }
                    Piece::King => cozy_chess::get_king_moves(from),
                    Piece::Pawn => unreachable!("pawns handled separately"),
                };
                if !(attacks & targets).is_empty() {
                    sources |= from.bitboard();
                }
            }
        }
        #[cfg(feature = "profile")]
        {
            self.q_profile.q_source_candidates += sources.len() as u64;
        }
        sources
    }

    #[cfg(test)]
    fn q_tactical_sources_loop_reference(&mut self, board: &Board) -> cozy_chess::BitBoard {
        #[cfg(feature = "profile")]
        {
            self.q_profile.q_source_masks += 1;
        }
        let color = board.side_to_move();
        let targets = board.colors(!color);
        let blockers = board.occupied();
        let pawns = board.colored_pieces(color, Piece::Pawn);
        let mut sources = pawns & cozy_chess::Rank::Seventh.relative_to(color).bitboard();
        if board.en_passant().is_some() {
            sources |= pawns;
        }
        for from in pawns & !sources {
            #[cfg(feature = "profile")]
            {
                self.q_profile.q_source_attack_calls += 1;
            }
            if !(cozy_chess::get_pawn_attacks(from, color) & targets).is_empty() {
                sources |= from.bitboard();
            }
        }
        for piece in [
            Piece::Knight,
            Piece::Bishop,
            Piece::Rook,
            Piece::Queen,
            Piece::King,
        ] {
            for from in board.colored_pieces(color, piece) {
                #[cfg(feature = "profile")]
                {
                    self.q_profile.q_source_attack_calls += 1 + u64::from(piece == Piece::Queen);
                }
                let attacks = match piece {
                    Piece::Knight => cozy_chess::get_knight_moves(from),
                    Piece::Bishop => cozy_chess::get_bishop_moves(from, blockers),
                    Piece::Rook => cozy_chess::get_rook_moves(from, blockers),
                    Piece::Queen => {
                        cozy_chess::get_bishop_moves(from, blockers)
                            | cozy_chess::get_rook_moves(from, blockers)
                    }
                    Piece::King => cozy_chess::get_king_moves(from),
                    Piece::Pawn => unreachable!("pawns handled separately"),
                };
                if !(attacks & targets).is_empty() {
                    sources |= from.bitboard();
                }
            }
        }
        #[cfg(feature = "profile")]
        {
            self.q_profile.q_source_candidates += sources.len() as u64;
        }
        sources
    }

    #[cfg(any(feature = "q-source-mask", test))]
    fn generate_q_tactical_sourced(&mut self, board: &Board) -> MoveList {
        #[cfg(feature = "profile")]
        let start = Instant::now();
        let sources = self.q_tactical_sources(board);
        let mut moves = MoveList::empty();
        if sources.is_empty() {
            #[cfg(feature = "profile")]
            {
                self.q_profile.q_source_empty += 1;
                self.profile.generation_ns += start.elapsed().as_nanos();
            }
            return moves;
        }
        #[cfg(feature = "profile")]
        let mut generated = 0;
        let captures = board.colors(!board.side_to_move());
        let pawns = board.pieces(Piece::Pawn);
        let promotion_rank = cozy_chess::Rank::Seventh.relative_to(board.side_to_move());
        // Geometry only chooses an overinclusive source set; the library owns legality.
        board.generate_moves_for(sources, |mut batch| {
            #[cfg(feature = "profile")]
            {
                generated += batch.len() as u64;
                self.q_profile.q_filter_batches += 1;
            }
            if pawns.has(batch.from) {
                if batch.from.rank() != promotion_rank {
                    batch.to &= !batch.from.file().bitboard();
                }
            } else {
                batch.to &= captures;
            }
            for mv in batch {
                moves.push(mv);
            }
            false
        });
        #[cfg(feature = "profile")]
        {
            self.profile.generation_calls += 1;
            self.profile.generated_moves += generated;
            self.q_profile.buffered_moves += moves.len() as u64;
            self.profile.generation_ns += start.elapsed().as_nanos();
        }
        moves
    }

    #[cfg(not(feature = "static-eval-cache"))]
    fn static_eval(&mut self, board: &Board) -> i32 {
        #[cfg(feature = "profile")]
        let start = Instant::now();
        let score = evaluate(board);
        #[cfg(feature = "profile")]
        {
            self.profile.evaluation_calls += 1;
            self.profile.evaluation_ns += start.elapsed().as_nanos();
        }
        score
    }

    #[cfg(feature = "static-eval-cache")]
    fn static_eval(&mut self, board: &Board) -> i32 {
        #[cfg(feature = "profile")]
        let start = Instant::now();
        let score = if let Some(score) = self.eval_cache.get(board) {
            #[cfg(feature = "profile")]
            {
                self.eval_profile.cache_hits += 1;
            }
            score
        } else {
            let score = evaluate(board);
            self.eval_cache.insert(board, score);
            #[cfg(feature = "profile")]
            {
                self.eval_profile.computations += 1;
                self.eval_profile.cache_misses += 1;
            }
            score
        };
        #[cfg(feature = "profile")]
        {
            self.profile.evaluation_calls += 1;
            self.profile.evaluation_ns += start.elapsed().as_nanos();
        }
        score
    }

    fn order(&mut self, board: &Board, moves: &mut MoveList, tt_move: Option<Move>) {
        #[cfg(feature = "profile")]
        let start = Instant::now();
        let _keys = order_moves(board, moves, tt_move);
        #[cfg(all(
            feature = "packed-ordering",
            feature = "profile",
            not(feature = "reference-ordering")
        ))]
        self.record_ordering_scratch(moves.len());
        #[cfg(feature = "profile")]
        {
            self.profile.ordering_calls += 1;
            self.profile.ordering_keys += _keys;
            self.profile.ordering_ns += start.elapsed().as_nanos();
        }
    }

    fn order_main<const HISTORY: bool>(
        &mut self,
        board: &Board,
        moves: &mut MoveList,
        tt_move: Option<Move>,
    ) {
        #[cfg(any(feature = "quiet-history", test))]
        if HISTORY {
            #[cfg(feature = "profile")]
            let start = Instant::now();
            let _keys = order_moves_with_history(board, moves, tt_move, &self.quiet_history);
            #[cfg(all(
                feature = "packed-ordering",
                feature = "profile",
                not(feature = "reference-ordering")
            ))]
            self.record_ordering_scratch(moves.len());
            #[cfg(feature = "profile")]
            {
                self.profile.ordering_calls += 1;
                self.profile.ordering_keys += _keys;
                self.profile.ordering_ns += start.elapsed().as_nanos();
            }
            return;
        }
        self.order(board, moves, tt_move);
    }

    #[cfg(any(feature = "lazy-ordering", test))]
    fn prepare_lazy_main<const HISTORY: bool>(
        &mut self,
        board: &Board,
        moves: &MoveList,
        tt_move: Option<Move>,
    ) -> LazyMovePicker {
        #[cfg(feature = "profile")]
        let start = Instant::now();
        let mut picker = LazyMovePicker::new(moves.as_slice(), |mv| {
            #[cfg(any(feature = "quiet-history", test))]
            if HISTORY {
                return quiet_history_key(board, mv, tt_move, &self.quiet_history);
            }
            let base = ordering_key(board, mv, tt_move);
            (base.0, 0, base.1, base.2, base.3)
        })
        .expect("main search has at least one legal move");
        let _comparisons = picker.take_comparisons();
        #[cfg(feature = "profile")]
        {
            self.profile.ordering_calls += 1;
            self.profile.ordering_keys += if moves.len() >= 2 {
                moves.len() as u64
            } else {
                0
            };
            self.profile.ordering_ns += start.elapsed().as_nanos();
            self.profile.lazy_ordering_nodes += 1;
            self.profile.lazy_ordering_comparisons += _comparisons;
        }
        picker
    }

    #[cfg(any(feature = "quiet-history", test))]
    fn reward_quiet_cutoff(
        &mut self,
        board: &Board,
        moves: &MoveList,
        cutoff: Move,
        depth: u8,
        ply: usize,
    ) {
        if is_tactical(board, cutoff) {
            return;
        }
        let depth = i32::from(depth).min(16);
        let bonus = depth * depth;
        self.quiet_history
            .update(board.side_to_move(), cutoff, bonus);
        #[cfg(feature = "profile")]
        {
            self.profile.quiet_history_rewards += 1;
        }
        for &earlier in moves.as_slice() {
            if earlier == cutoff {
                break;
            }
            if !is_tactical(board, earlier)
                && (ply != 0
                    || self
                        .limits
                        .root_moves
                        .as_ref()
                        .is_none_or(|allowed| allowed.contains(&earlier)))
            {
                self.quiet_history
                    .update(board.side_to_move(), earlier, -bonus);
                #[cfg(feature = "profile")]
                {
                    self.profile.quiet_history_penalties += 1;
                }
            }
        }
    }

    pub fn search(
        &mut self,
        position: &Position,
        limits: Limits,
        stop: Arc<AtomicBool>,
        report: impl FnMut(&SearchInfo),
    ) -> SearchResult {
        #[cfg(all(
            feature = "packed-ordering",
            feature = "profile",
            not(feature = "reference-ordering")
        ))]
        {
            self.scratch_profile = OrderingScratchProfile::default();
        }
        #[cfg(all(feature = "profile", not(feature = "reference-ordering")))]
        {
            self.ordering_opportunities = OrderingOpportunityProfile::default();
        }
        self.search_impl::<{ cfg!(feature = "pvs") }>(position, limits, stop, report)
    }

    fn search_impl<const PVS: bool>(
        &mut self,
        position: &Position,
        limits: Limits,
        stop: Arc<AtomicBool>,
        report: impl FnMut(&SearchInfo),
    ) -> SearchResult {
        self.search_ordered::<PVS, { cfg!(feature = "quiet-history") }>(
            position, limits, stop, report,
        )
    }

    fn search_ordered<const PVS: bool, const HISTORY: bool>(
        &mut self,
        position: &Position,
        limits: Limits,
        stop: Arc<AtomicBool>,
        report: impl FnMut(&SearchInfo),
    ) -> SearchResult {
        self.search_selected::<PVS, HISTORY, { cfg!(feature = "lazy-ordering") }>(
            position, limits, stop, report,
        )
    }

    #[cfg(not(feature = "aspiration"))]
    fn search_selected<const PVS: bool, const HISTORY: bool, const LAZY: bool>(
        &mut self,
        position: &Position,
        limits: Limits,
        stop: Arc<AtomicBool>,
        mut report: impl FnMut(&SearchInfo),
    ) -> SearchResult {
        self.limits = limits;
        self.stop = stop;
        self.started = Instant::now();
        self.nodes = 0;
        self.profile = SearchProfile::default();
        #[cfg(feature = "profile")]
        {
            self.q_profile = QuiescenceProfile::default();
            self.tt_profile = TtProfile::default();
            #[cfg(feature = "static-eval-cache")]
            {
                self.eval_profile = EvaluationProfile::default();
            }
        }
        #[cfg(any(feature = "quiet-history", test))]
        self.quiet_history.clear();
        self.keys = position.history_keys();
        self.keys.reserve(MAX_PLY);
        self.root_best = None;
        self.pv_len.fill(0);
        let board = position.board();
        let moves = self.generate(board);
        let fallback = moves.as_slice().iter().copied().find(|mv| {
            self.limits
                .root_moves
                .as_ref()
                .is_none_or(|allowed| allowed.contains(mv))
        });
        let score = if moves.is_empty() {
            if board.checkers().is_empty() {
                0
            } else {
                -MATE
            }
        } else {
            self.static_eval(board)
        };
        let mut result = SearchResult {
            best_move: fallback,
            score,
            depth: 0,
            nodes: 0,
            elapsed: Duration::ZERO,
            pv: fallback.into_iter().collect(),
        };
        if fallback.is_none() {
            return result;
        }
        let begin = self
            .keys
            .len()
            .saturating_sub(board.halfmove_clock() as usize + 1);
        let context = self.keys[begin..]
            .iter()
            .fold(0, |ctx, &key| next_context(ctx, key));
        for depth in 1..=self.limits.depth.clamp(1, (MAX_PLY - 1) as u8) {
            if depth > 1
                && self
                    .limits
                    .soft_time
                    .is_some_and(|t| self.started.elapsed() >= t)
            {
                break;
            }
            match self.negamax::<PVS, HISTORY, LAZY>(board, depth, -INF, INF, 0, context) {
                Ok(score) => {
                    let line: Vec<Move> = self.pv[0][..self.pv_len[0]]
                        .iter()
                        .flatten()
                        .copied()
                        .collect();
                    result.score = score;
                    result.depth = depth;
                    if let Some(&mv) = line.first() {
                        result.best_move = Some(mv);
                        result.pv = line;
                    }
                    self.root_best = result.best_move;
                    report(&SearchInfo {
                        depth,
                        score,
                        nodes: self.nodes,
                        elapsed: self.started.elapsed(),
                        pv: result.pv.clone(),
                    });
                }
                Err(Interrupted) => break,
            }
        }
        result.nodes = self.nodes;
        result.elapsed = self.started.elapsed();
        result
    }

    #[cfg(feature = "aspiration")]
    fn search_selected<const PVS: bool, const HISTORY: bool, const LAZY: bool>(
        &mut self,
        position: &Position,
        limits: Limits,
        stop: Arc<AtomicBool>,
        report: impl FnMut(&SearchInfo),
    ) -> SearchResult {
        self.search_aspirated::<PVS, HISTORY, LAZY, true>(position, limits, stop, report)
    }

    #[cfg(any(feature = "aspiration", test))]
    fn search_aspirated<const PVS: bool, const HISTORY: bool, const LAZY: bool, const ASP: bool>(
        &mut self,
        position: &Position,
        limits: Limits,
        stop: Arc<AtomicBool>,
        mut report: impl FnMut(&SearchInfo),
    ) -> SearchResult {
        self.limits = limits;
        self.stop = stop;
        self.started = Instant::now();
        self.nodes = 0;
        #[cfg(all(feature = "aspiration", feature = "profile"))]
        {
            self.aspiration_profile = AspirationProfile::default();
        }
        self.profile = SearchProfile::default();
        #[cfg(feature = "profile")]
        {
            self.q_profile = QuiescenceProfile::default();
            self.tt_profile = TtProfile::default();
            #[cfg(feature = "static-eval-cache")]
            {
                self.eval_profile = EvaluationProfile::default();
            }
        }
        #[cfg(any(feature = "quiet-history", test))]
        self.quiet_history.clear();
        self.keys = position.history_keys();
        self.keys.reserve(MAX_PLY);
        self.root_best = None;
        self.pv_len.fill(0);
        let board = position.board();
        let moves = self.generate(board);
        let fallback = moves.as_slice().iter().copied().find(|mv| {
            self.limits
                .root_moves
                .as_ref()
                .is_none_or(|allowed| allowed.contains(mv))
        });
        let score = if moves.is_empty() {
            if board.checkers().is_empty() {
                0
            } else {
                -MATE
            }
        } else {
            self.static_eval(board)
        };
        let mut result = SearchResult {
            best_move: fallback,
            score,
            depth: 0,
            nodes: 0,
            elapsed: Duration::ZERO,
            pv: fallback.into_iter().collect(),
        };
        if fallback.is_none() {
            return result;
        }
        let begin = self
            .keys
            .len()
            .saturating_sub(board.halfmove_clock() as usize + 1);
        let context = self.keys[begin..]
            .iter()
            .fold(0, |ctx, &key| next_context(ctx, key));
        for depth in 1..=self.limits.depth.clamp(1, (MAX_PLY - 1) as u8) {
            if depth > 1
                && self
                    .limits
                    .soft_time
                    .is_some_and(|t| self.started.elapsed() >= t)
            {
                break;
            }
            let searched = if ASP {
                self.aspiration_root::<PVS, HISTORY, LAZY>(board, depth, result.score, context)
            } else {
                self.negamax::<PVS, HISTORY, LAZY>(board, depth, -INF, INF, 0, context)
            };
            match searched {
                Ok(score) => {
                    let line: Vec<Move> = self.pv[0][..self.pv_len[0]]
                        .iter()
                        .flatten()
                        .copied()
                        .collect();
                    result.score = score;
                    result.depth = depth;
                    if let Some(&mv) = line.first() {
                        result.best_move = Some(mv);
                        result.pv = line;
                    }
                    self.root_best = result.best_move;
                    #[cfg(all(feature = "aspiration", feature = "profile"))]
                    if ASP {
                        self.aspiration_profile.reported_iterations += 1;
                    }
                    report(&SearchInfo {
                        depth,
                        score,
                        nodes: self.nodes,
                        elapsed: self.started.elapsed(),
                        pv: result.pv.clone(),
                    });
                }
                Err(Interrupted) => break,
            }
        }
        result.nodes = self.nodes;
        result.elapsed = self.started.elapsed();
        result
    }

    #[cfg(any(feature = "aspiration", test))]
    fn aspiration_root<const PVS: bool, const HISTORY: bool, const LAZY: bool>(
        &mut self,
        board: &Board,
        depth: u8,
        previous_score: i32,
        context: u64,
    ) -> Result<i32, Interrupted> {
        if depth < ASPIRATION_START_DEPTH
            || previous_score <= -MATE_THRESHOLD
            || previous_score >= MATE_THRESHOLD
        {
            #[cfg(all(feature = "aspiration", feature = "profile"))]
            {
                self.aspiration_profile.direct_requests += 1;
            }
            let result = self.negamax::<PVS, HISTORY, LAZY>(board, depth, -INF, INF, 0, context);
            #[cfg(all(feature = "aspiration", feature = "profile"))]
            if result.is_err() {
                self.aspiration_profile.direct_interruptions += 1;
            }
            return result;
        }
        let alpha = previous_score - ASPIRATION_HALF_WIDTH;
        let beta = previous_score + ASPIRATION_HALF_WIDTH;
        #[cfg(all(feature = "aspiration", feature = "profile"))]
        {
            self.aspiration_profile.narrow_attempts += 1;
        }
        let score = match self.negamax::<PVS, HISTORY, LAZY>(board, depth, alpha, beta, 0, context)
        {
            Ok(score) => score,
            Err(error) => {
                #[cfg(all(feature = "aspiration", feature = "profile"))]
                {
                    self.aspiration_profile.narrow_interruptions += 1;
                }
                return Err(error);
            }
        };
        if score > alpha && score < beta {
            #[cfg(all(feature = "aspiration", feature = "profile"))]
            {
                self.aspiration_profile.window_successes += 1;
            }
            return Ok(score);
        }
        #[cfg(all(feature = "aspiration", feature = "profile"))]
        {
            if score <= alpha {
                self.aspiration_profile.fail_lows += 1;
            } else {
                self.aspiration_profile.fail_highs += 1;
            }
            self.aspiration_profile.full_researches += 1;
        }
        // Neither the failed score nor its PV is published. Budgets/TT/history carry on.
        let result = self.negamax::<PVS, HISTORY, LAZY>(board, depth, -INF, INF, 0, context);
        #[cfg(all(feature = "aspiration", feature = "profile"))]
        if result.is_err() {
            self.aspiration_profile.research_interruptions += 1;
        }
        result
    }

    fn visit(&mut self, ply: usize) -> Result<(), Interrupted> {
        self.pv_len[ply] = 0;
        if self.stop.load(Ordering::Relaxed) || self.limits.nodes.is_some_and(|n| self.nodes >= n) {
            return Err(Interrupted);
        }
        self.nodes += 1;
        if (self.nodes == 1 || self.nodes & 1023 == 0)
            && self
                .limits
                .hard_time
                .is_some_and(|t| self.started.elapsed() >= t)
        {
            return Err(Interrupted);
        }
        Ok(())
    }

    fn drawn(&self, board: &Board) -> bool {
        if board.halfmove_clock() >= 100 || insufficient_material(board) {
            return true;
        }
        let key = *self.keys.last().unwrap();
        self.keys
            .iter()
            .rev()
            .take(board.halfmove_clock() as usize + 1)
            .filter(|&&k| k == key)
            .count()
            >= 3
    }

    fn update_pv(&mut self, ply: usize, mv: Move) {
        self.pv[ply][0] = Some(mv);
        let child_len = if ply + 1 < MAX_PLY {
            self.pv_len[ply + 1].min(MAX_PLY - ply - 1)
        } else {
            0
        };
        for i in 0..child_len {
            self.pv[ply][i + 1] = self.pv[ply + 1][i];
        }
        self.pv_len[ply] = child_len + 1;
    }

    fn negamax<const PVS: bool, const HISTORY: bool, const LAZY: bool>(
        &mut self,
        board: &Board,
        depth: u8,
        mut alpha: i32,
        beta: i32,
        ply: usize,
        context: u64,
    ) -> Result<i32, Interrupted> {
        if depth == 0 {
            return self.quiescence(board, alpha, beta, ply);
        }
        self.visit(ply)?;
        let mut moves = self.generate(board);
        if moves.is_empty() {
            return Ok(if board.checkers().is_empty() {
                0
            } else {
                -MATE + ply as i32
            });
        }
        if self.drawn(board) {
            return Ok(0);
        }
        if ply + 1 >= MAX_PLY {
            return Ok(self.static_eval(board));
        }
        // The context includes reversible history and the rule-50 clock. This
        // conservative bootstrap avoids reusing a score with different draw rights.
        let key = board.hash()
            ^ context.rotate_left(23)
            ^ (board.halfmove_clock() as u64).wrapping_mul(0x9e3779b97f4a7c15);
        let index = key as usize & (self.table.len() - 1);
        let entry = self.table[index];
        #[cfg(feature = "profile")]
        self.tt_profile
            .record_probe(entry, key, depth, ply, (alpha, beta));
        let hit = entry.bound != Bound::Empty && entry.key == key;
        #[cfg(feature = "profile")]
        if hit {
            self.profile.tt_hits += 1;
        }
        let tt_move = if ply == 0 {
            self.root_best
        } else if hit {
            entry.best
        } else {
            None
        };
        if hit && ply != 0 && entry.depth >= depth {
            let score = score_from_tt(tt_decode_score(entry.score), ply);
            if entry.bound == Bound::Exact
                || (entry.bound == Bound::Lower && score >= beta)
                || (entry.bound == Bound::Upper && score <= alpha)
            {
                #[cfg(feature = "profile")]
                {
                    self.profile.tt_cutoffs += 1;
                }
                return Ok(score);
            }
        }
        #[cfg(any(feature = "lazy-ordering", test))]
        let mut picker = if LAZY {
            Some(self.prepare_lazy_main::<HISTORY>(board, &moves, tt_move))
        } else {
            None
        };
        if !LAZY {
            self.order_main::<HISTORY>(board, &mut moves, tt_move);
        }
        #[cfg(all(feature = "profile", not(feature = "reference-ordering")))]
        let tt_first_diagnostic = if !LAZY && moves.len() >= 2 {
            self.ordering_opportunities.main_sorts += 1;
            self.ordering_opportunities.main_moves += moves.len() as u64;
            let eligible = tt_move.is_some_and(|mv| {
                moves.as_slice().first() == Some(&mv)
                    && (ply != 0
                        || self
                            .limits
                            .root_moves
                            .as_ref()
                            .is_none_or(|allowed| allowed.contains(&mv)))
            });
            if eligible {
                self.ordering_opportunities.tt_first_eligible += 1;
                self.ordering_opportunities.root_eligible += u64::from(ply == 0);
                self.ordering_opportunities.null_eligible += u64::from(beta - alpha == 1);
            }
            eligible
        } else {
            false
        };
        let original_alpha = alpha;
        let mut best = -INF;
        let mut best_move = None;
        for move_index in 0..moves.len() {
            #[cfg(any(feature = "lazy-ordering", test))]
            if let Some(picker) = &mut picker {
                #[cfg(feature = "profile")]
                let start = Instant::now();
                let mv = picker.next().expect("cached legal move count");
                // Keep the emitted prefix intact for the existing history penalties.
                moves.as_mut_slice()[move_index] = mv;
                let _comparisons = picker.take_comparisons();
                #[cfg(feature = "profile")]
                {
                    self.profile.ordering_ns += start.elapsed().as_nanos();
                    self.profile.lazy_ordering_picks += 1;
                    self.profile.lazy_ordering_comparisons += _comparisons;
                }
            }
            let mv = moves.as_slice()[move_index];
            if ply == 0
                && self
                    .limits
                    .root_moves
                    .as_ref()
                    .is_some_and(|allowed| !allowed.contains(&mv))
            {
                continue;
            }
            let mut child = board.clone();
            child.play_unchecked(mv);
            let rep_key = repetition_key(&child);
            self.keys.push(rep_key);
            let child_context = next_context(
                if child.halfmove_clock() == 0 {
                    0
                } else {
                    context
                },
                rep_key,
            );
            // best_move tracks searched moves, not generated moves excluded at root.
            let searched = if PVS && best_move.is_some() && beta - alpha > 1 {
                #[cfg(feature = "profile")]
                {
                    self.profile.pvs_scouts += 1;
                    self.profile.pvs_root_scouts += u64::from(ply == 0);
                }
                match self.negamax::<PVS, HISTORY, LAZY>(
                    &child,
                    depth - 1,
                    -alpha - 1,
                    -alpha,
                    ply + 1,
                    child_context,
                ) {
                    Ok(value) if -value > alpha && -value < beta => {
                        #[cfg(feature = "profile")]
                        {
                            self.profile.pvs_researches += 1;
                            self.profile.pvs_root_researches += u64::from(ply == 0);
                        }
                        self.negamax::<PVS, HISTORY, LAZY>(
                            &child,
                            depth - 1,
                            -beta,
                            -alpha,
                            ply + 1,
                            child_context,
                        )
                    }
                    scout => scout,
                }
            } else {
                self.negamax::<PVS, HISTORY, LAZY>(
                    &child,
                    depth - 1,
                    -beta,
                    -alpha,
                    ply + 1,
                    child_context,
                )
            };
            self.keys.pop();
            let score = -searched?;
            if score > best {
                best = score;
                best_move = Some(mv);
                self.update_pv(ply, mv);
            }
            alpha = alpha.max(score);
            if alpha >= beta {
                #[cfg(all(feature = "profile", not(feature = "reference-ordering")))]
                if tt_first_diagnostic && move_index == 0 {
                    let tails = (moves.len() - 1) as u64;
                    self.ordering_opportunities.tt_first_cutoffs += 1;
                    self.ordering_opportunities.tt_first_tail_keys += tails;
                    if ply == 0 {
                        self.ordering_opportunities.root_cutoffs += 1;
                        self.ordering_opportunities.root_tail_keys += tails;
                    }
                    self.ordering_opportunities.null_cutoffs +=
                        u64::from(beta - original_alpha == 1);
                }
                #[cfg(feature = "profile")]
                if LAZY {
                    self.profile.lazy_unselected_moves += (moves.len() - move_index - 1) as u64;
                }
                #[cfg(any(feature = "quiet-history", test))]
                if HISTORY {
                    self.reward_quiet_cutoff(board, &moves, mv, depth, ply);
                }
                break;
            }
        }
        if ply != 0 {
            let bound = if best <= original_alpha {
                Bound::Upper
            } else if best >= beta {
                Bound::Lower
            } else {
                Bound::Exact
            };
            #[cfg(feature = "profile")]
            self.tt_profile.record_store(self.table[index], key);
            self.table[index] = Entry {
                key,
                score: tt_encode_score(score_to_tt(best, ply)),
                depth,
                bound,
                best: best_move,
            };
        }
        Ok(best)
    }

    #[cfg(not(feature = "q-legal-probe"))]
    fn quiescence(
        &mut self,
        board: &Board,
        mut alpha: i32,
        beta: i32,
        ply: usize,
    ) -> Result<i32, Interrupted> {
        self.visit(ply)?;
        #[cfg(feature = "profile")]
        {
            self.profile.quiescence_nodes += 1;
        }
        let mut moves = self.generate(board);
        let in_check = !board.checkers().is_empty();
        if moves.is_empty() {
            return Ok(if in_check { -MATE + ply as i32 } else { 0 });
        }
        if self.drawn(board) {
            return Ok(0);
        }
        // In-check stand pat is unused, except at the maximum-ply fallback.
        let static_score = if cfg!(feature = "q-check-eval") && in_check && ply + 1 < MAX_PLY {
            0
        } else {
            self.static_eval(board)
        };
        if ply + 1 >= MAX_PLY {
            return Ok(static_score);
        }
        let mut best = if in_check { -INF } else { static_score };
        if !in_check {
            if best >= beta {
                return Ok(best);
            }
            alpha = alpha.max(best);
        }
        if cfg!(feature = "q-tactical-ordering") && !in_check {
            moves.retain(|mv| is_tactical(board, mv));
        }
        self.order(board, &mut moves, None);
        for &mv in moves.as_slice() {
            if !in_check && !is_tactical(board, mv) {
                continue;
            }
            let mut child = board.clone();
            child.play_unchecked(mv);
            self.keys.push(repetition_key(&child));
            let searched = self.quiescence(&child, -beta, -alpha, ply + 1);
            self.keys.pop();
            let score = -searched?;
            if score > best {
                best = score;
                self.update_pv(ply, mv);
            }
            alpha = alpha.max(score);
            if alpha >= beta {
                break;
            }
        }
        Ok(best)
    }

    #[cfg(feature = "q-legal-probe")]
    fn quiescence(
        &mut self,
        board: &Board,
        alpha: i32,
        beta: i32,
        ply: usize,
    ) -> Result<i32, Interrupted> {
        self.quiescence_impl::<true>(board, alpha, beta, ply)
    }

    #[cfg(any(feature = "q-legal-probe", test))]
    fn quiescence_impl<const PROBE: bool>(
        &mut self,
        board: &Board,
        mut alpha: i32,
        beta: i32,
        ply: usize,
    ) -> Result<i32, Interrupted> {
        self.visit(ply)?;
        #[cfg(feature = "profile")]
        {
            self.profile.quiescence_nodes += 1;
        }
        let in_check = !board.checkers().is_empty();
        let mut moves = if PROBE && !in_check {
            if !self.q_legal_probe(board) {
                return Ok(0);
            }
            MoveList::empty()
        } else {
            let moves = self.generate(board);
            if moves.is_empty() {
                return Ok(if in_check { -MATE + ply as i32 } else { 0 });
            }
            moves
        };
        if self.drawn(board) {
            return Ok(0);
        }
        // In-check stand pat is unused, except at the maximum-ply fallback.
        let static_score = if cfg!(feature = "q-check-eval") && in_check && ply + 1 < MAX_PLY {
            0
        } else {
            self.static_eval(board)
        };
        if ply + 1 >= MAX_PLY {
            return Ok(static_score);
        }
        let mut best = if in_check { -INF } else { static_score };
        if !in_check {
            if best >= beta {
                return Ok(best);
            }
            alpha = alpha.max(best);
        }
        if PROBE && !in_check {
            #[cfg(feature = "q-source-mask")]
            {
                moves = self.generate_q_tactical_sourced(board);
            }
            #[cfg(all(feature = "q-batch-filter", not(feature = "q-source-mask")))]
            {
                moves = self.generate_q_tactical_batched(board);
            }
            #[cfg(not(feature = "q-batch-filter"))]
            {
                moves = self.generate_q_tactical(board);
            }
        }
        if cfg!(feature = "q-tactical-ordering") && !in_check && !PROBE {
            moves.retain(|mv| is_tactical(board, mv));
        }
        self.order(board, &mut moves, None);
        for &mv in moves.as_slice() {
            if !in_check && !is_tactical(board, mv) {
                continue;
            }
            let mut child = board.clone();
            child.play_unchecked(mv);
            self.keys.push(repetition_key(&child));
            let searched = self.quiescence_impl::<PROBE>(&child, -beta, -alpha, ply + 1);
            self.keys.pop();
            let score = -searched?;
            if score > best {
                best = score;
                self.update_pv(ply, mv);
            }
            alpha = alpha.max(score);
            if alpha >= beta {
                break;
            }
        }
        Ok(best)
    }
}

#[cfg(feature = "reference-ordering")]
fn order_moves(board: &Board, list: &mut MoveList, tt_move: Option<Move>) -> u64 {
    #[cfg(feature = "profile")]
    let mut keys = 0;
    list.as_mut_slice().sort_unstable_by_key(|&mv| {
        #[cfg(feature = "profile")]
        {
            keys += 1;
        }
        let key = ordering_key(board, mv, tt_move);
        (key.0, key.1 as usize, key.2 as usize, key.3 as usize)
    });
    #[cfg(feature = "profile")]
    {
        keys
    }
    #[cfg(not(feature = "profile"))]
    {
        0
    }
}

#[cfg(all(not(feature = "reference-ordering"), not(feature = "packed-ordering")))]
fn order_moves(board: &Board, list: &mut MoveList, tt_move: Option<Move>) -> u64 {
    let len = list.len();
    if len < 2 {
        return 0;
    }
    // Cache expensive board queries once per move; the complete tie-break key
    // preserves the original total order without a heap allocation per node.
    let mut scored = [((0i32, 0u8, 0u8, 0u8), list.as_slice()[0]); MAX_MOVES];
    for (row, &mv) in scored.iter_mut().zip(list.as_slice()) {
        *row = (ordering_key(board, mv, tt_move), mv);
    }
    scored[..len].sort_unstable_by_key(|row| row.0);
    for (slot, row) in list.as_mut_slice().iter_mut().zip(&scored[..len]) {
        *slot = row.1;
    }
    #[cfg(feature = "profile")]
    {
        len as u64
    }
    #[cfg(not(feature = "profile"))]
    {
        0
    }
}

#[cfg(all(not(feature = "reference-ordering"), feature = "packed-ordering"))]
fn order_moves(board: &Board, list: &mut MoveList, tt_move: Option<Move>) -> u64 {
    let _keys = order_packed(list, |mv| {
        packed_key(ordering_key(board, mv, tt_move).0, 0, mv)
    });
    #[cfg(feature = "profile")]
    {
        _keys
    }
    #[cfg(not(feature = "profile"))]
    {
        0
    }
}

#[cfg(any(
    all(feature = "packed-ordering", not(feature = "reference-ordering")),
    test
))]
fn packed_key(primary: i32, history: i32, mv: Move) -> u64 {
    let history = i16::try_from(history).expect("history ordering exceeds signed 16-bit encoding");
    let primary = u64::from(primary as u32 ^ 0x8000_0000);
    let history = u64::from(history as u16 ^ 0x8000);
    let promotion = mv.promotion.map_or(0, |piece| piece as u64 + 1);
    (primary << 32) | (history << 15) | ((mv.from as u64) << 9) | ((mv.to as u64) << 3) | promotion
}

#[cfg(any(
    all(feature = "packed-ordering", not(feature = "reference-ordering")),
    test
))]
fn unpack_move(key: u64) -> Move {
    let promotion = (key & 7) as usize;
    Move {
        from: cozy_chess::Square::ALL[((key >> 9) & 63) as usize],
        to: cozy_chess::Square::ALL[((key >> 3) & 63) as usize],
        promotion: if promotion == 0 {
            None
        } else {
            Some(Piece::ALL[promotion - 1])
        },
    }
}

#[cfg(any(
    all(feature = "packed-ordering", not(feature = "reference-ordering")),
    test
))]
#[cfg(not(feature = "packed-small-scratch"))]
fn order_packed(list: &mut MoveList, mut key: impl FnMut(Move) -> u64) -> u64 {
    let len = list.len();
    if len < 2 {
        return 0;
    }
    // Scalar keys include the complete move: no parallel move rows or heap allocation.
    let mut scored = [0u64; crate::position::MAX_MOVES];
    for (slot, &mv) in scored.iter_mut().zip(list.as_slice()) {
        *slot = key(mv);
    }
    scored[..len].sort_unstable();
    for (slot, &value) in list.as_mut_slice().iter_mut().zip(&scored[..len]) {
        *slot = unpack_move(value);
    }
    len as u64
}

#[cfg(all(
    feature = "packed-small-scratch",
    any(not(feature = "reference-ordering"), test)
))]
fn order_packed(list: &mut MoveList, key: impl FnMut(Move) -> u64) -> u64 {
    if list.len() < 2 {
        return 0;
    }
    if packed_scratch_capacity(list.len()) == 16 {
        sort_packed_with_capacity::<16>(list, key)
    } else {
        sort_packed_with_capacity::<{ crate::position::MAX_MOVES }>(list, key)
    }
}

#[cfg(any(
    all(feature = "packed-small-scratch", not(feature = "reference-ordering")),
    all(
        feature = "packed-ordering",
        feature = "profile",
        not(feature = "reference-ordering")
    ),
    test
))]
fn packed_scratch_capacity(len: usize) -> usize {
    if cfg!(feature = "packed-small-scratch") && len <= 16 {
        16
    } else {
        crate::position::MAX_MOVES
    }
}

#[cfg(all(
    feature = "packed-small-scratch",
    any(not(feature = "reference-ordering"), test)
))]
fn sort_packed_with_capacity<const CAPACITY: usize>(
    list: &mut MoveList,
    mut key: impl FnMut(Move) -> u64,
) -> u64 {
    let len = list.len();
    assert!(len <= CAPACITY);
    let mut scored = [0u64; CAPACITY];
    for (slot, &mv) in scored.iter_mut().zip(list.as_slice()) {
        *slot = key(mv);
    }
    scored[..len].sort_unstable();
    for (slot, &value) in list.as_mut_slice().iter_mut().zip(&scored[..len]) {
        *slot = unpack_move(value);
    }
    len as u64
}

#[cfg(any(feature = "quiet-history", test))]
fn quiet_history_key(
    board: &Board,
    mv: Move,
    tt_move: Option<Move>,
    history: &QuietHistory,
) -> (i32, i32, u8, u8, u8) {
    let base = ordering_key(board, mv, tt_move);
    let learned = if Some(mv) != tt_move && !is_tactical(board, mv) {
        history.score(board.side_to_move(), mv)
    } else {
        0
    };
    // Learning only breaks existing quiet ties; tactical/TT priority is unchanged.
    (base.0, -learned, base.1, base.2, base.3)
}

#[cfg(any(feature = "quiet-history", test))]
fn order_moves_with_history(
    board: &Board,
    list: &mut MoveList,
    tt_move: Option<Move>,
    history: &QuietHistory,
) -> u64 {
    let len = list.len();
    if len < 2 {
        return 0;
    }
    #[cfg(feature = "reference-ordering")]
    {
        #[cfg(feature = "profile")]
        let mut keys = 0;
        list.as_mut_slice().sort_unstable_by_key(|&mv| {
            #[cfg(feature = "profile")]
            {
                keys += 1;
            }
            quiet_history_key(board, mv, tt_move, history)
        });
        #[cfg(feature = "profile")]
        {
            keys
        }
        #[cfg(not(feature = "profile"))]
        {
            0
        }
    }
    #[cfg(all(not(feature = "reference-ordering"), feature = "packed-ordering"))]
    {
        let _keys = order_packed(list, |mv| {
            let key = quiet_history_key(board, mv, tt_move, history);
            packed_key(key.0, key.1, mv)
        });
        #[cfg(feature = "profile")]
        {
            _keys
        }
        #[cfg(not(feature = "profile"))]
        {
            0
        }
    }
    #[cfg(all(not(feature = "reference-ordering"), not(feature = "packed-ordering")))]
    {
        let mut scored = [((0i32, 0i32, 0u8, 0u8, 0u8), list.as_slice()[0]); MAX_MOVES];
        for (row, &mv) in scored.iter_mut().zip(list.as_slice()) {
            *row = (quiet_history_key(board, mv, tt_move, history), mv);
        }
        scored[..len].sort_unstable_by_key(|row| row.0);
        for (slot, row) in list.as_mut_slice().iter_mut().zip(&scored[..len]) {
            *slot = row.1;
        }
        #[cfg(feature = "profile")]
        {
            len as u64
        }
        #[cfg(not(feature = "profile"))]
        {
            0
        }
    }
}

#[cfg(not(feature = "king-capture-ordering"))]
fn ordering_key(board: &Board, mv: Move, tt_move: Option<Move>) -> (i32, u8, u8, u8) {
    let mut score = if Some(mv) == tt_move { 1_000_000 } else { 0 };
    if is_tactical(board, mv) {
        let captured = board
            .piece_on(mv.to)
            .filter(|_| !board.colors(board.side_to_move()).has(mv.to))
            .unwrap_or(Piece::Pawn);
        score +=
            10_000 + piece_value(captured) * 10 - piece_value(board.piece_on(mv.from).unwrap());
    }
    if let Some(piece) = mv.promotion {
        score += 20_000 + piece_value(piece);
    }
    (
        -score,
        mv.from as u8,
        mv.to as u8,
        mv.promotion.map_or(0, |p| p as u8 + 1),
    )
}

fn piece_value(piece: Piece) -> i32 {
    match piece {
        Piece::Pawn => 100,
        Piece::Knight => 320,
        Piece::Bishop => 330,
        Piece::Rook => 500,
        Piece::Queen => 900,
        Piece::King => 20_000,
    }
}
fn next_context(context: u64, key: u64) -> u64 {
    context.rotate_left(7).wrapping_mul(0x517cc1b727220a95) ^ key
}

pub fn score_to_tt(score: i32, ply: usize) -> i32 {
    if score >= MATE_THRESHOLD {
        score + ply as i32
    } else if score <= -MATE_THRESHOLD {
        score - ply as i32
    } else {
        score
    }
}
pub fn score_from_tt(score: i32, ply: usize) -> i32 {
    if score >= MATE_THRESHOLD {
        score - ply as i32
    } else if score <= -MATE_THRESHOLD {
        score + ply as i32
    } else {
        score
    }
}

#[cfg(test)]
mod quiet_history_tests {
    use super::*;
    use crate::{history::HISTORY_LIMIT, position::parse_move, uci::legal_pv};
    use cozy_chess::Color;

    fn run<const PVS: bool, const HISTORY: bool>(
        position: &Position,
        limits: Limits,
    ) -> (SearchResult, SearchProfile) {
        let before = position.board().clone();
        let mut searcher = Searcher::new(1);
        let result = searcher.search_ordered::<PVS, HISTORY>(
            position,
            limits,
            Arc::new(AtomicBool::new(false)),
            |_| {},
        );
        assert_eq!(*position.board(), before);
        assert_eq!(searcher.keys, position.history_keys());
        assert!(legal_pv(position.board(), &result.pv));
        if let Some(best) = result.best_move {
            assert!(position.board().is_legal(best));
            assert_eq!(result.pv.first(), Some(&best));
        }
        (result, searcher.profile.clone())
    }

    fn compare<const PVS: bool>(position: &Position, depth: u8) -> u64 {
        let limits = Limits {
            depth,
            ..Limits::default()
        };
        let (reference, _) = run::<PVS, false>(position, limits.clone());
        let (candidate, profile) = run::<PVS, true>(position, limits);
        assert_eq!(candidate.depth, reference.depth);
        assert_eq!(
            candidate.score,
            reference.score,
            "PVS={PVS} depth {depth}: {}",
            position.board()
        );
        if let Some(best) = candidate.best_move {
            let (forced, _) = run::<false, false>(
                position,
                Limits {
                    depth,
                    root_moves: Some(vec![best]),
                    ..Limits::default()
                },
            );
            assert_eq!(forced.best_move, Some(best));
            assert_eq!(
                forced.score, reference.score,
                "history chose a weaker root move"
            );
        }
        profile.quiet_history_rewards
    }

    #[test]
    fn zero_history_preserves_order_and_learning_only_changes_quiet_ties() {
        for fixture in crate::fixtures::suite() {
            let board = fixture.position().unwrap().board().clone();
            let source = MoveList::new(&board);
            for tt_move in [None, source.as_slice().first().copied()] {
                let mut reference = MoveList::new(&board);
                order_moves(&board, &mut reference, tt_move);
                let mut actual = MoveList::new(&board);
                let mut history = QuietHistory::default();
                order_moves_with_history(&board, &mut actual, tt_move, &history);
                assert_eq!(actual.as_slice(), reference.as_slice(), "{}", fixture.id);
                for (index, &mv) in source.as_slice().iter().enumerate() {
                    history.update(board.side_to_move(), mv, (index as i32 % 17 - 8) * 64);
                    let key = quiet_history_key(&board, mv, tt_move, &history);
                    assert_eq!(key.0, ordering_key(&board, mv, tt_move).0);
                    if is_tactical(&board, mv) || Some(mv) == tt_move {
                        assert_eq!(key.1, 0, "tactical/TT move received a history tie break");
                    }
                }
            }
        }
        let board = Board::default();
        let early = parse_move(&board, "b1a3").unwrap();
        let preferred = parse_move(&board, "h2h3").unwrap();
        let mut history = QuietHistory::default();
        history.update(Color::White, early, -HISTORY_LIMIT);
        history.update(Color::White, preferred, HISTORY_LIMIT);
        let mut moves = MoveList::new(&board);
        order_moves_with_history(&board, &mut moves, None, &history);
        assert_eq!(moves.as_slice()[0], preferred);
        order_moves_with_history(&board, &mut moves, Some(early), &history);
        assert_eq!(
            moves.as_slice()[0],
            early,
            "TT priority must dominate learned quiet order"
        );
    }

    #[test]
    fn rewards_only_penalize_searched_legal_quiets_and_never_learn_tactics() {
        let board = Board::default();
        let moves = MoveList::new(&board);
        let first = moves.as_slice()[0];
        let excluded = moves.as_slice()[1];
        let cutoff = *moves.as_slice().last().unwrap();
        let mut searcher = Searcher::new(1);
        searcher.limits.root_moves = Some(vec![first, cutoff]);
        searcher.reward_quiet_cutoff(&board, &moves, cutoff, 3, 0);
        assert_eq!(searcher.quiet_history.score(Color::White, cutoff), 9);
        assert_eq!(searcher.quiet_history.score(Color::White, first), -9);
        assert_eq!(searcher.quiet_history.score(Color::White, excluded), 0);
        if cfg!(feature = "profile") {
            assert_eq!(searcher.profile.quiet_history_rewards, 1);
            assert_eq!(searcher.profile.quiet_history_penalties, 1);
        }
        for (fen, text) in [
            ("4k3/8/8/8/8/8/q7/R3K3 w Q - 0 1", "a1a2"),
            ("7k/P7/8/8/8/8/8/4K3 w - - 0 1", "a7a8q"),
        ] {
            let board: Board = fen.parse().unwrap();
            let mv = parse_move(&board, text).unwrap();
            let mut searcher = Searcher::new(1);
            searcher.reward_quiet_cutoff(&board, &MoveList::new(&board), mv, 3, 1);
            assert_eq!(searcher.quiet_history.score(board.side_to_move(), mv), 0);
            assert_eq!(searcher.profile.quiet_history_rewards, 0);
            assert_eq!(searcher.profile.quiet_history_penalties, 0);
        }
    }

    #[test]
    fn history_preserves_scores_and_optimal_roots_with_and_without_pvs() {
        let mut rewards = 0;
        for fixture in crate::fixtures::suite() {
            let position = fixture.position().unwrap();
            for depth in [2, 3] {
                rewards += compare::<false>(&position, depth);
                rewards += compare::<true>(&position, depth);
            }
            if matches!(fixture.id, "english" | "ruy-lopez") {
                rewards += compare::<false>(&position, 4);
                rewards += compare::<true>(&position, 4);
            }
        }
        if cfg!(feature = "profile") {
            assert!(
                rewards > 0,
                "the search must actually exercise quiet cutoff learning"
            );
        }
    }

    #[test]
    fn history_is_search_local_and_interrupted_searches_restore_position_history() {
        let position = Position::default();
        let seed = parse_move(position.board(), "g1f3").unwrap();
        let mut searcher = Searcher::new(1);
        searcher.quiet_history.update(Color::White, seed, 64);
        let result = searcher.search_ordered::<true, true>(
            &position,
            Limits {
                depth: 3,
                nodes: Some(0),
                ..Limits::default()
            },
            Arc::new(AtomicBool::new(false)),
            |_| {},
        );
        assert_eq!(result.depth, 0);
        assert_eq!(searcher.quiet_history.score(Color::White, seed), 0);
        assert_eq!(searcher.profile.quiet_history_rewards, 0);
        assert_eq!(searcher.keys, position.history_keys());
        searcher.quiet_history.update(Color::White, seed, 64);
        searcher.clear();
        assert_eq!(searcher.quiet_history.score(Color::White, seed), 0);
        let (reference, _) = run::<false, false>(
            &position,
            Limits {
                depth: 3,
                ..Limits::default()
            },
        );
        for cap in [1, 32, 128, 512] {
            let result = searcher.search_ordered::<true, true>(
                &position,
                Limits {
                    depth: 3,
                    nodes: Some(cap),
                    ..Limits::default()
                },
                Arc::new(AtomicBool::new(false)),
                |_| {},
            );
            assert!(result.nodes <= cap);
            assert_eq!(searcher.keys, position.history_keys());
            assert!(position.board().is_legal(result.best_move.unwrap()));
            assert!(legal_pv(position.board(), &result.pv));
            let recovered = searcher.search_ordered::<true, true>(
                &position,
                Limits {
                    depth: 3,
                    ..Limits::default()
                },
                Arc::new(AtomicBool::new(false)),
                |_| {},
            );
            assert_eq!(recovered.score, reference.score);
            assert_eq!(searcher.keys, position.history_keys());
        }
    }

    #[test]
    fn quiescence_does_not_consume_or_update_quiet_history() {
        let position = Position::from_fen("4k3/8/8/8/8/8/8/r3K3 w - - 0 1").unwrap();
        let mv = parse_move(position.board(), "e1d2").unwrap();
        let mut searcher = Searcher::new(1);
        searcher.keys = position.history_keys();
        searcher.quiet_history.update(Color::White, mv, 16);
        searcher
            .quiescence(position.board(), -INF, INF, MAX_PLY - 2)
            .unwrap();
        assert_eq!(searcher.quiet_history.score(Color::White, mv), 16);
        assert_eq!(searcher.profile.quiet_history_rewards, 0);
        assert_eq!(searcher.profile.quiet_history_penalties, 0);
        assert_eq!(searcher.keys, position.history_keys());
    }
}

#[cfg(test)]
mod pvs_tests {
    use super::*;
    use crate::{position::parse_move, uci::legal_pv};

    fn run<const PVS: bool>(position: &Position, limits: Limits) -> SearchResult {
        let before = position.board().clone();
        let history = position.history_keys();
        let mut searcher = Searcher::new(1);
        let result =
            searcher.search_impl::<PVS>(position, limits, Arc::new(AtomicBool::new(false)), |_| {});
        assert_eq!(*position.board(), before);
        assert_eq!(searcher.keys, history);
        assert!(legal_pv(position.board(), &result.pv));
        if let Some(best) = result.best_move {
            assert!(position.board().is_legal(best));
            assert_eq!(result.pv.first(), Some(&best));
        }
        result
    }

    fn compare(position: &Position, depth: u8) {
        let limits = Limits {
            depth,
            ..Limits::default()
        };
        let reference = run::<false>(position, limits.clone());
        let candidate = run::<true>(position, limits);
        assert_eq!(candidate.depth, reference.depth);
        assert_eq!(
            candidate.score,
            reference.score,
            "depth {depth}: {}",
            position.board()
        );
        if candidate.best_move != reference.best_move {
            let best = candidate.best_move.unwrap();
            let forced = run::<false>(
                position,
                Limits {
                    depth,
                    root_moves: Some(vec![best]),
                    ..Limits::default()
                },
            );
            assert_eq!(forced.best_move, Some(best));
            assert_eq!(
                forced.score, reference.score,
                "candidate chose a non-optimal root move"
            );
        }
    }

    #[test]
    fn pvs_matches_full_window_scores_and_optimal_moves_across_fixtures_and_walks() {
        for fixture in crate::fixtures::suite() {
            for depth in 1..=3 {
                compare(&fixture.position().unwrap(), depth);
            }
        }
        for mut seed in [42u64, 20261214, 0x123456789abcdef] {
            let mut position = Position::default();
            for turn in 0..12 {
                if turn % 4 == 0 {
                    compare(&position, 2);
                }
                let moves = MoveList::new(position.board());
                if moves.is_empty() {
                    break;
                }
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let text = crate::position::move_text(
                    position.board(),
                    moves.as_slice()[seed as usize % moves.len()],
                );
                position.play_uci(&text).unwrap();
            }
        }
    }

    #[test]
    fn pvs_researches_a_later_move_that_beats_the_first_move() {
        let position = Position::default();
        let mut moves = MoveList::new(position.board());
        order_moves(position.board(), &mut moves, None);
        let first = moves.as_slice()[0];
        let forced = run::<false>(
            &position,
            Limits {
                depth: 1,
                root_moves: Some(vec![first]),
                ..Limits::default()
            },
        );
        let reference = run::<false>(
            &position,
            Limits {
                depth: 1,
                ..Limits::default()
            },
        );
        assert!(
            reference.score > forced.score,
            "sentinel must require a later improvement"
        );
        let mut searcher = Searcher::new(1);
        let result = searcher.search_impl::<true>(
            &position,
            Limits {
                depth: 1,
                ..Limits::default()
            },
            Arc::new(AtomicBool::new(false)),
            |_| {},
        );
        assert_eq!(result.score, reference.score);
        if cfg!(feature = "profile") {
            assert!(searcher.profile.pvs_root_researches > 0);
            assert!(searcher.profile.pvs_scouts >= searcher.profile.pvs_researches);
        }
    }

    #[test]
    fn pvs_first_searched_root_move_is_not_confused_with_filtered_moves() {
        let position = Position::default();
        let mut searcher = Searcher::new(1);
        for texts in [vec!["h2h3"], vec!["g2g3", "h2h3"], vec!["a2a3"], vec![]] {
            let allowed: Vec<_> = texts
                .iter()
                .map(|text| parse_move(position.board(), text).unwrap())
                .collect();
            let limits = Limits {
                depth: 1,
                root_moves: Some(allowed.clone()),
                ..Limits::default()
            };
            let reference = run::<false>(&position, limits.clone());
            let result = searcher.search_impl::<true>(
                &position,
                limits,
                Arc::new(AtomicBool::new(false)),
                |_| {},
            );
            assert_eq!(result.score, reference.score);
            assert_eq!(result.best_move.is_none(), allowed.is_empty());
            if let Some(best) = result.best_move {
                assert!(allowed.contains(&best));
            }
            assert_eq!(searcher.keys, position.history_keys());
            if cfg!(feature = "profile") {
                assert_eq!(
                    searcher.profile.pvs_root_scouts,
                    allowed.len().saturating_sub(1) as u64
                );
            }
        }
    }

    #[test]
    fn pvs_interruptions_preserve_history_and_only_publish_completed_iterations() {
        let position = Position::default();
        let reference = run::<false>(
            &position,
            Limits {
                depth: 1,
                ..Limits::default()
            },
        );
        let mut interrupted_research = false;
        for cap in 0..64 {
            let mut searcher = Searcher::new(1);
            let mut reports = Vec::new();
            let result = searcher.search_impl::<true>(
                &position,
                Limits {
                    depth: 1,
                    nodes: Some(cap),
                    ..Limits::default()
                },
                Arc::new(AtomicBool::new(false)),
                |info| reports.push(info.clone()),
            );
            assert!(result.nodes <= cap);
            assert_eq!(searcher.keys, position.history_keys());
            assert!(legal_pv(position.board(), &result.pv));
            assert!(position.board().is_legal(result.best_move.unwrap()));
            assert_eq!(reports.len(), result.depth as usize);
            if result.depth == 0 {
                assert_eq!(result.pv, vec![result.best_move.unwrap()]);
                interrupted_research |= searcher.profile.pvs_root_researches > 0;
            } else {
                assert_eq!(result.score, reference.score);
            }
            let recovered = searcher.search_impl::<true>(
                &position,
                Limits {
                    depth: 1,
                    ..Limits::default()
                },
                Arc::new(AtomicBool::new(false)),
                |_| {},
            );
            assert_eq!(recovered.score, reference.score);
            assert_eq!(searcher.keys, position.history_keys());
        }
        if cfg!(feature = "profile") {
            assert!(interrupted_research);
        }
        for cap in [1, 32, 128, 512] {
            let mut searcher = Searcher::new(1);
            let result = searcher.search_impl::<true>(
                &position,
                Limits {
                    depth: 3,
                    nodes: Some(cap),
                    ..Limits::default()
                },
                Arc::new(AtomicBool::new(false)),
                |_| {},
            );
            assert!(result.nodes <= cap);
            assert_eq!(searcher.keys, position.history_keys());
            let recovered = searcher.search_impl::<true>(
                &position,
                Limits {
                    depth: 3,
                    ..Limits::default()
                },
                Arc::new(AtomicBool::new(false)),
                |_| {},
            );
            assert_eq!(
                recovered.score,
                run::<false>(
                    &position,
                    Limits {
                        depth: 3,
                        ..Limits::default()
                    }
                )
                .score
            );
        }
    }

    #[test]
    fn pvs_preserves_mate_rule50_and_repetition_scores_with_warm_hash() {
        let ordinary = Position::from_fen("7k/8/8/8/8/8/8/R3K3 w - - 0 1").unwrap();
        let near_draw = Position::from_fen("7k/8/8/8/8/8/8/R3K3 w - - 99 1").unwrap();
        let mate = Position::from_fen("7k/8/5KQ1/8/8/8/8/8 w - - 0 1").unwrap();
        let mated = Position::from_fen("7k/6Q1/6K1/8/8/8/8/8 b - - 100 1").unwrap();
        let mut repeated = Position::default();
        for _ in 0..2 {
            for text in ["g1f3", "g8f6", "f3g1", "f6g8"] {
                repeated.play_uci(text).unwrap();
            }
        }
        let mut searcher = Searcher::new(1);
        for position in [&ordinary, &near_draw, &mate, &mated, &repeated, &ordinary] {
            let reference = run::<false>(
                position,
                Limits {
                    depth: 3,
                    ..Limits::default()
                },
            );
            let result = searcher.search_impl::<true>(
                position,
                Limits {
                    depth: 3,
                    ..Limits::default()
                },
                Arc::new(AtomicBool::new(false)),
                |_| {},
            );
            assert_eq!(result.score, reference.score);
            assert!(legal_pv(position.board(), &result.pv));
            assert_eq!(searcher.keys, position.history_keys());
        }
    }
}
#[cfg(test)]
mod ordering_tests {
    use super::*;

    #[test]
    fn tactical_compaction_preserves_full_sort_then_skip_order_and_all_evasions() {
        let mut boards: Vec<Board> = crate::fixtures::suite()
            .map(|fixture| fixture.position().unwrap().board().clone())
            .collect();
        boards.push("4k3/8/8/8/8/8/8/r3K3 w - - 0 1".parse().unwrap());
        let mut checked = 0;
        let mut saw_empty = false;
        let mut saw_check = false;
        let mut saw_ep = false;
        let mut saw_promotion = false;
        for mut board in boards {
            for turn in 0..12 {
                let source = MoveList::new(&board);
                let in_check = !board.checkers().is_empty();
                let mut expected = source.as_slice().to_vec();
                expected.sort_unstable_by_key(|&mv| ordering_key(&board, mv, None));
                expected.retain(|&mv| in_check || is_tactical(&board, mv));
                let mut actual = MoveList::new(&board);
                if !in_check {
                    actual.retain(|mv| is_tactical(&board, mv));
                }
                order_moves(&board, &mut actual, None);
                assert_eq!(actual.as_slice(), expected.as_slice(), "{board}");
                saw_empty |= actual.is_empty() && !source.is_empty();
                saw_check |= in_check && actual.len() == source.len();
                saw_ep |= actual.as_slice().iter().any(|mv| {
                    board.piece_on(mv.from) == Some(Piece::Pawn)
                        && mv.from.file() != mv.to.file()
                        && board.piece_on(mv.to).is_none()
                });
                saw_promotion |= actual.as_slice().iter().any(|mv| mv.promotion.is_some());
                checked += 1;
                if source.is_empty() {
                    break;
                }
                board.play_unchecked(source.as_slice()[(turn * 7 + 3) % source.len()]);
            }
        }
        assert!(checked >= 100 && saw_empty && saw_check && saw_ep && saw_promotion);
    }

    fn qsearch_at(position: &Position, ply: usize) -> (i32, Searcher) {
        let mut searcher = Searcher::new(1);
        searcher.keys = position.history_keys();
        let score = searcher
            .quiescence(position.board(), -INF, INF, ply)
            .unwrap();
        assert_eq!(searcher.keys, position.history_keys());
        (score, searcher)
    }

    #[test]
    fn quiescence_keeps_quiet_evasions_and_evaluates_the_in_check_ply_cap() {
        let position = Position::from_fen("4k3/8/8/8/8/8/8/r3K3 w - - 0 1").unwrap();
        assert!(!position.board().checkers().is_empty());
        let evasions = MoveList::new(position.board());
        assert!(!evasions.is_empty());
        assert!(evasions
            .as_slice()
            .iter()
            .all(|&mv| !is_tactical(position.board(), mv)));
        let expected = evasions
            .as_slice()
            .iter()
            .map(|&mv| {
                let mut child = position.board().clone();
                child.play_unchecked(mv);
                -evaluate(&child)
            })
            .max()
            .unwrap();
        let (score, searcher) = qsearch_at(&position, MAX_PLY - 2);
        assert_eq!(score, expected);
        assert_eq!(searcher.nodes, evasions.len() as u64 + 1);
        if cfg!(feature = "profile") {
            assert_eq!(
                searcher.profile.evaluation_calls,
                evasions.len() as u64 + u64::from(!cfg!(feature = "q-check-eval"))
            );
        }
        let (score, searcher) = qsearch_at(&position, MAX_PLY - 1);
        assert_eq!(score, evaluate(position.board()));
        assert_eq!(searcher.nodes, 1);
        if cfg!(feature = "profile") {
            assert_eq!(searcher.profile.evaluation_calls, 1);
        }
    }

    #[test]
    fn quiescence_distinguishes_no_tactics_from_stalemate_and_mate() {
        let quiet = Position::from_fen("4k3/8/8/8/8/8/P7/4K3 w - - 0 1").unwrap();
        assert!(evaluate(quiet.board()) > 0);
        let (score, searcher) = qsearch_at(&quiet, 0);
        assert_eq!(score, evaluate(quiet.board()));
        assert_eq!(searcher.nodes, 1);
        for (fen, expected) in [
            ("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", 0),
            ("7k/6Q1/6K1/8/8/8/8/8 b - - 100 1", -MATE),
        ] {
            let position = Position::from_fen(fen).unwrap();
            let (score, searcher) = qsearch_at(&position, 0);
            assert_eq!(score, expected);
            assert_eq!(searcher.nodes, 1);
            assert_eq!(searcher.profile.evaluation_calls, 0);
        }
    }

    #[test]
    fn cached_keys_match_original_comparator_with_only_opt_in_king_delta() {
        let mut checked = 0;
        for fixture in crate::fixtures::suite() {
            let mut board = fixture.position().unwrap().board().clone();
            for turn in 0..12 {
                let source = MoveList::new(&board);
                if source.is_empty() {
                    break;
                }
                for tt_move in [
                    None,
                    source.as_slice().first().copied(),
                    source.as_slice().last().copied(),
                ] {
                    let mut expected = source.as_slice().to_vec();
                    expected.sort_unstable_by_key(|&mv| {
                        let mut score = if Some(mv) == tt_move { 1_000_000 } else { 0 };
                        if is_tactical(&board, mv) {
                            let captured = board
                                .piece_on(mv.to)
                                .filter(|_| !board.colors(board.side_to_move()).has(mv.to))
                                .unwrap_or(Piece::Pawn);
                            score += 10_000 + piece_value(captured) * 10
                                - piece_value(board.piece_on(mv.from).unwrap());
                            if cfg!(feature = "king-capture-ordering")
                                && board.piece_on(mv.from) == Some(Piece::King)
                            {
                                score += 19_000;
                            }
                        }
                        if let Some(piece) = mv.promotion {
                            score += 20_000 + piece_value(piece);
                        }
                        (
                            -score,
                            mv.from as usize,
                            mv.to as usize,
                            mv.promotion.map_or(0, |p| p as usize + 1),
                        )
                    });
                    let mut actual = MoveList::new(&board);
                    order_moves(&board, &mut actual, tt_move);
                    assert_eq!(
                        actual.as_slice(),
                        expected.as_slice(),
                        "{} turn {turn}",
                        fixture.id
                    );
                    checked += 1;
                }
                board.play_unchecked(source.as_slice()[(turn * 7 + 3) % source.len()]);
            }
        }
        assert!(checked >= 500);
    }

    #[test]
    fn profiling_is_opt_in_and_resets_for_each_search() {
        let mut searcher = Searcher::new(1);
        let position = Position::default();
        let run = |s: &mut Searcher, depth| {
            s.search(
                &position,
                Limits {
                    depth,
                    ..Limits::default()
                },
                Arc::new(AtomicBool::new(false)),
                |_| {},
            )
        };
        run(&mut searcher, 3);
        let old = searcher.profile().clone();
        run(&mut searcher, 1);
        let current = searcher.profile();
        if cfg!(feature = "profile") {
            assert!(current.ordering_calls > 0);
            assert!(current.ordering_keys > 0);
            assert!(current.ordering_keys < old.ordering_keys);
            let mut fresh = Searcher::new(1);
            run(&mut fresh, 1);
            assert_eq!(current.ordering_keys, fresh.profile().ordering_keys);
            assert_eq!(current.generation_calls, fresh.profile().generation_calls);
            assert_eq!(searcher.quiescence_profile(), fresh.quiescence_profile());
        } else {
            assert_eq!(current.ordering_keys, 0);
            assert_eq!(current.generation_ns, 0);
            assert_eq!(current.evaluation_calls, 0);
            assert_eq!(searcher.quiescence_profile(), QuiescenceProfile::default());
        }
    }
}

#[cfg(test)]
mod lazy_ordering_tests {
    use super::*;
    use crate::{position::parse_move, uci::legal_pv};
    use cozy_chess::Color;

    fn assert_same(left: &SearchResult, right: &SearchResult, context: &str) {
        assert_eq!(
            (left.depth, left.nodes, left.score, left.best_move, &left.pv),
            (
                right.depth,
                right.nodes,
                right.score,
                right.best_move,
                &right.pv
            ),
            "{context}"
        );
    }

    fn compare<const PVS: bool, const HISTORY: bool>(position: &Position, limits: Limits) {
        let mut eager = Searcher::new(1);
        let mut lazy = Searcher::new(1);
        let left = eager.search_selected::<PVS, HISTORY, false>(
            position,
            limits.clone(),
            Arc::new(AtomicBool::new(false)),
            |_| {},
        );
        let right = lazy.search_selected::<PVS, HISTORY, true>(
            position,
            limits,
            Arc::new(AtomicBool::new(false)),
            |_| {},
        );
        assert_same(&left, &right, &position.board().to_string());
        assert_eq!(eager.quiet_history, lazy.quiet_history);
        assert_eq!(eager.keys, position.history_keys());
        assert_eq!(lazy.keys, position.history_keys());
        assert!(legal_pv(position.board(), &right.pv));
        if cfg!(feature = "profile") {
            assert_eq!(
                eager.profile.generation_calls,
                lazy.profile.generation_calls
            );
            if !cfg!(feature = "reference-ordering") {
                assert_eq!(eager.profile.ordering_keys, lazy.profile.ordering_keys);
            }
            assert_eq!(
                eager.profile.quiet_history_rewards,
                lazy.profile.quiet_history_rewards
            );
            assert_eq!(
                eager.profile.quiet_history_penalties,
                lazy.profile.quiet_history_penalties
            );
        }
    }

    #[test]
    fn full_search_is_exact_with_and_without_pvs_and_history() {
        for fixture in crate::fixtures::suite() {
            let position = fixture.position().unwrap();
            for depth in [3, 4] {
                let limits = Limits {
                    depth,
                    ..Limits::default()
                };
                compare::<false, false>(&position, limits.clone());
                compare::<true, false>(&position, limits.clone());
                compare::<false, true>(&position, limits.clone());
                compare::<true, true>(&position, limits);
            }
        }
    }

    #[test]
    fn legal_walks_keep_ordered_prefixes_and_frozen_history_keys() {
        let mut checked = 0;
        for fixture in crate::fixtures::suite() {
            let mut board = fixture.position().unwrap().board().clone();
            for turn in 0..8 {
                let source = MoveList::new(&board);
                if source.is_empty() {
                    assert!(LazyMovePicker::new(source.as_slice(), |_| unreachable!()).is_none());
                    break;
                }
                for tt_move in [None, source.as_slice().first().copied()] {
                    let mut eager = Searcher::new(1);
                    for (index, &mv) in source.as_slice().iter().enumerate() {
                        eager.quiet_history.update(
                            board.side_to_move(),
                            mv,
                            (index as i32 % 17 - 8) * 64,
                        );
                    }
                    let mut expected = MoveList::new(&board);
                    eager.order_main::<true>(&board, &mut expected, tt_move);
                    let mut lazy = Searcher::new(1);
                    for &mv in source.as_slice() {
                        lazy.quiet_history.update(
                            board.side_to_move(),
                            mv,
                            eager.quiet_history.score(board.side_to_move(), mv),
                        );
                    }
                    let mut picker = lazy.prepare_lazy_main::<true>(&board, &source, tt_move);
                    // Deliberately reverse priorities after construction.
                    for &mv in source.as_slice() {
                        lazy.quiet_history.update(board.side_to_move(), mv, 4096);
                    }
                    let mut emitted = MoveList::new(&board);
                    for index in 0..source.len() {
                        emitted.as_mut_slice()[index] = picker.next().unwrap();
                        assert_eq!(
                            &emitted.as_slice()[..=index],
                            &expected.as_slice()[..=index],
                            "{} turn {turn}",
                            fixture.id
                        );
                    }
                    assert_eq!(picker.next(), None);
                    checked += 1;
                }
                board.play_unchecked(source.as_slice()[(turn * 7 + 3) % source.len()]);
            }
        }
        assert!(checked >= 200);
    }

    #[test]
    fn cutoff_prefix_penalties_match_even_with_root_exclusions() {
        let board = Board::default();
        let mut expected = MoveList::new(&board);
        order_moves(&board, &mut expected, None);
        for cutoff_index in 0..expected.len() {
            let cutoff = expected.as_slice()[cutoff_index];
            let allowed: Vec<Move> = expected
                .as_slice()
                .iter()
                .enumerate()
                .filter(|(index, mv)| index % 2 == 0 || **mv == cutoff)
                .map(|(_, &mv)| mv)
                .collect();
            let mut eager = Searcher::new(1);
            let mut lazy = Searcher::new(1);
            eager.limits.root_moves = Some(allowed.clone());
            lazy.limits.root_moves = Some(allowed);
            let mut emitted = MoveList::new(&board);
            let mut picker = lazy.prepare_lazy_main::<true>(&board, &emitted, None);
            for slot in emitted.as_mut_slice().iter_mut().take(cutoff_index + 1) {
                *slot = picker.next().unwrap();
            }
            eager.reward_quiet_cutoff(&board, &expected, cutoff, 4, 0);
            lazy.reward_quiet_cutoff(&board, &emitted, cutoff, 4, 0);
            assert_eq!(eager.quiet_history, lazy.quiet_history);
        }
        assert_eq!(
            Color::White,
            board.side_to_move(),
            "this fixture checks White history"
        );
    }

    #[test]
    fn root_filters_and_node_interruptions_preserve_exact_results_and_state() {
        let position = Position::default();
        let a = parse_move(position.board(), "a2a3").unwrap();
        let b = parse_move(position.board(), "h2h3").unwrap();
        for allowed in [None, Some(vec![a]), Some(vec![a, b]), Some(vec![])] {
            for cap in [0, 1, 64, 1024, 4096] {
                let limits = Limits {
                    depth: 5,
                    nodes: Some(cap),
                    root_moves: allowed.clone(),
                    ..Limits::default()
                };
                compare::<false, false>(&position, limits.clone());
                compare::<true, true>(&position, limits);
            }
        }
        let mut eager = Searcher::new(1);
        let mut lazy = Searcher::new(1);
        for nodes in [Some(1024), None, Some(64), None] {
            let limits = Limits {
                depth: 3,
                nodes,
                ..Limits::default()
            };
            let left = eager.search_selected::<true, true, false>(
                &position,
                limits.clone(),
                Arc::new(AtomicBool::new(false)),
                |_| {},
            );
            let right = lazy.search_selected::<true, true, true>(
                &position,
                limits,
                Arc::new(AtomicBool::new(false)),
                |_| {},
            );
            assert_same(&left, &right, "warm TT after interruption");
            assert_eq!(eager.quiet_history, lazy.quiet_history);
            assert_eq!(eager.keys, position.history_keys());
            assert_eq!(lazy.keys, position.history_keys());
        }
    }
}

#[cfg(test)]
mod q_probe_tests {
    use super::*;
    use crate::uci::legal_pv;

    fn positions() -> Vec<Position> {
        let mut positions: Vec<_> = crate::fixtures::suite()
            .map(|fixture| fixture.position().unwrap())
            .collect();
        for &(_, fen, _, _) in &crate::bench::CORPUS {
            positions.push(Position::from_fen(fen).unwrap());
        }
        for fen in [
            "4k3/8/8/8/8/8/P7/4K3 w - - 0 1",
            "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1",
            "7k/6Q1/6K1/8/8/8/8/8 b - - 100 1",
            "4k3/8/8/8/8/8/8/r3K3 w - - 0 1",
        ] {
            positions.push(Position::from_fen(fen).unwrap());
        }
        for mut seed in [1u64, 7, 42, 20261215] {
            let mut position = Position::default();
            for _ in 0..40 {
                positions.push(position.clone());
                let moves = MoveList::new(position.board());
                if moves.is_empty() {
                    break;
                }
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let mv = moves.as_slice()[(seed % moves.len() as u64) as usize];
                let text = crate::position::move_text(position.board(), mv);
                position.play_uci(&text).unwrap();
            }
        }
        assert!(positions.len() >= 120);
        positions
    }

    fn run<const PROBE: bool>(
        position: &Position,
        ply: usize,
        alpha: i32,
        beta: i32,
        nodes: Option<u64>,
        stopped: bool,
    ) -> (Result<i32, Interrupted>, Searcher) {
        let mut searcher = Searcher::new(1);
        searcher.keys = position.history_keys();
        searcher.limits.nodes = nodes;
        searcher.stop.store(stopped, Ordering::Relaxed);
        let result = searcher.quiescence_impl::<PROBE>(position.board(), alpha, beta, ply);
        assert_eq!(searcher.keys, position.history_keys());
        (result, searcher)
    }

    fn compare(position: &Position, ply: usize, alpha: i32, beta: i32, nodes: Option<u64>) {
        let (left, full) = run::<false>(position, ply, alpha, beta, nodes, false);
        let (right, probe) = run::<true>(position, ply, alpha, beta, nodes, false);
        assert_eq!(left.is_err(), right.is_err());
        assert_eq!(left.ok(), right.ok(), "{}", position.board());
        assert_eq!(full.nodes, probe.nodes, "{}", position.board());
        let left_pv: Vec<_> = full.pv[ply][..full.pv_len[ply]]
            .iter()
            .flatten()
            .copied()
            .collect();
        let right_pv: Vec<_> = probe.pv[ply][..probe.pv_len[ply]]
            .iter()
            .flatten()
            .copied()
            .collect();
        assert_eq!(left_pv, right_pv, "{}", position.board());
        assert!(legal_pv(position.board(), &right_pv));
        if cfg!(feature = "profile") {
            let full_q = full.quiescence_profile();
            let probe_q = probe.quiescence_profile();
            assert_eq!(
                full.profile.evaluation_calls,
                probe.profile.evaluation_calls
            );
            assert_eq!(
                full.profile.quiescence_nodes,
                probe.profile.quiescence_nodes
            );
            assert!(probe_q.buffered_moves <= full_q.buffered_moves);
            if cfg!(feature = "q-tactical-ordering") {
                assert_eq!(full.profile.ordering_keys, probe.profile.ordering_keys);
            }
        }
    }

    #[test]
    fn production_dispatch_matches_full_mode_scores_and_history() {
        for position in positions().iter().step_by(9) {
            for budget in [None, Some(7)] {
                let ply = MAX_PLY - 4;
                let (expected, full) = run::<false>(position, ply, -INF, INF, budget, false);
                let mut production = Searcher::new(1);
                production.keys = position.history_keys();
                production.limits.nodes = budget;
                let actual = production.quiescence(position.board(), -INF, INF, ply);
                assert_eq!(actual.is_err(), expected.is_err());
                assert_eq!(actual.ok(), expected.ok(), "{}", position.board());
                assert_eq!(production.nodes, full.nodes);
                assert_eq!(production.keys, position.history_keys());
                assert_eq!(
                    &production.pv[ply][..production.pv_len[ply]],
                    &full.pv[ply][..full.pv_len[ply]]
                );
            }
        }
    }

    #[test]
    fn probe_and_tactical_buffer_match_full_legal_generation() {
        for position in positions() {
            let board = position.board();
            let source = MoveList::new(board);
            let expected: Vec<_> = source
                .as_slice()
                .iter()
                .copied()
                .filter(|&mv| is_tactical(board, mv))
                .collect();
            let mut searcher = Searcher::new(1);
            assert_eq!(searcher.q_legal_probe(board), !source.is_empty());
            let actual = searcher.generate_q_tactical(board);
            assert_eq!(actual.as_slice(), expected.as_slice(), "{board}");
            if cfg!(feature = "profile") {
                let q = searcher.quiescence_profile();
                assert_eq!(q.buffered_moves, expected.len() as u64);
                assert_eq!(q.q_legal_probes, 1);
                assert_eq!(searcher.profile.generation_calls, 2);
            }
        }
    }

    #[test]
    fn probe_preserves_scores_nodes_pvs_and_ply_cap() {
        for position in positions().iter().step_by(7) {
            for ply in [MAX_PLY - 1, MAX_PLY - 2, MAX_PLY - 3] {
                for (alpha, beta) in [(-INF, INF), (-10, 10)] {
                    compare(position, ply, alpha, beta, None);
                }
            }
        }
        for fixture in crate::fixtures::suite() {
            compare(&fixture.position().unwrap(), MAX_PLY - 3, -INF, INF, None);
        }
    }

    #[test]
    fn probe_unwinds_interruption_and_balances_repetition_history() {
        for position in positions().iter().step_by(11) {
            for nodes in [0, 1, 2, 5, 17] {
                compare(position, MAX_PLY - 4, -INF, INF, Some(nodes));
            }
            let (left, full) = run::<false>(position, 0, -INF, INF, None, true);
            let (right, probe) = run::<true>(position, 0, -INF, INF, None, true);
            assert!(left.is_err() && right.is_err());
            assert_eq!(full.nodes, 0);
            assert_eq!(probe.nodes, 0);
        }
    }

    #[test]
    fn probe_avoids_unused_buffers_but_never_quiet_check_evasions() {
        let quiet = Position::from_fen("4k3/8/8/8/8/8/P7/4K3 w - - 0 1").unwrap();
        let (left, full) = run::<false>(&quiet, 0, -INF, -INF + 1, None, false);
        let (right, probe) = run::<true>(&quiet, 0, -INF, -INF + 1, None, false);
        assert_eq!(left.unwrap(), right.unwrap());
        assert_eq!(full.nodes, probe.nodes);
        if cfg!(feature = "profile") {
            let full_q = full.quiescence_profile();
            let probe_q = probe.quiescence_profile();
            assert!(full_q.buffered_moves > 0);
            assert_eq!(probe_q.buffered_moves, 0);
            assert_eq!(probe_q.q_legal_probes, 1);
        }
        let checked = Position::from_fen("4k3/8/8/8/8/8/8/r3K3 w - - 0 1").unwrap();
        let (left, full) = run::<false>(&checked, MAX_PLY - 1, -INF, INF, None, false);
        let (right, probe) = run::<true>(&checked, MAX_PLY - 1, -INF, INF, None, false);
        assert_eq!(left.unwrap(), right.unwrap());
        if cfg!(feature = "profile") {
            let full_q = full.quiescence_profile();
            let probe_q = probe.quiescence_profile();
            assert_eq!(probe_q.q_legal_probes, 0);
            assert_eq!(probe_q.buffered_moves, full_q.buffered_moves);
            assert!(probe_q.buffered_moves > 0);
            assert_eq!(probe.profile.evaluation_calls, 1);
        }
    }
}

#[cfg(test)]
mod tt_profile_tests {
    use super::*;
    use crate::uci::legal_pv;

    fn check_partitions(tt: TtProfile) {
        assert_eq!(
            tt.probes,
            tt.empty
                + tt.collisions
                + tt.root_hits
                + tt.depth_rejected
                + tt.exact_cutoffs
                + tt.lower_cutoffs
                + tt.upper_cutoffs
                + tt.bound_rejected
        );
        assert_eq!(
            tt.stores,
            tt.empty_stores + tt.same_key_stores + tt.collision_stores
        );
    }

    #[test]
    fn tt_diagnostics_classify_every_probe_without_reusing_root_or_shallow_scores() {
        let base = Entry {
            key: 7,
            depth: 4,
            score: tt_encode_score(score_to_tt(30, 3)),
            bound: Bound::Exact,
            best: None,
        };
        let collision = Entry { key: 8, ..base };
        let with_bound = |bound, score| Entry {
            bound,
            score,
            ..base
        };
        let mut tt = TtProfile::default();
        for (entry, depth, ply) in [
            (Entry::default(), 4, 3),
            (collision, 4, 3),
            (base, 4, 0),
            (base, 5, 3),
            (base, 4, 3),
            (with_bound(Bound::Lower, 30), 4, 3),
            (with_bound(Bound::Upper, -30), 4, 3),
            (with_bound(Bound::Lower, 0), 4, 3),
            (with_bound(Bound::Upper, 0), 4, 3),
        ] {
            tt.record_probe(entry, 7, depth, ply, (-20, 20));
        }
        assert_eq!(tt.probes, 9);
        for value in [
            tt.empty,
            tt.collisions,
            tt.root_hits,
            tt.depth_rejected,
            tt.exact_cutoffs,
            tt.lower_cutoffs,
            tt.upper_cutoffs,
        ] {
            assert_eq!(value, 1);
        }
        assert_eq!(tt.bound_rejected, 2);
        check_partitions(tt);
    }

    #[test]
    fn tt_diagnostics_use_mate_normalization_and_current_replacement_slot() {
        let mut tt = TtProfile::default();
        let entry = Entry {
            key: 7,
            depth: 4,
            score: tt_encode_score(score_to_tt(MATE - 10, 3)),
            bound: Bound::Lower,
            best: None,
        };
        tt.record_probe(entry, 7, 4, 6, (MATE - 15, MATE - 12));
        assert_eq!(tt.bound_rejected, 1);
        tt.record_store(Entry::default(), 7);
        tt.record_store(entry, 7);
        tt.record_store(Entry { key: 8, ..entry }, 7);
        assert_eq!(tt.empty_stores, 1);
        assert_eq!(tt.same_key_stores, 1);
        assert_eq!(tt.collision_stores, 1);
        check_partitions(tt);
    }

    #[test]
    fn tt_diagnostics_partition_real_searches_reset_and_match_legacy_counters() {
        let position = Position::default();
        let mut searcher = Searcher::new(1);
        for round in 0..2 {
            #[cfg(feature = "profile")]
            {
                searcher.tt_profile.probes = u64::MAX;
            }
            let result = searcher.search(
                &position,
                Limits {
                    depth: 4,
                    ..Limits::default()
                },
                Arc::new(AtomicBool::new(false)),
                |_| {},
            );
            assert!(legal_pv(position.board(), &result.pv));
            let tt = searcher.tt_profile();
            check_partitions(tt);
            if cfg!(feature = "profile") {
                let p = searcher.profile();
                assert!(tt.probes > 0);
                if round == 0 {
                    assert!(tt.stores > 0);
                }
                // A warm search may finish entirely through existing score cutoffs.
                assert_eq!(p.tt_hits, tt.probes - tt.empty - tt.collisions);
                assert_eq!(
                    p.tt_cutoffs,
                    tt.exact_cutoffs + tt.lower_cutoffs + tt.upper_cutoffs
                );
                assert!(tt.probes <= result.nodes - p.quiescence_nodes);
            } else {
                assert_eq!(tt, TtProfile::default());
            }
        }
    }
}

#[cfg(test)]
mod q_batch_tests {
    use super::*;

    fn check(board: &Board, reference: &mut Searcher, candidate: &mut Searcher) {
        let mut expected = Vec::new();
        board.generate_moves(|batch| {
            for mv in batch {
                if is_tactical(board, mv) {
                    expected.push(mv);
                }
            }
            false
        });
        let before = reference.generate_q_tactical(board);
        let after = candidate.generate_q_tactical_batched(board);
        assert_eq!(before.as_slice(), expected.as_slice(), "{board}");
        assert_eq!(after.as_slice(), expected.as_slice(), "{board}");
        if cfg!(feature = "profile") {
            let left = reference.quiescence_profile();
            let right = candidate.quiescence_profile();
            assert_eq!(left.q_filter_batches, right.q_filter_batches);
            assert_eq!(left.buffered_moves, right.buffered_moves);
            assert_eq!(right.q_filter_checks, 0);
            assert_eq!(
                reference.profile.generated_moves,
                candidate.profile.generated_moves
            );
            assert_eq!(
                reference.profile.generation_calls,
                candidate.profile.generation_calls
            );
        }
    }

    #[test]
    fn batch_masks_match_the_raw_tactical_sequence_on_thousands_of_legal_positions() {
        let mut tested = 0;
        let mut reference = Searcher::new(1);
        let mut candidate = Searcher::new(1);
        for mut state in [1u64, 7, 42, 123, 456, 789, 20261215, 20261216] {
            let mut board = Board::default();
            for _ in 0..320 {
                check(&board, &mut reference, &mut candidate);
                tested += 1;
                let moves = MoveList::new(&board);
                if moves.is_empty() || board.halfmove_clock() >= 100 {
                    board = Board::default();
                    continue;
                }
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                let mv = moves.as_slice()[(state % moves.len() as u64) as usize];
                board.play_unchecked(mv);
            }
        }
        assert_eq!(tested, 2560);
    }

    #[test]
    fn batch_masks_keep_ep_promotions_underpromotions_and_exclude_castling() {
        let mut reference = Searcher::new(1);
        let mut candidate = Searcher::new(1);
        for fixture in crate::fixtures::suite().chain(crate::fixtures::SMOKE_OPENINGS.iter()) {
            check(
                fixture.position().unwrap().board(),
                &mut reference,
                &mut candidate,
            );
        }
        for fen in [
            "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
            "k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
            "4k3/8/8/8/3pP3/8/8/4K3 b - e3 0 1",
            "1r5k/P7/8/8/8/8/8/4K3 w - - 0 1",
            "4k3/8/8/8/8/8/p7/1R5K b - - 0 1",
            "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1",
            "4k3/qqqq4/8/8/8/8/QQQQ4/4K3 w - - 0 1",
            "4k3/8/8/8/8/8/8/r3K3 w - - 0 1",
        ] {
            check(&fen.parse().unwrap(), &mut reference, &mut candidate);
        }
    }

    #[test]
    fn batch_masks_remove_quiet_move_predicates_without_claiming_less_generation() {
        let board = Board::default();
        let mut reference = Searcher::new(1);
        let mut candidate = Searcher::new(1);
        assert!(reference.generate_q_tactical(&board).is_empty());
        assert!(candidate.generate_q_tactical_batched(&board).is_empty());
        if cfg!(feature = "profile") {
            assert_eq!(reference.quiescence_profile().q_filter_checks, 20);
            assert_eq!(candidate.quiescence_profile().q_filter_checks, 0);
            assert_eq!(reference.profile.generated_moves, 20);
            assert_eq!(candidate.profile.generated_moves, 20);
            assert!(candidate.quiescence_profile().q_filter_batches > 0);
        }
    }
}

#[cfg(test)]
mod evaluation_cache_tests {
    use super::*;

    #[test]
    fn static_evaluator_matches_raw_hce_repeated_queries_and_clear() {
        let mut searcher = Searcher::new(1);
        for fixture in crate::fixtures::suite().chain(crate::fixtures::SMOKE_OPENINGS.iter()) {
            let position = fixture.position().unwrap();
            for _ in 0..2 {
                assert_eq!(
                    searcher.static_eval(position.board()),
                    evaluate(position.board())
                );
            }
            searcher.clear();
            assert_eq!(
                searcher.static_eval(position.board()),
                evaluate(position.board())
            );
        }
        let e = searcher.evaluation_profile();
        assert_eq!(
            e.computations + e.cache_hits,
            searcher.profile.evaluation_calls
        );
        if cfg!(all(feature = "static-eval-cache", feature = "profile")) {
            assert!(e.cache_hits > 0 && e.computations > 0);
            assert_eq!(e.cache_misses, e.computations);
        } else {
            assert_eq!(e.cache_hits, 0);
            assert_eq!(e.cache_misses, 0);
        }
        assert_eq!(
            searcher.evaluation_cache_bytes() > 0,
            cfg!(feature = "static-eval-cache")
        );
        assert!(searcher.evaluation_cache_bytes() <= 1024 * 1024);
    }

    #[test]
    fn evaluation_accounting_resets_per_search_with_warm_cache_and_after_clear() {
        let position = Position::default();
        let mut searcher = Searcher::new(1);
        for clear in [true, false, true] {
            if clear {
                searcher.clear();
            }
            let result = searcher.search(
                &position,
                Limits {
                    depth: 3,
                    ..Limits::default()
                },
                Arc::new(AtomicBool::new(false)),
                |_| {},
            );
            assert!(crate::uci::legal_pv(position.board(), &result.pv));
            let e = searcher.evaluation_profile();
            assert_eq!(
                e.computations + e.cache_hits,
                searcher.profile.evaluation_calls
            );
            if cfg!(all(feature = "static-eval-cache", feature = "profile")) {
                assert_eq!(e.cache_misses, e.computations);
            } else {
                assert_eq!(e.cache_hits + e.cache_misses, 0);
            }
        }
    }
}

#[cfg(test)]
mod q_source_tests {
    use super::*;

    fn check(board: &Board, reference: &mut Searcher, candidate: &mut Searcher) {
        let full = MoveList::new(board);
        let expected: Vec<_> = full
            .as_slice()
            .iter()
            .copied()
            .filter(|&mv| is_tactical(board, mv))
            .collect();
        let mask = candidate.q_tactical_sources(board);
        for mv in &expected {
            assert!(mask.has(mv.from), "missing tactical source {mv}: {board}");
        }
        let before = reference.generate_q_tactical_batched(board);
        let after = candidate.generate_q_tactical_sourced(board);
        assert_eq!(before.as_slice(), expected.as_slice(), "{board}");
        assert_eq!(after.as_slice(), expected.as_slice(), "{board}");
        if cfg!(feature = "profile") {
            assert_eq!(
                reference.quiescence_profile().buffered_moves,
                candidate.quiescence_profile().buffered_moves
            );
            assert_eq!(
                reference.profile.generation_calls - candidate.profile.generation_calls,
                candidate.quiescence_profile().q_source_empty
            );
            assert!(candidate.profile.generated_moves <= reference.profile.generated_moves);
        }
    }

    #[test]
    fn conservative_sources_never_drop_or_reorder_legal_tactics_on_seeded_walks() {
        let mut reference = Searcher::new(1);
        let mut candidate = Searcher::new(1);
        let mut tested = 0;
        for mut state in [1u64, 7, 42, 123, 456, 789, 20261215, 20261216] {
            let mut board = Board::default();
            for _ in 0..320 {
                check(&board, &mut reference, &mut candidate);
                tested += 1;
                let moves = MoveList::new(&board);
                if moves.is_empty() || board.halfmove_clock() >= 100 {
                    board = Board::default();
                    continue;
                }
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                board.play_unchecked(moves.as_slice()[(state % moves.len() as u64) as usize]);
            }
        }
        assert_eq!(tested, 2560);
    }

    #[test]
    fn conservative_sources_cover_pins_ep_promotions_check_and_promoted_material() {
        let mut reference = Searcher::new(1);
        let mut candidate = Searcher::new(1);
        for fixture in crate::fixtures::suite().chain(crate::fixtures::SMOKE_OPENINGS.iter()) {
            check(
                fixture.position().unwrap().board(),
                &mut reference,
                &mut candidate,
            );
        }
        for fen in [
            "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
            "k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
            "4k3/8/8/8/3pP3/8/8/4K3 b - e3 0 1",
            "1r5k/P7/8/8/8/8/8/4K3 w - - 0 1",
            "4k3/8/8/8/8/8/p7/1R5K b - - 0 1",
            "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1",
            "4k3/qqqq4/8/8/8/8/QQQQ4/4K3 w - - 0 1",
            "4k3/8/8/8/8/8/8/r3K3 w - - 0 1",
        ] {
            check(&fen.parse().unwrap(), &mut reference, &mut candidate);
        }
    }

    #[test]
    fn empty_tactical_sources_skip_only_the_second_generator_not_legal_existence() {
        let board = Board::default();
        let mut reference = Searcher::new(1);
        let mut candidate = Searcher::new(1);
        assert!(reference.q_legal_probe(&board));
        assert!(candidate.q_legal_probe(&board));
        assert!(reference.generate_q_tactical_batched(&board).is_empty());
        assert!(candidate.generate_q_tactical_sourced(&board).is_empty());
        if cfg!(feature = "profile") {
            assert_eq!(reference.profile.generation_calls, 2);
            assert_eq!(candidate.profile.generation_calls, 1);
            let q = candidate.quiescence_profile();
            assert_eq!(q.q_legal_probes, 1);
            assert_eq!(q.q_source_masks, 1);
            assert_eq!(q.q_source_empty, 1);
            assert_eq!(q.q_source_candidates, 0);
            assert!(q.q_source_attack_calls > 0);
            assert_eq!(q.buffered_moves, 0);
        }
    }
}

#[cfg(test)]
mod aspiration_tests {
    use super::*;
    use crate::{position::parse_move, uci::legal_pv};

    fn root_context(position: &Position) -> u64 {
        let keys = position.history_keys();
        let begin = keys
            .len()
            .saturating_sub(position.board().halfmove_clock() as usize + 1);
        keys[begin..]
            .iter()
            .fold(0, |context, &key| next_context(context, key))
    }

    fn prepared(position: &Position) -> Searcher {
        let mut searcher = Searcher::new(1);
        searcher.keys = position.history_keys();
        searcher.keys.reserve(MAX_PLY);
        searcher
    }

    fn run<const PVS: bool, const HISTORY: bool, const ASP: bool>(
        position: &Position,
        limits: Limits,
    ) -> (SearchResult, Searcher, Vec<SearchInfo>) {
        let original = position.board().clone();
        let mut searcher = Searcher::new(1);
        let mut reports = Vec::new();
        let result = searcher.search_aspirated::<PVS, HISTORY, false, ASP>(
            position,
            limits,
            Arc::new(AtomicBool::new(false)),
            |info| reports.push(info.clone()),
        );
        assert_eq!(position.board(), &original);
        assert_eq!(searcher.keys, position.history_keys());
        assert!(legal_pv(position.board(), &result.pv));
        if let Some(best) = result.best_move {
            assert!(position.board().is_legal(best));
        }
        (result, searcher, reports)
    }

    fn compare<const PVS: bool, const HISTORY: bool>(position: &Position, depth: u8) {
        let limits = Limits {
            depth,
            ..Limits::default()
        };
        let (reference, _, _) = run::<PVS, HISTORY, false>(position, limits.clone());
        let (candidate, _, _) = run::<PVS, HISTORY, true>(position, limits);
        assert_eq!(reference.depth, candidate.depth);
        assert_eq!(reference.score, candidate.score, "{}", position.board());
        if let Some(best) = candidate.best_move {
            let (forced, _, _) = run::<PVS, HISTORY, false>(
                position,
                Limits {
                    depth,
                    root_moves: Some(vec![best]),
                    ..Limits::default()
                },
            );
            assert_eq!(reference.score, forced.score, "candidate root not optimal");
        }
    }

    #[test]
    fn aspiration_preserves_raw_scores_and_optimal_roots_on_fixtures_and_mined_histories() {
        assert_eq!(ASPIRATION_START_DEPTH, 5);
        assert_eq!(ASPIRATION_HALF_WIDTH, 25);
        for fixture in crate::fixtures::suite().step_by(4) {
            let position = fixture.position().unwrap();
            compare::<true, false>(&position, 5);
            compare::<true, true>(&position, 5);
        }
        for fixture in &crate::fixtures::MINED_SMOKE {
            compare::<true, true>(&fixture.position().unwrap(), 5);
        }
        for fen in [
            "7k/8/5K2/8/5Q2/8/8/8 w - - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        ] {
            compare::<false, false>(&Position::from_fen(fen).unwrap(), 5);
        }
    }

    #[test]
    fn failed_and_exact_edge_windows_retry_to_the_full_raw_score() {
        let position = Position::default();
        let (reference, _, _) = run::<true, true, false>(
            &position,
            Limits {
                depth: 5,
                ..Limits::default()
            },
        );
        for offset in [-100, -25, 25, 100] {
            let mut searcher = prepared(&position);
            let score = searcher
                .aspiration_root::<true, true, false>(
                    position.board(),
                    5,
                    reference.score + offset,
                    root_context(&position),
                )
                .unwrap();
            assert_eq!(score, reference.score);
            assert_eq!(searcher.keys, position.history_keys());
            if cfg!(all(feature = "aspiration", feature = "profile")) {
                let p = searcher.aspiration_profile();
                assert_eq!(p.narrow_attempts, 1);
                assert_eq!(p.full_researches, 1);
                assert_eq!(p.fail_lows, u64::from(offset > 0));
                assert_eq!(p.fail_highs, u64::from(offset < 0));
                assert_eq!(p.window_successes, 0);
            }
        }
    }

    #[test]
    fn retry_budgets_accumulate_and_history_unwinds_on_full_retry_interruption() {
        let position = Position::default();
        let (reference, _, _) = run::<true, true, false>(
            &position,
            Limits {
                depth: 5,
                ..Limits::default()
            },
        );
        let center = reference.score + 100;
        let context = root_context(&position);
        let mut calibration = prepared(&position);
        calibration
            .negamax::<true, true, false>(position.board(), 5, center - 25, center + 25, 0, context)
            .unwrap();
        let cap = calibration.nodes;
        let mut searcher = prepared(&position);
        searcher.limits.nodes = Some(cap);
        let result =
            searcher.aspiration_root::<true, true, false>(position.board(), 5, center, context);
        assert!(result.is_err());
        assert_eq!(searcher.nodes, cap);
        assert_eq!(searcher.keys, position.history_keys());
        if cfg!(all(feature = "aspiration", feature = "profile")) {
            let p = searcher.aspiration_profile();
            assert_eq!(p.fail_lows, 1);
            assert_eq!(p.full_researches, 1);
            assert_eq!(p.research_interruptions, 1);
            assert_eq!(p.reported_iterations, 0);
        }
    }

    #[test]
    fn interrupted_first_narrow_iteration_keeps_last_exact_publication() {
        let position = Position::default();
        let (_, _, reports) = run::<true, true, true>(
            &position,
            Limits {
                depth: 5,
                ..Limits::default()
            },
        );
        let previous = reports.iter().find(|info| info.depth == 4).unwrap();
        let (result, searcher, bounded_reports) = run::<true, true, true>(
            &position,
            Limits {
                depth: 5,
                nodes: Some(previous.nodes + 1),
                ..Limits::default()
            },
        );
        assert_eq!(result.depth, 4);
        assert_eq!(result.score, previous.score);
        assert_eq!(result.pv, previous.pv);
        assert_eq!(bounded_reports.len(), 4);
        assert_eq!(result.nodes, previous.nodes + 1);
        if cfg!(all(feature = "aspiration", feature = "profile")) {
            let p = searcher.aspiration_profile();
            assert_eq!(p.narrow_interruptions, 1);
            assert_eq!(p.reported_iterations, 4);
            assert_eq!(p.full_researches, 0);
        }
    }

    #[test]
    fn mate_scores_and_draw_history_are_not_replaced_by_window_bounds() {
        for fen in [
            "7k/8/5K2/8/5Q2/8/8/8 w - - 0 1",
            "7k/8/5K1Q/8/8/8/8/8 b - - 0 1",
        ] {
            let position = Position::from_fen(fen).unwrap();
            let (reference, _, _) = run::<true, true, false>(
                &position,
                Limits {
                    depth: 5,
                    ..Limits::default()
                },
            );
            assert!(reference.score.abs() >= MATE_THRESHOLD);
            let mut searcher = prepared(&position);
            let score = searcher
                .aspiration_root::<true, true, false>(
                    position.board(),
                    5,
                    0,
                    root_context(&position),
                )
                .unwrap();
            assert_eq!(score, reference.score);
            if cfg!(all(feature = "aspiration", feature = "profile")) {
                assert_eq!(searcher.aspiration_profile().full_researches, 1);
            }
            let mut direct = prepared(&position);
            let score = direct
                .aspiration_root::<true, true, false>(
                    position.board(),
                    5,
                    reference.score,
                    root_context(&position),
                )
                .unwrap();
            assert_eq!(score, reference.score);
            if cfg!(all(feature = "aspiration", feature = "profile")) {
                assert_eq!(direct.aspiration_profile().narrow_attempts, 0);
                assert_eq!(direct.aspiration_profile().direct_requests, 1);
            }
        }
        for fixture in crate::fixtures::suite().filter(|fixture| {
            matches!(
                fixture.id,
                "rule50" | "history-twofold" | "history-threefold"
            )
        }) {
            compare::<true, true>(&fixture.position().unwrap(), 5);
        }
    }

    #[test]
    fn root_filters_empty_roots_and_immediate_stop_keep_safe_fallbacks() {
        let position = Position::default();
        for text in ["a2a3", "h2h3", "e2e4"] {
            let allowed = parse_move(position.board(), text).unwrap();
            let limits = Limits {
                depth: 5,
                root_moves: Some(vec![allowed]),
                ..Limits::default()
            };
            let (reference, _, _) = run::<true, true, false>(&position, limits.clone());
            let (candidate, _, _) = run::<true, true, true>(&position, limits);
            assert_eq!(candidate.best_move, Some(allowed));
            assert_eq!(candidate.score, reference.score);
        }
        let (empty, _, reports) = run::<true, true, true>(
            &position,
            Limits {
                root_moves: Some(vec![]),
                ..Limits::default()
            },
        );
        assert!(empty.best_move.is_none() && reports.is_empty());
        let mut stopped = Searcher::new(1);
        let result = stopped.search_aspirated::<true, true, false, true>(
            &position,
            Limits::default(),
            Arc::new(AtomicBool::new(true)),
            |_| {},
        );
        assert_eq!(result.depth, 0);
        assert!(position.board().is_legal(result.best_move.unwrap()));
        assert_eq!(stopped.keys, position.history_keys());
    }

    #[test]
    fn warm_tables_root_filters_clock_stops_and_recovery_keep_exact_results() {
        let position = Position::default();
        let mut full = Searcher::new(1);
        let mut asp = Searcher::new(1);
        for root in [None, Some("a2a3"), Some("h2h3"), None] {
            let allowed = root.map(|text| vec![parse_move(position.board(), text).unwrap()]);
            let limits = Limits {
                depth: 5,
                root_moves: allowed.clone(),
                ..Limits::default()
            };
            let reference = full.search_aspirated::<true, true, false, false>(
                &position,
                limits.clone(),
                Arc::new(AtomicBool::new(false)),
                |_| {},
            );
            let candidate = asp.search_aspirated::<true, true, false, true>(
                &position,
                limits,
                Arc::new(AtomicBool::new(false)),
                |_| {},
            );
            assert_eq!(candidate.depth, reference.depth);
            assert_eq!(candidate.score, reference.score);
            assert!(legal_pv(position.board(), &candidate.pv));
            if let Some(moves) = allowed {
                assert_eq!(candidate.best_move, moves.first().copied());
            }
            assert_eq!(asp.keys, position.history_keys());
        }
        for (hard, soft, expected_depth) in [
            (Some(Duration::ZERO), None, 0),
            (None, Some(Duration::ZERO), 1),
        ] {
            let bounded = asp.search_aspirated::<true, true, false, true>(
                &position,
                Limits {
                    depth: 5,
                    hard_time: hard,
                    soft_time: soft,
                    ..Limits::default()
                },
                Arc::new(AtomicBool::new(false)),
                |_| {},
            );
            assert_eq!(bounded.depth, expected_depth);
            assert!(position.board().is_legal(bounded.best_move.unwrap()));
            assert_eq!(asp.keys, position.history_keys());
        }
        asp.clear();
        let recovered = asp.search_aspirated::<true, true, false, true>(
            &position,
            Limits {
                depth: 5,
                ..Limits::default()
            },
            Arc::new(AtomicBool::new(false)),
            |_| {},
        );
        let (fresh, _, _) = run::<true, true, true>(
            &position,
            Limits {
                depth: 5,
                ..Limits::default()
            },
        );
        assert_eq!(recovered.nodes, fresh.nodes);
        assert_eq!(recovered.score, fresh.score);
        assert_eq!(recovered.pv, fresh.pv);
    }

    #[cfg(not(feature = "aspiration"))]
    #[test]
    fn full_mode_is_exact_with_unmodified_disabled_production_dispatch() {
        for fixture in crate::fixtures::suite().step_by(4) {
            let position = fixture.position().unwrap();
            let limits = Limits {
                depth: 5,
                ..Limits::default()
            };
            let original = Searcher::new(1).search_selected::<true, true, false>(
                &position,
                limits.clone(),
                Arc::new(AtomicBool::new(false)),
                |_| {},
            );
            let (copy, _, _) = run::<true, true, false>(&position, limits);
            assert_eq!(original.depth, copy.depth);
            assert_eq!(original.nodes, copy.nodes);
            assert_eq!(original.score, copy.score);
            assert_eq!(original.best_move, copy.best_move);
            assert_eq!(original.pv, copy.pv);
        }
    }

    #[cfg(feature = "aspiration")]
    #[test]
    fn production_dispatch_matches_the_opt_in_mode_and_profile_partitions() {
        let position = Position::default();
        let limits = Limits {
            depth: 5,
            ..Limits::default()
        };
        let mut production = Searcher::new(1);
        let actual = production.search(
            &position,
            limits.clone(),
            Arc::new(AtomicBool::new(false)),
            |_| {},
        );
        let mut expected_searcher = Searcher::new(1);
        let expected = expected_searcher.search_aspirated::<
            { cfg!(feature = "pvs") },
            { cfg!(feature = "quiet-history") },
            { cfg!(feature = "lazy-ordering") },
            true,
        >(&position, limits, Arc::new(AtomicBool::new(false)), |_| {});
        assert_eq!(actual.nodes, expected.nodes);
        assert_eq!(actual.score, expected.score);
        assert_eq!(actual.best_move, expected.best_move);
        assert_eq!(actual.pv, expected.pv);
        if cfg!(feature = "profile") {
            let p = production.aspiration_profile();
            assert_eq!(p.reported_iterations, actual.depth as u64);
            assert_eq!(p.full_researches, p.fail_lows + p.fail_highs);
            assert_eq!(
                p.narrow_attempts,
                p.narrow_interruptions + p.window_successes + p.fail_lows + p.fail_highs
            );
            assert_eq!(
                p.reported_iterations,
                p.direct_requests - p.direct_interruptions + p.window_successes + p.full_researches
                    - p.research_interruptions
            );
        }
    }
}

#[cfg(test)]
mod packed_order_tests {
    use super::*;
    use crate::history::HISTORY_LIMIT;
    use cozy_chess::Square;

    #[test]
    fn scalar_key_roundtrips_every_square_and_promotion_representation() {
        for from in Square::ALL {
            for to in Square::ALL {
                for promotion in std::iter::once(None).chain(Piece::ALL.map(Some)) {
                    let mv = Move {
                        from,
                        to,
                        promotion,
                    };
                    for (primary, history) in [
                        (i32::MIN, -HISTORY_LIMIT),
                        (-1_032_000, -1),
                        (-1, 0),
                        (0, 1),
                        (10_000, HISTORY_LIMIT),
                        (i32::MAX, i16::MAX as i32),
                    ] {
                        assert_eq!(unpack_move(packed_key(primary, history, mv)), mv);
                    }
                }
            }
        }
    }

    #[test]
    fn scalar_order_matches_signed_lexical_order_including_extreme_primary_keys() {
        let mv: Move = "a1h8".parse().unwrap();
        let mut tuples = Vec::new();
        for primary in [i32::MIN, -1_032_000, -1, 0, 10_000, i32::MAX] {
            for history in [
                i16::MIN as i32,
                -HISTORY_LIMIT,
                -1,
                0,
                1,
                HISTORY_LIMIT,
                i16::MAX as i32,
            ] {
                tuples.push((primary, history, mv));
            }
        }
        for &(a, ah, am) in &tuples {
            for &(b, bh, bm) in &tuples {
                assert_eq!(
                    (a, ah).cmp(&(b, bh)),
                    packed_key(a, ah, am).cmp(&packed_key(b, bh, bm))
                );
            }
        }
        assert!(std::panic::catch_unwind(|| packed_key(0, 32768, mv)).is_err());
        assert!(std::panic::catch_unwind(|| packed_key(0, -32769, mv)).is_err());
    }

    fn check(board: &Board) {
        let source = MoveList::new(board);
        for tt in [
            None,
            source.as_slice().first().copied(),
            source.as_slice().last().copied(),
        ] {
            for learned in [false, true] {
                let mut history = QuietHistory::default();
                if learned {
                    for (index, &mv) in source.as_slice().iter().enumerate() {
                        let bonus = match index % 4 {
                            0 => -HISTORY_LIMIT,
                            1 => HISTORY_LIMIT,
                            2 => 17,
                            _ => -31,
                        };
                        history.update(board.side_to_move(), mv, bonus);
                    }
                }
                let mut expected = source.as_slice().to_vec();
                expected.sort_unstable_by_key(|&mv| quiet_history_key(board, mv, tt, &history));
                let mut actual = MoveList::new(board);
                let calls = order_packed(&mut actual, |mv| {
                    let key = quiet_history_key(board, mv, tt, &history);
                    packed_key(key.0, key.1, mv)
                });
                assert_eq!(actual.as_slice(), expected.as_slice(), "{board}");
                assert_eq!(
                    calls,
                    if source.len() < 2 {
                        0
                    } else {
                        source.len() as u64
                    }
                );
                if !learned {
                    let mut plain = MoveList::new(board);
                    order_packed(&mut plain, |mv| {
                        packed_key(ordering_key(board, mv, tt).0, 0, mv)
                    });
                    assert_eq!(plain.as_slice(), expected.as_slice());
                }
                let mut dispatched = MoveList::new(board);
                order_moves_with_history(board, &mut dispatched, tt, &history);
                assert_eq!(dispatched.as_slice(), expected.as_slice());
            }
        }
    }

    #[test]
    fn scalar_sort_matches_full_tuple_sequences_on_2560_legal_seeded_boards() {
        let mut tested = 0;
        for mut state in [1u64, 7, 42, 123, 456, 789, 20261215, 20261216] {
            let mut board = Board::default();
            for _ in 0..320 {
                check(&board);
                tested += 1;
                let moves = MoveList::new(&board);
                if moves.is_empty() || board.halfmove_clock() >= 100 {
                    board = Board::default();
                    continue;
                }
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                board.play_unchecked(moves.as_slice()[(state % moves.len() as u64) as usize]);
            }
        }
        assert_eq!(tested, 2560);
    }

    #[test]
    fn scalar_sort_covers_special_moves_mined_histories_and_scratch_sizes() {
        for fixture in crate::fixtures::suite()
            .chain(crate::fixtures::SMOKE_OPENINGS.iter())
            .chain(crate::fixtures::MINED_SMOKE.iter())
        {
            check(fixture.position().unwrap().board());
        }
        for fen in [
            "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
            "k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
            "4k3/8/8/8/3pP3/8/8/4K3 b - e3 0 1",
            "1r5k/P7/8/8/8/8/8/4K3 w - - 0 1",
            "4k3/8/8/8/8/8/p7/1R5K b - - 0 1",
            "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1",
            "4k3/8/8/8/8/8/8/r3K3 w - - 0 1",
            "7k/6Q1/6K1/8/8/8/8/8 b - - 100 1",
        ] {
            check(&fen.parse().unwrap());
        }
        let ordinary =
            std::mem::size_of::<[((i32, u8, u8, u8), Move); crate::position::MAX_MOVES]>();
        let history =
            std::mem::size_of::<[((i32, i32, u8, u8, u8), Move); crate::position::MAX_MOVES]>();
        let packed = std::mem::size_of::<[u64; crate::position::MAX_MOVES]>();
        assert!(packed < ordinary && packed < history);
        println!("packed_scratch ordinary_bytes={ordinary} history_bytes={history} packed_bytes={packed}");
    }
}

#[cfg(test)]
mod small_scratch_tests {
    use super::*;
    use cozy_chess::Square;

    fn synthetic(len: usize) -> MoveList {
        let mut list = MoveList::empty();
        for index in (0..len).rev() {
            list.push(Move {
                from: Square::ALL[index / 64],
                to: Square::ALL[index % 64],
                promotion: None,
            });
        }
        list
    }

    #[test]
    fn short_route_boundaries_preserve_all_moves_and_key_call_counts() {
        for len in [0, 1, 2, 15, 16, 17, 255, 256] {
            let mut list = synthetic(len);
            let mut expected = list.as_slice().to_vec();
            expected.sort_unstable_by_key(|mv| (mv.from as u8, mv.to as u8));
            let mut calls = 0;
            let returned = order_packed(&mut list, |mv| {
                calls += 1;
                packed_key(0, 0, mv)
            });
            assert_eq!(list.as_slice(), expected.as_slice());
            let expected_calls = if len < 2 { 0 } else { len };
            assert_eq!(calls, expected_calls);
            assert_eq!(returned, expected_calls as u64);
            let capacity = if cfg!(feature = "packed-small-scratch") && len <= 16 {
                16
            } else {
                256
            };
            assert_eq!(packed_scratch_capacity(len), capacity);
        }
    }

    #[cfg(feature = "packed-small-scratch")]
    #[test]
    fn undersized_generic_buffer_refuses_instead_of_truncating() {
        let mut list = synthetic(17);
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            sort_packed_with_capacity::<16>(&mut list, |mv| packed_key(0, 0, mv));
        }))
        .is_err());
    }

    #[test]
    fn instrumentation_partitions_and_search_clear_reset_are_exact() {
        let position = Position::default();
        let limits = Limits {
            depth: 3,
            ..Limits::default()
        };
        let mut searcher = Searcher::new(1);
        searcher.search(
            &position,
            limits.clone(),
            Arc::new(AtomicBool::new(false)),
            |_| {},
        );
        let first = searcher.ordering_scratch_profile();
        if cfg!(all(
            feature = "packed-ordering",
            feature = "profile",
            not(feature = "reference-ordering")
        )) {
            assert!(first.sorts > 0);
            assert_eq!(first.sorts, first.small_sorts + first.large_sorts);
            assert_eq!(first.moves, first.small_moves + first.large_moves);
            assert_eq!(
                first.logical_scratch_slots,
                first.small_sorts * 16 + first.large_sorts * 256
            );
            assert!(first.sorts <= searcher.profile().ordering_calls);
            if !cfg!(feature = "lazy-ordering") {
                assert_eq!(first.moves, searcher.profile().ordering_keys);
            }
            if !cfg!(feature = "packed-small-scratch") {
                assert_eq!(first.small_sorts, 0);
                assert_eq!(first.logical_scratch_slots, first.sorts * 256);
            }
        } else {
            assert_eq!(first, OrderingScratchProfile::default());
        }
        searcher.clear();
        assert_eq!(
            searcher.ordering_scratch_profile(),
            OrderingScratchProfile::default()
        );
        searcher.search(&position, limits, Arc::new(AtomicBool::new(false)), |_| {});
        assert_eq!(searcher.ordering_scratch_profile(), first);
        let capped = searcher.search(
            &position,
            Limits {
                nodes: Some(0),
                ..Limits::default()
            },
            Arc::new(AtomicBool::new(false)),
            |_| {},
        );
        assert_eq!(capped.depth, 0);
        assert_eq!(
            searcher.ordering_scratch_profile(),
            OrderingScratchProfile::default()
        );
    }
}

#[cfg(test)]
mod q_pawn_source_tests {
    use super::*;
    use cozy_chess::{BitBoard, Color, Square};

    fn oracle(pawns: BitBoard, targets: BitBoard, color: Color) -> BitBoard {
        let mut result = BitBoard::EMPTY;
        for from in pawns {
            if !(cozy_chess::get_pawn_attacks(from, color) & targets).is_empty() {
                result |= from.bitboard();
            }
        }
        result
    }

    #[test]
    fn inverse_pawn_map_matches_all_square_pairs_both_colors_and_edges() {
        for color in Color::ALL {
            for from in Square::ALL {
                for target in Square::ALL {
                    let pawns = from.bitboard();
                    let targets = target.bitboard();
                    assert_eq!(
                        pawn_capture_sources(pawns, targets, color),
                        oracle(pawns, targets, color),
                        "{color:?} {from} {target}"
                    );
                }
            }
            for pawns in [
                BitBoard::EMPTY,
                BitBoard::FULL,
                cozy_chess::File::A.bitboard(),
                cozy_chess::File::H.bitboard(),
            ] {
                for targets in [
                    BitBoard::EMPTY,
                    BitBoard::FULL,
                    cozy_chess::Rank::First.bitboard(),
                    cozy_chess::Rank::Eighth.bitboard(),
                ] {
                    assert_eq!(
                        pawn_capture_sources(pawns, targets, color),
                        oracle(pawns, targets, color)
                    );
                }
            }
        }
    }

    #[test]
    fn inverse_pawn_map_matches_arbitrary_multi_bit_oracle() {
        let mut state = 20261216u64;
        for _ in 0..4096 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let pawns = BitBoard(state);
            state = state.rotate_left(23).wrapping_mul(0x517c_c1b7_2722_0a95);
            let targets = BitBoard(state);
            for color in Color::ALL {
                assert_eq!(
                    pawn_capture_sources(pawns, targets, color),
                    oracle(pawns, targets, color)
                );
            }
        }
    }

    fn check(board: &Board, reference: &mut Searcher, candidate: &mut Searcher) {
        let before_reference = reference.quiescence_profile();
        let before_candidate = candidate.quiescence_profile();
        let expected = reference.q_tactical_sources_loop_reference(board);
        let actual = candidate.q_tactical_sources(board);
        assert_eq!(actual, expected, "{board}");
        let old = reference.quiescence_profile();
        let new = candidate.quiescence_profile();
        if cfg!(feature = "profile") {
            let saved = (old.q_source_attack_calls - before_reference.q_source_attack_calls)
                - (new.q_source_attack_calls - before_candidate.q_source_attack_calls);
            let maps = new.q_pawn_maps - before_candidate.q_pawn_maps;
            let origins = new.q_pawn_origins - before_candidate.q_pawn_origins;
            assert_eq!(old.q_pawn_maps, 0);
            assert_eq!(old.q_pawn_origins, 0);
            if cfg!(feature = "q-pawn-source") {
                assert_eq!(saved, origins);
                assert!(maps <= origins && origins <= 64 * maps && maps <= 1);
            } else {
                assert_eq!(saved + maps + origins, 0);
            }
        }
        let full = MoveList::new(board);
        let expected: Vec<_> = full
            .as_slice()
            .iter()
            .copied()
            .filter(|&mv| is_tactical(board, mv))
            .collect();
        let actual = candidate.generate_q_tactical_sourced(board);
        assert_eq!(actual.as_slice(), expected.as_slice(), "{board}");
    }

    #[test]
    fn exact_source_masks_and_tactics_match_on_2560_legal_boards() {
        let mut reference = Searcher::new(1);
        let mut candidate = Searcher::new(1);
        let mut tested = 0;
        for mut state in [1u64, 7, 42, 123, 456, 789, 20261215, 20261216] {
            let mut board = Board::default();
            for _ in 0..320 {
                check(&board, &mut reference, &mut candidate);
                tested += 1;
                let moves = MoveList::new(&board);
                if moves.is_empty() || board.halfmove_clock() >= 100 {
                    board = Board::default();
                    continue;
                }
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                board.play_unchecked(moves.as_slice()[(state % moves.len() as u64) as usize]);
            }
        }
        assert_eq!(tested, 2560);
    }

    #[test]
    fn exact_sources_preserve_ep_promotion_pins_and_check_candidates() {
        let mut reference = Searcher::new(1);
        let mut candidate = Searcher::new(1);
        for fixture in crate::fixtures::suite()
            .chain(crate::fixtures::SMOKE_OPENINGS.iter())
            .chain(crate::fixtures::MINED_SMOKE.iter())
        {
            check(
                fixture.position().unwrap().board(),
                &mut reference,
                &mut candidate,
            );
        }
        for fen in [
            "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
            "k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
            "4k3/8/8/8/3pP3/8/8/4K3 b - e3 0 1",
            "1r5k/P7/8/8/8/8/8/4K3 w - - 0 1",
            "4k3/8/8/8/8/8/p7/1R5K b - - 0 1",
            "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1",
            "4k3/8/8/8/8/8/8/r3K3 w - - 0 1",
        ] {
            check(&fen.parse().unwrap(), &mut reference, &mut candidate);
        }
    }
}

#[cfg(any(feature = "q-pawn-source", test))]
fn pawn_capture_sources(
    pawns: cozy_chess::BitBoard,
    targets: cozy_chess::BitBoard,
    color: cozy_chess::Color,
) -> cozy_chess::BitBoard {
    let left = (targets & !cozy_chess::File::A.bitboard()).0;
    let right = (targets & !cozy_chess::File::H.bitboard()).0;
    let origins = if color == cozy_chess::Color::White {
        cozy_chess::BitBoard((left >> 9) | (right >> 7))
    } else {
        cozy_chess::BitBoard((left << 7) | (right << 9))
    };
    pawns & origins
}

#[inline]
fn tt_encode_score(score: i32) -> StoredTtScore {
    #[cfg(feature = "tt-compact")]
    {
        i16::try_from(score).expect("TT score exceeds the proven signed16 range")
    }
    #[cfg(not(feature = "tt-compact"))]
    {
        score
    }
}

#[inline]
fn tt_decode_score(score: StoredTtScore) -> i32 {
    #[cfg(feature = "tt-compact")]
    {
        i32::from(score)
    }
    #[cfg(not(feature = "tt-compact"))]
    {
        score
    }
}

fn tt_entry_count(hash_mb: usize) -> usize {
    // Keep the wide-control capacity/indexing, not extra entries from packing.
    let requested = hash_mb.clamp(1, 256) * 1024 * 1024 / std::mem::size_of::<EntryData<i32>>();
    1usize << (usize::BITS - 1 - requested.leading_zeros())
}

#[cfg(test)]
mod tt_compact_tests {
    use super::*;

    #[test]
    fn every_supported_score_and_ply_normalizes_losslessly_to_signed16() {
        for score in -INF..=INF {
            for ply in 0..MAX_PLY {
                let normalized = score_to_tt(score, ply);
                assert!(i16::try_from(normalized).is_ok());
                let stored = tt_encode_score(normalized);
                assert_eq!(tt_decode_score(stored), normalized);
                assert_eq!(score_from_tt(tt_decode_score(stored), ply), score);
            }
        }
    }

    #[test]
    fn checked_score_encoding_refuses_outside_range_without_clipping() {
        for score in [i32::MIN, -40000, 40000, i32::MAX] {
            let result = std::panic::catch_unwind(|| tt_encode_score(score));
            if cfg!(feature = "tt-compact") {
                assert!(result.is_err());
            } else {
                assert_eq!(tt_decode_score(result.unwrap()), score);
            }
        }
    }

    #[test]
    fn all_hash_counts_and_indices_use_wide_capacity_while_real_bytes_shrink() {
        let wide_bytes = std::mem::size_of::<EntryData<i32>>();
        let actual_bytes = std::mem::size_of::<Entry>();
        #[cfg(target_pointer_width = "64")]
        {
            assert_eq!(wide_bytes, 24);
            assert_eq!(
                actual_bytes,
                if cfg!(feature = "tt-compact") { 16 } else { 24 }
            );
        }
        for hash in 1..=256 {
            let requested = hash * 1024 * 1024 / wide_bytes;
            let expected = 1usize << (usize::BITS - 1 - requested.leading_zeros());
            assert_eq!(tt_entry_count(hash), expected);
            for key in [0u64, 1, 7, 0x1234_5678_9abc_def0, u64::MAX] {
                assert_eq!(
                    key as usize & (tt_entry_count(hash) - 1),
                    key as usize & (expected - 1)
                );
            }
        }
        assert_eq!(tt_entry_count(0), tt_entry_count(1));
        assert_eq!(tt_entry_count(usize::MAX), tt_entry_count(256));
        let searcher = Searcher::new(1);
        let info = searcher.tt_table_info();
        assert_eq!(info.entries, tt_entry_count(1) as u64);
        assert_eq!(info.table_bytes, info.entries * actual_bytes as u64);
        assert_eq!(info.reference_entry_bytes, wide_bytes as u64);
        assert_eq!(searcher.table.capacity(), searcher.table.len());
        println!(
            "tt_layout entries={} entry_bytes={} reference_entry_bytes={} table_bytes={}",
            info.entries, info.entry_bytes, info.reference_entry_bytes, info.table_bytes
        );
    }

    #[test]
    fn entry_fields_default_zero_keys_bounds_and_all_move_forms_roundtrip() {
        let empty = Entry::default();
        assert_eq!(empty.key, 0);
        assert_eq!(tt_decode_score(empty.score), 0);
        assert!(empty.bound == Bound::Empty && empty.best.is_none());
        for key in [0u64, 1, 8, u64::MAX] {
            for bound in [Bound::Empty, Bound::Exact, Bound::Lower, Bound::Upper] {
                for from in cozy_chess::Square::ALL {
                    for to in cozy_chess::Square::ALL {
                        for promotion in std::iter::once(None).chain(Piece::ALL.map(Some)) {
                            let mv = Move {
                                from,
                                to,
                                promotion,
                            };
                            let entry = Entry {
                                key,
                                score: tt_encode_score(score_to_tt(-MATE + 5, 3)),
                                depth: 255,
                                bound,
                                best: Some(mv),
                            };
                            let copied = entry;
                            assert_eq!(copied.key, key);
                            assert_eq!(copied.best, Some(mv));
                            assert_eq!(copied.depth, 255);
                            assert!(copied.bound == bound);
                            assert_eq!(score_from_tt(tt_decode_score(copied.score), 3), -MATE + 5);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tt_first_opportunity_tests {
    use super::*;

    fn partitions(searcher: &Searcher) {
        let p = searcher.ordering_opportunity_profile();
        assert!(p.main_sorts <= searcher.profile().ordering_calls);
        assert!(p.main_moves <= searcher.profile().ordering_keys);
        assert!(p.tt_first_eligible <= p.main_sorts);
        assert!(p.tt_first_cutoffs <= p.tt_first_eligible);
        assert!(p.root_eligible <= p.tt_first_eligible && p.root_cutoffs <= p.root_eligible);
        assert!(p.root_cutoffs <= p.tt_first_cutoffs && p.root_tail_keys <= p.tt_first_tail_keys);
        assert!(p.null_eligible <= p.tt_first_eligible && p.null_cutoffs <= p.null_eligible);
        assert!(p.null_cutoffs <= p.tt_first_cutoffs);
        assert!(p.tt_first_tail_keys >= p.tt_first_cutoffs);
        assert!(p.tt_first_tail_keys <= p.main_moves - p.tt_first_cutoffs);
    }

    #[test]
    fn real_search_opportunities_partition_reset_and_do_not_survive_empty_searches() {
        let position = Position::default();
        let limits = Limits {
            depth: 4,
            ..Limits::default()
        };
        let mut searcher = Searcher::new(1);
        searcher.search(
            &position,
            limits.clone(),
            Arc::new(AtomicBool::new(false)),
            |_| {},
        );
        let first = searcher.ordering_opportunity_profile();
        partitions(&searcher);
        if cfg!(all(
            feature = "profile",
            not(feature = "reference-ordering"),
            not(feature = "lazy-ordering")
        )) {
            assert!(first.main_sorts > 0 && first.main_moves > 0);
            assert!(first.tt_first_eligible > 0 && first.root_eligible > 0);
        } else {
            assert_eq!(first, OrderingOpportunityProfile::default());
        }
        searcher.clear();
        assert_eq!(
            searcher.ordering_opportunity_profile(),
            OrderingOpportunityProfile::default()
        );
        searcher.search(&position, limits, Arc::new(AtomicBool::new(false)), |_| {});
        assert_eq!(searcher.ordering_opportunity_profile(), first);
        searcher.search(
            &position,
            Limits {
                root_moves: Some(vec![]),
                ..Limits::default()
            },
            Arc::new(AtomicBool::new(false)),
            |_| {},
        );
        assert_eq!(
            searcher.ordering_opportunity_profile(),
            OrderingOpportunityProfile::default()
        );
    }

    #[test]
    fn root_restrictions_interruption_and_draw_history_keep_eligible_counts_honest() {
        let position = Position::default();
        let allowed = crate::position::parse_move(position.board(), "h2h3").unwrap();
        for nodes in [None, Some(0), Some(300)] {
            let mut searcher = Searcher::new(1);
            let result = searcher.search(
                &position,
                Limits {
                    depth: 4,
                    nodes,
                    root_moves: Some(vec![allowed]),
                    ..Limits::default()
                },
                Arc::new(AtomicBool::new(false)),
                |_| {},
            );
            assert_eq!(result.best_move, Some(allowed));
            assert!(crate::uci::legal_pv(position.board(), &result.pv));
            assert_eq!(searcher.keys, position.history_keys());
            partitions(&searcher);
        }
        for fixture in crate::fixtures::suite().filter(|fixture| fixture.id == "history-threefold")
        {
            let mut searcher = Searcher::new(1);
            let result = searcher.search(
                &fixture.position().unwrap(),
                Limits {
                    depth: 4,
                    ..Limits::default()
                },
                Arc::new(AtomicBool::new(false)),
                |_| {},
            );
            assert_eq!(result.score, 0);
            assert_eq!(
                searcher.ordering_opportunity_profile(),
                OrderingOpportunityProfile::default()
            );
        }
    }
}

#[cfg(any(feature = "king-capture-ordering", test))]
const KING_CAPTURE_ATTACKER_RANK: i32 = 1000;

#[cfg(feature = "king-capture-ordering")]
fn ordering_key(board: &Board, mv: Move, tt_move: Option<Move>) -> (i32, u8, u8, u8) {
    let mut score = if Some(mv) == tt_move { 1_000_000 } else { 0 };
    if is_tactical(board, mv) {
        let captured = board
            .piece_on(mv.to)
            .filter(|_| !board.colors(board.side_to_move()).has(mv.to))
            .unwrap_or(Piece::Pawn);
        score += 10_000 + piece_value(captured) * 10
            - ordering_attacker_value(board.piece_on(mv.from).unwrap());
    }
    if let Some(piece) = mv.promotion {
        score += 20_000 + piece_value(piece);
    }
    (
        -score,
        mv.from as u8,
        mv.to as u8,
        mv.promotion.map_or(0, |p| p as u8 + 1),
    )
}

#[cfg(feature = "king-capture-ordering")]
fn ordering_attacker_value(piece: Piece) -> i32 {
    if piece == Piece::King {
        KING_CAPTURE_ATTACKER_RANK
    } else {
        piece_value(piece)
    }
}

#[cfg(test)]
fn frozen_ordering_key(board: &Board, mv: Move, tt_move: Option<Move>) -> (i32, u8, u8, u8) {
    let mut score = if Some(mv) == tt_move { 1_000_000 } else { 0 };
    if is_tactical(board, mv) {
        let captured = board
            .piece_on(mv.to)
            .filter(|_| !board.colors(board.side_to_move()).has(mv.to))
            .unwrap_or(Piece::Pawn);
        score +=
            10_000 + piece_value(captured) * 10 - piece_value(board.piece_on(mv.from).unwrap());
    }
    if let Some(piece) = mv.promotion {
        score += 20_000 + piece_value(piece);
    }
    (
        -score,
        mv.from as u8,
        mv.to as u8,
        mv.promotion.map_or(0, |p| p as u8 + 1),
    )
}

#[cfg(test)]
mod king_capture_order_tests {
    use super::*;

    fn check(board: &Board) {
        let moves = MoveList::new(board);
        for tt in [
            None,
            moves.as_slice().first().copied(),
            moves.as_slice().last().copied(),
        ] {
            for &mv in moves.as_slice() {
                let reference = frozen_ordering_key(board, mv, tt);
                let actual = ordering_key(board, mv, tt);
                let king_capture =
                    board.piece_on(mv.from) == Some(Piece::King) && is_tactical(board, mv);
                if cfg!(feature = "king-capture-ordering") && king_capture {
                    assert_eq!(actual.0, reference.0 - 19000, "{board} {mv}");
                    assert_eq!(
                        (actual.1, actual.2, actual.3),
                        (reference.1, reference.2, reference.3)
                    );
                    if Some(mv) != tt {
                        assert!(actual.0 < 0, "capture should outrank ordinary quiets");
                    }
                } else {
                    assert_eq!(actual, reference, "{board} {mv}");
                }
            }
            if let Some(tt) = tt {
                let mut sorted = moves.as_slice().to_vec();
                sorted.sort_unstable_by_key(|&mv| ordering_key(board, mv, Some(tt)));
                assert_eq!(sorted.first().copied(), Some(tt));
            }
        }
    }

    #[test]
    fn change_is_only_legal_king_capture_rank_on_2560_seeded_boards() {
        assert_eq!(KING_CAPTURE_ATTACKER_RANK, 1000);
        assert_eq!(piece_value(Piece::King), 20000);
        let mut tested = 0;
        for mut state in [1u64, 7, 42, 123, 456, 789, 20261215, 20261216] {
            let mut board = Board::default();
            for _ in 0..320 {
                check(&board);
                tested += 1;
                let moves = MoveList::new(&board);
                if moves.is_empty() || board.halfmove_clock() >= 100 {
                    board = Board::default();
                    continue;
                }
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                board.play_unchecked(moves.as_slice()[(state % moves.len() as u64) as usize]);
            }
        }
        assert_eq!(tested, 2560);
    }

    #[test]
    fn ordering_rank_and_tt_rules_cover_audited_histories_and_special_moves() {
        for fixture in crate::fixtures::suite()
            .chain(crate::fixtures::KING_ORDER.iter())
            .chain(crate::fixtures::MINED_SMOKE.iter())
        {
            check(fixture.position().unwrap().board());
        }
        for fen in [
            "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
            "1r5k/P7/8/8/8/8/8/4K3 w - - 0 1",
            "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1",
        ] {
            check(&fen.parse().unwrap());
        }
    }
}
