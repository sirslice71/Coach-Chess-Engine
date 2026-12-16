# TT-First Diagnostic Result

Date: 2026-12-16. Status: valid diagnostic; fixed implementation gate FAILED.

Source `620216d0b14b83e98c08e9fe742ebf6badc3bb13`;
[run 49801476696](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49801476696)
passed895 test executions, all1072 prior exact gates,160 added plain/profile
fingerprints,64 opportunity-report sentinels and all strict/compatibility/
frozen-boundary checks. No sorting/TT/eval/clock/default policy changed.

Atdepth6 withhistory:17048372 total ordering keys,13064548 eager main moves
(76.63%),53941 eligible TT-first nodes,40264 actual first-TT cutoffs,
1323281 unused tail keys. Root cutoffs0;40256 cutoffs were null-window.
Whole tail-key exposure7.761920%; withoutKiwipete8.196382%. Eleven non-short
fixtures had opportunities. Base exposure4.308835%/4.406571%.

The prospective rule required>=10% both whole/withoutKiwipete and>=6 fixtures.
Magnitude failed, even though breadth passed. Do NOT implement deferred tails,
lower the threshold, rerun unchanged or relabel this a speed opportunity win.
The compact-TT parity roles yielded the same work counts, not independent data;
their repeated gate timings do not replace prior compact-TT outcome evidence.

An additional correctness caveat was identified: a child search mutates quiet
history. Delaying key construction until afterward can change tail order.
Any future exact design must freeze history-dependent values/keys before the
child and count that snapshot cost. Tail-key volume is not automatically
removable key work or a CPU-time bound.

Next switch evidence source: report-only king-capture ordering audit on the
fixed archived packed match. Current piece_value(King)=20000 is also used as
an ordering attacker penalty, which puts non-TT legal king captures behind
quiets. That is a static-priority fact, not yet a demonstrated engine bug or
improvement. [Prospective audit](KING-CAPTURE-AUDIT-PLAN.md).
[Full diagnostic/provenance](evidence/tt-first-diagnostic-20261216.json).
