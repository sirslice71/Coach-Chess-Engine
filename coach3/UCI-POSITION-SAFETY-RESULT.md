# UCI Position Safety Result

Tested source:3528392e9da2009efdd0b093e314bd5c2e31f38b. [Run49881220959](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49881220959),job153717043590,artifact17041089077 (seven-day retention).
[Durable evidence](evidence/uci-position-safety-20261216.json).

PASS:1170 Rust test executions,all1072 frozen exact depth/nodes/score/bestmove/legal-PV comparisons,strict formatting/Clippy/default/feature/boundary gates. Retained210x16 component/210scale/1921JS-round,56x8foundation/768PST/1921sym-round gates.

New tests passed:actual halfmove metadata roundtrip;quiet/pawn/capture/castle/clone/undo;transactional overflow with resetting move atu64::MAX;invalid/high-counter boards rejected;requested legal high-clock terminal/nonterminal boards used;invalid partial position blocks all subsequentgo without stale depth output;hash/readiness cannot recover invalid state;validposition/newgame recovers;active oldworker is joined before rejection.

Rejected position is transactional internally but no longer leaves the previous board searchable. Position::fen/halfmove_clock expose actualu64 counter;Position::board exposes Cozy0.3.4's internal bounded counter. Normal-position search/eval/time-management code and frozen oracles were not changed.

Not included:root claim-draw strategy (ClaudeF3-2),complete automatic75-move/fivefold policy,full Coach2 port or strength claims. First sourcece10692/run49880288410 failed formatting;hosted formatter output applied without test waivers.
