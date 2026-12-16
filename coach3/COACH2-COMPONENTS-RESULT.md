# Coach2 King, Bishop And Scaling Component Result

Tested source: 79bc5774a08eb006fd1faf5ab0aa2985e4caa4e7.
[Hosted run](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49871502902), job153682651773, artifact17035418706 (seven-day retention).
[Durable summary](evidence/coach2-components-20261216.json).

PASS:1128 Rust test executions;all1072 existing exact depth/nodes/score/bestmove/legal-PV comparisons;strict formatting,Clippy,default/frozen boundaries and existing feature gates.

New isolated coach2-eval component checker:210 independently validated/recreated default positions x16 fields,210 endgame scale/scaled-total rows,1921 JavaScript signed-round cases. Retained original56x8 foundation checks,768 literal PST values and1921 symmetric-round cases. King pawn shield/mop-up/default-zero safety,static bishop pair,per-side non-king material and endgame scaling match the pinned released reference. Full evaluator total is supplied to the scale probe;this does NOT mean Rust computes the remaining HCE terms yet.

Six normative boundary tests passed in default and optimized contexts:mate child at rule50=100;irrelevant,relevant and pinned-illegal EP full-history repetition;static bishop-pair versus dead-position search semantics;illegal nonmoving-king input rejection. Five audit observer tests passed,including exact pending-field allowlisting and unknown/misspelled-field failures.

No engine default/search/clock/dispatch promotion. Feature remains OFF by default. No Coach3-v-Coach2 match or strength claim. Existing TT descriptive timing output is regression-harness output,not a new experiment to promote.

Earlier a052558/run49870449716 failed formatting;79bc577 applied hosted rustfmt output and added the observer allowlist fix. No failed oracle was waived.

Next:fix invalid-position/high-halfmove UCI safety separately,then continue remaining released evaluation components. Broadened Muse447-row data remains received/inspected,not yet independently integrated.
