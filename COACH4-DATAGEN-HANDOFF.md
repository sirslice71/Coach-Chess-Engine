# Datagen Handoff: Exact Teacher + Raw-CP Calibration Candidate

Only codex/coach4-datagen. HOLD TRAINING; no calibration applied by default.
No pushes to coach4/*, merge/tag/release or engine search/eval changes.
The final docs commit follows verified code; see evidence below.

Muse 42 S1: Python audit labels now call the unchanged Rust production
Teacher::label and converter through --audit-teacher JSON-lines workers.
Exact-score/WDL row selection excludes bounds; both orientations tested on the
64-row committed fixture. Actual fixture audit equals direct teacher labels.

S2: helper resolves beside executable; Python resolves decoder/datagen beside
itself, with repository fallback only for source builds. Detached temp-folder
integration works outside the repo, including spaces and Windows short paths.
Packaged audit needs Python standard library, no python-chess/Cargo/repo.

Fresh private 2,000-position SF19 audit is complete. SAME sampled FENs as before,
50,000 nodes, 1 thread, Hash 16, one worker. Old Python-driven fits superseded.
The producer-linked NNUE-export cp/Q formula, not display tan, is documented;
original Q/WDL and exact converter revision are absent from binpack.
Both conditioning axes and signed/absolute expected-score gaps are reported.

Raw-cp addendum: same held-out chunks fit Leela cp vs WDL labels AND raw SF cp,
through-zero, linear and 17-knot monotone, with cp and native expected-score
residuals. Private report prefers a raw-cp monotone candidate over a blanket
scalar. Additional rounded-map cap sensitivity is included. Candidate only:
independent self-play-distribution validation is still needed before training.

Private evidence:
G:\nnue-data\leela-scale-audit\muse42-2000-be73048-analysis
Includes CSV, JSON, full text tables/knots, explicit-input raw-cp map, COMPLETE.
Do NOT commit/upload rows, map, fit statistics or other private dataset content.
Only the previously authorized original 4 KB/64-row fixture is public, ODbL.

Offline relabel: explicit mutually exclusive --label-scale, --raw-cp-scale or
--raw-cp-map. NEW output only, original data/PGN unchanged, no SF searches.
Raw copies declare raw-sf-calibrated-to-leela-cap-v1, embedded transform/cap,
training-only and no generation resume. Cap explicit 1..10000, default 1000.
Validator/trainer preflight understand the declared transform/cap. Numerical
trainer SCALE=400 and live generation defaults are unchanged.
Nothing was relabelled in Sir's real dataset and no training was invoked.
All previous N-S8/STOP/ACTIVE_RUN/locking/resume protections retained.

Full cmd.exe commands are in coach4/datagen/README.md and Muse 42 report.
Do not disturb G:\coach4 or update G:\coach4-datagen while an older binary runs.
User was given an optional exact-source raw-map relabel command privately.
Wait for Sir's decision; do not silently train/adopt a map. Preserve the
below-5%-remaining five-hour usage handoff rule.

## Verified Completion

Verified implementation: be73048e9fa542f15488ca230fbca3ccc4cf9af6.
Combined Windows/Linux GREEN:
https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50671307449
217 default + 265 datagen Rust tests per platform, strict Clippy/format/locks,
frozen-fixture teacher parity, detached actual package, 8 statistics tests,
3 relabel math tests, source-preserving WDL/raw-scale/raw-map rewrites with
subprocess creation forbidden, checker/trainer cap guards, lifecycle/legal
replay, PS7 and native Windows PowerShell 5.1 checks.

S1/S2-only Windows/Linux GREEN:
https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50670065968
SHA-verified tools from 5e98f7d were used for the fresh private 2,000-position
audit: exact production Rust teacher, SF19, 50,000 nodes, 1 thread, Hash 16,
one worker. All FENs matched the earlier frozen sample; old Python-driven
fit evidence is superseded. The teacher/bridge/converter source is unchanged
between that verified build and the combined implementation.

Combined-run SHA-verified statistics code then analysed those SAME freshly
scored rows, adding the raw-cp models without further SF searches. Same held-out
chunk IDs for WDL and raw cp. Private evidence:
G:\nnue-data\leela-scale-audit\muse42-2000-be73048-analysis
CSV, audit.json, AUDIT-SUMMARY.txt, 17-knot raw-cp-monotone-map.json and COMPLETE.
Additional sensitivity evaluates actual rounded maps at caps 1000 and 2500.
The local report suggests a raw-cp monotone candidate for further validation,
not a globally applied scalar. Training remains HOLD.

Only the separately authorized original 4 KB/64-row fixture is public. Private
sample rows, raw results, fitted knots and measured fit statistics were NOT
committed/uploaded. No production dataset was relabelled, no training/strength
match was run, no engine search/eval/default calibration was changed. No local
source checkout rebuild/update; CI tools ran from a detached package. No merge,
tag, release or pushes outside codex/coach4-datagen. Final docs commit only.
