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
