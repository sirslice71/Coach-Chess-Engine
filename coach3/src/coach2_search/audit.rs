//! Independent, untuned search candidates. None is enabled by default.
use super::tt::MATE_THRESHOLD;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AuditOptions {
    pub improving_lmr: bool,
    pub improving_lmr_both: bool,
    pub improving_margins: bool,
    pub iir: bool,
    pub probcut: bool,
    pub multi_cut: bool,
    pub pv_reduction_guard: bool,
    pub quiet_pruning_guard: bool,
}
impl AuditOptions {
    pub fn tracks_evaluation(self) -> bool {
        self.improving_lmr || self.improving_lmr_both || self.improving_margins
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct AuditStats {
    pub improving_nodes: u64,
    pub lmr_adjustments: u64,
    pub iir_reductions: u64,
    pub probcut_attempts: u64,
    pub probcut_cutoffs: u64,
    pub multicut_attempts: u64,
    pub multicut_cutoffs: u64,
}
#[derive(Clone, Copy, Debug)]
struct Sample {
    score: i32,
    white: bool,
}
#[derive(Clone, Debug, Default)]
pub(crate) struct EvalHistory {
    samples: Vec<Option<Sample>>,
}
impl EvalHistory {
    pub fn clear(&mut self) {
        self.samples.clear();
    }
    pub fn enter(&mut self, ply: usize) {
        self.samples.truncate(ply);
        self.samples.resize(ply + 1, None);
    }
    pub fn record(&mut self, ply: usize, score: i32, white: bool) -> bool {
        let sample = (score.abs() < MATE_THRESHOLD).then_some(Sample { score, white });
        let improving = ply >= 2
            && self.samples[ply - 1].is_some()
            && sample.is_some_and(|now| {
                self.samples[ply - 2].is_some_and(|old| old.white == white && now.score > old.score)
            });
        self.samples[ply] = sample;
        improving
    }
}
pub(crate) fn improving_lmr(reduction: i32, improving: bool) -> i32 {
    (reduction - i32::from(improving)).max(0)
}
pub(crate) fn improving_lmr_both(reduction: i32, improving: bool, pv_node: bool) -> i32 {
    if pv_node {
        reduction
    } else {
        (reduction + if improving { -1 } else { 1 }).max(0)
    }
}
pub(crate) fn rfp_margin(base: i32, improving: bool) -> i32 {
    base - if improving { 50 } else { 0 }
}
pub(crate) fn futility_margin(base: i32, improving: bool) -> i32 {
    base + if improving { 50 } else { 0 }
}
pub(crate) const IIR_MIN_DEPTH: i32 = 6;
pub(crate) const PROBCUT_MIN_DEPTH: i32 = 6;
pub(crate) const PROBCUT_MARGIN: i32 = 150;
pub(crate) const PROBCUT_MAX_CAPTURES: usize = 8;
pub(crate) const MULTICUT_MIN_DEPTH: i32 = 7;
pub(crate) const MULTICUT_MOVES: usize = 6;
pub(crate) const MULTICUT_REQUIRED: usize = 3;

#[derive(Clone, Copy, Debug)]
pub(crate) struct PruneGate {
    pub root: bool,
    pub in_check: bool,
    pub repetition: bool,
    pub excluded: bool,
    pub null_allowed: bool,
    pub alpha: i32,
    pub beta: i32,
    pub non_pawn: usize,
    pub promotion_ready: bool,
    pub probing: bool,
}
impl PruneGate {
    pub fn allows(self) -> bool {
        !self.probing
            && !self.root
            && !self.in_check
            && !self.repetition
            && !self.excluded
            && self.null_allowed
            && self.beta == self.alpha + 1
            && self.alpha.abs() < MATE_THRESHOLD
            && self.beta.abs() < MATE_THRESHOLD
            && self.non_pawn >= 4
            && !self.promotion_ready
    }
}
pub(crate) fn pv_lmr_allowed(pv_node: bool, guard: bool) -> bool {
    !pv_node || !guard
}
pub(crate) fn quiet_pruning_allowed(depth: i32, searched_quiets: usize) -> bool {
    let minimum = match depth {
        1 | 2 => 8,
        3 => 12,
        _ => 0,
    };
    searched_quiets >= minimum
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_and_independent_switches() {
        let off = AuditOptions::default();
        assert!(!off.tracks_evaluation() && !off.iir && !off.probcut && !off.multi_cut);
        assert!(AuditOptions {
            improving_lmr: true,
            ..off
        }
        .tracks_evaluation());
        assert!(AuditOptions {
            improving_lmr_both: true,
            ..off
        }
        .tracks_evaluation());
        assert!(AuditOptions {
            improving_margins: true,
            ..off
        }
        .tracks_evaluation());
    }
    #[test]
    fn improving_is_same_side_two_real_plies_and_never_a_stale_sibling() {
        let mut h = EvalHistory::default();
        h.enter(0);
        assert!(!h.record(0, 10, true));
        h.enter(1);
        assert!(!h.record(1, 5, false));
        h.enter(2);
        assert!(h.record(2, 11, true));
        h.enter(2);
        assert!(!h.record(2, 10, true));
        h.enter(2);
        assert!(!h.record(2, 99, false));
        h.enter(1); // null/check nodes do not record a static evaluation
        h.enter(2);
        assert!(!h.record(2, 99, true));
        h.clear();
        h.enter(0);
        h.record(0, MATE_THRESHOLD, true);
        h.enter(1);
        h.record(1, 0, false);
        h.enter(2);
        assert!(!h.record(2, 100, true));
    }
    #[test]
    fn improvement_constants_are_bounded_and_unknown_is_baseline() {
        assert_eq!(improving_lmr(0, true), 0);
        assert_eq!(improving_lmr(3, true), 2);
        assert_eq!(improving_lmr(3, false), 3);
        assert_eq!(rfp_margin(300, true), 250);
        assert_eq!(rfp_margin(300, false), 300);
        assert_eq!(futility_margin(200, true), 250);
        assert_eq!(futility_margin(200, false), 200);
    }
    #[test]
    fn improving_both_adjusts_only_non_pv_and_keeps_a_positive_child_depth() {
        assert_eq!(improving_lmr_both(3, true, false), 2);
        assert_eq!(improving_lmr_both(3, false, false), 4);
        assert_eq!(improving_lmr_both(0, true, false), 0);
        assert_eq!(improving_lmr_both(0, false, false), 1);
        for improving in [false, true] {
            assert_eq!(improving_lmr_both(3, improving, true), 3);
            let reduction = improving_lmr_both(8, improving, false);
            assert_eq!((2 - reduction).max(1), 1);
        }
        // The existing one-sided experiment still leaves non-improving unchanged.
        assert_eq!(improving_lmr(3, true), 2);
        assert_eq!(improving_lmr(3, false), 3);
    }
    #[test]
    fn speculative_guards_and_quiet_floors() {
        let good = PruneGate {
            root: false,
            in_check: false,
            repetition: false,
            excluded: false,
            null_allowed: true,
            alpha: -1001,
            beta: -1000,
            non_pawn: 4,
            promotion_ready: false,
            probing: false,
        };
        assert!(good.allows());
        assert!(!pv_lmr_allowed(true, true));
        assert!(pv_lmr_allowed(true, false));
        assert!(pv_lmr_allowed(false, true));
        for bad in [
            PruneGate { root: true, ..good },
            PruneGate {
                in_check: true,
                ..good
            },
            PruneGate {
                repetition: true,
                ..good
            },
            PruneGate {
                excluded: true,
                ..good
            },
            PruneGate {
                null_allowed: false,
                ..good
            },
            PruneGate {
                alpha: -2000,
                ..good
            },
            PruneGate {
                alpha: MATE_THRESHOLD,
                beta: MATE_THRESHOLD + 1,
                ..good
            },
            PruneGate {
                non_pawn: 2,
                ..good
            },
            PruneGate {
                promotion_ready: true,
                ..good
            },
            PruneGate {
                probing: true,
                ..good
            },
        ] {
            assert!(!bad.allows());
        }
        for depth in [1, 2] {
            assert!(!quiet_pruning_allowed(depth, 7));
            assert!(quiet_pruning_allowed(depth, 8));
        }
        assert!(!quiet_pruning_allowed(3, 11));
        assert!(quiet_pruning_allowed(3, 12));
    }
}
