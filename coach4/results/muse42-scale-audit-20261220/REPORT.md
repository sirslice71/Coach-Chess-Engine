# Muse 42: Exact Teacher, Portable Audit, Calibration Diagnostics

Branch codex/coach4-datagen, base 7c32b0d81f82a5de3e0a76c4835e0eb90376e2cf.
HOLD TRAINING. No playing-engine search/eval/default calibration changes.

## S1: The Same Labelling Path

The Python audit no longer uses python-chess for SF labels. It launches a
persistent Rust --audit-teacher bridge for each worker, calling the unchanged
datagen::uci::Teacher::label (ucinewgame, Clear Hash, readiness, go nodes) and
score_units::from_wdl_scaled at 1.0. Raw cp, W/D/L, mate and nodes come from the
same parser; lowerbound/upperbound rows cannot replace an exact score.
Production generation and its label policy are not modified.

Rust transcript tests run on all 64 committed fixture FENs, with a final
lowerbound and upperbound after an exact score, both orientations, and bound-only
refusal. CI compares the complete audit CSV against independent calls to the
Rust production teacher for every quiet entry in the authorized fixture.

## S2: Detached Package

The executable resolves the audit script beside itself before repo fallback.
Python resolves both Rust tools beside itself before an explicit repository
build fallback. An extracted package needs Python 3 standard library and SF19;
it does not need python-chess, Cargo or repository-relative working directories.
CI copies actual binaries/scripts to a detached folder and runs them from a
different cwd. CARGO_TARGET_DIR remains supported for source builds.

## Additional Diagnostics

Report ratios and signed/absolute expected-score percentage-point differences
in both |Leela| and |new label| buckets, including counts/zero denominators.
Ratios condition on either score, so neither table alone proves a scale.
"Win chance" here is expected game score W+D/2, not P(win) alone.

Use the BINPACK producer-linked NNUE-export conversion, not Lc0's UCI display
formula:
cp = round(660.6*Q/(1-0.9751875*Q^10)); invert monotonically, p=(Q+1)/2.
New-label p = sigmoid(capped label/400); rounded/clipped information loss remains.

Provenance:
- https://robotmoon.com/nnue-training-data/ links the producer's converter.
- https://github.com/linrock/lc0-data-converter/blob/master/rescore_tar_files.sh
  selects nnue-best-score and its Dockerfile selects Tilps/lc0 rescore_tb.
- https://github.com/Tilps/lc0/blob/a69c7fb1f2aefce9a8f22e6fa867e466c1d3687e/src/selfplay/loop.cc#L440-L457
  defines the NNUE-export conversion. Source hash pinned, equation independently
  implemented. The binpack stores no original Q/WDL or converter revision, so
  exact per-file provenance is inferred, not independently provable from bytes.
  Integer-score inversion is approximate within original score rounding.

Candidate map: aggregate tied labels, form 17 ordered bins of distinct x values,
weighted pool-adjacent-violators fit of mean Leela cp, linear interpolation.
Print all knots and compare cp RMSE/MAE with a through-zero slope fitted on the
SAME training rows. Also use a deterministic whole-chunk 20%-ish holdout, not
position-wise splits. Only these are candidate calibration diagnostics, not an
approved production transform; tails/capped ties and cross-engine search error
can dominate. No automatic factor or monotone map is applied.

All private rows/CSV/JSON/fit statistics stay on Sir's PC. Only the separately
authorized original 4 KB and 64 decoded rows are public under their ODbL notice.
No new dataset samples are uploaded to CI or committed.

## Full Command Prompt Commands

After any active generator exits, update the separate worktree:

    cd /d G:\coach4-datagen && git pull --ff-only origin codex/coach4-datagen

Read-only 2,000-position audit, one teacher worker:

    cd /d G:\coach4-datagen && coach4\pack\RUN_LEELA_SCALE_AUDIT.cmd -Binpack G:\nnue-data\test80-2024-01-jan-2tb7p.min-v2.v6.binpack -Positions 2000 -Workers 1

The audit prints both bucket tables, expected-score gaps, slope fits and knot
tables, and saves AUDIT-SUMMARY.txt, CSV, JSON, sampler.log and COMPLETE in a NEW
audit folder. It never changes a training dataset or invokes training.

## Raw-CP Addendum

The same unchanged sampled rows and exact same held-out chunk IDs also fit
Leela cp against raw_stockfish_cp_white: through-zero, linear and 17-knot
monotone models, cp RMSE/MAE and expected-score signed/absolute/RMSE residuals.
Compare models in Leela native expected-score space AFTER transforming their
predicted cp to Leela cp. This is distinct from the uncalibrated label-vs-Q
difference tables. No new SF searches are needed to change report views.

raw-cp-monotone-map.json is an explicit input-qualified candidate map. It is
not applied automatically. Offline relabel supports exactly one of --label-scale
(WDL), --raw-cp-scale or --raw-cp-map; raw mode has an explicit optional
--label-cap (default 1000, 1..10000) and separate source/transform metadata.
Raw mode preserves raw cp and W/D/L audit columns, recomputes weights/histograms,
and refuses any mate/post-cutoff source score; production already excludes these.
It writes a NEW complete training-only copy; original data and PGN are untouched.
Validator and trainer preflight recognize the explicit transform/cap, but neither
changes trainer SCALE, starts training nor approves calibration. Resume refuses
all training-only copies. Missing/ambiguous/non-monotone maps fail closed.

CI validates source-byte preservation, both transform modes, unchanged raw
columns and games, rejected resumes, valid caps, malformed maps and default-WDL
parity. Offline tests forbid any subprocess creation during the rewrite.

An explicit identity-scale mechanics example, NOT a training recommendation:

    cd /d G:\coach4-datagen && coach4\pack\RELABEL_LATEST.cmd -RawCpScale 1 -LabelCap 2500

No transform is chosen by default; the launcher requires an explicit selection.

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
